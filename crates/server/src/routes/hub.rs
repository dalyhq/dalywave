//! Мост DalyHub: `/api/hub/v1/*`. Хаб приходит с токеном моста и спрашивает о человеке по его `sub`; без подключения
//! или с чужим токеном — 401. Незнакомый `sub` — пустой ответ: человек мог ещё не заходить.

use std::sync::Arc;

use axum::{
    Router,
    extract::{FromRequestParts, State},
    http::{HeaderMap, StatusCode, request::Parts},
    routing::{get, post},
};
use dalyhub_protocol::{
    bridge::{Feed, Hit, Items, Manifest, Person, Room, Soundtrack},
    music::{Shelf, Song, Sound},
};
use dalywave_protocol::ErrorBody;
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use crate::{
    auth::bearer,
    crypto::secrets_match,
    dalyhub::{self, Link, manifest, music, ost, people, shelf, words::Lang},
    error::{AppError, AppResult},
    extract::{Json, Query},
    state::AppState,
};

const SEARCH: usize = 6;
const MAX_SEARCH: usize = 20;
const SONGS: usize = 30;
const MAX_SONGS: usize = 50;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/hub/v1/manifest", get(manifest_of))
        .route("/hub/v1/feed", get(feed))
        .route("/hub/v1/rooms", get(rooms))
        .route("/hub/v1/search", get(search))
        .route("/hub/v1/people", post(person))
        .route("/hub/v1/ost-lookup", get(ost_lookup))
        .route("/hub/v1/music", get(self::music))
        .route("/hub/v1/music/list", get(music_list))
        .route("/hub/v1/music/song", get(music_song))
}

/// Запрос пришёл от подключённого Хаба. Токен сравнивается за постоянное время.
pub fn from_hub(st: &AppState, headers: &HeaderMap) -> Option<Arc<Link>> {
    let link = st.home.link()?;
    let token = bearer(headers)?;
    secrets_match(token, link.token()).then(|| {
        st.home.heard();
        link
    })
}

pub struct Bridge(Arc<Link>);

impl FromRequestParts<AppState> for Bridge {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        from_hub(st, &parts.headers)
            .map(Self)
            .ok_or(AppError::Unauthorized)
    }
}

/// О ком спрашивает Хаб и на каком языке отвечать.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[serde(default)]
#[into_params(parameter_in = Query)]
pub struct Whose {
    /// `sub` человека в Хабе
    pub sub: Option<Uuid>,
    /// `ru`, `uk` или `en`
    pub lang: Option<String>,
}

impl Whose {
    fn lang(&self) -> Lang {
        Lang::parse(self.lang.as_deref())
    }

    /// Человек с доступом: без ролей он видит «ждём доступа», и Хабу показать о нём нечего.
    async fn user(&self, st: &AppState, link: &Link) -> AppResult<Option<Uuid>> {
        let Some(sub) = self.sub else {
            return Ok(None);
        };
        let Some(user) = dalyhub::user_of(&st.db, link, sub).await? else {
            return Ok(None);
        };
        Ok(crate::social::person(&st.db, user).await?.map(|p| p.id))
    }
}

#[utoipa::path(
    get,
    path = "/api/hub/v1/manifest",
    tag = "hub",
    operation_id = "bridge_manifest",
    security(("bridge" = [])),
    params(Whose),
    responses(
        (status = 200, description = "Версия, адрес, приложения, здоровье, диски и нагрузка (`Manifest` моста)"),
        (status = 401, description = "Сервер не подключён к DalyHub или токен чужой", body = ErrorBody),
    ),
)]
pub async fn manifest_of(
    State(st): State<AppState>,
    _: Bridge,
    Query(q): Query<Whose>,
) -> Json<Manifest> {
    Json(manifest::current(&st, q.lang()).await)
}

#[utoipa::path(
    get,
    path = "/api/hub/v1/feed",
    tag = "hub",
    operation_id = "bridge_feed",
    security(("bridge" = [])),
    params(Whose),
    responses(
        (status = 200, description = "До четырёх карточек «Продолжить» и строка новостей (`Feed` моста)"),
        (status = 401, description = "Сервер не подключён к DalyHub или токен чужой", body = ErrorBody),
    ),
)]
pub async fn feed(
    State(st): State<AppState>,
    Bridge(link): Bridge,
    Query(q): Query<Whose>,
) -> AppResult<Json<Feed>> {
    Ok(Json(match q.user(&st, &link).await? {
        Some(user) => shelf::feed(&st, user, q.lang()).await?,
        None => Feed::default(),
    }))
}

#[utoipa::path(
    get,
    path = "/api/hub/v1/rooms",
    tag = "hub",
    operation_id = "bridge_rooms",
    security(("bridge" = [])),
    params(Whose),
    responses(
        (status = 200, description = "«Слушать вместе» самого человека и его друзей (`Items<Room>` моста)"),
        (status = 401, description = "Сервер не подключён к DalyHub или токен чужой", body = ErrorBody),
    ),
)]
pub async fn rooms(
    State(st): State<AppState>,
    Bridge(link): Bridge,
    Query(q): Query<Whose>,
) -> AppResult<Json<Items<Room>>> {
    let items = match q.user(&st, &link).await? {
        Some(user) => shelf::rooms(&st, &link, user, q.lang()).await?,
        None => Vec::new(),
    };
    Ok(Json(Items { items }))
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[serde(default)]
#[into_params(parameter_in = Query)]
pub struct BridgeSearch {
    pub q: String,
    /// `sub` человека в Хабе
    pub sub: Option<Uuid>,
    /// Сколько находок: по умолчанию 6, не больше 20
    pub limit: Option<usize>,
}

#[utoipa::path(
    get,
    path = "/api/hub/v1/search",
    tag = "hub",
    operation_id = "bridge_search",
    security(("bridge" = [])),
    params(BridgeSearch),
    responses(
        (status = 200, description = "Треки, альбомы и артисты библиотеки (`Items<Hit>` моста)"),
        (status = 401, description = "Сервер не подключён к DalyHub или токен чужой", body = ErrorBody),
    ),
)]
pub async fn search(
    State(st): State<AppState>,
    Bridge(link): Bridge,
    Query(q): Query<BridgeSearch>,
) -> AppResult<Json<Items<Hit>>> {
    let text: String = q.q.trim().chars().take(200).collect();
    let limit = q.limit.unwrap_or(SEARCH).clamp(1, MAX_SEARCH);
    let whose = Whose {
        sub: q.sub,
        lang: None,
    };
    let items = match whose.user(&st, &link).await? {
        Some(user) if !text.is_empty() => shelf::search(&st, user, &text, limit).await?,
        _ => Vec::new(),
    };
    Ok(Json(Items { items }))
}

#[utoipa::path(
    post,
    path = "/api/hub/v1/people",
    tag = "hub",
    operation_id = "bridge_people",
    security(("bridge" = [])),
    responses(
        (status = 204, description = "Доступ, право администратора и приватная сессия применены (`Person` моста)"),
        (status = 401, description = "Сервер не подключён к DalyHub или токен чужой", body = ErrorBody),
    ),
)]
pub async fn person(
    State(st): State<AppState>,
    Bridge(link): Bridge,
    Json(p): Json<Person>,
) -> AppResult<StatusCode> {
    people::apply(&st, &link, &p).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// О каком фильме речь. Номера в чужих каталогах (`imdbId` и другие) приходят тоже, но в музыке их нет.
#[derive(Debug, Default, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase", default)]
#[into_params(parameter_in = Query)]
pub struct OstQuery {
    pub title: Option<String>,
    pub original_title: Option<String>,
    pub year: Option<String>,
    pub composer: Option<String>,
    /// Связку выбрал администратор Хаба: вернуть именно этот альбом
    pub album_id: Option<String>,
}

#[utoipa::path(
    get,
    path = "/api/hub/v1/ost-lookup",
    tag = "hub",
    operation_id = "bridge_ost_lookup",
    security(("bridge" = [])),
    params(OstQuery),
    responses(
        (status = 200, description = "Альбом или плейлист с музыкой к фильму и уверенность 0…1 (`Soundtrack` моста) или `null`"),
        (status = 401, description = "Сервер не подключён к DalyHub или токен чужой", body = ErrorBody),
    ),
)]
pub async fn ost_lookup(
    State(st): State<AppState>,
    Bridge(link): Bridge,
    Query(q): Query<OstQuery>,
) -> AppResult<Json<Option<Soundtrack>>> {
    if let Some(id) = q.album_id.as_deref().filter(|id| !id.is_empty()) {
        return Ok(Json(match id.parse() {
            Ok(id) => ost::exact(&st, id).await?,
            Err(_) => None,
        }));
    }
    let film = ost::Film {
        title: q.title.unwrap_or_default(),
        original_title: q.original_title,
        // Кривой год — не повод отказать: ищем без него
        year: q.year.and_then(|y| y.trim().parse().ok()),
        composer: q.composer,
    };
    Ok(Json(ost::find(&st, &link, &film).await?))
}

#[utoipa::path(
    get,
    path = "/api/hub/v1/music",
    tag = "hub",
    operation_id = "bridge_music",
    security(("bridge" = [])),
    params(BridgeSearch),
    responses(
        (status = 200, description = "Песни и списки человека для других сервисов: без `q` — любимое и плейлисты, с `q` — найденное (`Shelf` моста)"),
        (status = 401, description = "Сервер не подключён к DalyHub или токен чужой", body = ErrorBody),
    ),
)]
pub async fn music(
    State(st): State<AppState>,
    Bridge(link): Bridge,
    Query(q): Query<BridgeSearch>,
) -> AppResult<Json<Shelf>> {
    let text: String = q.q.trim().chars().take(200).collect();
    let limit = q.limit.unwrap_or(SONGS).clamp(1, MAX_SONGS);
    Ok(Json(match whose(q.sub).user(&st, &link).await? {
        None => Shelf::default(),
        Some(user) if text.is_empty() => music::offer(&st, user, limit).await?,
        Some(user) => music::search(&st, user, &text, limit).await?,
    }))
}

fn whose(sub: Option<Uuid>) -> Whose {
    Whose { sub, lang: None }
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[serde(default)]
#[into_params(parameter_in = Query)]
pub struct MusicQuery {
    /// `sub` человека в Хабе
    pub sub: Option<Uuid>,
    /// Номер списка или песни из `/api/hub/v1/music`
    pub id: String,
    /// Плеер без Opus (iPhone, iPad, Mac, Safari)
    pub aac: bool,
}

#[utoipa::path(
    get,
    path = "/api/hub/v1/music/list",
    tag = "hub",
    operation_id = "bridge_music_list",
    security(("bridge" = [])),
    params(MusicQuery),
    responses(
        (status = 200, description = "Песни списка по порядку, до 200 (`Items<Song>` моста)"),
        (status = 401, description = "Сервер не подключён к DalyHub или токен чужой", body = ErrorBody),
    ),
)]
pub async fn music_list(
    State(st): State<AppState>,
    Bridge(link): Bridge,
    Query(q): Query<MusicQuery>,
) -> AppResult<Json<Items<Song>>> {
    let items = match whose(q.sub).user(&st, &link).await? {
        Some(user) => music::list(&st, user, &q.id).await?,
        None => Vec::new(),
    };
    Ok(Json(Items { items }))
}

#[utoipa::path(
    get,
    path = "/api/hub/v1/music/song",
    tag = "hub",
    operation_id = "bridge_music_song",
    security(("bridge" = [])),
    params(MusicQuery),
    responses(
        (status = 200, description = "Временная ссылка на звук, «подождите» или «нет такой песни» (`Sound` моста)"),
        (status = 401, description = "Сервер не подключён к DalyHub или токен чужой", body = ErrorBody),
    ),
)]
pub async fn music_song(
    State(st): State<AppState>,
    Bridge(link): Bridge,
    Query(q): Query<MusicQuery>,
) -> AppResult<Json<Sound>> {
    Ok(Json(match whose(q.sub).user(&st, &link).await? {
        Some(user) => music::sound(&st, user, &q.id, q.aac).await?,
        None => Sound::Unavailable,
    }))
}
