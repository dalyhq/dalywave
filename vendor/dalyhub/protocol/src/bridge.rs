//! Hub Bridge v1.
//!
//! Хаб ходит на сервис: `GET /api/hub/v1/{manifest,feed,rooms,search,ost-lookup}` и `POST /api/hub/v1/people`
//! с `Authorization: Bearer dhb_…`. Сервис ходит на Хаб: `POST /api/bridge/{presence,notify,changed,private,address}`,
//! `GET /api/bridge/services`, `POST /api/bridge/people/known`, `POST /api/bridge/agent/{machines,fetch}` и `GET /api/bridge/agent/status` с тем же токеном. Токен один на обе стороны и выдаётся при подключении.
//!
//! Незнакомое поле пропускается, недостающее необязательное — это `null`: стороны обновляются порознь.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Kind;

pub const VERSION: u32 = 1;
/// Начало всех маршрутов моста на сервисе
pub const PATH: &str = "/api/hub/v1";
/// Сколько карточек «Продолжить» сервис отдаёт для гостиной
pub const FEED: usize = 4;

/// Кто этот сервис и как у него дела.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    pub protocol: u32,
    pub kind: Kind,
    /// Как сервер назвал хозяин: «Домашнее кино»
    #[serde(default)]
    pub name: Option<String>,
    pub version: String,
    /// Адрес, по которому сервис открывают люди. Задаётся в настройках сервиса, Хаб его только показывает
    pub public_url: String,
    #[serde(default)]
    pub builds: Vec<Build>,
    #[serde(default)]
    pub health: Vec<Health>,
    #[serde(default)]
    pub disks: Vec<Disk>,
    #[serde(default)]
    pub load: Option<Load>,
    /// Что сервис умеет для соседей, [`ability`]. Прежние версии ничего не присылают
    #[serde(default)]
    pub abilities: Vec<String>,
}

/// Умения сервисов. Это строки, а не перечисление: новое умение не должно ждать обновления Хаба.
pub mod ability {
    /// Отдаёт музыку от имени человека, [`crate::music`]
    pub const MUSIC: &str = "music";
}

/// Сервис, который есть у человека рядом с тем, кто спрашивает: `GET /api/bridge/services?sub=`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Neighbour {
    pub id: Uuid,
    /// `dalycinema`, `dalywave`, `dalyphotos`. Строка: о новом виде сервиса прежние версии ещё не знают
    pub kind: String,
    pub title: String,
    /// Адрес для людей
    pub url: String,
    /// Человек управляет этим сервисом
    #[serde(default)]
    pub admin: bool,
    /// Отвечает ли он сейчас
    pub online: bool,
    #[serde(default)]
    pub abilities: Vec<String>,
}
impl Neighbour {
    pub fn can(&self, ability: &str) -> bool {
        self.abilities.iter().any(|a| a == ability)
    }
}

/// Готовое приложение для страницы «Приложения».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Build {
    pub platform: Platform,
    /// Прямая ссылка на файл или страница магазина
    pub url: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub size_bytes: Option<u64>,
    /// App Store, Google Play, AUR: загрузки файла нет, открывается страница
    #[serde(default)]
    pub store: Option<String>,
    /// Самая старая система: «macOS 15». Слова «и новее» Хаб добавит сам, на языке человека
    #[serde(default)]
    pub needs: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Mac,
    Windows,
    Linux,
    Ios,
    Android,
    AppleTv,
    AndroidTv,
    Web,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum State {
    Ok,
    Warn,
    Down,
    /// Выключено хозяином: это не поломка
    Off,
}

/// Часть сервиса: база, анализ звука, торрент-движок.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Health {
    pub id: String,
    pub name: String,
    pub state: State,
    #[serde(default)]
    pub note: Option<String>,
}

/// Диск, на котором лежат данные сервиса. Одинаковый `volume` у двух сервисов значит один и тот же диск.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Disk {
    /// «Медиатека»
    pub name: String,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub volume: Option<String>,
    pub total_bytes: u64,
    pub free_bytes: u64,
    /// Сколько из занятого — сам сервис
    #[serde(default)]
    pub own_bytes: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Load {
    /// Доля всех ядер, `0..1`
    #[serde(default)]
    pub cpu: Option<f32>,
    #[serde(default)]
    pub memory_bytes: Option<u64>,
    #[serde(default)]
    pub uptime_ms: Option<u64>,
}

/// Что лежит на карточке. Незнакомый вид карточки Хаб показывает как обычный.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum CardKind {
    Movie,
    Series,
    Episode,
    Anime,
    Book,
    Track,
    Album,
    Artist,
    Playlist,
    /// Личная волна: играет без конца, поэтому прогресса у неё нет
    Wave,
    Memory,
    SharedAlbum,
    #[serde(other)]
    Other,
}

/// Карточка полки «Продолжить».
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub kind: CardKind,
    pub title: String,
    /// «2 сезон, 7 серия», «Саундтрек, 18 треков»
    #[serde(default)]
    pub line: Option<String>,
    /// Название серии или трека, исполнитель
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub about: Option<String>,
    /// Квадрат или постер. Картинки — адреса сервиса, полные или от корня; Хаб отдаёт их людям сам
    #[serde(default)]
    pub cover_url: Option<String>,
    /// Широкий кадр 16:9 для большой сцены
    #[serde(default)]
    pub still_url: Option<String>,
    /// `0..1`
    #[serde(default)]
    pub progress: Option<f32>,
    #[serde(default)]
    pub remaining_ms: Option<u64>,
    /// Если считать удобнее не временем: «12 треков»
    #[serde(default)]
    pub remaining: Option<String>,
    pub updated_at: DateTime<Utc>,
    #[serde(flatten)]
    pub open: Links,
    /// Тайтл DalyCinema или альбом DalyWave: по нему Хаб находит пару «кино — саундтрек»
    #[serde(default)]
    pub title_id: Option<String>,
}

/// Два адреса одного места. В `appUrl` есть адрес сервера (`server=https%3A%2F%2F…`), а токенов нет ни в одном.
///
/// DalyCinema: `dalycinema://title/<id>`, `dalycinema://play/<id>?episode=<id>&t=<секунды>`,
/// `dalycinema://watch/<id>?room=<id>`. DalyWave: `dalywave://{album,artist,playlist,track}/<id>`, `dalywave://jam/<код>`,
/// `dalywave://play?type=album&id=<id>`, `dalywave://wave`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Links {
    #[serde(default)]
    pub app_url: Option<String>,
    pub web_url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Room {
    pub id: String,
    pub title: String,
    /// «идёт 41-я минута», «играет «Медный чайник»»
    #[serde(default)]
    pub state: Option<String>,
    /// `sub` тех, кто в комнате. Имена и лица знает Хаб
    pub people: Vec<Uuid>,
    /// Гости без аккаунта в Хабе
    #[serde(default)]
    pub guests: u32,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub still_url: Option<String>,
    #[serde(flatten)]
    pub open: Links,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub id: String,
    pub kind: CardKind,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub still_url: Option<String>,
    #[serde(flatten)]
    pub open: Links,
    #[serde(flatten)]
    pub about: Work,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

/// По чему сопоставляют фильм и саундтрек.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase", default)]
pub struct Work {
    pub title_id: Option<String>,
    pub original_title: Option<String>,
    pub year: Option<i32>,
    pub composer: Option<String>,
    pub imdb_id: Option<String>,
    pub tmdb_id: Option<String>,
    pub shikimori_id: Option<String>,
}

/// Ответ `ost-lookup`: альбом или плейлист DalyWave.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Soundtrack {
    pub id: String,
    /// Плейлист вместо альбома
    #[serde(default)]
    pub playlist: bool,
    pub title: String,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub cover_url: Option<String>,
    #[serde(default)]
    pub year: Option<i32>,
    #[serde(default)]
    pub track_count: Option<u32>,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    /// Первые треки, чтобы показать в поиске
    #[serde(default)]
    pub tracks: Vec<Track>,
    /// Насколько сервис уверен, `0..1`
    pub confidence: f32,
    #[serde(flatten)]
    pub open: Links,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub title: String,
    #[serde(default)]
    pub duration_ms: Option<u64>,
}

/// Ответ-список. Обёртка, а не голый массив: потом в неё можно добавить поле.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Items<T> {
    pub items: Vec<T>,
}

/// Ответ `GET /feed`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Feed {
    pub items: Vec<Card>,
    /// Что показать этому человеку под названием сервиса: «Вышла 8-я серия «Станции Сайто»»
    #[serde(default)]
    pub news: Option<String>,
}

// ─── От Хаба сервису ───

/// `POST /people`: у человека поменялось то, что сервис иначе узнал бы только при следующем входе.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Person {
    pub sub: Uuid,
    /// Есть ли у него доступ к этому сервису. `false` — закончить его сессии
    pub access: bool,
    pub admin: bool,
    pub max_age_rating: Option<i16>,
    pub private_session: bool,
}

// ─── От сервиса Хабу ───

/// `POST /api/bridge/presence`. Пока человек смотрит, сервис повторяет это не реже раза в минуту.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    pub sub: Uuid,
    /// `null` — остановился или закрыл приложение
    #[serde(default)]
    pub activity: Option<Activity>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    /// «Смотрит «Станция Сайто» · 2×07»
    pub label: String,
    /// Комната, в которую можно войти
    #[serde(default)]
    pub room_url: Option<String>,
    #[serde(default)]
    pub app_url: Option<String>,
}
/// Дольше этого без повтора присутствие не живёт
pub const PRESENCE_TTL_SECS: u64 = 150;

/// `POST /api/bridge/notify`
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Notify {
    pub to: Vec<Uuid>,
    /// Вид события, по нему человек отключает лишнее: `episode`, `room`, `release`…
    pub topic: String,
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub image_url: Option<String>,
    #[serde(default)]
    pub app_url: Option<String>,
    #[serde(default)]
    pub web_url: Option<String>,
    /// Приглашение в комнату: тихие часы его не держат до утра, через полчаса оно никому не нужно
    #[serde(default)]
    pub urgent: bool,
    /// Повтор с тем же ключом не создаёт второго уведомления
    #[serde(default)]
    pub key: Option<String>,
}

/// `POST /api/bridge/changed`: полку или комнаты пора спросить заново.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub what: Vec<Part>,
    /// У кого. Пусто — у всех
    #[serde(default)]
    pub subs: Vec<Uuid>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Manifest,
    Feed,
    Rooms,
    #[serde(other)]
    Other,
}

/// `POST /api/bridge/private`: человек включил приватную сессию в самом сервисе.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Private {
    pub sub: Uuid,
    pub on: bool,
}

/// `POST /api/bridge/people/known`: кого из этих людей Хаб знает.
///
/// Сервис спрашивает перед тем, как перевести своих людей с прежнего центра входа на Хаб: тот, кого в Хабе нет,
/// после перевода не смог бы войти ни там, ни здесь.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Subs {
    pub subs: Vec<Uuid>,
}
/// Столько людей за один раз
pub const SUBS: usize = 1000;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn card_is_flat_and_forgiving() {
        let card: Card = serde_json::from_value(json!({
            "id": "1", "kind": "hologram", "title": "Станция Сайто", "updatedAt": "2026-12-30T20:00:00Z",
            "webUrl": "https://cinema.example/watch/1", "appUrl": "dalycinema://play/1?server=https%3A%2F%2Fcinema.example", "новое": 1
        }))
        .unwrap();
        assert_eq!(card.kind, CardKind::Other);
        assert_eq!(card.open.app_url.as_deref(), Some("dalycinema://play/1?server=https%3A%2F%2Fcinema.example"));
        assert_eq!(serde_json::to_value(&card).unwrap()["webUrl"], "https://cinema.example/watch/1");
    }

    #[test]
    fn manifest_needs_only_the_basics() {
        let m: Manifest =
            serde_json::from_value(json!({"protocol": 1, "kind": "dalywave", "version": "1.0.0", "publicUrl": "https://wave.example"}))
                .unwrap();
        assert_eq!((m.kind, m.builds.len(), m.load, m.abilities.len()), (Kind::Wave, 0, None, 0));
    }
}
