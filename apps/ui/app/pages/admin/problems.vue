<script setup lang="ts">
import type { Problem, ProblemList } from '~/api/types'

// Проблемы: о чём люди пишут в «Сообщить о проблеме». Что не ушло разработчикам само — issue заводят
// отсюда, из текста без личного
definePageMeta({ layout: 'admin' })

const bridge = useBridge()
const toast = useToast()
const lang = useLang()
const { refresh: refreshCounts } = useAdminCounts()
const { t } = useScopedI18n('pages.admin.problems')
useHead({ title: () => t('title') })

const show = ref<'open' | 'all'>('open')
const { data, state, load } = useLoad<ProblemList>(() => bridge.admin.problems(show.value === 'all'))
watch(show, () => void load())

const busy = ref<string | null>(null)
async function resolve(p: Problem) {
  busy.value = p.id
  try {
    await bridge.admin.resolveProblem(p.id)
    await Promise.all([load(), refreshCounts()])
  }
  catch {
    toast.error(t('failed'))
  }
  finally {
    busy.value = null
  }
}
const status = (p: Problem) => (p.resolvedAt ? t('resolved') : p.sentAt ? t('sent') : p.waiting ? t('waiting') : null)
// Версия сервера важна, когда приложение от неё отстало
const server = (p: Problem) => (p.app.split(' ')[0] === p.server ? null : t('server', { version: p.server }))
const meta = (p: Problem) => [p.userName, formatRelative(p.createdAt, lang.value), problemWhere(p), server(p), status(p)].filter(Boolean).join(' · ')
const byHand = (p: Problem) => !p.sentAt && !p.waiting && !p.resolvedAt
</script>

<template>
  <div class="ap">
    <header class="ap-head">
      <h1 class="ap-title">{{ t('title') }}</h1>
      <UiSegmentedControl v-model="show" size="sm" :label="t('filter')" :options="[{ value: 'open', label: t('open') }, { value: 'all', label: t('all') }]" />
    </header>

    <AdminState
      :loading="state === 'loading'"
      :error="state === 'error'"
      :empty="!!data && !data.items.length"
      :empty-title="t('none')"
      :empty-text="t('noneText')"
      @retry="load"
    >
      <ul v-if="data" class="pr">
        <li v-for="p in data.items" :key="p.id" class="pr__row" :class="{ 'is-done': p.resolvedAt }">
          <div class="pr__main">
            <p class="pr__text">{{ p.text }}</p>
            <p class="pr__meta">{{ meta(p) }}</p>
            <AdminProblemShot v-if="p.shot" :id="p.id" />
            <details v-if="p.trail.length" class="pr__steps">
              <summary>{{ t('steps') }}</summary>
              <ol>
                <li v-for="(s, i) in p.trail" :key="i"><span class="tnum">{{ stepAgo(s) }}</span>{{ s.what }}</li>
              </ol>
            </details>
          </div>
          <div v-if="!p.resolvedAt" class="pr__actions">
            <UiButton v-if="data.repository && byHand(p)" size="sm" variant="ghost" :href="issueLink(data.repository, p)" target="_blank" rel="noopener">{{ t('issue') }}</UiButton>
            <UiButton size="sm" :loading="busy === p.id" @click="resolve(p)">{{ t('resolve') }}</UiButton>
          </div>
        </li>
      </ul>
    </AdminState>
  </div>
</template>

<style scoped>
.pr { margin: 0; padding: 0; list-style: none; }
.pr__row { display: flex; align-items: center; gap: 16px; padding: 14px 0; border-bottom: 1px solid var(--hair); }
.pr__row:last-child { border-bottom: 0; }
.pr__row.is-done { opacity: 0.6; }
.pr__main { flex: 1; min-width: 0; }
.pr__text { margin: 0; line-height: 1.45; white-space: pre-line; overflow-wrap: anywhere; }
.pr__meta { margin: 4px 0 0; font-size: var(--fs-small); color: var(--text-3); overflow-wrap: anywhere; }
.pr__steps { margin-top: 8px; font-size: var(--fs-small); color: var(--text-3); }
.pr__steps summary { width: fit-content; cursor: pointer; }
.pr__steps summary:hover { color: var(--text-1); }
.pr__steps ol { margin: 6px 0 0; padding: 0; list-style: none; line-height: 1.6; overflow-wrap: anywhere; }
.pr__steps li { display: flex; gap: 10px; }
.pr__steps li span { flex: none; min-width: 44px; }
.pr__actions { display: flex; flex: none; gap: 8px; }
@media (max-width: 699px) {
  .pr__row { flex-direction: column; align-items: stretch; gap: 10px; }
  .pr__actions { justify-content: flex-end; }
  .pr__steps summary { padding: 10px 0; }
}
</style>
