// Значки Windows: Phosphor (MIT) из пакета сайта → apps/windows/App/Ui/Ic.cs. Запуск: bun tools/native/icons-win.mjs [папка node_modules]
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const root = join(import.meta.dirname, "../..");
const { icons } = JSON.parse(readFileSync(join(process.argv[2] ?? join(root, "apps/ui/node_modules"), "@iconify-json/ph/icons.json"), "utf8"));

// имя в коде → имя Phosphor; «-fill» — залитый
const names = {
  home: "house", homeFill: "house-fill", library: "books", libraryFill: "books-fill", friends: "users", friendsFill: "users-fill", search: "magnifying-glass",
  play: "play-fill", pause: "pause-fill", next: "skip-forward-fill", previous: "skip-back-fill", stop: "stop-circle", heart: "heart", heartFill: "heart-fill", dislike: "thumbs-down", dislikeFill: "thumbs-down-fill",
  shuffle: "shuffle", repeat: "repeat", repeatOne: "repeat-once", queue: "queue", lyrics: "microphone-stage", devices: "devices", more: "dots-three-bold", plus: "plus", close: "x", back: "arrow-left", forward: "arrow-right",
  left: "caret-left", right: "caret-right", up: "caret-up", down: "caret-down", updown: "caret-up-down", check: "check", checkCircle: "check-circle-fill", download: "arrow-circle-down", downloaded: "arrow-circle-down-fill",
  folder: "folder", folderPlus: "folder-plus", folderMove: "folder-simple", playlist: "playlist", addTo: "list-plus", pin: "push-pin", pinFill: "push-pin-fill", unpin: "push-pin-slash", sparkle: "sparkle", gear: "gear-six", bell: "bell",
  moon: "moon", moonFill: "moon-fill", clock: "clock", history: "clock-counter-clockwise", person: "user", personAdd: "user-plus", personRemove: "user-minus", people: "users-three", link: "link", share: "share-network", trash: "trash", edit: "pencil-simple",
  hidden: "eye-slash", shown: "eye", offline: "wifi-slash", globe: "globe", info: "info", list: "list-bullets", grid: "squares-four", sliders: "sliders-horizontal", wave: "waveform", radio: "broadcast", album: "vinyl-record", artist: "microphone", note: "music-note",
  notes: "music-notes", calendar: "calendar-blank", chart: "chart-bar", trend: "trend-up", compass: "compass", party: "confetti", upload: "upload-simple", save: "download-simple", file: "file-audio", out: "arrow-square-out", copy: "copy", expand: "arrows-out",
  collapse: "arrows-in", mini: "picture-in-picture", headphones: "headphones", ear: "ear", bluetooth: "bluetooth", speaker: "speaker-high", speakerLow: "speaker-low", speakerNone: "speaker-none", muted: "speaker-x", box: "speaker-hifi", laptop: "laptop", computer: "desktop",
  phone: "device-mobile", tablet: "device-tablet", tv: "television", car: "car", browser: "browser", warning: "warning-circle", wait: "hourglass-medium", signOut: "sign-out", palette: "palette", lock: "lock-simple", minus: "minus-circle", clear: "x-circle-fill",
  again: "arrow-clockwise", undo: "arrow-counter-clockwise", disk: "hard-drives", video: "film-strip", text: "text-align-left", why: "question", flag: "flag", versions: "intersect", story: "device-mobile-camera", key: "key", desktopTower: "desktop-tower", log: "article",
  arrowDown: "arrow-down", top: "crown-simple", sort: "arrows-down-up", import: "tray-arrow-down", bolt: "lightning", grab: "dots-six-vertical", keyboard: "keyboard", image: "image", star: "star", equalizer: "equalizer", cake: "cake", next10: "caret-double-right",
};
// После z перо в SVG возвращается в начало фигуры, а Windows оставляет его в последней точке. Поэтому каждая фигура начинается с точного места
const args = { m: 2, l: 2, h: 1, v: 1, c: 6, s: 4, q: 4, t: 2, a: 7, z: 0 };
const round = (v) => +v.toFixed(3);
function exact(d) {
  let out = "", i = 0, [x, y, sx, sy] = [0, 0, 0, 0];
  const num = () => { const m = /^[\s,]*([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)/i.exec(d.slice(i)); if (!m) return null; i += m[0].length; return +m[1]; };
  const flag = () => { const m = /^[\s,]*([01])/.exec(d.slice(i)); i += m[0].length; return +m[1]; };
  while (i < d.length) {
    const c = d[i++];
    if (/[\s,]/.test(c)) continue;
    const low = c.toLowerCase(), rel = c === low;
    if (low === "z") { out += "Z"; [x, y] = [sx, sy]; continue; }
    let first = true;
    for (;;) {
      const at = i;
      const v = [];
      for (let n = 0; n < args[low]; n++) { const a = low === "a" && (n === 3 || n === 4) ? flag() : num(); if (a === null) break; v.push(a); }
      if (v.length < args[low]) { i = at; break; }
      const [bx, by] = rel ? [x, y] : [0, 0];
      if (low === "h") x = bx + v[0]; else if (low === "v") y = by + v[0]; else [x, y] = [bx + v.at(-2), by + v.at(-1)];
      if (low === "m" && first) { [sx, sy] = [x, y]; out += `M${round(x)} ${round(y)}`; } else out += `${low === "m" ? (rel ? "l" : "L") : c}${v.join(" ")}`;
      first = false;
    }
  }
  return out;
}
const lines = Object.entries(names).map(([ours, ph]) => {
  const icon = icons[ph];
  if (!icon) throw new Error(`нет значка ${ph}`);
  const paths = [...icon.body.matchAll(/ d="([^"]+)"/g)].map((m) => m[1]);
  if (!paths.length || /<(circle|rect|line|polyline)\b/.test(icon.body)) throw new Error(`${ph}: не только пути`);
  // F1 — заливка по ненулевому правилу, как в SVG
  return `    public const string ${["out", "lock"].includes(ours) ? "@" : ""}${ours} = "F1 ${paths.map(exact).join("")}";`;
});
writeFileSync(join(root, "apps/windows/App/Ui/Ic.cs"), `// Значки Phosphor (MIT), поле 256×256. Собрано tools/native/icons-win.mjs. Руками не править.\nnamespace DalyWave.Ui;\n\nstatic class Ic {\n${lines.join("\n")}\n}\n`);
console.log(`${lines.length} значков`);
