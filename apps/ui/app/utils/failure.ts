import { ApiError, type FailureFrame } from '../api/types'

/** Не ошибки сайта: отменённый запрос, запрет звука браузером, обновление сайта под открытой вкладкой */
const NOISE = /AbortError|NotAllowedError|ResizeObserver loop|dynamically imported module|Importing a module script failed|Unable to preload CSS|Script error/

export interface Caught { kind: string, message: string, frames: FailureFrame[] }

/** Стек Chrome («at play (https://…/_nuxt/a.js:1:42)») и Safari с Firefox («play@https://…/_nuxt/a.js:1:42»). Чужие файлы не берём */
export function framesOf(stack: string, origin: string): FailureFrame[] {
  const out: FailureFrame[] = []
  for (const line of stack.split('\n')) {
    const m = /^\s*(?:at (?:async )?(?:(.*?) \()?|(.*?)@)?(https?:\/\/[^\s)]+?):(\d+):(\d+)\)?\s*$/.exec(line)
    if (!m?.[3]?.startsWith(`${origin}/`)) continue
    const name = (m[1] || m[2] || '').replace(/^new /, '').trim()
    out.push({ file: m[3].slice(origin.length + 1).split(/[?#]/)[0]!, function: name || null, line: Number(m[4]), column: Number(m[5]) })
  }
  return out
}

/** Что прислать; `null` — об этом сообщать незачем */
export function caught(e: unknown, origin: string): Caught | null {
  if (!(e instanceof Error) || e instanceof ApiError) return null
  if (NOISE.test(e.name) || NOISE.test(e.message)) return null
  const frames = framesOf(e.stack ?? '', origin)
  // Без единой своей строки это расширение браузера
  return frames.length ? { kind: e.name, message: e.message.slice(0, 500), frames: frames.slice(0, 50) } : null
}
