// Наполняет стенд: владелец, друзья, лайки, плейлисты с папками и месяц прослушиваний. Повторный запуск
// ничего не дублирует. Токен приложения владельца — в <папка>/token.
import { createHash, randomBytes } from 'node:crypto'
import { existsSync, readFileSync, writeFileSync } from 'node:fs'

const [server, dir, store] = process.argv.slice(2)
const library = store ? [...new Set(JSON.parse(readFileSync(store, 'utf8')).map(a => a.artist))] : null
const password = process.env.STAND_PASSWORD

async function call(auth, method, path, body) {
  for (let i = 0; ; i++) {
    const r = await fetch(server + path, {
      method,
      redirect: 'manual',
      headers: { 'content-type': 'application/json', 'origin': server, ...(auth?.startsWith('dwd_') ? { authorization: `Bearer ${auth}` } : auth ? { cookie: auth } : {}) },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
    if (r.status === 429 && i < 20) {
      await new Promise(done => setTimeout(done, 4000))
      continue
    }
    const text = await r.text()
    if (r.status >= 400) throw new Error(`${method} ${path}: ${r.status} ${text}`)
    return { json: text && r.status !== 302 ? JSON.parse(text) : null, r }
  }
}
const cookies = r => r.headers.getSetCookie().map(c => c.split(';')[0]).join('; ')

/** Вход приложения тем же путём, что у настоящего: start → форма входа → код → токен. */
async function signIn(username, first, device = 'iPhone (стенд)') {
  const verifier = randomBytes(32).toString('base64url')
  const q = new URLSearchParams({
    redirect_uri: 'dalywave://auth', state: 's', code_challenge_method: 'S256', platform: 'ios',
    code_challenge: createHash('sha256').update(verifier).digest('base64url'), device_name: device,
  })
  const start = await call(null, 'GET', `/api/auth/app/start?${q}`)
  const login = await call(cookies(start.r), 'POST', first ? '/api/auth/setup' : '/api/auth/local/login',
    { username, password, app: true, ...(first ? { name: first } : {}) })
  const code = new URL(login.json.redirect).searchParams.get('code')
  return (await call(null, 'POST', '/api/auth/app/token', { code, codeVerifier: verifier, appVersion: '1.0.0' })).json
}

// Библиотеке для снимков нужны два устройства владельца и друзья, которые «слушают сейчас» (store/live.mjs)
async function devices() {
  if (!library || existsSync(`${dir}/token-sonya`)) return
  for (const [file, who, name] of [['token', 'anya', 'iPhone'], ['token-ipad', 'anya', 'iPad'], ['token-mark', 'mark', 'iPhone'], ['token-june', 'june', 'iPhone'], ['token-sonya', 'sonya', 'iPhone']])
    writeFileSync(`${dir}/${file}`, (await signIn(who, undefined, name)).token, { mode: 0o600 })
}

if (existsSync(`${dir}/token`)) {
  await devices()
  console.log('Стенд уже наполнен')
  process.exit(0)
}

const people = [['mark', 'Марк Дюна'], ['sonya', 'Соня Карась'], ['ilya', 'Илья Воробей'], ['june', 'June Park'], ['timur', 'Тимур Лось'], ['vera', 'Вера Пчёлкина']]
let me = await signIn('anya', 'Аня Соколова').catch(() => signIn('anya'))
const owner = me.token
for (const [username, name] of people) await call(owner, 'POST', '/api/admin/users', { username, name, password, roles: ['listener'] }).catch(e => console.warn(e.message))

process.stdout.write('Сканирование музыки')
let tracks = []
for (let i = 0; i < 120; i++) {
  const { rows } = await catalog()
  if (rows.length >= 60) { tracks = rows; break }
  process.stdout.write('.')
  await new Promise(done => setTimeout(done, 2000))
}
console.log(` ${tracks.length} треков`)

async function catalog() {
  const seen = new Map()
  for (const q of library ?? ['Северный причал', 'Лида Ветер', 'Neon Harbor', 'Paper Lanterns', 'Ольга Крайнева', 'Гроза и Компания', 'Mira Solane', 'Хор двора', 'Капитан Дождь']) {
    const { json } = await call(owner, 'GET', `/api/search?q=${encodeURIComponent(q)}&limit=50`)
    for (const t of json.tracks?.items ?? json.tracks ?? []) seen.set(t.id, t)
  }
  return { rows: [...seen.values()] }
}

const by = name => tracks.filter(t => t.artists.some(a => a.name === name))
const pick = (list, n, seed) => list.map((t, i) => [Math.sin((i + 1) * seed) * 1e4 % 1, t]).sort((a, b) => a[0] - b[0]).slice(0, n).map(x => x[1])

async function fill(token, seed, likes, days) {
  const liked = pick(tracks, likes, seed)
  for (const t of liked) await call(token, 'PUT', `/api/library/tracks/${t.id}`)
  const plays = []
  for (let d = days; d >= 0; d--) {
    const day = pick(tracks, 6 + (d * seed) % 9 | 0, seed + d)
    day.forEach((t, i) => plays.push({
      clientEventId: crypto.randomUUID(), trackId: t.id, durationMs: t.durationMs, playedMs: i % 5 ? t.durationMs : 21000,
      endReason: i % 5 ? 'completed' : 'skipped', source: 'stream', contextType: i % 3 ? 'album' : 'wave', contextId: i % 3 ? t.album?.id ?? null : null,
      startedAt: new Date(Date.now() - d * 864e5 - (day.length - i) * 24e4).toISOString(),
    }))
  }
  for (let i = 0; i < plays.length; i += 50) {
    const { json } = await call(token, 'POST', '/api/events', { plays: plays.slice(i, i + 50) })
    if (json.rejected?.length) console.warn('не приняты:', json.rejected.length, json.rejected[0])
  }
}

await fill(owner, 3, 24, 28)
const albums = [...new Map(tracks.filter(t => t.album).map(t => [t.album.id, t.album])).values()]
for (const a of albums.slice(0, library ? 99 : 9)) await call(owner, 'PUT', `/api/library/albums/${a.id}`)
const artists = [...new Map(tracks.flatMap(t => t.artists).map(a => [a.id, a])).values()]
for (const a of artists.slice(0, 6)) await call(owner, 'PUT', `/api/library/artists/${a.id}`, {})

const playlist = async (title, description, list) => (await call(owner, 'POST', '/api/playlists', { title, description, trackIds: list.map(t => t.id) })).json.playlist
const pin = p => call(owner, 'PUT', `/api/playlists/${p.id}/pin`).catch(e => console.warn(e.message))
if (library) {
  // Названия на нужном языке ставит store/lang.mjs
  await pin(await playlist('road', '', [...by('The Quiet Atlas'), ...by('Neon Harbor'), ...by('Kite Weather')]))
  await playlist('morning', '', [...by('Paper Lanterns'), ...by('Fern & Sable'), ...by('Ada Lindqvist')])
  await playlist('run', '', [...by('Velvet Ohm'), ...by('Mira Solane'), ...by('Coastline Social')])
  await playlist('evening', '', [...by('Juno Arkwell'), ...by('Tomas Reyl')])
} else {
  const morning = await playlist('Утро без будильника', 'Тихое начало дня', [...by('Paper Lanterns'), ...by('Ольга Крайнева')])
  const road = await playlist('Дорога на север', '', [...by('Северный причал'), ...by('Neon Harbor')])
  await playlist('Бег', 'Не останавливаться', [...by('Гроза и Компания'), ...by('Mira Solane')])
  await playlist('Дождливый вторник', '', by('Капитан Дождь'))
  const { json: folder } = await call(owner, 'POST', '/api/playlist-folders', { title: 'Настроение' })
  await call(owner, 'POST', `/api/playlists/${morning.id}/move`, { folderId: folder.id }).catch(e => console.warn(e.message))
  await pin(road)
}

for (const [i, [username]] of people.entries()) {
  const friend = await signIn(username)
  await fill(friend.token, 5 + i * 2, 10, i < 4 ? 14 : 3)
  if (i < 4) {
    await call(owner, 'POST', '/api/friends/requests', { userId: friend.user.id })
    await call(friend.token, 'POST', `/api/friends/requests/${me.user.id}/accept`)
  } else if (i === 4) {
    await call(friend.token, 'POST', '/api/friends/requests', { userId: me.user.id })
  }
}
writeFileSync(`${dir}/token`, owner, { mode: 0o600 })
await devices()
console.log('Готово: владелец anya')
