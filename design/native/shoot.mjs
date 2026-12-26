// Снимки всех экранов: bun design/native/shoot.mjs [платформа] [экран]. Раздача design/ — на порту 4410
import { chromium } from '../../tools/node_modules/playwright-core/index.mjs'
import { mkdirSync } from 'node:fs'
const SIZE = { ios: [402, 874], android: [412, 915], ipad: [1194, 834], mac: [1360, 850], win: [1360, 850] }
const [fp, fs] = process.argv.slice(2)
const out = new URL('shots/', import.meta.url).pathname; mkdirSync(out, { recursive: true })
// Файлы раздаёт сам скрипт: отдельный сервер не нужен
const root = new URL('..', import.meta.url).pathname
const web = Bun.serve({ port: 0, hostname: '127.0.0.1', async fetch(r) {
  const f = Bun.file(root + decodeURIComponent(new URL(r.url).pathname).slice(1))
  return await f.exists() ? new Response(f) : new Response(null, { status: r.url.endsWith('favicon.ico') ? 204 : 404 })
} })
const b = await chromium.launch({ channel: 'chrome', args: ['--use-angle=metal', '--enable-gpu'] })
// Платформы — одновременно, каждая в своей вкладке
await Promise.all(Object.entries(SIZE).filter(([p]) => !fp || fp === p).map(async ([p, [w, h]]) => {
  const page = await b.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 2 })
  page.on('pageerror', (e) => console.log(p, 'ошибка', e.message)); page.on('requestfailed', (r) => console.log(p, r.url()))
  page.on('response', (r) => r.status() >= 400 && console.log(p, r.status(), r.url()))
  for (const s of ['home', 'player', 'library', 'search', 'friends']) if (!fs || fs === s) {
    await page.goto(`http://127.0.0.1:${web.port}/native/screen.html?p=${p}&s=${s}`); await page.evaluate(() => document.fonts.ready); await page.waitForLoadState('networkidle'); await page.waitForTimeout(s === 'home' || s === 'player' ? 1200 : 150)
    await page.screenshot({ path: `${out}${p}-${s}.png` })
  }
}))
await b.close(); web.stop(true)
