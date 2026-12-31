<script setup lang="ts">
import type { HubFormer, HubStatus } from '~/api/types'
import { ApiError } from '~/api/types'

// DalyHub: подключить этот сервер по коду, перенести людей с прежнего центра входа, отключить.
// Подключение из окружения здесь только видно
definePageMeta({ layout: 'admin' })

const bridge = useBridge()
const toast = useToast()
const lang = useLang()
const { t } = useScopedI18n('pages.admin.hub')
useHead({ title: () => t('title') })

const { data, state, load } = useLoad<HubStatus>(() => bridge.admin.hub())
const byEnv = computed(() => data.value?.source === 'env')
// Хаб забыл этот сервер: переподключить можно сразу, не отключая
const form = computed(() => !!data.value && (!data.value.connected || (data.value.hub?.state === 'denied' && !byEnv.value)))

const url = ref('')
// Подключают заново к тому же Хабу: адрес уже известен
watch(form, (on) => {
  if (on && !url.value) url.value = data.value?.hub?.url ?? ''
})
const code = ref('')
const error = ref<string | null>(null)
const busy = ref(false)
const ERRORS = ['bad_url', 'bad_code', 'hub_unreachable', 'hub_by_env', 'too_many_requests', 'hub_too_old', 'no_hub']
const reason = (e: unknown) => t(`errors.${e instanceof ApiError && ERRORS.includes(e.code) ? e.code : 'unknown'}`)

async function pair() {
  if (busy.value || !url.value.trim() || !code.value.trim()) return
  busy.value = true
  error.value = null
  try {
    data.value = await bridge.admin.pairHub({ url: url.value.trim(), code: code.value.trim() })
    code.value = ''
    toast.show({ text: t('paired', { name: data.value.hub?.name ?? 'DalyHub' }), icon: 'ph:check' })
  }
  catch (e) {
    error.value = reason(e)
  }
  finally {
    busy.value = false
  }
}

const host = (issuer: string) => {
  try {
    return new URL(issuer).host
  }
  catch {
    return issuer
  }
}

const status = computed(() => {
  const hub = data.value?.hub
  if (!hub) return null
  const seen = hub.lastSeenAt ? formatRelative(hub.lastSeenAt, lang.value) : null
  return {
    tone: hub.state === 'ok' ? 'ok' as const : hub.state === 'silent' ? 'warn' as const : 'bad' as const,
    label: t(`state.${hub.state}`),
    // Когда был последний разговор, важно, только если Хаб замолчал
    note: hub.state === 'silent' && seen ? t('seen', { when: seen }) : null,
  }
})
const computer = computed(() => {
  const agent = data.value?.agent
  if (!agent) return t('computer.unknown')
  if (!agent.shared) return t('computer.none')
  return `${agent.shared.name} · ${t(agent.shared.online ? 'computer.online' : 'computer.offline')}`
})

function formerText(f: HubFormer) {
  const p = { n: f.people, from: host(f.issuer) }
  if (f.known == null) return t('former.unknown', p, f.people)
  return f.known ? t('former.known', { ...p, known: f.known }, f.people) : t('former.none', p, f.people)
}
const moving = ref<string | null>(null)
async function move(f: HubFormer) {
  moving.value = f.issuer
  try {
    const r = await bridge.admin.moveToHub(f.issuer)
    const parts = [t('moved', { n: r.moved }), r.left ? t('left', { n: r.left }) : null, r.conflicts ? t('conflicts', { n: r.conflicts }) : null]
    toast.show({ text: parts.filter(Boolean).join(' · '), icon: 'ph:check' })
    data.value = await bridge.admin.hub()
  }
  catch (e) {
    toast.error(reason(e))
  }
  finally {
    moving.value = null
  }
}

const leaving = ref(false)
const back = ref(true)
const off = ref(false)
const relocated = computed(() => !!data.value?.moved.length)
watch(leaving, (open) => {
  if (open) back.value = true
})
async function unpair() {
  off.value = true
  try {
    await bridge.admin.unpairHub(relocated.value && back.value)
    leaving.value = false
    await load()
    toast.show({ text: t('unpaired'), icon: 'ph:check' })
  }
  catch (e) {
    toast.error(reason(e))
  }
  finally {
    off.value = false
  }
}
</script>

<template>
  <div class="ap hb">
    <header class="ap-head">
      <h1 class="ap-title">{{ t('title') }}</h1>
    </header>

    <AdminState :loading="state === 'loading'" :error="state === 'error'" :rows="3" @retry="load">
      <template v-if="data">
        <SettingsGroup v-if="data.hub && status" :footnote="byEnv ? t('env') : undefined">
          <SettingsRow :description="status.note ?? undefined">
            <template #title>
              <a class="hb__name" :href="data.hub.url" target="_blank" rel="noopener">{{ data.hub.name }}<Icon name="ph:arrow-up-right" /></a>
            </template>
            <AdminStatus :tone="status.tone">{{ status.label }}</AdminStatus>
          </SettingsRow>
          <SettingsRow v-if="data.hub.state !== 'denied'" :title="t('computer.title')" :description="computer" />
          <template v-for="f in data.former" :key="f.issuer">
            <SettingsRow v-if="f.known" :title="formerText(f)" stack>
              <UiButton size="sm" :loading="moving === f.issuer" :disabled="!!moving" @click="move(f)">{{ t('move') }}</UiButton>
            </SettingsRow>
            <SettingsRow v-else :title="formerText(f)" />
          </template>
          <SettingsRow v-for="m in data.moved" :key="m.issuer" :title="t('movedFrom', { from: host(m.issuer), n: m.people })" :description="formatShortDate(m.at, lang)" />
          <SettingsRow v-if="!byEnv" as="button" danger :title="t('unpair')" @click="leaving = true" />
        </SettingsGroup>

        <form v-if="form" class="hb__form" novalidate @submit.prevent="pair">
          <p class="hb__lead">{{ data.connected ? t('again') : t('lead') }}</p>
          <input
            v-model="url"
            class="hb__input"
            type="text"
            inputmode="url"
            autocapitalize="none"
            autocorrect="off"
            spellcheck="false"
            maxlength="300"
            :aria-label="t('url')"
            :placeholder="t('urlPlaceholder')"
          >
          <input
            v-model="code"
            class="hb__input"
            type="text"
            autocomplete="off"
            autocapitalize="characters"
            autocorrect="off"
            spellcheck="false"
            maxlength="40"
            :aria-label="t('code')"
            :aria-describedby="error ? 'hub-error' : undefined"
            placeholder="PAIR-XXXX-XXXX"
          >
          <p v-if="error" id="hub-error" class="hb__error" role="alert">{{ error }}</p>
          <UiButton type="submit" variant="primary" :loading="busy" :disabled="!url.trim() || !code.trim()">{{ t('pair') }}</UiButton>
        </form>
      </template>
    </AdminState>

    <UiModal v-model:open="leaving" :title="t('leave.title')" :width="400">
      <div class="hb__leave">
        <p>{{ t('leave.text') }}</p>
        <UiSwitch v-if="relocated" v-model="back" :label="t('leave.back')" :hint="back ? undefined : t('leave.stuck')" />
        <div class="hb__actions">
          <UiButton size="lg" block @click="leaving = false">{{ t('leave.cancel') }}</UiButton>
          <UiButton size="lg" block variant="danger" :loading="off" @click="unpair">{{ t('unpair') }}</UiButton>
        </div>
      </div>
    </UiModal>
  </div>
</template>

<style scoped>
.hb { max-width: 760px; }
.hb__name { display: inline-flex; align-items: center; gap: 6px; color: inherit; text-decoration: none; }
.hb__name :deep(.iconify) { color: var(--text-3); font-size: 14px; }
.hb__name:hover { text-decoration: underline; text-underline-offset: 3px; }
.hb__form { display: flex; flex-direction: column; align-items: flex-start; gap: 12px; max-width: 420px; }
.hb__lead { margin: 0 0 4px; line-height: 1.5; color: var(--text-2); text-wrap: pretty; }
.hb__input {
  width: 100%;
  height: 48px;
  padding: 0 18px;
  border: 0;
  border-radius: var(--r-pill);
  background: var(--fill-1);
  box-shadow: inset 0 0 0 1px var(--line);
  color: var(--text-1);
  font: inherit;
  font-size: 16px;
}
.hb__input::placeholder { color: var(--text-4); }
.hb__input:focus-visible { outline: none; background: var(--fill-2); box-shadow: inset 0 0 0 1.5px var(--focus); }
.hb__error { margin: 0; padding: 0 18px; color: var(--danger); font-size: var(--fs-small); }
.hb__leave { display: flex; flex-direction: column; gap: 20px; padding: 0 20px 20px; }
.hb__leave p { margin: 0; color: var(--text-2); text-wrap: pretty; }
.hb__actions { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
@media (pointer: fine) {
  .hb__input { height: 44px; font-size: 15px; }
}
@media (max-width: 699px) {
  .hb__form { max-width: none; }
  .hb__form :deep(.btn) { width: 100%; }
}
</style>
