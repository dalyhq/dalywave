<script setup lang="ts">
// «Сообщить о проблеме»: строка в «О приложении» и окно с одним полем. Экран — тот, с которого человек
// пришёл в настройки, последние шаги добавляются сами, снимок — только руками. Демо и старому серверу
// сообщать нельзя — строки нет
const bridge = useBridge()
const auth = useAuthStore()
const toast = useToast()
const { t } = useScopedI18n('components.settings.Problem')

const open = ref(false)
// Недописанное не пропадает, если окно закрыли случайно
const text = ref('')
/** Снимок экрана в base64 */
const shot = ref('')
const busy = ref(false)
const readers = computed(() => auth.me?.problems ?? null)
const account = useAccountSettings()
const share = computed({ get: () => account.settings.shareProblems !== false, set: v => void account.update({ shareProblems: v }) })

// Ошибки уходят и тогда, когда сообщения остаются администратору: выключатель нужен в обоих случаях
const sends = computed(() => readers.value === 'developers' || !!auth.me?.errors)

async function attach(file?: Blob | null) {
  if (!file) return
  try {
    shot.value = await shotOf(file)
  }
  catch {
    toast.error(t('shotFailed'))
  }
}
function picked(e: Event) {
  const input = e.target as HTMLInputElement
  void attach(input.files?.[0])
  // Ту же картинку можно убрать и выбрать снова
  input.value = ''
}
function pasted(e: ClipboardEvent) {
  const file = [...e.clipboardData?.files ?? []].find(f => f.type.startsWith('image/'))
  if (!file) return
  e.preventDefault()
  void attach(file)
}

async function send() {
  if (!text.value.trim() || busy.value) return
  busy.value = true
  const back = (history.state as { back?: string | null } | null)?.back
  try {
    await bridge.reportProblem({
      text: text.value.trim(),
      screen: back ? screenOf(back) : null,
      // Версию приложения сервер знает по устройству
      app: bridge.kind === 'web' ? __VERSION__ : null,
      trail: trail(),
      shot: shot.value || null,
    })
    open.value = false
    text.value = ''
    shot.value = ''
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
  <SettingsRow v-if="readers && sends" :title="t('share')" :description="t(auth.me?.errors ? 'shareErrors' : 'shareNote')">
    <UiSwitch v-model="share" :label="t('share')" hide-label />
  </SettingsRow>
  <UiModal v-model:open="open" :title="t('title')" :width="440">
    <form class="pb" @submit.prevent="send" @paste="pasted">
      <textarea v-model="text" class="pb__text" rows="5" maxlength="2000" autofocus :placeholder="t('hint')" :aria-label="t('what')" />
      <div v-if="shot" class="pb__shot">
        <img :src="`data:image/jpeg;base64,${shot}`" :alt="t('shotAlt')">
        <UiButton size="sm" variant="ghost" @click="shot = ''">{{ t('shotRemove') }}</UiButton>
      </div>
      <label v-else class="pb__add">
        <Icon name="ph:image" aria-hidden="true" />{{ t('shot') }}
        <input type="file" accept="image/*" class="sr-only" :disabled="busy" @change="picked">
      </label>
      <p class="pb__note">{{ t(readers === 'developers' && share ? 'toDevelopers' : 'toAdmin') }}{{ shot ? ` ${t('shotNote')}` : '' }}</p>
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
.pb__shot { display: flex; align-items: center; gap: 12px; }
.pb__shot img { max-width: 180px; max-height: 120px; border-radius: var(--r-2); box-shadow: 0 0 0 1px var(--hair); }
.pb__add {
  display: flex;
  align-items: center;
  align-self: flex-start;
  gap: 8px;
  min-height: 32px;
  border-radius: var(--r-2);
  color: var(--text-2);
  font-size: var(--fs-small);
  cursor: pointer;
}
.pb__add:hover { color: var(--text-1); }
.pb__add:focus-within { outline: 2px solid var(--focus); outline-offset: 2px; }
.pb__note { margin: 0; font-size: var(--fs-small); line-height: 1.45; color: var(--text-3); }
@media (max-width: 699px) {
  .pb { padding-bottom: 8px; }
  .pb__text { font-size: 16px; }
  .pb__add { min-height: 44px; }
}
</style>
