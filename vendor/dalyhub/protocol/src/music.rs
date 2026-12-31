//! Музыка DalyWave в других сервисах: выбрать песню и включить её под слайд-шоу.
//!
//! Сервис спрашивает Хаб (`GET /api/bridge/music…`), Хаб проверяет доступ человека и спрашивает DalyWave
//! (`GET /api/hub/v1/music…`). Сам звук через Хаб не идёт: в ответе временная ссылка, по ней играет устройство человека.
//!
//! | | Хаб | DalyWave | Ответ |
//! |---|---|---|---|
//! | Что предложить или найти | [`HUB`] | [`PATH`] | [`Shelf`] |
//! | Песни списка | [`HUB_LIST`] | [`PATH_LIST`] | `Items<Song>` |
//! | Включить | [`HUB_SONG`] | [`PATH_SONG`] | [`Sound`] |

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::bridge::Links;

pub const HUB: &str = "/api/bridge/music";
pub const HUB_LIST: &str = "/api/bridge/music/list";
pub const HUB_SONG: &str = "/api/bridge/music/song";
/// То же на DalyWave, после [`crate::bridge::PATH`]
pub const PATH: &str = "music";
pub const PATH_LIST: &str = "music/list";
pub const PATH_SONG: &str = "music/song";

/// Экран выбора музыки. Без `q` — что человек любит и его плейлисты, с `q` — найденное.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct Shelf {
    /// `false` — доступ есть, но в DalyWave человек ещё не заходил
    pub known: bool,
    pub songs: Vec<Song>,
    pub lists: Vec<List>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Song {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub artist: Option<String>,
    /// Полный адрес, открывается без входа
    #[serde(default)]
    pub cover_url: Option<String>,
    pub duration_ms: u64,
    /// Звук уже на сервере. `false` — перед первым включением его придётся подождать
    pub ready: bool,
    /// Есть нецензурное
    #[serde(default)]
    pub explicit: bool,
    /// Спокойная или бодрая, `0..1`
    #[serde(default)]
    pub energy: Option<f32>,
    #[serde(default)]
    pub bpm: Option<f32>,
    #[serde(flatten)]
    pub open: Links,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct List {
    /// Передаётся обратно как есть
    pub id: String,
    /// `liked`, `playlist`, `album`. У `liked` название подбирает тот, кто показывает
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub cover_url: Option<String>,
    pub count: u32,
}

/// Ответ на «включить».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Sound {
    Ready(Box<Play>),
    /// Звук готовят: спросить снова не раньше `retryAfterMs`
    #[serde(rename_all = "camelCase")]
    Waiting {
        retry_after_ms: u32,
    },
    /// Песни больше нет или её негде взять
    #[serde(other)]
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Play {
    pub song: Song,
    /// Временная ссылка на звук. Не хранить: после `expiresAt` спросить новую
    pub url: String,
    pub expires_at: DateTime<Utc>,
    /// `audio/mp4; codecs="mp4a.40.2"`
    pub mime_type: String,
    /// Громкость по EBU R128: по ней песни выравнивают между собой
    #[serde(default)]
    pub loudness_lufs: Option<f32>,
    /// Начало самого яркого места: с него начинать короткое слайд-шоу
    #[serde(default)]
    pub highlight_ms: Option<u64>,
    /// Сильные доли от начала файла: на них хорошо менять кадр. Пусто — песня ещё не разобрана
    #[serde(default)]
    pub downbeats_ms: Vec<u32>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn sound_tells_what_to_do_next() {
        let read = |v| serde_json::from_value::<Sound>(v).unwrap();
        assert_eq!(read(json!({"status": "waiting", "retryAfterMs": 3000})), Sound::Waiting { retry_after_ms: 3000 });
        assert_eq!(read(json!({"status": "unavailable"})), Sound::Unavailable);
        assert_eq!(read(json!({"status": "что-то новое"})), Sound::Unavailable);
        let ready = json!({"status": "ready", "url": "https://wave.example/a", "expiresAt": "2026-12-31T20:00:00Z", "mimeType": "audio/mpeg",
            "song": {"id": "1", "title": "Медный чайник", "durationMs": 180_000, "ready": true, "webUrl": "https://wave.example/track/1"}});
        let Sound::Ready(p) = read(ready) else { panic!() };
        assert_eq!((p.song.title.as_str(), p.downbeats_ms.len(), p.highlight_ms), ("Медный чайник", 0, None));
        assert_eq!(serde_json::to_value(Sound::Ready(p)).unwrap()["status"], "ready");
    }
}
