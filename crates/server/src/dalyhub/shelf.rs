//! Что человек видит в Хабе: полка «Продолжить», комнаты «Слушать вместе» и поиск. Только своя база: Хаб ждёт 400 мс.

use std::collections::{HashMap, HashSet};

use dalyhub_protocol::bridge::{Card, CardKind, FEED, Feed, Hit, Links, Room, Work};
use dalywave_protocol::jam::IDLE_HOURS;
use uuid::Uuid;

use super::{Link, ost, people::subs_of, words::Lang};
use crate::{
    catalog::{Types, find, views},
    error::AppResult,
    jam,
    routes::playlists,
    social,
    state::AppState,
};

/// Дослушано: дальше в альбоме уже нечего продолжать.
const HEARD: f64 = 0.9;
/// Сколько недавних источников смотреть: часть из них окажется дослушанной.
const LOOK: i64 = 12;

/// Два адреса одного места: в приложении и на сайте. `server` нужен приложению, где серверов несколько.
fn links(public: &str, app: &str, web: &str) -> Links {
    let server: String = url::form_urlencoded::byte_serialize(public.as_bytes()).collect();
    let and = if app.contains('?') { '&' } else { '?' };
    Links {
        app_url: Some(format!("dalywave://{app}{and}server={server}")),
        web_url: format!("{public}{web}"),
    }
}

/// Включить альбом, плейлист или трек; на сайте — его страница.
pub fn play(public: &str, kind: &str, id: Uuid) -> Links {
    links(
        public,
        &format!("play?type={kind}&id={id}"),
        &format!("/{kind}/{id}"),
    )
}

pub fn track(public: &str, id: Uuid) -> Links {
    links(public, &format!("track/{id}"), &format!("/track/{id}"))
}

pub fn jam_room(public: &str, code: &str) -> Links {
    links(public, &format!("jam/{code}"), &format!("/jam/{code}"))
}

/// Путь сайта из уведомления: приложения открывают те же пути (`/album/<id>` → `dalywave://album/<id>`).
pub fn page(public: &str, path: &str) -> Links {
    links(public, path.trim_start_matches('/'), path)
}

pub fn album_cover(id: Uuid) -> String {
    format!("/api/images/albums/{id}/1000.jpg")
}

pub fn playlist_cover(id: Uuid) -> String {
    format!("/api/images/playlists/{id}/1000.jpg")
}

/// Где человек остановился в альбоме или плейлисте.
struct Place {
    total: i64,
    left: i64,
    left_ms: i64,
    last: String,
}

pub async fn feed(st: &AppState, user: Uuid, lang: Lang) -> AppResult<Feed> {
    let recent = sqlx::query!(
        r#"WITH recent AS (
               SELECT pe.started_at, pe.track_id,
                      (pe.end_reason = 'completed' OR pe.played_ms >= $2::float8 * pe.duration_ms) AS heard,
                      CASE WHEN pe.context_type = 'playlist' AND pe.context_id IS NOT NULL
                           THEN 'playlist' ELSE 'album' END AS kind,
                      CASE WHEN pe.context_type IN ('album', 'playlist') AND pe.context_id IS NOT NULL
                           THEN pe.context_id ELSE t.album_id::text END AS ref
               FROM play_events pe JOIN tracks t ON t.id = pe.track_id
               WHERE pe.user_id = $1 AND pe.source <> 'import'
                 -- Волна, артист и поиск — не то, что продолжают с места: у волны своя карточка
                 AND (pe.context_type IS NULL OR pe.context_type IN ('album', 'playlist'))
               ORDER BY pe.started_at DESC
               LIMIT 300
           ), last AS (
               SELECT DISTINCT ON (kind, ref) kind, ref, started_at, track_id, heard
               FROM recent WHERE ref IS NOT NULL ORDER BY kind, ref, started_at DESC
           )
           SELECT kind AS "kind!", ref AS "ref!", started_at AS "at!", track_id AS "track!", heard AS "heard!"
           FROM last ORDER BY started_at DESC LIMIT $3"#,
        user,
        HEARD,
        LOOK
    )
    .fetch_all(&st.db)
    .await?;
    let wanted = |kind: &str| -> (Vec<Uuid>, Vec<Uuid>) {
        recent
            .iter()
            .filter(|r| r.kind == kind)
            .filter_map(|r| Some((r.r#ref.parse::<Uuid>().ok()?, r.track)))
            .unzip()
    };
    let (album_ids, album_last) = wanted("album");
    let (list_ids, list_last) = wanted("playlist");
    let (albums, album_places, lists, list_places, wave, news) = tokio::try_join!(
        async { Ok(views::albums(&st.db, &album_ids, user).await?) },
        album_places(st, &album_ids, &album_last),
        async {
            Ok(match list_ids.is_empty() {
                true => Vec::new(),
                false => {
                    playlists::summaries_in(
                        &st.db,
                        user,
                        playlists::Scope::Readable,
                        Some(&list_ids),
                        false,
                    )
                    .await?
                }
            })
        },
        list_places(st, &list_ids, &list_last),
        wave(st, user, lang),
        news(st, user, lang),
    )?;
    let albums: HashMap<Uuid, _> = albums.into_iter().map(|a| (a.id, a)).collect();
    let lists: HashMap<Uuid, _> = lists.into_iter().map(|p| (p.id, p)).collect();
    let public = &st.config.public_url;
    let mut items: Vec<Card> = Vec::new();
    for r in &recent {
        if items.len() == FEED {
            break;
        }
        let Ok(id) = r.r#ref.parse::<Uuid>() else {
            continue;
        };
        let place = match r.kind.as_str() {
            "album" => album_places.get(&id),
            _ => list_places.get(&id),
        };
        // Последний трек дослушан до конца — продолжать нечего
        if place.is_some_and(|p| p.left == 0) && r.heard {
            continue;
        }
        let (progress, remaining, remaining_ms) = match place {
            Some(p) if p.total > 0 => {
                let left = if r.heard { p.left } else { p.left + 1 };
                (
                    Some((1.0 - left as f32 / p.total as f32).clamp(0.0, 1.0)),
                    Some(lang.tracks(left)),
                    u64::try_from(p.left_ms).ok(),
                )
            }
            _ => (None, None, None),
        };
        let card = match r.kind.as_str() {
            "album" => albums.get(&id).map(|a| {
                let what = match ost::is_soundtrack(&a.title) {
                    true => lang.soundtrack(),
                    false => lang.record(a.record_type),
                };
                Card {
                    id: id.to_string(),
                    kind: CardKind::Album,
                    title: a.title.clone(),
                    line: Some(lang.line(what, i64::from(a.tracks_count.unwrap_or(0)))),
                    subtitle: Some(a.artist.name.clone()),
                    about: None,
                    cover_url: a.image.as_ref().map(|i| i.large.clone()),
                    still_url: None,
                    progress,
                    remaining_ms,
                    remaining,
                    updated_at: r.at,
                    open: play(public, "album", id),
                    title_id: Some(id.to_string()),
                }
            }),
            _ => lists.get(&id).map(|p| Card {
                id: id.to_string(),
                kind: CardKind::Playlist,
                title: p.title.clone(),
                line: Some(lang.line(lang.playlist(), p.tracks_count)),
                subtitle: place.map(|p| p.last.clone()),
                about: Some(p.description.clone()).filter(|d| !d.is_empty()),
                cover_url: p
                    .image
                    .as_ref()
                    .or(p.covers.first())
                    .map(|i| i.large.clone()),
                still_url: None,
                progress,
                remaining_ms,
                remaining,
                updated_at: r.at,
                open: play(public, "playlist", id),
                title_id: None,
            }),
        };
        items.extend(card);
    }
    if let Some(wave) = wave {
        items.truncate(FEED - 1);
        items.push(wave);
        items.sort_by_key(|c| std::cmp::Reverse(c.updated_at));
    }
    Ok(Feed { items, news })
}

async fn album_places(
    st: &AppState,
    ids: &[Uuid],
    last: &[Uuid],
) -> AppResult<HashMap<Uuid, Place>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(sqlx::query!(
        r#"WITH want AS (SELECT * FROM unnest($1::uuid[], $2::uuid[]) AS w(album_id, track_id)),
           list AS (
               SELECT t.album_id, t.id, t.title,
                      count(*) OVER (PARTITION BY t.album_id) AS loaded,
                      row_number() OVER (PARTITION BY t.album_id
                                         ORDER BY t.disc_number DESC, t.track_position DESC NULLS FIRST, t.id DESC) - 1 AS after,
                      COALESCE(sum(t.duration_ms) OVER (PARTITION BY t.album_id
                          ORDER BY t.disc_number DESC, t.track_position DESC NULLS FIRST, t.id DESC
                          ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING), 0) AS after_ms
               FROM tracks t WHERE t.album_id = ANY($1)
           )
           SELECT l.album_id AS "album!", l.title, l.after AS "after!", l.after_ms::bigint AS "after_ms!",
                  l.loaded AS "loaded!", al.tracks_count
           FROM want w JOIN list l ON l.album_id = w.album_id AND l.id = w.track_id JOIN albums al ON al.id = w.album_id"#,
        ids,
        last
    )
    .fetch_all(&st.db)
    .await?
    .into_iter()
    // Список треков у каталога мог загрузиться не весь: места в нём ещё не посчитать
    .filter(|r| i64::from(r.tracks_count.unwrap_or(0)) <= r.loaded)
    .map(|r| {
        let place = Place {
            total: r.loaded,
            left: r.after,
            left_ms: r.after_ms,
            last: r.title,
        };
        (r.album, place)
    })
    .collect())
}

async fn list_places(
    st: &AppState,
    ids: &[Uuid],
    last: &[Uuid],
) -> AppResult<HashMap<Uuid, Place>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    Ok(sqlx::query!(
        r#"WITH want AS (SELECT * FROM unnest($1::uuid[], $2::uuid[]) AS w(playlist_id, track_id)),
           list AS (
               SELECT i.playlist_id, i.track_id, t.title,
                      count(*) OVER (PARTITION BY i.playlist_id) AS total,
                      row_number() OVER (PARTITION BY i.playlist_id ORDER BY i.position DESC, i.id DESC) - 1 AS after,
                      COALESCE(sum(t.duration_ms) OVER (PARTITION BY i.playlist_id ORDER BY i.position DESC, i.id DESC
                          ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING), 0) AS after_ms
               FROM playlist_items i JOIN tracks t ON t.id = i.track_id WHERE i.playlist_id = ANY($1)
           )
           SELECT DISTINCT ON (l.playlist_id) l.playlist_id AS "list!", l.title, l.after AS "after!",
                  l.after_ms::bigint AS "after_ms!", l.total AS "total!"
           FROM want w JOIN list l ON l.playlist_id = w.playlist_id AND l.track_id = w.track_id
           ORDER BY l.playlist_id, l.after DESC"#,
        ids,
        last
    )
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|r| {
        let place = Place {
            total: r.total,
            left: r.after,
            left_ms: r.after_ms,
            last: r.title,
        };
        (r.list, place)
    })
    .collect())
}

/// Волна есть у того, кто её включал или хоть что-то здесь слушал и любил: иначе ей не с чего начать.
async fn wave(st: &AppState, user: Uuid, lang: Lang) -> AppResult<Option<Card>> {
    let r = sqlx::query!(
        r#"SELECT (SELECT max(last_active_at) FROM wave_sessions WHERE user_id = $1) AS wave_at,
                  (SELECT max(created_at) FROM liked_tracks WHERE user_id = $1) AS liked_at,
                  (SELECT max(started_at) FROM play_events WHERE user_id = $1) AS played_at,
                  (SELECT t.id FROM play_events p JOIN tracks t ON t.id = p.track_id
                   WHERE p.user_id = $1 AND p.wave_session_id IS NOT NULL
                   ORDER BY p.started_at DESC LIMIT 1) AS track"#,
        user
    )
    .fetch_one(&st.db)
    .await?;
    let Some(at) = r.wave_at.or(r.played_at).or(r.liked_at) else {
        return Ok(None);
    };
    let track = match r.track {
        Some(id) => views::track(&st.db, id, user).await?,
        None => None,
    };
    let public = &st.config.public_url;
    Ok(Some(Card {
        id: "wave".into(),
        kind: CardKind::Wave,
        title: lang.wave().into(),
        line: Some(lang.wave_line().into()),
        subtitle: track.as_ref().map(|t| named(t, lang)),
        about: None,
        cover_url: track.and_then(|t| t.album?.image).map(|i| i.large),
        still_url: None,
        progress: None,
        remaining_ms: None,
        remaining: None,
        updated_at: at,
        open: links(public, "wave", "/"),
        title_id: None,
    }))
}

/// ««Медный чайник» — Идрис Вале».
pub fn named(t: &dalywave_protocol::catalog::Track, lang: Lang) -> String {
    let title = lang.quoted(&t.title);
    match t.artists.first() {
        Some(a) => format!("{title} — {}", a.name),
        None => title,
    }
}

/// Самый свежий релиз подписок за неделю — строкой под названием сервиса.
async fn news(st: &AppState, user: Uuid, lang: Lang) -> AppResult<Option<String>> {
    Ok(sqlx::query!(
        "SELECT al.title, a.name AS artist FROM albums al JOIN artists a ON a.id = al.artist_id
         WHERE al.id IN (SELECT r.album_id FROM followed_artists f
                         JOIN artist_releases r ON r.artist_id = f.artist_id WHERE f.user_id = $1)
           AND al.release_date >= current_date - 7 AND al.release_date <= current_date
           AND NOT EXISTS (SELECT 1 FROM blocked_items b
                           WHERE b.user_id = $1 AND b.kind = 'artist' AND b.ref_id = al.artist_id)
         ORDER BY al.release_date DESC, al.id DESC LIMIT 1",
        user
    )
    .fetch_optional(&st.db)
    .await?
    .map(|r| lang.new_release(&r.artist, &r.title)))
}

/// «Слушать вместе»: своя сессия и сессии друзей. Кто слушает приватно или не показывает музыку друзьям, того нет
/// ни среди хозяев, ни среди гостей.
pub async fn rooms(st: &AppState, link: &Link, user: Uuid, lang: Lang) -> AppResult<Vec<Room>> {
    let mut circle = social::friend_ids(&st.db, user).await?;
    circle.push(user);
    let open = sqlx::query!(
        r#"SELECT j.id, j.code, j.user_id AS host, u.name FROM jam_sessions j JOIN users u ON u.id = j.user_id
           WHERE j.user_id = ANY($1) AND j.ended_at IS NULL
             AND j.last_activity_at > now() - make_interval(hours => $2)
             AND NOT u.disabled AND cardinality(u.roles) > 0
           ORDER BY (j.user_id = $3) DESC, j.last_activity_at DESC, j.id"#,
        &circle,
        IDLE_HOURS as i32,
        user
    )
    .fetch_all(&st.db)
    .await?;
    if open.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<Uuid> = open.iter().map(|j| j.id).collect();
    let guests = sqlx::query!(
        "SELECT jam_id, user_id FROM jam_guests
         WHERE jam_id = ANY($1) AND removed_at IS NULL
           AND last_seen_at > now() - make_interval(secs => $2)
         ORDER BY joined_at, id",
        &ids,
        jam::ONLINE_SECS
    )
    .fetch_all(&st.db)
    .await?;
    let known: Vec<Uuid> = open
        .iter()
        .map(|j| j.host)
        .chain(guests.iter().filter_map(|g| g.user_id))
        .collect();
    let subs = subs_of(&st.db, link, &known).await?;
    let mut hidden: HashSet<Uuid> = HashSet::new();
    for &person in known.iter().collect::<HashSet<_>>() {
        if person != user && !social::sharing(&st.db, person).await? {
            hidden.insert(person);
        }
    }
    let mut out = Vec::new();
    for j in open.iter().filter(|j| !hidden.contains(&j.host)) {
        let state = crate::connect::playback(&st.db, j.host).await?.1;
        let current = state.as_ref().and_then(|s| s.current.as_ref());
        let playing = state.as_ref().is_some_and(|s| s.playing);
        let here = || guests.iter().filter(|g| g.jam_id == j.id);
        let mut people: Vec<Uuid> = subs.get(&j.host).copied().into_iter().collect();
        people.extend(
            here()
                .filter_map(|g| g.user_id)
                .filter(|g| *g != j.host && !hidden.contains(g))
                .filter_map(|g| subs.get(&g).copied()),
        );
        let strangers = here()
            .filter(|g| {
                g.user_id
                    .is_none_or(|u| !hidden.contains(&u) && !subs.contains_key(&u))
            })
            .count();
        out.push(Room {
            id: j.id.to_string(),
            title: lang.together(&jam::host_label(&j.name)),
            state: Some(lang.plays(current.filter(|_| playing).map(|c| c.track.title.as_str()))),
            people,
            guests: u32::try_from(strangers).unwrap_or_default(),
            cover_url: current
                .and_then(|c| c.track.album.as_ref()?.image.as_ref())
                .map(|i| i.large.clone()),
            still_url: None,
            open: jam_room(&st.config.public_url, &j.code),
        });
    }
    Ok(out)
}

/// Поиск по библиотеке: ближайшее каждого вида по очереди, чтобы треки не вытеснили альбом с тем же именем.
pub async fn search(st: &AppState, user: Uuid, q: &str, limit: usize) -> AppResult<Vec<Hit>> {
    let every = Types {
        track: true,
        album: true,
        artist: true,
    };
    let found = find::library(&st.db, user, q, every, limit as i64)
        .await?
        .hits;
    let (tracks, albums, artists) = tokio::try_join!(
        views::tracks(&st.db, &found.tracks, user),
        views::albums(&st.db, &found.albums, user),
        views::artists(&st.db, &found.artists, user),
    )?;
    let public = &st.config.public_url;
    let hit = |id: Uuid, kind: CardKind, title: String, open: Links| Hit {
        id: id.to_string(),
        kind,
        title,
        subtitle: None,
        cover_url: None,
        still_url: None,
        open,
        about: Work::default(),
        duration_ms: None,
    };
    let mut albums = albums.into_iter().map(|a| Hit {
        subtitle: Some(a.artist.name.clone()),
        cover_url: a.image.map(|i| i.medium),
        about: Work {
            title_id: Some(a.id.to_string()),
            year: a.release_date.map(|d| chrono::Datelike::year(&d)),
            ..Work::default()
        },
        duration_ms: a.duration_ms.and_then(|d| u64::try_from(d).ok()),
        ..hit(a.id, CardKind::Album, a.title, play(public, "album", a.id))
    });
    let mut artists = artists.into_iter().map(|a| Hit {
        cover_url: a.image.map(|i| i.medium),
        ..hit(
            a.id,
            CardKind::Artist,
            a.name,
            links(
                public,
                &format!("artist/{}", a.id),
                &format!("/artist/{}", a.id),
            ),
        )
    });
    let mut tracks = tracks.into_iter().map(|t| Hit {
        subtitle: t.artists.first().map(|a| a.name.clone()),
        cover_url: t.album.and_then(|a| a.image).map(|i| i.medium),
        duration_ms: u64::try_from(t.duration_ms).ok(),
        ..hit(t.id, CardKind::Track, t.title, play(public, "track", t.id))
    });
    let mut out: Vec<Hit> = Vec::new();
    while out.len() < limit {
        let before = out.len();
        out.extend(albums.next());
        out.extend(tracks.next());
        out.extend(artists.next());
        if out.len() == before {
            break;
        }
    }
    out.truncate(limit);
    Ok(out)
}
