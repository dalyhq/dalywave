// Иконки Phosphor для Android: собирает в Icons.kt ровно те, что названы в коде (`Ph.Имя`).
// bun tools/native/icons.mjs — нужен apps/ui/node_modules (или PH=<icons.json>).
import { readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'

const root = join(import.meta.dirname, '../..')
const code = join(root, 'apps/android/app/src/main/kotlin')
const out = join(code, 'rest/daly/wave/Generated/ui/Icons.kt')
const { icons } = JSON.parse(readFileSync(process.env.PH ?? join(root, 'apps/ui/node_modules/@iconify-json/ph/icons.json')))

const used = new Set()
for (const f of readdirSync(code, { recursive: true })) {
  if (f.endsWith('.kt') && !f.includes('Generated')) for (const m of readFileSync(join(code, f), 'utf8').matchAll(/\bPh\.([A-Z]\w*)/g)) used.add(m[1])
}
const kebab = (s) => s.replace(/([a-z])([A-Z0-9])/g, '$1-$2').replace(/([A-Z])([A-Z][a-z])/g, '$1-$2').toLowerCase()
const rows = [...used].sort().map((name) => {
  const icon = icons[kebab(name)]
  if (!icon) throw new Error(`нет иконки ${name} (${kebab(name)})`)
  return `    ${name}("${[...icon.body.matchAll(/ d="([^"]+)"/g)].map((m) => m[1]).join(' ')}"),`
})
writeFileSync(out, `// Собрано tools/native/icons.mjs из Phosphor. Руками не править.
package rest.daly.wave.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.dp

enum class Ph(private val d: String) {
${rows.join('\n')}
    ;
    val vector by lazy { ImageVector.Builder(name, 24.dp, 24.dp, 256f, 256f).addPath(PathParser().parsePathString(d).toNodes(), fill = SolidColor(Color.Black)).build() }
}
`)
console.log(`${rows.length} иконок`)
