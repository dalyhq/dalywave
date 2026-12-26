// Макеты нативных приложений: ?p=ios|android|ipad|mac|win&s=home|player|library|search|friends
const q = new URLSearchParams(location.search)
const P = q.get('p') || 'ios', S = q.get('s') || 'home'
const phone = P === 'ios' || P === 'android', apple = P !== 'android' && P !== 'win'
document.documentElement.dataset.p = P
document.documentElement.dataset.s = S
document.documentElement.dataset.form = phone ? 'phone' : 'wide'
const D = window.DW_DATA
const I = (n, s = 22) => `<svg class="ic" width="${s}" height="${s}" viewBox="0 0 256 256" aria-hidden="true">${IC[n]}</svg>`
const track = (id) => D.tracks.find((t) => t.id === id)
const album = (id) => D.albums.find((a) => a.id === id)
const artist = (n) => D.artists.find((a) => a.name === n)
const img = (src, c = '') => `<img class="cv ${c}" src="../fixtures/${src}" alt="">`
const mmss = (ms) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, '0')}`
const W = (s = 20) => `<svg class="w" width="${s * 1.35}" height="${s * 1.35}" viewBox="0 0 100 100"><path d="M16 31C18.83 37.33 27.33 67.33 33 69C38.67 70.67 44.33 41 50 41C55.67 41 61.33 70.67 67 69C72.67 67.33 81.17 37.33 84 31" fill="none" stroke="currentColor" stroke-width="11.5" stroke-linecap="round"/></svg>`

const NOW = track(4265032922)                      // i’mfine. — Lowborn
const QUEUE = [3661060002, 3580793301, 1750553117, 836932762, 3657352302, 4249360291, 3510731991, 3683220072].map(track)
const LISTS = [
  ['Тихо, работаю', 'Плейлист · 20 треков', [218790452, 865754812, 123870262, 856814892], true],
  ['Ночной фонк', 'Плейлист · 42 трека', [1064380721, 987268811, 938784091, 1045828142], true],
  ['Дорога домой', 'Плейлист · 15 треков', [177632952, 318453887, 856840472, 948296221]],
  ['Открытия недели', 'Подборка · 30 треков', [830316231, 198446142, 856899912, 177633052]],
  ['Микс дня 1', 'Подборка · 30 треков', [858284472, 830316361, 186551162, 805644001]],
  ['Для Миши', 'Общий · 26 треков', [805630221, 186550932, 856896652, 177141902]],
]
const mosaic = (ids, c = '') => `<span class="cv mosaic ${c}">${ids.map((i) => `<img src="../fixtures/img/album-${i}.jpg" alt="">`).join('')}</span>`
const liked = (c = '') => `<span class="cv liked ${c}">${I('heart-fill', 24)}</span>`
const eq = '<span class="eq"><i></i><i></i><i></i></span>'
const PEOPLE = [
  ['Миша', 'М', '#3f6f8f', track(3580793301)], ['Аня', 'А', '#8f4f6b', track(836932762)], ['Лёва', 'Л', '#6a6240', track(1750553117)],
  ['Тимур', 'Т', '#4d7458', track(3898084841), '20 минут назад'], ['Катя', 'К', '#6b5a94', track(1099765662), 'вчера'], ['Рома', 'Р', '#8a5a3c', track(3657352302), 'вчера'],
]
const ava = (p, c = '') => `<span class="ava ${c}" style="background:${p[2]}">${p[1]}</span>`

/* Хром системы */
const status = () => P === 'ios' ? `<div class="status"><b>9:41</b><i class="island"></i><span class="bat"></span></div>`
  : P === 'android' ? `<div class="status"><b>9:41</b><i class="cam"></i><span class="bat"></span></div>`
  : P === 'ipad' ? `<div class="status"><b>9:41</b><span class="bat"></span></div>` : ''
const TABS = [['home', 'Главная', 'house'], ['library', 'Медиатека', 'books'], ['friends', 'Друзья', 'users'], ['search', 'Поиск', 'magnifying-glass']]
const ico = (t) => (t[0] === S && t[0] !== 'search' ? t[2] + '-fill' : t[2])
const mini = () => `<div class="mini">${img(NOW.cover)}<span class="grow"><b>${NOW.title}</b><small>${NOW.artist}</small></span><button>${I('pause-fill', 24)}</button><button>${I('skip-forward-fill', 24)}</button><i class="line"><i></i></i></div>`
const tabbar = () => {
  if (P === 'android') return `<div class="dock">${mini()}<nav class="nav">${TABS.map((t) => `<a class="${t[0] === S ? 'on' : ''}"><span>${I(ico(t), 24)}</span>${t[1]}</a>`).join('')}</nav></div>`
  if (S === 'search') return `<div class="dock">${mini()}<div class="glassrow"><a class="glass round">${I('house', 24)}</a><span class="glass field">${I('magnifying-glass', 20)}<b>lowborn</b><em></em>${I('waveform', 22)}</span></div></div>`
  return `<div class="dock">${mini()}<div class="glassrow"><nav class="glass nav">${TABS.slice(0, 3).map((t) => `<a class="${t[0] === S ? 'on' : ''}">${I(ico(t), 24)}${t[1]}</a>`).join('')}</nav><a class="glass round">${I('magnifying-glass', 24)}</a></div></div>`
}
const side = () => `<aside class="side"><div class="brand">${P === 'mac' ? '<span class="lights"><i></i><i></i><i></i></span>' : `${W(16)}<b>DalyWave</b>`}</div>
  ${TABS.filter((t) => P === 'ipad' || t[0] !== 'search').map((t) => `<a class="${t[0] === S ? 'on' : ''}">${I(ico(t), 20)}${t[1]}</a>`).join('')}
  <h6>Плейлисты</h6><a class="pl">${liked()}<span>Любимые треки</span></a>${LISTS.map((l) => `<a class="pl">${mosaic(l[2])}<span>${l[0]}</span></a>`).join('')}
  <div class="me"><span class="ava" style="background:#4a5568">З</span><span>Захар</span></div></aside>`
const field = (hint) => `<span class="find">${I('magnifying-glass', 16)}${S === 'search' ? '<b>lowborn</b><em></em>' : `<span>${hint}</span>`}</span>`
const winbar = () => P === 'win' ? `<header class="winbar"><span class="logo">${W(14)}DalyWave</span>${field('Треки, альбомы, артисты')}<span class="caps">${I('minus', 14)}${I('square', 13)}${I('x', 14)}</span></header>` : ''
const tool = () => P === 'mac' ? `<header class="tool"><span class="glass pair">${I('caret-left', 16)}${I('caret-right', 16)}</span>${field('Поиск')}</header>` : ''
const bar = () => `<div class="bar"><span class="bl">${img(NOW.cover)}<span class="grow"><b>${NOW.title}</b><small>${NOW.artist}</small></span>${I('heart-fill', 20)}</span>
  <span class="bc"><span class="trans">${I('skip-back-fill', 22)}<b class="pp">${I('pause-fill', 22)}</b>${I('skip-forward-fill', 22)}</span><span class="seek"><small>1:04</small><i class="line"><i></i></i><small>2:18</small></span></span>
  <span class="br">${I('microphone-stage', 20)}${I('queue', 20)}${I('devices', 20)}<span class="vol">${I('speaker-high', 20)}<i class="line"><i></i></i></span></span></div>`

/* Части экранов */
const MOODS = [['Любое', 'any'], ['Бодрое', 'energetic'], ['Весёлое', 'happy'], ['Спокойное', 'calm'], ['Грустное', 'sad']]
const moods = () => `<div class="moods">${MOODS.map((m, i) => `<a class="${i ? '' : 'on'}"><i class="${m[1]}"></i>${m[0]}</a>`).join('')}</div>`
const card = (cover, t, s, round) => `<a class="card ${round ? 'round' : ''}">${cover}<b>${t}</b><small>${s}</small></a>`
const shelf = (t, items) => `<section class="shelf"><h3>${t}${I('caret-right-bold', 14)}</h3><div>${items.join('')}</div></section>`
const al = (id) => { const a = album(id); return card(img(a.cover), a.title, a.artist) }
const cont = () => [al(1070416932), card(mosaic(LISTS[1][2]), 'Ночной фонк', 'Плейлист'), al(948296221), al(1138050861), card(img(artist('Mytch').picture, 'circle'), 'Mytch', 'Артист', 1), al(318453887), al(573797331)]
const fresh = () => [al(1134273871), al(1135471731), al(1103896852), al(1133587031), al(996799431), al(966593741), al(1125801282)]
const row = (t, o = {}) => `<div class="row ${o.on ? 'on' : ''}">${o.n ? `<span class="n">${o.n}</span>` : ''}${img(t.cover)}<span class="grow"><b>${t.title}</b><small>${t.artist}${o.album ? ` · ${t.album}` : ''}</small></span>${o.on ? eq : ''}${o.heart ? I('heart-fill', 18) : ''}${o.time ? `<small class="time">${mmss(t.durationMs)}</small>` : ''}${o.more === false ? '' : I(P === 'android' ? 'dots-three-vertical' : 'dots-three', 22)}</div>`
const texttabs = (a, on = 0) => `<div class="tt">${a.map((x, i) => `<a class="${i === on ? 'on' : ''}">${x}</a>`).join('')}</div>`
const title = (t, ...ic) => `<div class="title"><h1>${t}</h1>${ic.map((i) => `<a class="tb">${I(i, 22)}</a>`).join('')}</div>`
const wave = () => { let s = ''; const n = phone ? 88 : 110; for (let i = 0; i < n; i++) { const x = i / n; const h = 5 + 27 * Math.abs(Math.sin(i * 0.9) * 0.45 + Math.sin(i * 0.23 + 1) * 0.35 + Math.sin(i * 2.7) * 0.2) * (x < 0.08 ? 0.35 : x > 0.93 ? 0.3 : x > 0.42 && x < 0.52 ? 0.5 : 1); s += `<i class="${x < 0.46 ? 'p' : ''}" style="height:${h.toFixed(1)}px"></i>` } return `<div class="wf">${s}<u style="left:93%"></u></div>` }

const VIEW = {
  home: () => `<div class="hero"><div class="cw"></div><div class="fade"></div>${phone ? `<div class="top"><span class="mark">${W(17)}</span><span class="ava" style="background:#4a5568">З</span></div>` : ''}
    <div class="ht"><div class="grow"><h1>Моя волна</h1><p>Знакомое и новое, любой язык</p></div><button class="play">${I('play-fill', phone ? 28 : 30)}</button></div>
    <div class="hm">${moods()}<a class="tune">${I('sliders-horizontal', 22)}</a></div></div>
    <div class="pad">${shelf('Продолжить', cont())}${shelf('Новинки подписок', fresh())}</div>`,
  library: () => phone ? `<div class="pad">${title('Медиатека', 'arrows-down-up', 'plus')}${texttabs(['Плейлисты', 'Альбомы', 'Артисты', 'Скачанное'])}
    <div class="row lg">${liked()}<span class="grow"><b>Любимые треки</b><small>318 треков</small></span></div>${LISTS.map((l) => `<div class="row lg">${mosaic(l[2])}<span class="grow"><b>${l[0]}</b><small>${l[1]}</small></span>${l[3] ? I('push-pin-fill', 16) : ''}</div>`).join('')}
    <div class="row lg">${mosaic([856814892, 830316321, 177632872, 198446142])}<span class="grow"><b>Микс дня 2</b><small>Подборка · 30 треков</small></span></div></div>`
    : `<div class="pad">${title('Медиатека', 'arrows-down-up', 'plus')}${texttabs(['Плейлисты', 'Альбомы', 'Артисты', 'Скачанное'], 1)}<div class="grid">${[1070416932, 318453887, 573797331, 948296221, 805630221, 1134273871, 1138050861, 719950681, 922607561, 957193101, 805631951, 1103896852, 418402827, 996799431, 966593741, 932378661, 908412752, 723518421].map(al).join('')}</div></div>`,
  search: () => { const a = artist('Lowborn'); const T = [4265032922, 3661060002, 3657352302, 3657134452, 3657203312].map(track)
    const best = `<div class="best">${img(a.picture, 'circle')}<span class="grow"><b>Lowborn</b><small>Артист · вы подписаны</small></span><button class="play sm">${I('play-fill', 20)}</button></div>`
    const tabs = texttabs(['Всё', 'Треки', 'Альбомы', 'Артисты', 'Тексты', 'По звучанию'])
    return phone ? `<div class="pad">${P === 'android' ? `<div class="mfield">${I('caret-left', 22)}<b>lowborn</b><em></em>${I('x', 20)}</div>` : title('Поиск')}${tabs}${best}${T.map((t, i) => row(t, { album: 0, heart: i === 0, on: 0 })).join('')}<div class="gap"></div>${shelf('Альбомы', [1070416932].map(al).concat([['Collection One', 856896652], ['Dark Inside', 856899912]].map((x) => card(`<img class="cv" src="../fixtures/img/album-${x[1]}.jpg">`, x[0], 'Lowborn'))))}</div>`
      : `<div class="pad">${P === 'ipad' ? `<div class="mfield">${I('magnifying-glass', 20)}<b>lowborn</b><em></em>${I('waveform', 22)}</div>` : ''}${tabs}<div class="two"><div><h3>Лучшее</h3><div class="bigbest">${img(a.picture, 'circle')}<b>Lowborn</b><small>Артист · вы подписаны</small><button class="play sm">${I('play-fill', 22)}</button></div></div><div><h3>Треки</h3>${T.map((t, i) => row(t, { heart: i === 0, time: 1 })).join('')}</div></div>${shelf('Альбомы', [al(1070416932)].concat([['Collection One', 856896652], ['Dark Inside', 856899912], ['Reckless', 858284472], ['Doctor Doctor', 856814892], ['Crazy', 856896562]].map((x) => card(`<img class="cv" src="../fixtures/img/album-${x[1]}.jpg">`, x[0], 'Lowborn'))))}</div>` },
  friends: () => { const link = P === 'android' || P === 'win'
    const note = link ? `<div class="note">${I('link', 22)}<span class="grow"><b>Друзья из daly.rest</b><small>Один список для DalyWave и DalyCinema</small></span><button class="quiet">Подключить</button></div>`
      : `<div class="note"><span class="ava" style="background:#7a4a5e">С</span><span class="grow"><b>Соня</b><small>хочет дружить</small></span><button class="quiet">Принять</button><a class="tb">${I('x', 18)}</a></div>`
    const live = PEOPLE.slice(0, 3).map((p) => `<div class="live">${img(p[3].cover)}<div class="lt"><span class="who">${ava(p)}<b>${p[0]}</b>${eq}</span><b class="tr">${p[3].title}</b><small>${p[3].artist}</small></div><button class="quiet">${I('headphones', 18)}Слушать вместе</button></div>`)
    const rows = PEOPLE.map((p, i) => i < 3 && !phone ? '' : `<div class="row fr">${ava(p, i < 3 ? 'online' : '')}<span class="grow"><b>${p[0]}</b><small>${p[3].title} — ${p[3].artist}</small></span>${i < 3 ? eq : `<small class="time">${p[4]}</small>`}${i < 3 ? img(p[3].cover) : ''}</div>`)
    return phone ? `<div class="pad">${title('Друзья', 'user-plus')}${note}<h3 class="sec">Слушают сейчас</h3>${live[0]}${rows.slice(1, 3).join('')}<h3 class="sec">Недавно</h3>${rows.slice(3).join('')}</div>`
      : `<div class="pad">${title('Друзья', 'user-plus')}${note}<h3 class="sec">Слушают сейчас</h3><div class="lives">${live.join('')}</div><h3 class="sec">Недавно</h3>${rows.join('')}</div>` },
}
const player = () => { const head = `<div class="ph"><a class="tb">${I('caret-down-bold', 22)}</a><span><b>Моя волна</b></span><a class="tb">${I(P === 'android' ? 'dots-three-vertical' : 'dots-three', 24)}</a></div>`
  const main = `<div class="art">${img(NOW.cover)}</div><div class="pt"><span class="grow"><h2>${NOW.title}</h2><p>${NOW.artist}</p></span><a>${I('thumbs-down', 26)}</a><a class="lk">${I('heart-fill', 26)}</a></div>
    ${wave()}<div class="times"><small>1:04</small><small>−1:14</small></div><div class="ctl">${I('shuffle', 22)}${I('skip-back-fill', 34)}<b class="pp">${I('pause-fill', 34)}</b>${I('skip-forward-fill', 34)}${I('repeat', 22)}</div>`
  if (phone) return `<div class="full"><img class="bg" src="../fixtures/${NOW.cover}"><div class="cw"></div><div class="veil"></div>${status()}${head}${main}<div class="pf"><a>${I('microphone-stage', 24)}</a><a class="dev">${I('headphones', 20)}AirPods Захара</a><a>${I('queue', 24)}</a></div></div>`
  const lyr = `<div class="ly"><p>Строка песни до этой</p><p>Ещё одна строка, чуть длиннее</p><p class="on">Строка, которая звучит сейчас</p><p>Следующая строка текста</p><p>И та, что будет после неё</p><p>Последняя видимая строка</p></div>`
  const qu = `<div class="qu"><h6>Далее — Моя волна</h6>${QUEUE.map((t) => row(t, { time: 1, more: false })).join('')}</div>`
  return `<div class="full"><img class="bg" src="../fixtures/${NOW.cover}"><div class="cw"></div><div class="veil"></div>${status()}${P === 'win' ? '<span class="caps abs">' + I('minus', 14) + I('square', 13) + I('x', 14) + '</span>' : P === 'mac' ? '<span class="lights abs"><i></i><i></i><i></i></span>' : ''}
    <div class="stage"><div class="left">${main}</div><div class="right">${texttabs(['Текст', 'Очередь', 'О треке'], P === 'win' ? 1 : 0)}${P === 'win' ? qu : lyr}</div></div>
    <div class="pf wide"><a>${I('caret-down-bold', 22)}</a><span class="grow"></span><a class="dev">${I(P === 'ipad' ? 'headphones' : 'speaker-high', 20)}${P === 'ipad' ? 'AirPods Захара' : P === 'mac' ? 'Динамики MacBook Pro' : 'Динамики (Realtek)'}</a><span class="vol">${I('speaker-high', 20)}<i class="line"><i></i></i></span></div></div>` }

document.body.innerHTML = S === 'player' ? player()
  : phone ? `${status()}<main>${VIEW[S]()}</main>${tabbar()}`
  : `${status()}${winbar()}${side()}<main>${tool()}${VIEW[S]()}</main>${bar()}`
const host = document.querySelector('.cw')
if (host) { const w = waveEngine(); w.setMood('any', { instant: true }); w.mount(host, { layout: S === 'player' ? (phone ? 'stage-phone' : 'stage') : phone ? 'hero-phone' : 'hero' }); w.setBpm(96); w.setEnergy(0.62); w.setPlaying(true) }
