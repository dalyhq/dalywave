// Swift: модели API и токены.

const WORDS = new Set(['as', 'break', 'case', 'catch', 'class', 'continue', 'default', 'do', 'else', 'enum',
  'extension', 'false', 'for', 'func', 'if', 'import', 'in', 'init', 'internal', 'is', 'let', 'nil', 'operator',
  'private', 'protocol', 'public', 'repeat', 'return', 'self', 'static', 'struct', 'super', 'switch', 'throw',
  'true', 'try', 'typealias', 'var', 'where', 'while', 'Type', 'Self'])
// Имена, занятые Swift и SwiftUI
const RENAME = { Error: 'APIError', Notification: 'AppNotification', Set: 'APISet', Task: 'APITask', Image: 'APIImage', Color: 'APIColor', Error_: 'APIError' }

const typeName = n => RENAME[n] ?? n
const camel = (s) => {
  const parts = String(s).split(/[^\p{L}\p{N}]+/u).filter(Boolean)
  const name = parts.map((p, i) => (i ? p[0].toUpperCase() + p.slice(1) : p[0].toLowerCase() + p.slice(1))).join('')
  return /^\d/.test(name) ? `n${name}` : name
}
const ident = s => (WORDS.has(s) ? `\`${s}\`` : s)
const doc = (d, pad = '') => (d ? d.trim().split('\n').map(l => `${pad}/// ${l}`.trimEnd()).join('\n') + '\n' : '')

function base(t) {
  switch (t.kind) {
    case 'string': return 'String'
    case 'int': return 'Int'
    case 'double': return 'Double'
    case 'bool': return 'Bool'
    case 'ref': return typeName(t.name)
    case 'list': return `[${swift(t.of)}]`
    case 'map': return `[String: ${swift(t.of)}]`
    default: return 'JSON'
  }
}
const swift = t => base(t) + (t.optional ? '?' : '')

/** Чем заменить поле, которого сервер постарше ещё не присылает. */
function fallback(t, byName) {
  if (t.optional) return 'nil'
  switch (t.kind) {
    case 'string': return '""'
    case 'int': case 'double': return '0'
    case 'bool': return 'false'
    case 'list': return '[]'
    case 'map': return '[:]'
    case 'json': return '.null'
  }
  const m = byName.get(t.name)
  if (m?.kind === 'enum') return '.unknown'
  if (m?.kind === 'alias') return fallback(m.type, byName)
  return null
}

function struct(name, fields, byName, { description, pad = '' } = {}) {
  const p = pad + '    '
  let s = `${doc(description, pad)}${pad}struct ${name}: Codable, Hashable, Sendable${fields.some(f => f.name === 'id') ? ', Identifiable' : ''} {\n`
  if (!fields.length) return `${s}${pad}}\n`
  // Структура внутри себя: значение Swift бесконечного размера не бывает
  for (const f of fields) s += `${doc(f.doc, p)}${p}var ${ident(f.name)}: ${swift(f.type)}\n`
  s += `\n${p}init(${fields.map((f) => {
    const d = fallback(f.type, byName)
    return `${f.name}: ${swift(f.type)}${d === null ? '' : ` = ${d}`}`
  }).join(', ')}) {\n`
  for (const f of fields) s += `${p}    self.${f.name} = ${ident(f.name)}\n`
  s += `${p}}\n\n${p}init(from decoder: any Decoder) throws {\n${p}    let c = try decoder.container(keyedBy: Key.self)\n`
  for (const f of fields) {
    const d = fallback(f.type, byName)
    const key = JSON.stringify(f.name)
    s += f.type.optional
      ? `${p}    ${ident(f.name)} = try c.decodeIfPresent(${base(f.type)}.self, forKey: ${key})\n`
      : f.name === 'id' || d === null
        ? `${p}    ${ident(f.name)} = try c.decode(${base(f.type)}.self, forKey: ${key})\n`
        : `${p}    ${ident(f.name)} = try c.decodeIfPresent(${base(f.type)}.self, forKey: ${key}) ?? ${d}\n`
  }
  return `${s}${p}}\n${pad}}\n`
}

function enumeration(m) {
  let s = `${doc(m.doc)}enum ${typeName(m.name)}: String, Codable, Hashable, Sendable, CaseIterable {\n`
  for (const v of m.values) s += `    case ${ident(camel(v))} = ${JSON.stringify(v)}\n`
  if (!m.values.includes('unknown')) s += '    /// Значение, которого это приложение ещё не знает.\n    case unknown\n'
  return `${s}
    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}
`
}

function union(m, byName) {
  const name = typeName(m.name)
  const cases = m.cases.map((c) => {
    const label = camel(c.value)
    if (!c.own.length && c.refs.length === 1) return { ...c, label, type: typeName(c.refs[0]) }
    const own = [...c.refs.flatMap(r => byName.get(r)?.fields ?? []), ...c.own]
    return own.length ? { ...c, label, type: label[0].toUpperCase() + label.slice(1), own } : { ...c, label }
  })
  let s = `${doc(m.doc)}enum ${name}: Codable, Hashable, Sendable {\n`
  for (const c of cases) s += `${doc(c.doc, '    ')}    case ${ident(c.label)}${c.type ? `(${c.type})` : ''}\n`
  s += '    case unknown(String)\n\n'
  for (const c of cases) if (c.type && c.own.length) s += `${struct(c.type, c.own, byName, { pad: '    ' })}\n`
  s += `    init(from decoder: any Decoder) throws {\n        let tag = try decoder.container(keyedBy: Key.self).decode(String.self, forKey: ${JSON.stringify(m.tag)})\n        switch tag {\n`
  for (const c of cases) s += `        case ${JSON.stringify(c.value)}: self = .${c.label}${c.type ? `(try ${c.type}(from: decoder))` : ''}\n`
  s += `        default: self = .unknown(tag)\n        }\n    }\n\n    func encode(to encoder: any Encoder) throws {\n        var c = encoder.container(keyedBy: Key.self)\n        switch self {\n`
  for (const c of cases) {
    s += `        case .${c.label}${c.type ? '(let v)' : ''}:\n            try c.encode(${JSON.stringify(c.value)}, forKey: ${JSON.stringify(m.tag)})\n`
    if (c.type) s += '            try v.encode(to: encoder)\n'
  }
  return `${s}        case .unknown(let tag): try c.encode(tag, forKey: ${JSON.stringify(m.tag)})\n        }\n    }\n}\n`
}

/** Модели, которые содержат сами себя: в Swift им нужен `indirect` или коробка. */
export function swiftModels(models, head) {
  const byName = new Map(models.map(m => [m.name, m]))
  let s = `// ${head}\n// swiftlint:disable all\n\nimport Foundation\n\n`
  for (const m of models) {
    if (m.kind === 'enum') s += enumeration(m)
    else if (m.kind === 'union') s += union(m, byName)
    else if (m.kind === 'struct') s += struct(typeName(m.name), m.fields, byName, { description: m.doc })
    else s += `${doc(m.doc)}typealias ${typeName(m.name)} = ${swift(m.type)}\n`
    s += '\n'
  }
  return s
}

const rgba = c => `RGBA(${c.map(x => +x.toFixed(4)).join(', ')})`

export function swiftTokens({ colors, sizes, moods }, head) {
  let s = `// ${head}\n\nimport SwiftUI\n\nstruct RGBA: Hashable, Sendable {\n    var r, g, b, a: Double\n    init(_ r: Double, _ g: Double, _ b: Double, _ a: Double) { (self.r, self.g, self.b, self.a) = (r, g, b, a) }\n    var color: Color { Color(.sRGB, red: r, green: g, blue: b, opacity: a) }\n}\n\n/// Цвета сайта: тёмная «Полночь» и светлая.\nenum Ink {\n`
  for (const c of colors) s += `    static let ${ident(camel(c.name))} = Color.themed(${rgba(c.dark)}, ${rgba(c.light)})\n`
  s += '}\n\n/// Размеры сайта.\nenum Size {\n'
  for (const v of sizes) s += `    static let ${camel(v.name)}: CGFloat = ${v.value}\n`
  s += '}\n\n/// Цвет настроения волны: акцент и спектр линии.\nenum MoodPalette {\n    static let accent: [String: (dark: RGBA, light: RGBA)] = [\n'
  for (const m of moods) s += `        "${m.mood}": (${rgba(m.dark)}, ${rgba(m.light)}),\n`
  s += '    ]\n    static let spectrum: [String: [RGBA]] = [\n'
  for (const m of moods) s += `        "${m.mood}": [${m.spectrum.map(rgba).join(', ')}],\n`
  return `${s}    ]\n}\n`
}
