// Друзья «слушают сейчас» на снимках: bun tools/native/store/live.mjs — работает, пока не остановят
import { readFileSync } from 'node:fs'

const read = name => readFileSync(new URL(`../../../target/native-store/${name}`, import.meta.url), 'utf8').trim()
for (const [who, song] of [['mark', 'Orbit'], ['june', 'Swimming Late'], ['sonya', 'Night Garden']]) {
  const token = read(`token-${who}`), headers = { authorization: `Bearer ${token}` }
  const found = await (await fetch(`http://localhost:8411/api/search?q=${encodeURIComponent(song)}&limit=20`, { headers })).json()
  const track = (found.tracks.items ?? found.tracks).find(t => t.title === song)
  const ws = new WebSocket('ws://localhost:8411/api/ws', { headers })
  const say = m => ws.send(JSON.stringify(m))
  const state = () => say({ type: 'connect.state', state: { current: { uid: '1', track, source: 'context' }, playing: true, positionMs: 40_000, durationMs: track.durationMs } })
  ws.onopen = () => {
    say({ type: 'connect.hello', deviceId: `store-${who}`, name: 'iPhone', kind: 'phone', platform: 'ios' })
    say({ type: 'connect.claim' })
    state()
    setInterval(() => say({ type: 'connect.heartbeat' }), 5000)
    setInterval(state, 60_000)
  }
  ws.onclose = () => { console.error(who, 'связь закрылась'); process.exit(1) }
  console.log(who, 'слушает', song)
}
