import type { Problem, ProblemStep } from '~/api/types'

/** Вид экрана для сообщения о проблеме: первое слово адреса, без номеров и названий */
export function screenOf(path: string) {
  const [first = '', second = ''] = path.split(/[?#]/)[0]!.split('/').filter(Boolean)
  if (!first) return 'home'
  return (first === 'admin' && /^[a-z]+$/.test(second) ? `${first}-${second}` : first).replace(/[^a-z-]/g, '')
}

const PLATFORMS: Record<string, string> = {
  web: 'Web', ios: 'iPhone', ipados: 'iPad', macos: 'Mac', tvos: 'Apple TV', watchos: 'Apple Watch',
  android: 'Android', windows: 'Windows', linux: 'Linux', streamdeck: 'Stream Deck',
}

/** Где случилось: «iPhone 0.2.0 (7)», у сайта вместо устройства — браузер */
export const problemWhere = (p: Problem) => `${p.platform === 'web' ? p.system ?? 'Web' : PLATFORMS[p.platform] ?? p.platform} ${p.app}`

/** Сколько до сообщения: «−0:09» */
export const stepAgo = (s: ProblemStep) => `−${Math.floor(s.ago / 60)}:${String(s.ago % 60).padStart(2, '0')}`

/** Заполненная форма issue: её ещё прочитают перед отправкой, а внутри только очищенный текст */
export function issueLink(repository: string, p: Problem) {
  const first = p.outgoing.split('\n')[0]!
  const title = first.length > 70 ? `${first.slice(0, 69).trimEnd()}…` : first
  const about = [`DalyWave ${p.server}`, problemWhere(p), p.platform !== 'web' && p.system, p.screen, ...p.trail.map(s => `${stepAgo(s)} ${s.what}`)].filter(Boolean).join('\n')
  const body = `${p.outgoing}\n\n\`\`\`text\n${about}\n\`\`\``
  return `https://github.com/${repository}/issues/new?${new URLSearchParams({ title, body, labels: 'bug' })}`
}
