<script setup lang="ts">
// «Сообщить о проблеме»: строка в «О приложении» и окно с одним полем. Версию добавляет сервер, экран —
// тот, с которого человек пришёл в настройки. Демо и старому серверу сообщать нельзя — строки нет
const bridge = useBridge()
const auth = useAuthStore()
const toast = useToast()
const { t } = useScopedI18n('components.settings.Problem')

const open = ref(false)
// Недописанное не пропадает, если окно закрыли случайно
const text = ref('')
const busy = ref(false)
const readers = computed(() => auth.me?.problems ?? null)
const account = useAccountSettings()
const share = computed({ get: () => account.settings.shareProblems !== false, set: v => void account.update({ shareProblems: v }) })

async function send() {
  if (!text.value.trim() || busy.value) return
  busy.value = true
  const back = (history.state as { back?: string | null } | null)?.back
  try {
    await bridge.reportProblem({ text: text.value.trim(), screen: back ? screenOf(back) : null })
    open.value = false
    text.value = ''
    toast.show({ text: t('sent'), icon: 'ph:check-circle' })
  }
  catch {
    toast.error(t('failed'))
  }
  finally {
    busy.value = false
  }
}
</script>

<template>
  <SettingsRow v-if="readers" as="button" :title="t('title')" @click="open = true">
    <Icon name="ph:caret-right" class="pb__chev" aria-hidden="true" />
  </SettingsRow>
  <SettingsRow v-if="readers === 'developers'" :title="t('share')" :description="t('shareNote')">
    <UiSwitch v-model="share" :label="t('share')" hide-label />
  </SettingsRow>
  <UiModal v-model:open="open" :title="t('title')" :width="440">
    <form class="pb" @submit.prevent="send">
      <textarea v-model="text" class="pb__text" rows="5" maxlength="2000" autofocus :placeholder="t('hint')" :aria-label="t('what')" />
      <p class="pb__note">{{ t(readers === 'developers' && share ? 'toDevelopers' : 'toAdmin') }}</p>
      <UiButton type="submit" variant="primary" size="lg" block :loading="busy" :disabled="!text.trim()">{{ t('send') }}</UiButton>
    </form>
  </UiModal>
</template>

<style scoped>
.pb__chev { font-size: 18px; color: var(--text-3); }
.pb { display: flex; flex-direction: column; gap: 12px; padding: 0 20px 16px; }
.pb__text {
  width: 100%;
  min-height: 120px;
  padding: 10px 12px;
  border: 0;
  border-radius: var(--r-3);
  background: var(--fill-1);
  box-shadow: inset 0 0 0 1px var(--hair);
  color: var(--text-1);
  font: inherit;
  font-size: var(--fs-body);
  line-height: 1.4;
  resize: none;
  outline: none;
}
.pb__text::placeholder { color: var(--text-3); }
.pb__text:focus { box-shadow: inset 0 0 0 1px var(--focus); }
.pb__note { margin: 0; font-size: var(--fs-small); line-height: 1.45; color: var(--text-3); }
@media (max-width: 699px) {
  .pb { padding-bottom: 8px; }
  .pb__text { font-size: 16px; }
}
</style>
