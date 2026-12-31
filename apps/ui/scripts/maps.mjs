// После сборки (bun run build): карты кода — из .output/public в .output/maps. Публичную папку целиком
// берут образ сервера и приложения, а карты нужны только Sentry (apps/shell/scripts/sentry.sh)
import { cpSync, mkdirSync, readdirSync, renameSync, rmSync } from 'node:fs'
import { dirname, join } from 'node:path'

const out = new URL('../.output/', import.meta.url).pathname
const from = join(out, 'public')
const to = join(out, 'maps')
rmSync(to, { recursive: true, force: true })

const files = readdirSync(from, { recursive: true }).map(String)
const maps = files.filter(f => f.endsWith('.js.map'))
if (!maps.length) throw new Error('в сборке нет карт кода: проверьте sourcemap в nuxt.config.ts')
for (const map of maps) {
  mkdirSync(dirname(join(to, map)), { recursive: true })
  renameSync(join(from, map), join(to, map))
  // Sentry сопоставляет карту со скриптом по имени, поэтому рядом нужен и он
  cpSync(join(from, map.slice(0, -4)), join(to, map.slice(0, -4)))
}
for (const f of files) if (/\.map(\.\w+)?$/.test(f)) rmSync(join(from, f), { force: true })
console.log(`карты кода: ${maps.length} → .output/maps`)
