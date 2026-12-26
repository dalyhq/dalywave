// Kotlin: модели API и токены. Правила те же, что у Swift: чего сервер ещё не присылает — значение по
// умолчанию, незнакомое значение списка — Unknown.

const WORDS = new Set(['as', 'break', 'class', 'continue', 'do', 'else', 'false', 'for', 'fun', 'if', 'in', 'interface', 'is',
  'null', 'object', 'package', 'return', 'super', 'this', 'throw', 'true', 'try', 'typealias', 'typeof', 'val', 'var', 'when', 'while'])
// Имена, занятые Kotlin и Compose
const RENAME = { Error: 'APIError', Notification: 'AppNotification', Set: 'APISet', Task: 'APITask', Image: 'APIImage', Color: 'APIColor' }

const typeName = n => RENAME[n] ?? n
const parts = s => String(s).split(/[^\p{L}\p{N}]+/u).filter(Boolean)
const pascal = (s) => {
  const name = parts(s).map(p => p[0].toUpperCase() + p.slice(1)).join('')
  return /^\d/.test(name) ? `N${name}` : name
}
const camel = s => pascal(s).replace(/^./, c => c.toLowerCase())
const ident = s => (WORDS.has(s) ? `\`${s}\`` : s)
const doc = (d, pad = '') => {
  if (!d) return ''
  const lines = d.trim().split('\n').map(l => l.trimEnd().replaceAll('/*', '/ *').replaceAll('*/', '* /'))
  return lines.length === 1 ? `${pad}/** ${lines[0]} */\n` : `${pad}/**\n${lines.map(l => `${pad} * ${l}`.trimEnd()).join('\n')}\n${pad} */\n`
}

// Числа, которым мало 31 бита: размеры, id Deezer, годовое время
const LONG = /(bytes|deezer\w*id|views|rev|listenedms)$/i

/** `q` — полное имя: внутри объединения случай может зваться так же, как его модель. */
function base(t, field, q = '') {
  switch (t.kind) {
    case 'string': return 'String'
    case 'int': return t.format === 'int64' && LONG.test(field) ? 'Long' : 'Int'
    case 'double': return 'Double'
    case 'bool': return 'Boolean'
    case 'ref': return q + typeName(t.name)
    case 'list': return `List<${kotlin(t.of, field, q)}>`
    case 'map': return `Map<String, ${kotlin(t.of, field, q)}>`
    default: return 'JsonElement'
  }
}
const kotlin = (t, field = '', q = '') => base(t, field, q) + (t.optional ? '?' : '')

function fallback(t, field, byName, q = '') {
  if (t.optional) return 'null'
  switch (t.kind) {
    case 'string': return '""'
    case 'int': return base(t, field) === 'Long' ? '0L' : '0'
    case 'double': return '0.0'
    case 'bool': return 'false'
    case 'list': return 'emptyList()'
    case 'map': return 'emptyMap()'
    case 'json': return 'JsonNull'
  }
  const m = byName.get(t.name)
  if (m?.kind === 'enum') return `${q}${typeName(t.name)}.Unknown`
  if (m?.kind === 'alias') return fallback(m.type, field, byName)
  return null
}

function struct(name, fields, byName, { description, pad = '', q = '', of = '' } = {}) {
  const head = `${doc(description, pad)}${pad}@Serializable `
  if (!fields.length) return `${head}class ${name}${of}\n`
  let s = `${head}data class ${name}(\n`
  for (const f of fields) {
    const d = f.name === 'id' && !f.type.optional ? null : fallback(f.type, f.name, byName, q)
    s += `${doc(f.doc, `${pad}    `)}${pad}    val ${ident(f.name)}: ${kotlin(f.type, f.name, q)}${d === null ? '' : ` = ${d}`},\n`
  }
  return `${s}${pad})${of}\n`
}

function enumeration(m) {
  const name = typeName(m.name), values = m.values.includes('unknown') ? m.values : [...m.values, 'unknown']
  return `${doc(m.doc)}@Serializable(with = ${name}.S::class)
enum class ${name}(override val raw: String) : Raw {
    ${values.map(v => `${pascal(v)}(${JSON.stringify(v)})`).join(', ')};
    object S : RawSerializer<${name}>("${name}", entries, Unknown)
}
`
}

function union(m, byName) {
  const name = typeName(m.name), q = 'rest.daly.wave.api.'
  const cases = m.cases.map((c) => {
    const label = pascal(c.value)
    if (!c.own.length && c.refs.length === 1) return { ...c, label, ref: q + typeName(c.refs[0]) }
    const own = [...c.refs.flatMap(r => byName.get(r)?.fields ?? []), ...c.own]
    return { ...c, label, own }
  })
  let s = `${doc(m.doc)}@Serializable(with = ${name}.S::class)\nsealed interface ${name} {\n`
  for (const c of cases) {
    s += c.ref ? `${doc(c.doc, '    ')}    data class ${c.label}(val v: ${c.ref}) : ${name}\n`
      : c.own.length ? struct(c.label, c.own, byName, { description: c.doc, pad: '    ', q, of: ` : ${name}` })
        : `${doc(c.doc, '    ')}    data object ${c.label} : ${name}\n`
  }
  s += `    data class Unknown(val tag: String) : ${name}\n\n    object S : TaggedSerializer<${name}>("${name}", ${JSON.stringify(m.tag)}) {\n        override fun read(tag: String, o: JsonObject) = when (tag) {\n`
  for (const c of cases) s += `            ${JSON.stringify(c.value)} -> ${c.ref ? `${c.label}(o.to())` : c.own.length ? `o.to<${c.label}>()` : c.label}\n`
  s += `            else -> Unknown(tag)\n        }\n        override fun write(v: ${name}) = when (v) {\n`
  for (const c of cases) s += `            is ${c.label} -> ${JSON.stringify(c.value)} to ${c.ref ? 'v.v.json()' : c.own.length ? 'v.json()' : 'null'}\n`
  return `${s}            is Unknown -> v.tag to null\n        }\n    }\n}\n`
}

export function kotlinModels(models, head) {
  const byName = new Map(models.map(m => [m.name, m]))
  let s = `// ${head}\n@file:Suppress("unused", "RedundantVisibilityModifier")\n\npackage rest.daly.wave.api\n\nimport kotlinx.serialization.Serializable\nimport kotlinx.serialization.json.JsonElement\nimport kotlinx.serialization.json.JsonNull\nimport kotlinx.serialization.json.JsonObject\n\n`
  for (const m of models) {
    if (m.kind === 'enum') s += enumeration(m)
    else if (m.kind === 'union') s += union(m, byName)
    else if (m.kind === 'struct') s += struct(typeName(m.name), m.fields, byName, { description: m.doc })
    else s += `${doc(m.doc)}typealias ${typeName(m.name)} = ${kotlin(m.type)}\n`
    s += '\n'
  }
  return `${s.trimEnd()}\n`
}

const argb = ([r, g, b, a]) => `0x${[a, r, g, b].map(x => Math.round(x * 255).toString(16).padStart(2, '0')).join('').toUpperCase()}`

export function kotlinTokens({ colors, sizes, moods }, head) {
  let s = `// ${head}\npackage rest.daly.wave.ui\n\nimport androidx.compose.runtime.Composable\nimport androidx.compose.runtime.ReadOnlyComposable\n\n/** Цвета сайта: тёмная «Полночь» и светлая. */\nobject Ink {\n`
  for (const c of colors) s += `    val ${ident(camel(c.name))} @Composable @ReadOnlyComposable get() = ink(${argb(c.dark)}, ${argb(c.light)})\n`
  s += '}\n\n/** Цвет настроения волны: акцент (тёмная тема, светлая) и спектр линии. */\nobject MoodPalette {\n    val accent = mapOf(\n'
  for (const m of moods) s += `        "${m.mood}" to longArrayOf(${argb(m.dark)}, ${argb(m.light)}),\n`
  s += '    )\n    val spectrum = mapOf(\n'
  for (const m of moods) s += `        "${m.mood}" to longArrayOf(${m.spectrum.map(argb).join(', ')}),\n`
  return `${s}    )\n}\n`
}
