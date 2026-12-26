// Имена людей и плейлистов библиотеки для снимков на нужном языке: bun tools/native/store/lang.mjs <en|ru>
import { readFileSync } from 'node:fs'

const lang = process.argv[2]
const server = 'http://localhost:8411'
const token = readFileSync(new URL('../../../target/native-store/token', import.meta.url), 'utf8').trim()
const WORDS = {
  en: { anya: 'Anna', mark: 'Mark', sonya: 'Sophie', ilya: 'Eli', june: 'June', timur: 'Theo', vera: 'Vera',
    lists: { road: 'Road north', morning: 'No alarm today', run: 'One more lap', evening: 'After sunset' } },
  ru: { anya: 'Аня', mark: 'Марк', sonya: 'Соня', ilya: 'Илья', june: 'Женя', timur: 'Тимур', vera: 'Вера',
    lists: { road: 'Дорога на север', morning: 'Утро без будильника', run: 'Ещё один круг', evening: 'После заката' } },
}
async function call(method, path, body) {
  const r = await fetch(server + path, { method, headers: { 'authorization': `Bearer ${token}`, 'content-type': 'application/json' }, body: body && JSON.stringify(body) })
  if (!r.ok) throw new Error(`${method} ${path}: ${r.status} ${await r.text()}`)
  return r.status === 204 ? null : r.json().catch(() => null)
}
const all = Object.values(WORDS)
const { items: people } = await call('GET', '/api/admin/users/table?limit=50')
for (const p of people) {
  const u = p.user ?? p
  const key = Object.keys(WORDS.en).find(k => k !== 'lists' && (u.username === k || u.login === k || all.some(w => w[k] === u.name)))
    ?? { 'Аня Соколова': 'anya', 'Марк Дюна': 'mark', 'Соня Карась': 'sonya', 'Илья Воробей': 'ilya', 'June Park': 'june', 'Тимур Лось': 'timur', 'Вера Пчёлкина': 'vera' }[u.name]
  if (key) await call('PATCH', `/api/admin/users/${u.id}`, { name: WORDS[lang][key] })
  else console.warn('кто это?', u.name)
}
const lists = await call('GET', '/api/playlists?limit=50')
for (const p of lists.items ?? lists) {
  const key = Object.keys(WORDS.en.lists).find(k => p.title === k || all.some(w => w.lists[k] === p.title))
  if (key) await call('PATCH', `/api/playlists/${p.id}`, { title: WORDS[lang].lists[key] })
}
console.log('Имена:', lang)
