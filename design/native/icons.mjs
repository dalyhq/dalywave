// Значки Phosphor для макетов: список → icons.js. Запуск: bun design/native/icons.mjs
import ph from '../../apps/ui/node_modules/@iconify-json/ph/icons.json'
import { writeFileSync } from 'node:fs'
const names = `house house-fill books books-fill users users-fill magnifying-glass magnifying-glass-bold play-fill pause-fill skip-forward-fill skip-back-fill heart heart-fill
thumbs-down microphone-stage queue devices dots-three dots-three-vertical caret-down caret-left caret-right caret-right-bold caret-down-bold plus sliders-horizontal shuffle repeat speaker-high speaker-low x minus square
push-pin-fill gear-six arrows-down-up squares-four arrow-down user-plus headphones waveform microphone check link desktop device-mobile laptop bell sidebar-simple sparkle download-simple list users-three clock-counter-clockwise`.split(/\s+/)
const out = {}
for (const n of names) { if (!ph.icons[n]) throw new Error('нет значка ' + n); out[n] = ph.icons[n].body }
writeFileSync(new URL('icons.js', import.meta.url), 'window.IC = ' + JSON.stringify(out))
