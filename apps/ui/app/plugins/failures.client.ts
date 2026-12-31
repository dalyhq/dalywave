/** За одно открытие сайта: сломанный цикл не должен завалить сервер */
const MOST = 10

/** Шаги для «Сообщить о проблеме» и ошибки сайта: те уходят разработчикам через свой сервер, если это
 *  включил администратор и не выключил человек */
export default defineNuxtPlugin((nuxt) => {
  const router = useRouter()
  router.afterEach(to => step('screen', screenOf(to.path)))

  const bridge = useBridge()
  // Приложение — отдельная программа со своим стеком: его файлы с сайтом не совпадают
  if (bridge.kind !== 'web') return
  const auth = useAuthStore()
  const account = useAccountSettings()
  const seen = new Set<string>()
  const report = (e: unknown) => {
    if (!auth.me?.errors || !account.settings.shareProblems || seen.size >= MOST) return
    const c = caught(e, location.origin)
    if (!c) return
    const at = c.frames[0]!
    const key = `${c.kind} ${c.message} ${at.file}:${at.line}:${at.column}`
    if (seen.has(key)) return
    seen.add(key)
    const failure = { ...c, crash: false, screen: screenOf(router.currentRoute.value.path), app: __VERSION__, trail: trail() }
    void bridge.reportFailure(failure).catch(() => {})
  }
  nuxt.hook('vue:error', report)
  nuxt.hook('app:error', report)
  addEventListener('error', e => report(e.error))
  addEventListener('unhandledrejection', e => report(e.reason))
})
