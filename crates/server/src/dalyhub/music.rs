//! Музыка человека для других сервисов дома: выбрать песню и включить её под слайд-шоу. Просит Хаб, он же проверил
//! доступ. В историю прослушиваний и в волну это не попадает.

use std::collections::{HashMap, HashSet};

use dalyhub_protocol::music::{List, Play, Shelf, Song, Sound};
use dalywave_protocol::{
    catalog::{AudioStatus, Track},
    stream::{StreamQuality, TrackStream},
};
use uuid::Uuid;

use super::shelf;
use crate::{
    catalog::{Types, find, views},
    chorus,
    error::{AppError, AppResult},
    routes::{playlists, settings, stream},
    state::AppState,
};

/// Песен в одном списке: длиннее слайд-шоу не бывает.
const LIST: i64 = 200;
const LISTS: usize = 50;
const ALBUMS: usize = 10;
/// Столько звука должно остаться после яркого места.
const TAIL_MS: i64 = 30_000;
/// Качать некому, пока не откроют приложение с загрузчиком: спрашивать часто незачем.
const NOBODY_MS: u32 = 15_000;
const SOON_MS: u32 = 3_000;

/// Песни по id в том же порядке: одна запись — один раз, без скрытых фильтром «Без нецензурного».
async fn songs(st: &AppState, user: Uuid, ids: &[Uuid]) -> AppResult<Vec<Song>> {
    let clean_only = settings::of(&st.db, user).await?.hide_explicit;
    let sound: HashMap<Uuid, (Option<f32>, Option<f32>)> = sqlx::query!(
        "SELECT t.id, a.energy, a.bpm FROM tracks t JOIN track_analysis a ON a.recording_id = t.recording_id
         WHERE t.id = ANY($1)",
        ids
    )
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|r| (r.id, (r.energy, r.bpm)))
    .collect();
    let mut seen = HashSet::new();
    Ok(views::tracks(&st.db, ids, user)
        .await?
        .into_iter()
        .filter(|t| !(clean_only && t.explicit))
        .filter(|t| t.recording_id.is_none_or(|r| seen.insert(r)))
        .map(|t| {
            let (energy, bpm) = sound.get(&t.id).copied().unwrap_or_default();
            song(&st.config.public_url, t, energy, bpm)
        })
        .collect())
}

fn song(public: &str, t: Track, energy: Option<f32>, bpm: Option<f32>) -> Song {
    Song {
        id: t.id.to_string(),
        title: match t.version.as_str() {
            "" => t.title,
            version => format!("{} ({version})", t.title),
        },
        artist: t.artists.into_iter().next().map(|a| a.name),
        cover_url: t.album.and_then(|a| a.image).map(|i| i.medium),
        duration_ms: u64::try_from(t.duration_ms).unwrap_or_default(),
        ready: t.audio_status == AudioStatus::Ready,
        explicit: t.explicit,
        energy: energy.filter(|e| e.is_finite()).map(|e| e.clamp(0.0, 1.0)),
        bpm: bpm.filter(|b| b.is_finite() && *b > 0.0),
        open: shelf::track(public, t.id),
    }
}

/// Что предложить сразу: песни, которые человек любит и часто слушает, и его плейлисты. Только то, что уже на сервере.
pub async fn offer(st: &AppState, user: Uuid, limit: usize) -> AppResult<Shelf> {
    let ids = sqlx::query_scalar!(
        r#"WITH plays AS (
               SELECT track_id, count(*) AS n FROM play_events
               WHERE user_id = $1 AND started_at > now() - interval '90 days' AND end_reason = 'completed'
               GROUP BY track_id
           )
           SELECT t.id AS "id!" FROM tracks t
           JOIN recordings r ON r.id = t.recording_id AND r.audio_status = 'ready'
           LEFT JOIN liked_tracks l ON l.track_id = t.id AND l.user_id = $1
           LEFT JOIN plays p ON p.track_id = t.id
           WHERE (l.track_id IS NOT NULL OR p.n >= 2)
             AND NOT EXISTS (SELECT 1 FROM blocked_items b WHERE b.user_id = $1
                             AND ((b.kind = 'track' AND b.ref_id = t.id)
                               OR (b.kind = 'artist' AND b.ref_id IN (SELECT artist_id FROM track_artists WHERE track_id = t.id))))
           ORDER BY COALESCE(p.n, 0) + CASE WHEN l.track_id IS NOT NULL THEN 3 ELSE 0 END DESC,
                    l.created_at DESC NULLS LAST, t.id
           LIMIT $2"#,
        user,
        // С запасом: повторы и скрытое отсеются
        limit as i64 * 2
    )
    .fetch_all(&st.db)
    .await?;
    let liked = sqlx::query_scalar!(
        r#"SELECT count(*) AS "n!" FROM liked_tracks WHERE user_id = $1"#,
        user
    )
    .fetch_one(&st.db)
    .await?;
    let mut songs = songs(st, user, &ids).await?;
    songs.truncate(limit);
    let own = (liked > 0).then(|| List {
        id: "liked".into(),
        kind: "liked".into(),
        title: String::new(),
        cover_url: None,
        count: u32::try_from(liked).unwrap_or(u32::MAX),
    });
    let lists = playlists::summaries(&st.db, user, None, false)
        .await?
        .into_iter()
        .filter(|p| p.tracks_count > 0)
        .map(|p| List {
            id: format!("playlist:{}", p.id),
            kind: "playlist".into(),
            cover_url: p.image.or(p.covers.into_iter().next()).map(|i| i.medium),
            title: p.title,
            count: u32::try_from(p.tracks_count).unwrap_or(u32::MAX),
        });
    Ok(Shelf {
        known: true,
        songs,
        lists: own.into_iter().chain(lists).take(LISTS).collect(),
    })
}

pub async fn search(st: &AppState, user: Uuid, q: &str, limit: usize) -> AppResult<Shelf> {
    let types = Types {
        track: true,
        album: true,
        artist: false,
    };
    let found = find::library(&st.db, user, q, types, limit as i64)
        .await?
        .hits;
    let (songs, albums) = tokio::try_join!(songs(st, user, &found.tracks), async {
        Ok(views::albums(&st.db, &found.albums, user).await?)
    })?;
    let lists = albums.into_iter().take(ALBUMS).map(|a| List {
        id: format!("album:{}", a.id),
        kind: "album".into(),
        title: a.title,
        cover_url: a.image.map(|i| i.medium),
        count: u32::try_from(a.tracks_count.unwrap_or(0)).unwrap_or_default(),
    });
    Ok(Shelf {
        known: true,
        songs,
        lists: lists.collect(),
    })
}

/// Песни списка по порядку. Чужой закрытый плейлист, как и незнакомый номер, — пустой список.
pub async fn list(st: &AppState, user: Uuid, id: &str) -> AppResult<Vec<Song>> {
    let of = |kind: &str| id.strip_prefix(kind).and_then(|id| id.parse::<Uuid>().ok());
    let ids = match (id, of("playlist:"), of("album:")) {
        ("liked", ..) => {
            sqlx::query_scalar!(
                "SELECT track_id FROM liked_tracks WHERE user_id = $1 ORDER BY created_at DESC, track_id DESC LIMIT $2",
                user,
                LIST
            )
            .fetch_all(&st.db)
            .await?
        }
        (_, Some(id), _) => {
            let scope = playlists::Scope::Readable;
            if playlists::summaries_in(&st.db, user, scope, Some(&[id]), false)
                .await?
                .is_empty()
            {
                return Ok(Vec::new());
            }
            sqlx::query_scalar!(
                "SELECT track_id FROM playlist_items WHERE playlist_id = $1 ORDER BY position, id LIMIT $2",
                id,
                LIST
            )
            .fetch_all(&st.db)
            .await?
        }
        (_, _, Some(id)) => {
            sqlx::query_scalar!(
                "SELECT id FROM tracks WHERE album_id = $1 ORDER BY disc_number, track_position NULLS LAST, id LIMIT $2",
                id,
                LIST
            )
            .fetch_all(&st.db)
            .await?
        }
        _ => Vec::new(),
    };
    songs(st, user, &ids).await
}

/// Ссылка на звук. Нет файла на сервере — он ставится на скачивание, как при обычном запуске песни.
pub async fn sound(st: &AppState, user: Uuid, id: &str, aac: bool) -> AppResult<Sound> {
    let Ok(id) = id.parse::<Uuid>() else {
        return Ok(Sound::Unavailable);
    };
    let ready = match stream::open(st, user, id, StreamQuality::Normal, aac).await {
        Ok(TrackStream::Ready(ready)) => ready,
        Ok(TrackStream::Acquiring(_)) => {
            return Ok(Sound::Waiting {
                retry_after_ms: SOON_MS,
            });
        }
        Ok(TrackStream::WaitingForDownloader(_)) => {
            return Ok(Sound::Waiting {
                retry_after_ms: NOBODY_MS,
            });
        }
        Ok(TrackStream::Preparing(p)) => {
            return Ok(Sound::Waiting {
                retry_after_ms: p.retry_after_ms,
            });
        }
        Err(AppError::NotFound | AppError::Conflict { .. }) => return Ok(Sound::Unavailable),
        Err(e) => return Err(e),
    };
    let Some(track) = views::track(&st.db, id, user).await? else {
        return Ok(Sound::Unavailable);
    };
    let analysis = sqlx::query!(
        r#"SELECT a.energy, a.bpm, a.downbeats_ms,
                  -- Доли считаны по одному файлу записи: у другого файла они сдвинуты, у его копии — те же
                  COALESCE(a.source = 'full' AND (a.file_id = $2 OR EXISTS (
                      SELECT 1 FROM audio_renditions c WHERE c.id = $2 AND c.source_file_id = a.file_id)), false) AS "same!"
           FROM tracks t JOIN track_analysis a ON a.recording_id = t.recording_id WHERE t.id = $1"#,
        id,
        ready.file_id
    )
    .fetch_optional(&st.db)
    .await?;
    let (energy, bpm) = analysis
        .as_ref()
        .map(|a| (a.energy, a.bpm))
        .unwrap_or_default();
    let downbeats = analysis
        .filter(|a| a.same)
        .map(|a| a.downbeats_ms.unwrap_or_default());
    let highlight = match downbeats {
        Some(_) => chorus::starts(&st.db, &[id], TAIL_MS)
            .await?
            .get(&id)
            .filter(|(_, exact)| *exact)
            .and_then(|(at, _)| u64::try_from(*at).ok()),
        None => None,
    };
    Ok(Sound::Ready(Box::new(Play {
        song: song(&st.config.public_url, track, energy, bpm),
        url: ready.url,
        expires_at: ready.expires_at,
        mime_type: ready.mime_type,
        loudness_lufs: ready.loudness_lufs,
        highlight_ms: highlight,
        downbeats_ms: downbeats
            .unwrap_or_default()
            .into_iter()
            .filter_map(|ms| u32::try_from(ms).ok())
            .collect(),
    })))
}
