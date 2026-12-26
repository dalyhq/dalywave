"""Вымышленная музыка для проверки приложений: альбомы с тегами, обложками и словами-заглушками.

    python3 tools/native/music.py <папка> [<альбомы.json> <обложки>]

Звук синтезируется: аккорды, бас и ударные в темпе и тональности альбома, у каждого трека вступление,
припев и концовка — форма волны и «Диджей» выглядят как на настоящей музыке. Артисты и названия выдуманы.
"""

import json
import math
import pathlib
import random
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

RATE = 44_100

# артист, альбом, год, жанр, темп, тоника (полутоны от ля), минор, рисунок обложки, цвета, треки
ALBUMS = [
    ("Северный причал", "Маяк на том берегу", 2024, "Indie", 104, 0, True, "sun", ("#12263a", "#f2a65a", "#f6e7cb"),
     ["Огни порта", "Маяк на том берегу", "Прилив", "Туман до утра", "Письмо капитану", "Последний паром"]),
    ("Северный причал", "Тихая вода", 2021, "Indie", 88, 3, True, "waves", ("#0f3d3e", "#7fb7be", "#e2f1e7"),
     ["Тихая вода", "Лёд тронулся", "Чайки", "Вброд"]),
    ("Лида Ветер", "Комната с окном на крышу", 2025, "Pop", 118, 5, False, "window", ("#f0c4b0", "#c8553d", "#2d3047"),
     ["Окно на крышу", "Не звони", "Мятный чай", "Танцуй на кухне", "Ключи под ковриком", "Рыжий свет", "До субботы"]),
    ("Лида Ветер", "Мятный чай", 2025, "Pop", 122, 7, False, "circle", ("#cfe8d5", "#2f6f5e", "#f7f3e3"), ["Мятный чай"]),
    ("Neon Harbor", "Midnight Ferry", 2023, "Synthwave", 110, 2, True, "grid", ("#170b3b", "#ff3d7a", "#4b21ff"),
     ["Midnight Ferry", "Glass Avenue", "Static Hearts", "Low Tide Drive", "Afterimage"]),
    ("Neon Harbor", "Signals", 2025, "Synthwave", 126, 9, True, "bars", ("#06141b", "#33e1c1", "#ff9a3c"),
     ["Signals", "Runaway Satellite", "Echo Park", "Zero Hour"]),
    ("Paper Lanterns", "Slow Morning", 2022, "Lo-Fi", 78, 4, False, "moon", ("#e8dcc4", "#8a5a44", "#403d39"),
     ["Slow Morning", "Rain on Tin", "Second Cup", "Library Card", "Window Seat", "Sleepy Tram"]),
    ("Ольга Крайнева", "Ноктюрны для пустого зала", 2019, "Classical", 66, 0, True, "piano",
     ("#f4f1ea", "#1d1d1f", "#b08968"), ["Ноктюрн № 1", "Ноктюрн № 2", "Ноктюрн № 3", "Вальс забытых кресел"]),
    ("Гроза и Компания", "Громче!", 2024, "Rock", 142, 7, True, "bolt", ("#1b1b1e", "#ffd23f", "#ee4266"),
     ["Громче!", "Провода", "Бетон", "Сорок ступеней", "Без тормозов"]),
    ("Гроза и Компания", "Живьём в «Ангаре»", 2025, "Rock", 138, 2, True, "crowd", ("#3a0f0f", "#e85d04", "#ffba08"),
     ["Провода (концерт)", "Громче! (концерт)", "Соло на прощание"]),
    ("Mira Solane", "Orbit", 2024, "Electronic", 124, 10, True, "orbit", ("#0b132b", "#5bc0be", "#e0fbfc"),
     ["Orbit", "Weightless", "Perigee", "Dark Side Radio", "Re-entry"]),
    ("Mira Solane", "Weightless EP", 2023, "Electronic", 128, 5, False, "dots", ("#f7b2bd", "#6d2e46", "#fffcf9"),
     ["Weightless (Club Mix)", "Weightless (Dub)", "Feather"]),
    ("Хор двора № 5", "Песни с балкона", 2020, "Folk", 96, 5, False, "houses", ("#f6bd60", "#84a59d", "#f28482"),
     ["Соседка с третьего", "Бельё на ветру", "Песня с балкона", "Кот Василий"]),
    ("Капитан Дождь", "Зонт", 2025, "Hip-Hop", 92, 0, True, "rain", ("#22333b", "#c6ac8f", "#eae0d5"),
     ["Зонт", "Лужи", "Метро до конечной", "Капюшон", "Прогноз"]),
]


def tone(freq, n, kind="soft"):
    t = np.arange(n) / RATE
    if kind == "saw":
        return sum(np.sin(2 * np.pi * freq * k * t) / k for k in range(1, 7)) * 0.55
    if kind == "bass":
        return np.sin(2 * np.pi * freq * t) + 0.35 * np.sin(4 * np.pi * freq * t)
    return np.sin(2 * np.pi * freq * t) + 0.3 * np.sin(4 * np.pi * freq * t) + 0.12 * np.sin(6 * np.pi * freq * t)


def song(genre, bpm, tonic, minor, seed, full=False):
    rnd = random.Random(seed)
    rng = np.random.default_rng(seed)
    beat = 60 / bpm
    bar = int(beat * 4 * RATE)
    scale = [0, 2, 3, 5, 7, 8, 10] if minor else [0, 2, 4, 5, 7, 9, 11]
    chords = rnd.choice([[0, 5, 2, 6], [0, 3, 4, 3], [0, 5, 3, 4], [5, 3, 0, 4]])
    drums = genre not in ("Classical", "Folk")
    kind = "saw" if genre in ("Synthwave", "Electronic", "Rock") else "soft"
    # вступление, куплет, припев, куплет, припев, концовка: (тактов, громкость, ударные)
    plan = [(2, 0.35, 0), (6, 0.6, 1), (8, 1.0, 2), (6, 0.55, 1), (8, 1.0, 2), (2, 0.3, 0)]
    if genre == "Classical":
        plan = [(3, 0.4, 0), (6, 0.8, 0), (4, 0.5, 0), (4, 0.9, 0), (2, 0.3, 0)]
    if full:  # как у настоящей песни — три-четыре минуты
        plan = plan[:-1] + plan[1:-1] * 2 + plan[1 : 2 + seed % 3] + plan[-1:]
    freq = lambda deg, octave: 220 * 2 ** ((tonic + scale[deg % 7]) / 12 + octave + deg // 7)
    out, n = [], 0
    for bars, level, hits in plan:
        for _ in range(bars):
            root = chords[n % 4]
            n += 1
            buf = np.zeros((bar, 2))
            env = np.minimum(1, np.arange(bar) / (0.03 * RATE)) * (0.55 + 0.45 * np.exp(-np.arange(bar) / (RATE * 0.9)))
            for i, deg in enumerate((root, root + 2, root + 4)):
                v = tone(freq(deg, 0), bar, kind) * env * 0.13
                pan = 0.35 + 0.15 * i
                buf[:, 0] += v * (1 - pan)
                buf[:, 1] += v * pan
            step = bar // 8
            for i in range(8):
                if rnd.random() < 0.62:
                    m = min(step * 2, bar - i * step)
                    v = tone(freq(root + rnd.choice([0, 2, 4, 6, 7]), 1), m) * np.exp(-np.arange(m) / (RATE * 0.22)) * 0.16
                    buf[i * step : i * step + m] += v[:, None] * (0.8, 1.0)
            v = tone(freq(root, -2), bar, "bass") * 0.2
            buf += (v * (0.4 + 0.6 * (hits > 0)))[:, None]
            if drums and hits:
                q = bar // 4
                for i in range(4):
                    m = int(0.2 * RATE)
                    t = np.arange(m) / RATE
                    if hits == 2 or i % 2 == 0:
                        buf[i * q : i * q + m] += (np.sin(2 * np.pi * (45 * t + 6 * (1 - np.exp(-t * 28)))) * np.exp(-t * 16) * 0.75)[:, None]
                    if i % 2:
                        buf[i * q : i * q + m] += (rng.standard_normal(m) * np.exp(-t * 24) * 0.22)[:, None]
                    h = int(0.05 * RATE)
                    for off in (0, q // 2):
                        buf[i * q + off : i * q + off + h] += (rng.standard_normal(h) * np.exp(-np.arange(h) / (RATE * 0.012)) * 0.08)[:, None]
            out.append(buf * level)
    x = np.concatenate(out)
    fade = int(2.5 * RATE)
    x[-fade:] *= np.linspace(1, 0, fade)[:, None] ** 1.5
    return (np.tanh(x * 1.25) * 0.86 * 32767).astype("<i2")


def cover(kind, colors, seed, size=1000):
    a, b, c = colors
    rnd = random.Random(seed)
    img = Image.new("RGB", (size, size), a)
    d = ImageDraw.Draw(img)
    s = size / 100
    box = lambda x, y, w, h: [x * s, y * s, (x + w) * s, (y + h) * s]
    if kind == "sun":
        d.ellipse(box(30, 22, 40, 40), fill=b)
        for i in range(7):
            d.rectangle(box(0, 56 + i * 7, 100, 1.2 + i * 0.7), fill=c if i % 2 else b)
    elif kind == "waves":
        for i in range(9):
            pts = [(x * s, (18 + i * 9 + 3.2 * math.sin(x / 9 + i * 0.8)) * s) for x in range(0, 101)]
            d.line(pts, fill=b if i % 2 else c, width=int(2.6 * s))
    elif kind == "window":
        d.rectangle(box(22, 16, 56, 68), fill=b)
        for x, y in ((26, 20), (52, 20), (26, 50), (52, 50)):
            d.rectangle(box(x, y, 22, 26), fill=c)
        d.ellipse(box(57, 24, 11, 11), fill=a)
    elif kind == "circle":
        d.ellipse(box(18, 18, 64, 64), fill=b)
        d.ellipse(box(34, 34, 32, 32), fill=c)
    elif kind == "grid":
        d.ellipse(box(26, 14, 48, 48), fill=b)
        d.rectangle(box(0, 58, 100, 42), fill=a)
        for i in range(-8, 9):
            d.line([(50 * s + i * 4 * s, 58 * s), (50 * s + i * 16 * s, 100 * s)], fill=c, width=int(0.7 * s))
        for i in range(6):
            y = 58 + 1.3 * i * (i + 1.4)
            d.line([(0, y * s), (size, y * s)], fill=c, width=int(0.7 * s))
    elif kind == "bars":
        for i in range(13):
            h = 14 + 58 * abs(math.sin(i * 1.7 + 0.6))
            d.rounded_rectangle(box(9 + i * 6.4, 50 - h / 2, 3.8, h), radius=2 * s, fill=b if i % 3 else c)
    elif kind == "moon":
        d.ellipse(box(24, 20, 52, 52), fill=b)
        d.ellipse(box(38, 14, 48, 48), fill=a)
        d.rectangle(box(0, 80, 100, 20), fill=c)
    elif kind == "piano":
        for i in range(7):
            d.rectangle(box(8 + i * 12, 30, 11.4, 58), fill="#ffffff", outline=b, width=int(0.5 * s))
        for i in (0, 1, 3, 4, 5):
            d.rectangle(box(16 + i * 12, 30, 7, 36), fill=b)
        d.rectangle(box(8, 16, 83.4, 3), fill=c)
    elif kind == "bolt":
        d.polygon([(x * s, y * s) for x, y in ((58, 8), (24, 56), (46, 56), (38, 92), (76, 40), (54, 40))], fill=b)
        d.rectangle(box(0, 94, 100, 6), fill=c)
    elif kind == "crowd":
        d.polygon([(30 * s, 0), (70 * s, 0), (100 * s, 70 * s), (0, 70 * s)], fill=b)
        for i in range(15):
            r = 5 + rnd.random() * 3
            d.ellipse(box(i * 7 - 3, 66 + rnd.random() * 8, r * 2, r * 2), fill=a)
        d.rectangle(box(0, 82, 100, 18), fill=a)
        d.ellipse(box(44, 40, 12, 12), fill=c)
    elif kind == "orbit":
        for r in (42, 31, 20):
            d.ellipse(box(50 - r, 50 - r, 2 * r, 2 * r), outline=b, width=int(0.8 * s))
        d.ellipse(box(41, 41, 18, 18), fill=c)
        d.ellipse(box(76, 28, 8, 8), fill=b)
    elif kind == "dots":
        for y in range(8):
            for x in range(8):
                r = 1.4 + 3.4 * abs(math.sin(x * 0.6 + y * 0.5))
                d.ellipse(box(12 + x * 10.8 - r, 12 + y * 10.8 - r, 2 * r, 2 * r), fill=b if (x + y) % 4 else c)
    elif kind == "houses":
        for i, h in enumerate((44, 58, 36, 64, 48)):
            d.rectangle(box(i * 20, 100 - h, 20, h), fill=b if i % 2 else c)
            for wy in range(int(100 - h) + 6, 94, 12):
                d.rectangle(box(i * 20 + 4, wy, 4, 6), fill=a)
                d.rectangle(box(i * 20 + 12, wy, 4, 6), fill=a)
    else:
        for _ in range(70):
            x, y = rnd.random() * 100, rnd.random() * 100
            d.line([(x * s, y * s), ((x - 3) * s, (y + 9) * s)], fill=b, width=int(0.6 * s))
        d.pieslice(box(24, 30, 52, 52), 180, 360, fill=c)
        d.line([(50 * s, 56 * s), (50 * s, 82 * s)], fill=c, width=int(1.6 * s))
    return img.filter(ImageFilter.GaussianBlur(0.4))


def words(seconds, seed, lines=None):
    """Слова-заглушки со временем: настоящих текстов в репозитории нет."""
    lines = lines or ["Первая строка этой песни", "Вторая строка чуть длиннее первой", "Третья — короче", "Здесь начинается припев",
             "Он повторяется дважды", "Строка для проверки переноса, она нарочно заметно длиннее остальных", "Конец куплета"]
    out, t, i = [], 8.0, seed
    while t < seconds - 8:
        out.append(f"[{int(t // 60):02d}:{t % 60:05.2f}]{lines[i % len(lines)]}")
        t += 4.2
        i += 1
    return "\n".join(out)


def build(root, ai, album, ti, lines=None):
    artist, title, year, genre, bpm, tonic, minor, _, _, tracks = album
    folder = root / artist.replace("/", "-") / title.replace("/", "-")
    file = folder / f"{ti + 1:02d}.m4a"
    if file.exists():
        return
    pcm = song(genre, bpm + ti % 3 * 2, tonic + ti * 5 % 12, minor, ai * 100 + ti, bool(lines))
    seconds = len(pcm) / RATE
    tags = {"title": tracks[ti], "artist": artist, "album_artist": artist, "album": title, "date": year, "genre": genre,
            "track": f"{ti + 1}/{len(tracks)}", "disc": "1/1"}
    meta = [x for k, v in tags.items() for x in ("-metadata", f"{k}={v}")]
    if genre != "Classical":
        file.with_suffix(".lrc").write_text(words(seconds, 0 if lines else ai + ti, lines), "utf-8")
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(RATE), "-ac", "2", "-i", "-", "-i", folder / "cover.jpg",
         "-map", "0:a", "-map", "1:v", "-c:a", "aac", "-b:a", "160k", "-c:v", "copy", "-disposition:v", "attached_pic", *meta, file],
        input=pcm.tobytes(), check=True)


def main():
    root = pathlib.Path(sys.argv[1])
    jobs, albums, lines = [], ALBUMS, None
    if len(sys.argv) > 2:  # свой набор: библиотека для снимков App Store
        store = pathlib.Path(sys.argv[2])
        albums = [(a["artist"], a["album"], a["year"], a["genre"], a["bpm"], a["tonic"], a["minor"], a["art"], None, a["tracks"])
                  for a in json.loads(store.read_text("utf-8"))]
        lines = store.with_name("words.txt").read_text("utf-8").splitlines()
    for ai, album in enumerate(albums):
        folder = root / album[0] / album[1]
        folder.mkdir(parents=True, exist_ok=True)
        if len(sys.argv) > 3:
            shutil.copy(pathlib.Path(sys.argv[3]) / f"{album[7]}.jpg", folder / "cover.jpg")
        elif not (folder / "cover.jpg").exists():
            cover(album[7], album[8], ai).save(folder / "cover.jpg", quality=92)
        jobs += [(root, ai, album, ti, lines) for ti in range(len(album[9]))]
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(lambda j: build(*j), jobs))
    print(json.dumps({"albums": len(albums), "tracks": len(jobs)}))


main()
