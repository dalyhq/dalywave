import { beforeEach, expect, test } from 'bun:test'
import { ApiError } from '../app/api/types'
import { caught, framesOf } from '../app/utils/failure'
import { screenOf } from '../app/utils/problem'
import { forgetTrail, step, stepApi, trail, watched } from '../app/utils/trail'

const home = 'https://music.example.org'
beforeEach(forgetTrail)

test('вид экрана не выдаёт, что открыто', () => {
  expect(screenOf('/album/42?play=1')).toBe('album')
  expect(screenOf('/admin/problems')).toBe('admin-problems')
  expect(screenOf('/')).toBe('home')
})

test('шаги: повтор не копится, поиск не попадает, хранится 30', () => {
  step('screen', 'home', 1000)
  step('screen', 'home', 3000)
  stepApi('GET', `${home}/api/search?q=Маяк`, 502)
  expect(trail(8000)[0]).toEqual({ ago: 5, kind: 'screen', what: 'home' })
  expect(trail()[1]!.what).toBe('GET /api/search 502')
  for (let i = 0; i < 50; i++) step('screen', `s${i}`)
  expect(trail()).toHaveLength(30)
})

test('запоминаются отказ и обрыв, но не отмена', async () => {
  await watched('GET', '/api/home', async () => new Response('', { status: 200 }))
  await watched('GET', '/api/home', async () => new Response('', { status: 500 }))
  await watched('POST', '/api/events', () => Promise.reject(new TypeError('Failed to fetch'))).catch(() => {})
  await watched('GET', '/api/search', () => Promise.reject(new DOMException('x', 'AbortError'))).catch(() => {})
  expect(trail().map(s => s.what)).toEqual(['GET /api/home 500', 'POST /api/events 0'])
})

test('стек Chrome и Safari — одинаковые строки, чужие файлы не берём', () => {
  const want = [{ file: '_nuxt/a.js', function: 'play', line: 1, column: 42 }, { file: '_nuxt/b.js', function: null, line: 2, column: 7 }]
  expect(framesOf(`TypeError: x\n    at play (${home}/_nuxt/a.js:1:42)\n    at ${home}/_nuxt/b.js:2:7\n    at z (chrome-extension://q/c.js:1:1)`, home)).toEqual(want)
  expect(framesOf(`play@${home}/_nuxt/a.js:1:42\n@${home}/_nuxt/b.js:2:7`, home)).toEqual(want)
})

test('отказ сервера и расширения браузера — не ошибки сайта', () => {
  const own = (e: Error) => Object.assign(e, { stack: `at play (${home}/_nuxt/a.js:1:42)` })
  expect(caught(own(new TypeError('x is null')), home)?.kind).toBe('TypeError')
  expect(caught(own(new TypeError('Failed to fetch dynamically imported module')), home)).toBeNull()
  expect(caught(own(new ApiError(502, 'http_502', 'x')), home)).toBeNull()
  expect(caught(Object.assign(new Error('x'), { stack: 'at q (chrome-extension://q/c.js:1:1)' }), home)).toBeNull()
  expect(caught('строка', home)).toBeNull()
})
