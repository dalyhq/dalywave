import type { ProblemStep } from '~/api/types'

/** Последние шаги для разбора проблемы: виды экранов и отказы сервера. Живут в памяти, уходят только вместе с сообщением */
const KEEP = 30
let steps: { at: number, kind: ProblemStep['kind'], what: string }[] = []

export function step(kind: ProblemStep['kind'], what: string, now = Date.now()) {
  if (!what) return
  const last = steps.at(-1)
  if (last?.kind === kind && last.what === what) {
    last.at = now
    return
  }
  steps = [...steps.slice(1 - KEEP), { at: now, kind, what }]
}

/** Адрес без слов из поиска; номера уберёт сервер. 0 — нет связи */
export function stepApi(method: string, url: string, status: number) {
  step('api', `${method} ${url.replace(/^\w+:\/\/[^/]+/, '').split('?')[0]} ${status}`)
}

export const trail = (now = Date.now()): ProblemStep[] =>
  steps.map(s => ({ ago: Math.max(0, Math.round((now - s.at) / 1000)), kind: s.kind, what: s.what }))

export const forgetTrail = () => {
  steps = []
}

/** Запрос, отказ которого запоминается */
export async function watched(method: string, url: string, call: () => Promise<Response>): Promise<Response> {
  let res: Response
  try {
    res = await call()
  }
  catch (e) {
    if ((e as Error).name !== 'AbortError') stepApi(method, url, 0)
    throw e
  }
  if (!res.ok) stepApi(method, url, res.status)
  return res
}
