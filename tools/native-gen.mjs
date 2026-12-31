// Модели API и дизайн-токены для нативных приложений — из тех же источников, что у сайта.
//
//   bun tools/native-gen.mjs           схема из target/debug/dalywave-api openapi (или файл в OPENAPI)
//   bun tools/native-gen.mjs --check   ничего не пишет, падает, если файлы устарели
//
// Поменялся сервер — перегенерированные модели не соберутся там, где экран ждёт прежнее поле.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs'
import { dirname } from 'node:path'
import { fileURLToPath } from 'node:url'
import { csharpModels, csharpTokens } from './native/csharp.mjs'
import { kotlinModels, kotlinTokens } from './native/kotlin.mjs'
import { swiftModels, swiftTokens } from './native/swift.mjs'

const root = fileURLToPath(new URL('..', import.meta.url))
const spec = JSON.parse(process.env.OPENAPI
  ? readFileSync(process.env.OPENAPI, 'utf8')
  : execFileSync(`${root}target/debug/dalywave-api`, ['openapi'], { maxBuffer: 1 << 28 }))

const head = 'Собрано tools/native-gen.mjs из OpenAPI сервера и tokens.css сайта. Руками не править.'

// ---------- модели ----------

// Админка, воркеры, мост DalyHub и страницы без входа — не для приложений
const SITE_ONLY = /^\/api\/(admin|hub|fetcher|worker|embed|overlay|party|desktop|updates|openapi)/
const all = spec.components.schemas
const refName = ref => ref?.replace('#/components/schemas/', '')

function reachable() {
  const seen = new Set()
  const walk = (node) => {
    if (Array.isArray(node)) return node.forEach(walk)
    if (!node || typeof node !== 'object') return
    const name = refName(typeof node.$ref === 'string' ? node.$ref : undefined)
    if (name && !seen.has(name)) {
      seen.add(name)
      walk(all[name])
    }
    Object.values(node).forEach(walk)
  }
  for (const [path, item] of Object.entries(spec.paths)) if (!SITE_ONLY.test(path)) walk(item)
  for (const extra of ['ServerEvent', 'PlaybackState']) walk({ $ref: `#/components/schemas/${extra}` })
  return [...seen].sort()
}

/** Тип поля: { kind: 'string'|'int'|'double'|'bool'|'json'|'ref'|'list'|'map', of?, name?, optional } */
function type(s) {
  if (!s) return { kind: 'json' }
  if (s.$ref) return { kind: 'ref', name: refName(s.$ref) }
  const variants = s.oneOf ?? s.anyOf
  if (variants) {
    const real = variants.filter(v => v.type !== 'null')
    const t = real.length === 1 ? type(real[0]) : { kind: 'json' }
    return real.length < variants.length ? { ...t, optional: true } : t
  }
  if (s.allOf) return s.allOf.length === 1 ? type(s.allOf[0]) : { kind: 'json' }
  const types = [s.type].flat()
  const optional = types.includes('null') || undefined
  switch (types.find(t => t !== 'null')) {
    case 'string': return { kind: 'string', optional, values: s.enum }
    case 'integer': return { kind: 'int', optional, format: s.format }
    case 'number': return { kind: 'double', optional }
    case 'boolean': return { kind: 'bool', optional }
    case 'array': return { kind: 'list', of: type(s.items), optional }
    case 'object':
      if (s.additionalProperties && typeof s.additionalProperties === 'object')
        return { kind: 'map', of: type(s.additionalProperties), optional }
  }
  return { kind: 'json', optional }
}

function fields(s) {
  const need = new Set(s.required ?? [])
  return Object.entries(s.properties ?? {}).map(([name, p]) => {
    const t = type(p)
    return { name, doc: p.description, type: { ...t, optional: t.optional || !need.has(name) } }
  })
}

/** Все поля варианта объединения, включая `allOf` из ссылок. */
function parts(v) {
  if (v.allOf) return v.allOf.flatMap(parts)
  return v.$ref ? [{ ref: refName(v.$ref) }] : [{ inline: v }]
}

function model(name) {
  const s = all[name]
  const doc = s.description
  if (s.enum) return { name, doc, kind: 'enum', values: s.enum }
  const variants = s.oneOf ?? s.anyOf
  if (variants) {
    const cases = variants.map((v) => {
      const p = parts(v)
      let tag, value
      for (const { inline } of p) for (const [k, f] of Object.entries(inline?.properties ?? {})) {
        const only = f.enum?.length === 1 ? f.enum[0] : f.const
        if (only !== undefined) [tag, value] = [k, only]
      }
      const refs = p.filter(x => x.ref).map(x => x.ref)
      const own = p.flatMap(x => (x.inline ? fields(x.inline) : [])).filter(f => f.name !== tag)
      return { tag, value, refs, own, doc: v.description }
    })
    const tag = cases[0].tag
    if (tag && cases.every(c => c.tag === tag)) return { name, doc, kind: 'union', tag, cases }
    // Перечисление, где у каждого значения своё описание
    if (variants.every(v => v.enum || v.const !== undefined))
      return { name, doc, kind: 'enum', values: variants.flatMap(v => v.enum ?? [v.const]) }
    return { name, doc, kind: 'alias', type: { kind: 'json' } }
  }
  if (s.allOf) return { name, doc, kind: 'struct', fields: merged(s) }
  if (s.properties) return { name, doc, kind: 'struct', fields: fields(s) }
  return { name, doc, kind: 'alias', type: type(s) }
}

function merged(s) {
  const out = new Map()
  for (const p of parts(s)) {
    const src = p.ref ? all[p.ref] : p.inline
    for (const f of src.allOf ? merged(src) : fields(src)) out.set(f.name, f)
  }
  return [...out.values()]
}

const models = reachable().map(model)

// ---------- токены ----------

const css = readFileSync(`${root}apps/ui/app/assets/css/tokens.css`, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '')

function block(selector) {
  const vars = {}
  for (const m of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    const selectors = m[1].split(',').map(x => x.trim())
    if (!selectors.includes(selector)) continue
    for (const v of m[2].matchAll(/--([\w-]+):\s*([^;]+);/g)) vars[v[1]] = v[2].trim()
  }
  return vars
}

/** Цвет CSS → [r, g, b, a] в 0…1; не цвет — undefined. */
function color(v, vars) {
  const link = v?.match(/^var\(--([\w-]+)\)$/)
  if (link) return color(vars[link[1]], vars)
  if (v === 'transparent') return [0, 0, 0, 0]
  const hex = v?.match(/^#([\da-f]{3}|[\da-f]{6})$/i)?.[1]
  if (hex) {
    const full = hex.length === 3 ? [...hex].map(c => c + c).join('') : hex
    return [...[0, 2, 4].map(i => parseInt(full.slice(i, i + 2), 16) / 255), 1]
  }
  const rgb = v?.match(/^rgba?\(([\d.]+),\s*([\d.]+),\s*([\d.]+)(?:,\s*([\d.]+))?\)$/)
  return rgb && [rgb[1] / 255, rgb[2] / 255, rgb[3] / 255, Number(rgb[4] ?? 1)]
}

const base = block(':root')
const dark = { ...base, ...block('.scheme-dark') }
const light = { ...dark, ...block(":root[data-theme='light']") }
const colors = Object.keys(dark)
  .map(name => ({ name, dark: color(dark[name], dark), light: color(light[name], light) }))
  .filter(c => c.dark && c.light)
const sizes = Object.entries(base)
  .filter(([k, v]) => /^(fs|s|r)-/.test(k) && v.endsWith('px'))
  .map(([name, v]) => ({ name, value: parseFloat(v) }))
const moods = ['any', 'energetic', 'happy', 'calm', 'sad'].map((mood) => {
  const vars = { ...dark, ...block(`:root[data-mood='${mood}']`) }
  return {
    mood,
    dark: color(vars.accent, vars),
    light: color(block(`:root[data-theme='light'][data-mood='${mood}']`).accent, {}),
    spectrum: ['m1', 'm2', 'm3', 'm4'].map(k => color(vars[k], vars)),
  }
})
const tokens = { colors, sizes, moods }

// ---------- запись ----------

const android = 'apps/android/app/src/main/kotlin/rest/daly/wave/Generated'
const out = {
  'apps/apple/Shared/Generated/Models.swift': swiftModels(models, head),
  'apps/apple/Shared/Generated/Tokens.swift': swiftTokens(tokens, head),
  'apps/windows/Core/Generated/Models.cs': csharpModels(models, head),
  'apps/windows/Core/Generated/Tokens.cs': csharpTokens(tokens, head),
  [`${android}/api/Models.kt`]: kotlinModels(models, head),
  [`${android}/ui/Tokens.kt`]: kotlinTokens(tokens, head),
}
let stale = 0
for (const [path, text] of Object.entries(out)) {
  const file = root + path
  if (existsSync(file) && readFileSync(file, 'utf8') === text) continue
  stale++
  if (process.argv.includes('--check')) {
    console.error(`✗ устарел ${path}: bun tools/native-gen.mjs`)
    continue
  }
  mkdirSync(dirname(file), { recursive: true })
  writeFileSync(file, text)
}
console.log(`${models.length} моделей, ${colors.length} цветов; изменилось файлов: ${stale}`)
if (stale && process.argv.includes('--check')) process.exit(1)
