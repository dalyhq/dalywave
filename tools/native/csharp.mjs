// C#: модели API и токены для Windows. Разбор JSON — System.Text.Json, помощники (Arr, Wire, Tagged) лежат в apps/windows/Core/Json.cs.

// Имена, занятые .NET
const RENAME = { Error: 'ApiError', Notification: 'AppNotification', Set: 'ApiSet', Task: 'ApiTask', Image: 'ApiImage', Color: 'ApiColor' }

const typeName = n => RENAME[n] ?? n
const pascal = (s) => {
  const name = String(s).split(/[^\p{L}\p{N}]+/u).filter(Boolean).map(p => p[0].toUpperCase() + p.slice(1)).join('')
  return /^\d/.test(name) ? `N${name}` : name || 'None'
}
const escape = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;')
const doc = (d, pad = '') => (d ? `${pad}/// <summary>${escape(d.trim()).split('\n').map(l => l.trim()).join(' ')}</summary>\n` : '')
const text = JSON.stringify

/** Псевдонимы в C# не живут за пределами файла: подставляем то, что за ними стоит. */
function real(t, byName) {
  const m = t.kind === 'ref' && byName.get(t.name)
  return m?.kind === 'alias' ? { ...real(m.type, byName), optional: t.optional || m.type.optional } : t
}
function base(type, byName) {
  const t = real(type, byName)
  switch (t.kind) {
    case 'string': return 'string'
    case 'int': return 'long'
    case 'double': return 'double'
    case 'bool': return 'bool'
    case 'ref': return typeName(t.name)
    case 'list': return `Arr<${full(t.of, byName)}>`
    case 'map': return `Dictionary<string, ${full(t.of, byName)}>`
    default: return 'JsonNode'
  }
}
const full = (type, byName) => base(type, byName) + (real(type, byName).optional || real(type, byName).kind === 'json' ? '?' : '')

/** Чем заменить поле, которого сервер постарше ещё не присылает; null — без него модели нет. */
function fallback(type, byName) {
  const t = real(type, byName)
  if (t.optional || t.kind === 'json') return ''
  switch (t.kind) {
    case 'string': return ' = "";'
    case 'int': case 'double': case 'bool': return ''
    case 'list': case 'map': return ' = [];'
  }
  return byName.get(t.name)?.kind === 'enum' ? '' : null
}

function record(name, fields, byName, { description, pad = '', parent } = {}) {
  let s = `${doc(description, pad)}${pad}public sealed record ${name}${parent ? ` : ${parent}` : ''} {\n`
  for (const f of fields) {
    const own = pascal(f.name)
    // Свойство не может зваться так же, как сам тип
    const prop = own === name ? `${own}Value` : own
    const d = f.name === 'id' && !real(f.type, byName).optional ? null : fallback(f.type, byName)
    const same = prop[0].toLowerCase() + prop.slice(1) === f.name
    s += `${doc(f.doc, `${pad}    `)}${pad}    ${same ? '' : `[JsonPropertyName(${text(f.name)})] `}public ${d === null ? 'required ' : ''}${full(f.type, byName)} ${prop} { get; init; }${d ?? ''}\n`
  }
  return `${s}${pad}}\n`
}

function enumeration(m) {
  const name = typeName(m.name)
  let s = `${doc(m.doc)}[JsonConverter(typeof(Wire<${name}>))]\npublic enum ${name} {\n    /// <summary>Значение, которого это приложение ещё не знает</summary>\n    ${m.values.includes('unknown') ? '[Word("unknown")] ' : ''}Unknown,\n`
  for (const v of m.values) if (v !== 'unknown') s += `    [Word(${text(v)})] ${pascal(v)},\n`
  return `${s}}\n`
}

function union(m, byName) {
  const name = typeName(m.name)
  let s = `${doc(m.doc)}[JsonConverter(typeof(Tagged<${name}>)), Tag(${text(m.tag)})]\npublic abstract record ${name} {\n`
  for (const c of m.cases) {
    const label = pascal(c.value)
    const own = !c.own.length && c.refs.length === 1 ? null : [...c.refs.flatMap(r => byName.get(r)?.fields ?? []), ...c.own]
    // Вариант — готовая модель: она лежит внутри целиком
    s += own === null
      ? `${doc(c.doc, '    ')}    [Case(${text(c.value)})] public sealed record ${label}Case(${typeName(c.refs[0])} Value) : ${name};\n`
      : `${doc(c.doc, '    ')}    [Case(${text(c.value)})]\n${record(`${label}Case`, own, byName, { pad: '    ', parent: name })}`
  }
  return `${s}    /// <summary>Вариант, которого это приложение ещё не знает</summary>\n    public sealed record UnknownCase : ${name};\n}\n`
}

export function csharpModels(models, head) {
  const byName = new Map(models.map(m => [m.name, m]))
  let s = `// ${head}\n#nullable enable\nusing System.Text.Json.Nodes;\nusing System.Text.Json.Serialization;\n\nnamespace DalyWave.Core;\n\n`
  for (const m of models) {
    if (m.kind === 'enum') s += `${enumeration(m)}\n`
    else if (m.kind === 'union') s += `${union(m, byName)}\n`
    else if (m.kind === 'struct') s += `${record(typeName(m.name), m.fields, byName, { description: m.doc })}\n`
  }
  return s
}

const rgba = c => `new(${c.map(x => +x.toFixed(4)).join(', ')})`

export function csharpTokens({ colors, sizes, moods }, head) {
  let s = `// ${head}\n#nullable enable\nnamespace DalyWave.Core;\n\npublic readonly record struct Rgba(double R, double G, double B, double A);\n\n/// <summary>Цвета сайта: тёмная «Полночь» и светлая</summary>\npublic static class Palette {\n`
  for (const c of colors) s += `    public static readonly (Rgba Dark, Rgba Light) ${pascal(c.name)} = (${rgba(c.dark)}, ${rgba(c.light)});\n`
  s += '}\n\n/// <summary>Размеры сайта</summary>\npublic static class Sizes {\n'
  for (const v of sizes) s += `    public const double ${pascal(v.name)} = ${v.value};\n`
  s += '}\n\n/// <summary>Цвет настроения волны: акцент и спектр линии</summary>\npublic static class MoodPalette {\n    public static readonly Dictionary<string, (Rgba Dark, Rgba Light)> Accent = new() {\n'
  for (const m of moods) s += `        ["${m.mood}"] = (${rgba(m.dark)}, ${rgba(m.light)}),\n`
  s += '    };\n    public static readonly Dictionary<string, Rgba[]> Spectrum = new() {\n'
  for (const m of moods) s += `        ["${m.mood}"] = [${m.spectrum.map(rgba).join(', ')}],\n`
  return `${s}    };\n}\n`
}
