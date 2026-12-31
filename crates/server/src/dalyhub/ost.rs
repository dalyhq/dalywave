//! Саундтрек к фильму или сериалу: ищет в своей библиотеке альбом (или общий плейлист) по названию, году и композитору.
//!
//! Одно совпавшее имя ничего не значит: «Станция» может быть и фильмом, и альбомом рок-группы. Поэтому уверенность даёт
//! не название, а слова о саундтреке рядом с ним или композитор фильма среди исполнителей. Хаб показывает только 0,6 и выше.

use std::sync::LazyLock;

use dalyhub_protocol::bridge::{Soundtrack, Track};
use dalywave_protocol::catalog::RecordType;
use dalywave_textmatch::{Query, edits, latin, normalize, shape_key, sound_key};
use sqlx::PgPool;
use uuid::Uuid;

use super::{Link, shelf};
use crate::state::AppState;

/// Кандидатов из базы: дальше по сходству — случайные совпадения.
const CANDIDATES: i64 = 60;
/// Треков в ответе: показать в поиске, а не слушать.
const PREVIEW: i64 = 5;
/// Ниже этого ответ не нужен и самому Хабу.
const WORTH: f32 = 0.2;

/// Фильм, к которому ищут музыку.
#[derive(Debug, Clone, Default)]
pub struct Film {
    pub title: String,
    pub original_title: Option<String>,
    pub year: Option<i32>,
    pub composer: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct Candidate {
    title: String,
    artists: Vec<String>,
    year: Option<i32>,
    genres: Vec<String>,
    single: bool,
    playlist: bool,
}

/// Слова о саундтреке, длинные раньше коротких: «музыка из фильма» — не «музыка» и отдельно «из фильма».
const MARKS: &[&str] = &[
    "music from and inspired by the original motion picture",
    "music from and inspired by the motion picture",
    "music from the original motion picture soundtrack",
    "music from the motion picture soundtrack",
    "music from the original motion picture",
    "music from the motion picture",
    "original motion picture soundtrack",
    "original motion picture score",
    "original television soundtrack",
    "original series soundtrack",
    "original netflix soundtrack",
    "original anime soundtrack",
    "original movie soundtrack",
    "original film soundtrack",
    "original game soundtrack",
    "original tv soundtrack",
    "original film score",
    "motion picture soundtrack",
    "motion picture score",
    "music from the series",
    "music from the movie",
    "music from the film",
    "original soundtrack",
    "official soundtrack",
    "original score",
    "film score",
    "o s t",
    "soundtrack",
    "ost",
    "оригинальный саундтрек",
    "официальный саундтрек",
    "саундтрек к мультфильму",
    "саундтрек из сериала",
    "саундтрек к сериалу",
    "саундтрек из фильма",
    "саундтрек к фильму",
    "саундтрек к аниме",
    "саундтреки",
    "саундтрек",
    "музыка из телесериала",
    "музыка из мультфильма",
    "музыка к мультфильму",
    "музыка из кинофильма",
    "музыка к кинофильму",
    "музыка из сериала",
    "музыка к сериалу",
    "музыка из фильма",
    "музыка к фильму",
    "музыка из аниме",
    "песни из мультфильма",
    "песни из кинофильма",
    "песни из сериала",
    "песни из фильма",
    "оригінальний саундтрек",
    "саундтрек до серіалу",
    "саундтрек до фільму",
    "музика із серіалу",
    "музика з серіалу",
    "музика до серіалу",
    "музика із фільму",
    "музика з фільму",
    "музика до фільму",
    "пісні з фільму",
];

/// Хвосты изданий: «Deluxe», «Vol. 2», «2 сезон» — то же название.
const TAILS: &[&str] = &[
    "deluxe",
    "expanded",
    "extended",
    "complete",
    "edition",
    "version",
    "remastered",
    "remaster",
    "издание",
];
const PARTS: &[&str] = &[
    "vol",
    "volume",
    "season",
    "disc",
    "cd",
    "сезон",
    "том",
    "диск",
];

/// Жанры каталога, которые говорят о кино не хуже названия.
const GENRES: &[&str] = &[
    "soundtrack",
    "film",
    "score",
    "movie",
    "кино",
    "фильм",
    "саундтрек",
];

/// Исполнитель сборника — не чужой композитор.
const VARIOUS: &[&str] = &[
    "various artists",
    "various",
    "разные исполнители",
    "сборник",
    "різні виконавці",
];

/// Слова в том же виде, в каком сравниваются названия: «й» у [`normalize`] — это «и».
static NEEDLES: LazyLock<Vec<String>> =
    LazyLock::new(|| MARKS.iter().map(|m| format!(" {} ", words(m))).collect());

/// Название без слов о саундтреке и хвостов изданий; второе — были ли эти слова.
fn strip(title: &str) -> (String, bool) {
    let mut text = format!(" {} ", words(title));
    let mut marked = false;
    // «(Score)» и «— Score» без слова original: в скобках или после тире это помета, а не часть названия
    let raw = title.to_lowercase();
    if ["(score)", "[score]", "- score", "— score"]
        .iter()
        .any(|m| raw.contains(m))
    {
        marked = true;
        text = text.replacen(" score ", " ", 1);
    }
    for needle in NEEDLES.iter() {
        while let Some(at) = text.find(needle) {
            marked = true;
            text.replace_range(at..at + needle.len(), " ");
        }
    }
    let mut list: Vec<&str> = text.split_whitespace().collect();
    loop {
        let number = |w: &str| w.chars().all(|c| c.is_ascii_digit());
        match list[..] {
            [.., a, b]
                if (PARTS.contains(&a) && number(b)) || (number(a) && PARTS.contains(&b)) =>
            {
                list.truncate(list.len() - 2);
            }
            [_, .., last] if TAILS.contains(&last) => {
                list.pop();
            }
            _ => break,
        }
    }
    (list.join(" "), marked)
}

fn words(s: &str) -> String {
    normalize(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// То же ли это название: целиком, в записи другим алфавитом или с одной опечаткой в длинном.
fn same(a: &str, b: &str) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let (la, lb) = (latin(a), latin(b));
    if la == lb {
        return 0.97;
    }
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    // Номер части — не опечатка: второй фильм — другой фильм
    if la.chars().count() < 8 || digits(&la) != digits(&lb) {
        return 0.0;
    }
    let sounds = sound_key(a) == sound_key(b) && shape_key(a) == shape_key(b);
    if sounds || edits(&la, &lb, 1).is_some() {
        0.92
    } else {
        0.0
    }
}

/// Композитор среди исполнителей. `None` — судить не по чему.
fn composed(film: &Film, c: &Candidate) -> Option<bool> {
    let wanted: Vec<Query> = film
        .composer
        .as_deref()?
        .split([',', ';', '&', '/'])
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(Query::new)
        .collect();
    let known: Vec<&String> = c
        .artists
        .iter()
        .filter(|a| !VARIOUS.contains(&words(a).as_str()))
        .collect();
    if wanted.is_empty() || known.is_empty() {
        return None;
    }
    Some(wanted.iter().any(|q| {
        known
            .iter()
            .any(|a| q.score(a) >= dalywave_textmatch::STRONG)
    }))
}

/// Насколько это саундтрек именно к этому фильму, `0..1`.
fn confidence(film: &Film, c: &Candidate) -> f32 {
    let (whole, marked) = strip(&c.title);
    let wanted: Vec<String> = std::iter::once(&film.title)
        .chain(film.original_title.iter())
        .map(|t| strip(t).0)
        .collect();
    let best = |name: &str| wanted.iter().map(|w| same(w, name)).fold(0.0, f32::max);
    let mut alike = best(&whole);
    if marked {
        // «Юки Танабэ — Станция Сайто (OST)» или «Станция Сайто / Station Saito»
        for part in c
            .title
            .split(['/', '|', '(', ')', '[', ']', '«', '»', '"', '“', '”', ':'])
            .flat_map(|p| p.split(" - "))
            .flat_map(|p| p.split(" — "))
            .flat_map(|p| p.split(" – "))
        {
            alike = alike.max(0.95 * best(&strip(part).0));
        }
    }
    if alike == 0.0 {
        return 0.0;
    }
    let genre = c.genres.iter().any(|g| {
        let g = g.to_lowercase();
        GENRES.iter().any(|w| g.contains(w))
    });
    let composer = composed(film, c);
    let mut sure: f32 = match (marked, composer) {
        (true, Some(true)) => 0.9,
        (true, None) => 0.75,
        // Песни из фильма часто поёт не композитор
        (true, Some(false)) => 0.65,
        (false, Some(true)) => 0.7,
        (false, _) if genre => 0.55,
        (false, _) => 0.35,
    };
    if let (Some(film), Some(album)) = (film.year, c.year) {
        sure += match album - film {
            -1..=1 => 0.1,
            2..=3 => 0.0,
            // Музыка к фильму не выходит за годы до него: это альбом-тёзка или прежняя экранизация
            ..=-2 => -0.3,
            // Переиздание или новая экранизация с тем же названием
            _ => -0.1,
        };
    }
    if c.single {
        sure -= 0.3;
    }
    if c.playlist {
        sure -= 0.05;
    }
    // Имя и год без слов о саундтреке и без композитора — всё ещё только тёзка
    if !marked && composer != Some(true) {
        sure = sure.min(0.55);
    }
    (sure * alike).clamp(0.0, 1.0)
}

struct Row {
    id: Uuid,
    seen: Candidate,
}

/// Альбомы, которые здесь есть: со звуком, свои или у кого-то сохранённые. Каталог целиком — ещё не библиотека.
async fn albums(db: &PgPool, names: &[String]) -> Result<Vec<Row>, sqlx::Error> {
    Ok(sqlx::query!(
        r#"SELECT al.id, al.title, al.record_type, al.genres,
                  extract(year FROM al.release_date)::int AS year,
                  ARRAY(SELECT DISTINCT x.name FROM artists x
                        WHERE x.id = al.artist_id
                           OR x.id IN (SELECT ta.artist_id FROM tracks t JOIN track_artists ta ON ta.track_id = t.id
                                       WHERE t.album_id = al.id)) AS "artists!"
           FROM albums al
           WHERE EXISTS (SELECT 1 FROM unnest($1::text[]) w
                         WHERE strpos(al.latin, w) > 0 OR word_similarity(w, al.latin) >= 0.7)
             AND (al.source = 'local'
                  OR EXISTS (SELECT 1 FROM saved_albums s WHERE s.album_id = al.id)
                  OR EXISTS (SELECT 1 FROM tracks t JOIN recordings r ON r.id = t.recording_id
                             WHERE t.album_id = al.id AND r.audio_status = 'ready'))
           ORDER BY (SELECT max(similarity(w, al.latin)) FROM unnest($1::text[]) w) DESC, al.id
           LIMIT $2"#,
        names,
        CANDIDATES
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| Row {
        id: r.id,
        seen: Candidate {
            title: r.title,
            artists: r.artists,
            year: r.year,
            genres: r.genres,
            single: r.record_type == RecordType::Single.as_str(),
            playlist: false,
        },
    })
    .collect())
}

/// Плейлисты, которые открыты всем, кто пришёл через этот Хаб: ответ один на весь дом, и чужого в нём быть не должно.
async fn playlists(db: &PgPool, link: &Link, names: &[String]) -> Result<Vec<Row>, sqlx::Error> {
    Ok(sqlx::query!(
        "SELECT p.id, p.title FROM playlists p
         WHERE p.kind = 'user' AND p.friends_can_see
           AND EXISTS (SELECT 1 FROM playlist_items i WHERE i.playlist_id = p.id)
           AND EXISTS (SELECT 1 FROM unnest($1::text[]) w
                       WHERE strpos(search_latin(p.title), w) > 0 OR word_similarity(w, search_latin(p.title)) >= 0.7)
           AND NOT EXISTS (
               SELECT 1 FROM user_identities i JOIN users u ON u.id = i.user_id
               WHERE rtrim(i.issuer, '/') = $3 AND NOT u.disabled AND cardinality(u.roles) > 0
                 AND u.id <> p.user_id
                 AND NOT EXISTS (SELECT 1 FROM friendships f WHERE f.user_id = u.id AND f.friend_id = p.user_id)
                 AND NOT EXISTS (SELECT 1 FROM playlist_members m WHERE m.playlist_id = p.id AND m.user_id = u.id))
         ORDER BY p.updated_at DESC, p.id LIMIT $2",
        names,
        CANDIDATES,
        link.issuer
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| Row {
        id: r.id,
        seen: Candidate {
            title: r.title,
            playlist: true,
            ..Candidate::default()
        },
    })
    .collect())
}

pub async fn find(
    st: &AppState,
    link: &Link,
    film: &Film,
) -> Result<Option<Soundtrack>, sqlx::Error> {
    let names: Vec<String> = std::iter::once(&film.title)
        .chain(film.original_title.iter())
        .map(|t| latin(&strip(t).0))
        .filter(|n| !n.is_empty())
        .collect();
    if names.is_empty() {
        return Ok(None);
    }
    let (albums, lists) =
        tokio::try_join!(albums(&st.db, &names), playlists(&st.db, link, &names))?;
    let mut best: Option<(f32, Row)> = None;
    for row in albums.into_iter().chain(lists) {
        let sure = confidence(film, &row.seen);
        if sure >= WORTH && best.as_ref().is_none_or(|(b, _)| sure > *b) {
            best = Some((sure, row));
        }
    }
    match best {
        Some((sure, row)) if row.seen.playlist => playlist(st, row.id, sure).await,
        Some((sure, row)) => album(st, row.id, sure).await,
        None => Ok(None),
    }
}

/// Связку выбрал администратор: ровно этот альбом.
pub async fn exact(st: &AppState, id: Uuid) -> Result<Option<Soundtrack>, sqlx::Error> {
    album(st, id, 1.0).await
}

async fn album(st: &AppState, id: Uuid, sure: f32) -> Result<Option<Soundtrack>, sqlx::Error> {
    let Some(a) = sqlx::query!(
        r#"SELECT al.title, a.name AS artist, al.tracks_count, al.duration_ms,
                  extract(year FROM al.release_date)::int AS year,
                  (al.cover_key IS NOT NULL OR al.cover_source IS NOT NULL) AS "cover!",
                  (SELECT count(*) FROM tracks t WHERE t.album_id = al.id) AS "loaded!"
           FROM albums al JOIN artists a ON a.id = al.artist_id WHERE al.id = $1"#,
        id
    )
    .fetch_optional(&st.db)
    .await?
    else {
        return Ok(None);
    };
    let tracks = sqlx::query!(
        "SELECT title, duration_ms FROM tracks WHERE album_id = $1
         ORDER BY disc_number, track_position NULLS LAST, id LIMIT $2",
        id,
        PREVIEW
    )
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|t| track(t.title, t.duration_ms))
    .collect();
    Ok(Some(Soundtrack {
        id: id.to_string(),
        playlist: false,
        title: a.title,
        artist: Some(a.artist),
        cover_url: a.cover.then(|| shelf::album_cover(id)),
        year: a.year,
        track_count: u32::try_from(i64::from(a.tracks_count.unwrap_or(0)).max(a.loaded))
            .ok()
            .filter(|n| *n > 0),
        duration_ms: a.duration_ms.and_then(|d| u64::try_from(d).ok()),
        tracks,
        confidence: sure,
        open: shelf::play(&st.config.public_url, "album", id),
    }))
}

async fn playlist(st: &AppState, id: Uuid, sure: f32) -> Result<Option<Soundtrack>, sqlx::Error> {
    let Some(p) = sqlx::query!(
        r#"SELECT p.title, u.name AS owner, p.cover_key IS NOT NULL AS "own_cover!",
                  (SELECT count(*) FROM playlist_items i WHERE i.playlist_id = p.id) AS "tracks!",
                  (SELECT COALESCE(sum(t.duration_ms), 0) FROM playlist_items i JOIN tracks t ON t.id = i.track_id
                   WHERE i.playlist_id = p.id)::bigint AS "ms!",
                  (SELECT t.album_id FROM playlist_items i JOIN tracks t ON t.id = i.track_id
                   WHERE i.playlist_id = p.id AND t.album_id IS NOT NULL ORDER BY i.position, i.id LIMIT 1) AS first_album
           FROM playlists p JOIN users u ON u.id = p.user_id WHERE p.id = $1"#,
        id
    )
    .fetch_optional(&st.db)
    .await?
    else {
        return Ok(None);
    };
    let tracks = sqlx::query!(
        "SELECT t.title, t.duration_ms FROM playlist_items i JOIN tracks t ON t.id = i.track_id
         WHERE i.playlist_id = $1 ORDER BY i.position, i.id LIMIT $2",
        id,
        PREVIEW
    )
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|t| track(t.title, t.duration_ms))
    .collect();
    Ok(Some(Soundtrack {
        id: id.to_string(),
        playlist: true,
        title: p.title,
        artist: Some(p.owner).filter(|n| !n.is_empty()),
        cover_url: if p.own_cover {
            Some(shelf::playlist_cover(id))
        } else {
            p.first_album.map(shelf::album_cover)
        },
        year: None,
        track_count: u32::try_from(p.tracks).ok(),
        duration_ms: u64::try_from(p.ms).ok(),
        tracks,
        confidence: sure,
        open: shelf::play(&st.config.public_url, "playlist", id),
    }))
}

fn track(title: String, ms: i32) -> Track {
    Track {
        title,
        duration_ms: u64::try_from(ms).ok(),
    }
}

/// Говорит ли название, что это саундтрек: для подписи на полке.
pub fn is_soundtrack(title: &str) -> bool {
    strip(title).1
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURE: f32 = 0.6;

    fn film() -> Film {
        Film {
            title: "Станция Сайто".into(),
            original_title: Some("Saito Station".into()),
            year: Some(2024),
            composer: Some("Юки Танабэ".into()),
        }
    }

    fn album(title: &str, artist: &str, year: i32) -> Candidate {
        Candidate {
            title: title.into(),
            artists: vec![artist.into()],
            year: Some(year),
            ..Candidate::default()
        }
    }

    #[test]
    fn soundtrack_words_in_any_form() {
        for title in [
            "Станция Сайто (OST)",
            "Станция Сайто (O.S.T.)",
            "Saito Station (Original Soundtrack)",
            "Saito Station: Original Motion Picture Score",
            "Saito Station (Score)",
            "Музыка из фильма «Станция Сайто»",
            "Станция Сайто. Музыка из сериала, 2 сезон",
            "Саундтрек к фильму Станция Сайто",
            "Станція Сайто (музика з фільму)",
            "Saito Station (Original Soundtrack) [Deluxe Edition]",
            "Saito Station / Станция Сайто — Original Soundtrack, Vol. 2",
            "Stantsiya Saito (OST)",
        ] {
            let film = Film {
                title: if title.contains("Станція") {
                    "Станція Сайто".into()
                } else {
                    film().title
                },
                composer: None,
                ..film()
            };
            let sure = confidence(&film, &album(title, "Разные исполнители", 2024));
            assert!(sure >= SURE, "{title}: {sure}");
        }
    }

    #[test]
    fn namesake_stays_below_the_threshold() {
        for (title, artist, year) in [
            ("Станция Сайто", "Медные трубы", 2024),
            ("Станция Сайто", "Медные трубы", 2010),
            ("Станция", "Юки Танабэ", 2024),
            ("Станция Сайто 2 (OST)", "Юки Танабэ", 2024),
            ("Станция Сайто на рассвете", "Юки Танабэ", 2024),
            ("Музыка из фильма «Дальний перрон»", "Юки Танабэ", 2024),
        ] {
            let sure = confidence(&film(), &album(title, artist, year));
            assert!(sure < SURE, "{title} — {artist}: {sure}");
        }
        // Год совпал и жанр «Кино» — всё равно только имя
        let mut c = album("Станция Сайто", "Медные трубы", 2024);
        c.genres = vec!["Films/Games".into()];
        assert!(confidence(&film(), &c) < SURE);
    }

    #[test]
    fn composer_is_worth_the_words() {
        let sure = |title: &str, artist: &str| confidence(&film(), &album(title, artist, 2024));
        assert!(sure("Станция Сайто", "Юки Танабэ") >= SURE);
        assert!(sure("Saito Station", "Yuki Tanabe") >= SURE);
        assert!(
            sure("Станция Сайто (OST)", "Юки Танабэ") > sure("Станция Сайто (OST)", "Лада Верес")
        );
    }

    #[test]
    fn year_tells_remakes_apart() {
        let mut film = film();
        film.composer = None;
        let sure = |year| confidence(&film, &album("Станция Сайто (OST)", "Лада Верес", year));
        assert!(sure(2024) > sure(2027));
        assert!(sure(1999) < SURE);
    }

    #[test]
    fn one_song_is_not_a_soundtrack() {
        let mut c = album("Станция Сайто (OST)", "Лада Верес", 2024);
        c.single = true;
        assert!(confidence(&film(), &c) < SURE);
    }
}
