// Обложки вымышленных альбомов для снимков App Store: bun tools/native/store/covers.mjs <папка>
import { chromium } from '../../node_modules/playwright-core/index.mjs'
import { mkdirSync, readFileSync } from 'node:fs'

const out = process.argv[2]
mkdirSync(out, { recursive: true })
const albums = JSON.parse(readFileSync(new URL('albums.json', import.meta.url), 'utf8'))

let seed = 1
const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647
const defs = (id, stops, x2 = 0, y2 = 1) => `<linearGradient id="${id}" x1="0" y1="0" x2="${x2}" y2="${y2}">${stops.map(([o, c, a = 1]) => `<stop offset="${o}" stop-color="${c}" stop-opacity="${a}"/>`).join('')}</linearGradient>`
const ball = (id, stops, cx = 0.5, cy = 0.5, r = 0.5) => `<radialGradient id="${id}" cx="${cx}" cy="${cy}" r="${r}">${stops.map(([o, c, a = 1]) => `<stop offset="${o}" stop-color="${c}" stop-opacity="${a}"/>`).join('')}</radialGradient>`
const blur = (id, n) => `<filter id="${id}" x="-60%" y="-60%" width="220%" height="220%"><feGaussianBlur stdDeviation="${n}"/></filter>`
/** Склон: плавная линия на высоте y с размахом h, вниз до края. */
const hill = (y, h, waves, shift, rough = 0) => {
  let d = `M-20 1020 L-20 ${y}`
  for (let x = -20; x <= 1020; x += 10) d += ` L${x} ${(y + h * Math.sin((x / 1000) * waves * 6.283 + shift) + h * 0.4 * Math.sin((x / 1000) * waves * 15 + shift * 2) + (rnd() - 0.5) * rough).toFixed(1)}`
  return d + ' L1020 1020Z'
}
const ridge = (y, h, n) => {
  let d = `M-20 1020 L-20 ${y}`
  for (let i = 0; i <= n; i++) d += ` L${(i / n) * 1040 - 20} ${(y - (i % 2 ? h * (0.45 + 0.55 * rnd()) : h * 0.25 * rnd())).toFixed(0)}`
  return d + ' L1020 1020Z'
}
const type = (text, x, y, size, font, color, more = '') => `<text x="${x}" y="${y}" font-family="${font}" font-size="${size}" fill="${color}" ${more}>${text}</text>`

const ART = {
  dunes: () => `<defs>${defs('s', [[0, '#f7b267'], [0.45, '#f4845f'], [0.8, '#9c3d54']])}${ball('sun', [[0, '#fff3d6'], [1, '#ffd9a0']])}${blur('b', 60)}${defs('d1', [[0, '#c4525a'], [1, '#6b2540']])}${defs('d2', [[0, '#8a3450'], [1, '#3c1531']])}${defs('d3', [[0, '#4e1d3c'], [1, '#1d0a1c']])}</defs>
    <rect width="1000" height="1000" fill="url(#s)"/><circle cx="640" cy="430" r="230" fill="#ffe2ae" opacity=".55" filter="url(#b)"/><circle cx="640" cy="430" r="132" fill="url(#sun)"/>
    <path d="${hill(560, 46, 0.8, 1.2)}" fill="url(#d1)"/><path d="${hill(680, 60, 0.7, 3.4)}" fill="url(#d2)"/><path d="${hill(830, 60, 0.6, 5.4)}" fill="url(#d3)"/>`,
  planet: () => `<defs>${ball('bg', [[0, '#1a2350'], [1, '#05060f']], 0.7, 0.3, 0.9)}${ball('p', [[0, '#ffe0c2'], [0.35, '#f08a6c'], [0.62, '#7c2f6b'], [1, '#0a0820']], 0.26, 0.24, 0.92)}${defs('r', [[0, '#ffd9b8', 0.95], [0.5, '#ff9e80', 0.5], [1, '#8f6bff', 0.1]], 1, 0)}${blur('b', 34)}</defs>
    <rect width="1000" height="1000" fill="url(#bg)"/>${Array.from({ length: 130 }, () => `<circle cx="${rnd() * 1000}" cy="${rnd() * 1000}" r="${0.6 + rnd() * 1.7}" fill="#fff" opacity="${0.15 + rnd() * 0.7}"/>`).join('')}
    <circle cx="500" cy="520" r="280" fill="#f08a6c" opacity=".3" filter="url(#b)"/><g transform="rotate(-20 500 520)"><path d="M70 520a430 96 0 0 1 860 0" fill="none" stroke="url(#r)" stroke-width="20"/><circle cx="500" cy="520" r="262" fill="url(#p)"/><path d="M70 520a430 96 0 0 0 860 0" fill="none" stroke="url(#r)" stroke-width="20"/><path d="M30 520a470 116 0 0 0 940 0" fill="none" stroke="url(#r)" stroke-width="5"/></g>`,
  ferry: () => `<defs>${defs('s', [[0, '#0b0a2a'], [0.5, '#3a1a63'], [0.62, '#c43d7f'], [0.66, '#ff8f7a']])}${defs('w', [[0, '#7a2a6d'], [0.35, '#251650'], [1, '#070618']])}${blur('b', 40)}${blur('c', 5)}</defs>
    <rect width="1000" height="1000" fill="url(#s)"/><circle cx="500" cy="560" r="170" fill="#ff7a8a" filter="url(#b)" opacity=".85"/><circle cx="500" cy="560" r="118" fill="#ffd0b0"/>
    <rect y="620" width="1000" height="380" fill="url(#w)"/>${Array.from({ length: 34 }, (_, i) => { const w = 250 - i * 3 + rnd() * 90; return `<rect x="${500 - w / 2 + (rnd() - 0.5) * 60}" y="${626 + i * 10.6}" width="${w}" height="${3 + i * 0.12}" rx="2" fill="${i % 3 ? '#ff8f8a' : '#ffd0b0'}" opacity="${0.9 - i * 0.022}" filter="url(#c)"/>` }).join('')}
    <path d="M250 604h190l-18 26H270z M292 604v-26h96v26z M322 578v-20h34v20z" fill="#120a2c"/>`,
  morning: () => `<defs>${defs('s', [[0, '#f3e6d2'], [1, '#e2b897']], 1, 1)}${blur('b', 26)}${blur('c', 9)}${ball('o', [[0, '#ffb26b'], [1, '#e8743b']])}</defs>
    <rect width="1000" height="1000" fill="url(#s)"/><g filter="url(#c)" opacity=".5" transform="rotate(-14 500 500)">${[0, 1, 2, 3].map(i => `<rect x="${120 + i * 200}" y="-100" width="150" height="1200" fill="#fff6e8"/>`).join('')}</g><circle cx="500" cy="520" r="215" fill="#b4552a" opacity=".35" filter="url(#b)" transform="translate(26 46)"/><circle cx="500" cy="500" r="205" fill="url(#o)"/>
    <g fill="#5b4334" opacity=".62" filter="url(#c)" transform="translate(760 980) rotate(-24)">${Array.from({ length: 13 }, (_, i) => `<ellipse cx="${(i % 2 ? 1 : -1) * 66}" cy="${-i * 62}" rx="78" ry="23" transform="rotate(${(i % 2 ? -1 : 1) * 32} ${(i % 2 ? 1 : -1) * 66} ${-i * 62})"/>`).join('')}<rect x="-4" y="-800" width="8" height="820"/></g>`,
  hills: () => `<defs>${defs('s', [[0, '#dfe9d8'], [0.6, '#b9d0b4']])}${blur('m', 26)}</defs><rect width="1000" height="1000" fill="url(#s)"/><circle cx="300" cy="260" r="84" fill="#fbf7e6"/>
    ${[['#9fbf9f', 430, 34, 0.9], ['#73a083', 530, 40, 0.8], ['#487a64', 640, 46, 0.7], ['#28574a', 760, 50, 0.7], ['#123631', 880, 40, 0.9]].map(([c, y, h, w], i) => `<path d="${hill(y, h, w, i * 1.9, 0)}" fill="${c}"/><rect x="-50" y="${y + 60}" width="1100" height="60" fill="#dfe9d8" opacity="${0.3 - i * 0.05}" filter="url(#m)"/>`).join('')}`,
  peaks: () => `<defs>${defs('s', [[0, '#0c1c3d'], [0.55, '#31538c'], [0.85, '#a9c3df']])}${blur('m', 22)}</defs><rect width="1000" height="1000" fill="url(#s)"/><circle cx="690" cy="250" r="70" fill="#f6f1de"/>
    ${[['#7f9fc7', 640, 260, 9], ['#4c70a3', 740, 250, 8], ['#274878', 850, 220, 9], ['#0f2145', 960, 190, 11]].map(([c, y, h, n], i) => `<path d="${ridge(y, h, n)}" fill="${c}" stroke="${c}" stroke-width="10" stroke-linejoin="round"/><rect x="-50" y="${y - 30}" width="1100" height="70" fill="#a9c3df" opacity="${0.34 - i * 0.08}" filter="url(#m)"/>`).join('')}`,
  nocturne: () => `<rect width="1000" height="1000" fill="#0d0d10"/><g fill="none" stroke="#e9e3d6">${Array.from({ length: 34 }, (_, i) => `<path d="M${120 + i * 11.2} 500a${380 - i * 11.2} ${380 - i * 7.6} 0 0 1 ${760 - i * 22.4} 0" stroke-width="${2.6 - i * 0.05}" opacity="${1 - i * 0.022}"/>`).join('')}</g>
    ${type('Ada Lindqvist', 120, 640, 62, 'Didot', '#e9e3d6')}${type('Nocturnes', 120, 712, 62, 'Didot', '#e9e3d6', 'font-style="italic" opacity=".7"')}`,
  blobs: () => `<defs>${blur('g', 70)}</defs><rect width="1000" height="1000" fill="#ff4d3d"/><g filter="url(#g)"><ellipse cx="230" cy="240" rx="300" ry="250" fill="#ffb3d1"/><ellipse cx="820" cy="380" rx="270" ry="330" fill="#ff8a1f"/><ellipse cx="380" cy="820" rx="380" ry="230" fill="#7a1fd1"/><ellipse cx="900" cy="920" rx="240" ry="200" fill="#ff4fa0"/><ellipse cx="520" cy="500" rx="150" ry="130" fill="#ffe7a8"/></g>${type('LOUD', 60, 236, 220, 'Futura', '#fff', 'font-weight="700" letter-spacing="-8"')}${type('COLOURS', 60, 940, 176, 'Futura', '#fff', 'font-weight="700" letter-spacing="-7"')}`,
  eclipse: () => `<defs>${ball('c', [[0.56, '#000'], [0.6, '#fff1dc'], [0.66, '#ffa95c'], [0.8, '#d2356b', 0.6], [1, '#2a0f4f', 0]])}${ball('bg', [[0, '#3b1457'], [1, '#07040f']])}</defs><rect width="1000" height="1000" fill="url(#bg)"/><circle cx="500" cy="500" r="430" fill="url(#c)"/><circle cx="500" cy="500" r="243" fill="#08040f"/>`,
  pool: () => `<defs>${defs('s', [[0, '#38c6d9'], [1, '#0a6fb0']], 0.4, 1)}<filter id="t" x="0" y="0" width="100%" height="100%"><feTurbulence type="turbulence" baseFrequency=".006 .009" numOctaves="2" seed="8"/><feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  -9 0 0 0 1.55"/><feGaussianBlur stdDeviation="2.4"/></filter></defs><rect width="1000" height="1000" fill="url(#s)"/><rect width="1000" height="1000" filter="url(#t)" opacity=".62"/>
    <g transform="rotate(-18 520 540)"><circle cx="520" cy="540" r="176" fill="#063f6b" opacity=".3" transform="translate(24 40)"/><circle cx="520" cy="540" r="132" fill="none" stroke="#fff" stroke-width="86"/>${[0, 90, 180, 270].map(a => `<path d="M520 540m-175 0a175 175 0 0 1 51 -124l61 61a89 89 0 0 0 -26 63z" fill="#ff5b4a" transform="rotate(${a} 520 540)"/>`).join('')}</g>`,
  stripes: () => `<rect width="1000" height="1000" fill="#f3ead9"/>${['#e4572e', '#f3a712', '#a8c686', '#669bbc', '#29335c'].map((c, i) => `<path d="M${-20} ${360 + i * 74}C260 ${360 + i * 74} 330 ${900 - i * 74} 560 ${760 - i * 74}S800 ${200 + i * 40} 1040 ${150 + i * 74}" fill="none" stroke="${c}" stroke-width="75"/>`).join('')}`,
  bloom: () => `<defs>${ball('bg', [[0, '#29423a'], [1, '#0c1714']])}${defs('p', [[0, '#ffd7e2'], [1, '#d8527c']])}${defs('q', [[0, '#fff0e6'], [1, '#f0906f']])}</defs><rect width="1000" height="1000" fill="url(#bg)"/><g transform="translate(500 500)">${[0, 1].map(k => Array.from({ length: 10 }, (_, i) => `<path d="M0 0C${-120 + k * 40} ${-150 + k * 30} ${-90 + k * 30} ${-370 + k * 130} 0 ${-400 + k * 140}C${90 - k * 30} ${-370 + k * 130} ${120 - k * 40} ${-150 + k * 30} 0 0" fill="url(#${k ? 'q' : 'p'})" opacity=".9" stroke="#0c1714" stroke-opacity=".18" stroke-width="3" transform="rotate(${i * 36 + k * 18})"/>`).join('')).join('')}<circle r="62" fill="#ffcf5c"/>${Array.from({ length: 26 }, (_, i) => `<circle r="5" cx="${46 * Math.cos(i * 2.4) * Math.sqrt(i / 26)}" cy="${46 * Math.sin(i * 2.4) * Math.sqrt(i / 26)}" fill="#9a5a16"/>`).join('')}</g>`,
  window: () => `<defs>${defs('w', [[0, '#2a1a3f'], [1, '#150c22']])}${defs('l', [[0, '#ffd08a'], [1, '#ff8b5e']])}${blur('b', 44)}</defs><rect width="1000" height="1000" fill="url(#w)"/><rect x="330" y="210" width="340" height="500" fill="#ff9b62" opacity=".55" filter="url(#b)"/><rect x="330" y="210" width="340" height="500" rx="170" fill="url(#l)"/><path d="M492 210h16v500h-16zM330 470h340v16H330z" fill="#241536"/><path d="M330 710L200 1000H800L670 710Z" fill="#ff9b62" opacity=".2"/><path d="M400 710c0-90 20-150 60-150s60 60 60 150z" fill="#241536"/><circle cx="460" cy="530" r="38" fill="#241536"/>`,
  tape: () => `<rect width="1000" height="1000" fill="#d9e2ec"/><rect x="0" y="0" width="1000" height="500" fill="#ff6b4a"/><g fill="none" stroke="#14213d" stroke-width="26">${[0, 1, 2, 3, 4, 5].map(i => `<circle cx="500" cy="500" r="${70 + i * 56}"/>`).join('')}</g><rect x="0" y="500" width="1000" height="500" fill="#d9e2ec" opacity=".0"/><path d="M0 500h1000" stroke="#14213d" stroke-width="26"/><circle cx="500" cy="500" r="40" fill="#14213d"/>`,
}

const b = await chromium.launch({ channel: 'chrome' })
const page = await b.newPage({ viewport: { width: 1400, height: 1400 } })
for (const [i, a] of albums.entries()) {
  seed = 97 + i * 131
  const grain = `<filter id="grain"><feTurbulence type="fractalNoise" baseFrequency=".8" numOctaves="2" seed="${i + 3}"/><feColorMatrix type="saturate" values="0"/></filter>`
  await page.setContent(`<style>body{margin:0}svg{display:block}</style><svg width="1400" height="1400" viewBox="0 0 1000 1000" xmlns="http://www.w3.org/2000/svg"><defs>${grain}</defs>${ART[a.art]()}<rect width="1000" height="1000" filter="url(#grain)" opacity=".17" style="mix-blend-mode:overlay"/></svg>`)
  await page.screenshot({ path: `${out}/${a.art}.jpg`, type: 'jpeg', quality: 93 })
}
await b.close()
