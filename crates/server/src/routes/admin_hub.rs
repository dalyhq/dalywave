//! Админка → «DalyHub»: подключить по коду, перенести людей с прежнего центра входа, отключить.

use std::time::Duration;

use axum::{
    Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use dalyhub_protocol::agent::Ready;
use dalywave_protocol::ErrorBody;
use futures_util::future::join_all;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::{
    auth::Principal,
    dalyhub::{
        Source, Talk,
        link::{self, Ask},
        people,
    },
    error::AppResult,
    extract::{Json, Query},
    state::AppState,
};

/// Страница админки дольше не ждёт: чего Хаб не успел сказать, того на ней нет.
const WAIT: Duration = Duration::from_secs(3);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/hub", get(status).delete(unpair))
        .route("/hub/pair", post(pair))
        .route("/hub/move", post(relocate))
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HubStatus {
    pub connected: bool,
    /// `env` — задано в окружении, `code` — подключён по коду
    #[schema(required = true)]
    pub source: Option<Source>,
    #[schema(required = true)]
    pub hub: Option<HubInfo>,
    /// Прежние центры входа, у которых здесь остались люди
    pub former: Vec<HubFormer>,
    /// Кого уже перевели
    pub moved: Vec<HubMoved>,
    /// Домашний компьютер для сервера; `null` — Хаб не ответил
    #[schema(required = true)]
    pub agent: Option<Ready>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HubInfo {
    pub name: String,
    pub url: String,
    #[schema(required = true)]
    pub paired_at: Option<DateTime<Utc>>,
    /// Последний удачный разговор в любую сторону
    #[schema(required = true)]
    pub last_seen_at: Option<DateTime<Utc>>,
    pub state: Talk,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HubFormer {
    pub issuer: String,
    pub people: i64,
    /// Скольких из них Хаб уже знает; `null` — не ответил или ещё не умеет
    #[schema(required = true)]
    pub known: Option<i64>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HubMoved {
    pub issuer: String,
    pub people: i64,
    pub at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HubPairRequest {
    /// Адрес DalyHub
    pub url: String,
    /// `PAIR-XXXX-XXXX`
    pub code: String,
    /// Адрес этого сервера для Хаба, если он не публичный: соседний контейнер, домашняя сеть
    #[serde(default)]
    pub internal_url: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct HubMoveRequest {
    /// Прежний issuer из `former`
    pub from: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct HubMoveResult {
    pub moved: i64,
    /// Кого Хаб не знает: остались на прежнем входе
    pub left: i64,
    /// У кого здесь уже есть второй аккаунт из Хаба: не тронуты
    pub conflicts: i64,
}

#[derive(Debug, Default, Deserialize, IntoParams)]
#[serde(rename_all = "camelCase", default)]
#[into_params(parameter_in = Query)]
pub struct HubUnpairQuery {
    /// Вернуть переведённых людей на прежний вход
    pub move_back: bool,
}

async fn view(st: &AppState) -> AppResult<HubStatus> {
    let moved = people::moved(&st.db)
        .await?
        .into_iter()
        .map(|m| HubMoved {
            issuer: m.issuer,
            people: m.people,
            at: m.at,
        })
        .collect();
    let Some(link) = st.home.link() else {
        return Ok(HubStatus {
            connected: false,
            source: None,
            hub: None,
            former: Vec::new(),
            moved,
            agent: None,
        });
    };
    let former = people::former(&st.db, &link).await?;
    let asked = former
        .iter()
        .map(|f| people::known_count(st, &link, f, WAIT));
    let (known, agent) = tokio::join!(join_all(asked), st.home.agent(None, WAIT));
    // Состояние — после разговора: страница показывает, чем он кончился
    let (state, last_seen_at) = st.home.talk();
    Ok(HubStatus {
        connected: true,
        source: Some(link.source),
        hub: Some(HubInfo {
            name: link.name.clone(),
            url: link.url.clone(),
            paired_at: link.paired_at,
            last_seen_at,
            state,
        }),
        former: former
            .iter()
            .zip(known)
            .map(|(f, known)| HubFormer {
                issuer: f.issuer.clone(),
                people: f.people,
                known,
            })
            .collect(),
        moved,
        agent,
    })
}

#[utoipa::path(
    get,
    path = "/api/admin/hub",
    tag = "admin",
    operation_id = "hub_status",
    security(("session" = []), ("device" = [])),
    responses(
        (status = 200, description = "Подключение к DalyHub, люди прежних центров входа и домашний компьютер", body = HubStatus),
        (status = 403, description = "Нет права admin", body = ErrorBody),
    ),
)]
pub async fn status(State(st): State<AppState>) -> AppResult<Json<HubStatus>> {
    Ok(Json(view(&st).await?))
}

#[utoipa::path(
    post,
    path = "/api/admin/hub/pair",
    tag = "admin",
    operation_id = "hub_pair",
    security(("session" = []), ("device" = [])),
    request_body = HubPairRequest,
    responses(
        (status = 200, description = "Подключено; прежнее подключение по коду заменено", body = HubStatus),
        (status = 400, description = "Адрес не подходит (`bad_url`) или Хаб не принял код (`bad_code`)", body = ErrorBody),
        (status = 403, description = "Нет права admin", body = ErrorBody),
        (status = 409, description = "Подключение задано в окружении (`hub_by_env`)", body = ErrorBody),
        (status = 502, description = "Хаб не отвечает (`hub_unreachable`)", body = ErrorBody),
    ),
)]
pub async fn pair(
    State(st): State<AppState>,
    principal: Principal,
    Json(body): Json<HubPairRequest>,
) -> AppResult<Json<HubStatus>> {
    let ask = Ask {
        url: body.url,
        code: body.code,
        internal_url: body.internal_url,
    };
    link::pair(&st, ask, Some(principal.user.id)).await?;
    Ok(Json(view(&st).await?))
}

#[utoipa::path(
    post,
    path = "/api/admin/hub/move",
    tag = "admin",
    operation_id = "hub_move",
    security(("session" = []), ("device" = [])),
    request_body = HubMoveRequest,
    responses(
        (status = 200, description = "Сколько переведено, осталось и пропущено", body = HubMoveResult),
        (status = 403, description = "Нет права admin", body = ErrorBody),
        (status = 409, description = "Сервер не подключён (`no_hub`) или Хаб ещё не умеет переносить людей (`hub_too_old`)", body = ErrorBody),
        (status = 502, description = "Хаб не отвечает (`hub_unreachable`)", body = ErrorBody),
    ),
)]
pub async fn relocate(
    State(st): State<AppState>,
    principal: Principal,
    Json(body): Json<HubMoveRequest>,
) -> AppResult<Json<HubMoveResult>> {
    let done = people::relocate(&st, &body.from, Some(principal.user.id)).await?;
    Ok(Json(HubMoveResult {
        moved: done.moved,
        left: done.left,
        conflicts: done.conflicts,
    }))
}

#[utoipa::path(
    delete,
    path = "/api/admin/hub",
    tag = "admin",
    operation_id = "hub_unpair",
    security(("session" = []), ("device" = [])),
    params(HubUnpairQuery),
    responses(
        (status = 204, description = "Подключение забыто"),
        (status = 403, description = "Нет права admin", body = ErrorBody),
        (status = 409, description = "Подключение задано в окружении (`hub_by_env`)", body = ErrorBody),
    ),
)]
pub async fn unpair(
    State(st): State<AppState>,
    principal: Principal,
    Query(q): Query<HubUnpairQuery>,
) -> AppResult<StatusCode> {
    link::unpair(&st, q.move_back, Some(principal.user.id)).await?;
    Ok(StatusCode::NO_CONTENT)
}
