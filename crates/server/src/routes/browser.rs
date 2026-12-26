//! Приложение открывает окно браузера от имени вошедшего человека.
//!
//! Токен устройства в адрес не кладём: приложение меняет его на одноразовый билет и открывает
//! `/api/auth/ticket?t=…`. Билет ведёт либо к провайдеру входа (доступ к друзьям, привязка входа — без
//! новой сессии), либо на страницу сайта уже со входом (админка). Живёт две минуты, в памяти процесса:
//! после перезапуска приложение просто попросит новый.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{extract::State, http::HeaderMap, response::Response};
use axum_extra::extract::cookie::{CookieJar, PrivateCookieJar};
use dalywave_protocol::{
    ErrorBody,
    auth::{BrowserTicket, ConnectPurpose, ConnectRequest, OpenSiteRequest, SessionKind},
};
use serde::Deserialize;
use utoipa::IntoParams;
use uuid::Uuid;

use super::auth::{self as sign_in, Back, Begin, Fail, app_redirect_allowed, found, local_path};
use crate::{
    auth::{self, Principal},
    crypto::{random_token, sha256},
    error::{AppError, AppResult, bad},
    extract::{Json, Path, Query},
    session::{Method, SESSION_COOKIE},
    state::{AppState, ClientIp},
};

const TICKET_TTL: Duration = Duration::from_secs(120);

#[derive(Clone)]
enum Goal {
    Provider { id: String, back: Back },
    Site { next: String },
}

struct Ticket {
    user: Uuid,
    goal: Goal,
    until: Instant,
}

/// Выданные билеты: ключ — отпечаток, сам билет знает только приложение.
#[derive(Default)]
pub struct Tickets(Mutex<HashMap<[u8; 32], Ticket>>);

impl Tickets {
    fn issue(&self, user: Uuid, goal: Goal) -> AppResult<BrowserTicket> {
        let token = random_token()?;
        let now = Instant::now();
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|_, t| t.until > now);
        let until = now + TICKET_TTL;
        all.insert(sha256(&token), Ticket { user, goal, until });
        Ok(BrowserTicket {
            url: format!("/api/auth/ticket?t={token}"),
        })
    }

    fn take(&self, token: &str) -> Option<(Uuid, Goal)> {
        let mut all = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let t = all.remove(&sha256(token))?;
        (t.until > Instant::now()).then_some((t.user, t.goal))
    }
}

/// Этот вход — человека `user`.
pub(crate) async fn owns_identity(
    st: &AppState,
    user: Uuid,
    issuer: &str,
    subject: &str,
) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM user_identities WHERE user_id = $1 AND issuer = $2 AND subject = $3) AS "own!""#,
        user,
        issuer,
        subject,
    )
    .fetch_one(&st.db)
    .await
}

#[utoipa::path(
    post,
    path = "/api/auth/oidc/{provider}/connect",
    tag = "auth",
    params(("provider" = String, Path, description = "id провайдера из `/api/auth/providers`")),
    request_body = ConnectRequest,
    security(("device" = [])),
    responses(
        (status = 200, description = "Адрес для окна браузера. Итог — на `redirectUri`: `connected=1` или \
                                      `error=cancelled|expired|other_account|linked_elsewhere|provider`", body = BrowserTicket),
        (status = 400, description = "Недопустимый `redirectUri`", body = ErrorBody),
        (status = 401, description = "Нет сессии", body = ErrorBody),
        (status = 403, description = "Общий аккаунт демо (`demo_account`)", body = ErrorBody),
        (status = 404, description = "Нет такого провайдера", body = ErrorBody),
    ),
)]
pub async fn connect(
    State(st): State<AppState>,
    principal: Principal,
    Path(provider): Path<String>,
    Json(body): Json<ConnectRequest>,
) -> AppResult<Json<BrowserTicket>> {
    principal.not_demo()?;
    let provider = st.provider(&provider).ok_or(AppError::NotFound)?;
    if !app_redirect_allowed(&body.redirect_uri) {
        return Err(bad("redirectUri не разрешён"));
    }
    let goal = Goal::Provider {
        id: provider.id().to_string(),
        back: Back {
            redirect_uri: body.redirect_uri,
            state: body.state.filter(|s| s.len() <= 512),
            friends: body.purpose == ConnectPurpose::Friends,
        },
    };
    st.tickets.issue(principal.user.id, goal).map(Json)
}

#[utoipa::path(
    post,
    path = "/api/auth/site",
    tag = "auth",
    request_body = OpenSiteRequest,
    security(("device" = [])),
    responses(
        (status = 200, description = "Адрес для браузера: страница сайта откроется уже со входом", body = BrowserTicket),
        (status = 400, description = "`next` — не путь на этом сайте", body = ErrorBody),
        (status = 401, description = "Нет сессии приложения", body = ErrorBody),
        (status = 403, description = "Общий аккаунт демо (`demo_account`)", body = ErrorBody),
    ),
)]
pub async fn open_site(
    State(st): State<AppState>,
    principal: Principal,
    Json(body): Json<OpenSiteRequest>,
) -> AppResult<Json<BrowserTicket>> {
    principal.not_demo()?;
    // Сайту билет не нужен: он и так со входом
    if principal.kind != SessionKind::Device {
        return Err(AppError::Unauthorized);
    }
    let next = local_path(&body.next)
        .ok_or_else(|| bad("next должен быть путём на этом сайте, например /admin"))?
        .to_string();
    st.tickets
        .issue(principal.user.id, Goal::Site { next })
        .map(Json)
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TicketQuery {
    /// Одноразовый билет
    pub t: String,
}

#[utoipa::path(
    get,
    path = "/api/auth/ticket",
    tag = "auth",
    params(TicketQuery),
    responses((status = 302, description = "К провайдеру или на страницу сайта; истёкший билет — `/login?error=expired`")),
)]
pub async fn enter(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    jar: PrivateCookieJar,
    sessions: CookieJar,
    Query(q): Query<TicketQuery>,
) -> AppResult<(PrivateCookieJar, CookieJar, Response)> {
    let Some((user, goal)) = st.tickets.take(&q.t) else {
        let to = st.config.login_error(Fail::Expired.code(), "/");
        return Ok((jar, sessions, found(&to)));
    };
    match goal {
        Goal::Provider { id, back } => {
            let provider = st.provider(&id).cloned().ok_or(AppError::NotFound)?;
            let intent = Begin {
                next: "/".into(),
                link: Some(user),
                back: Some(back),
                ..Begin::default()
            };
            let (jar, response) = sign_in::begin(&st, jar, provider, intent).await?;
            Ok((jar, sessions, response))
        }
        Goal::Site { next } => {
            // В этом браузере уже вошёл тот же человек — вторая сессия ни к чему
            let here = sessions.get(SESSION_COOKIE).is_some()
                && auth::authenticate(&st, &headers)
                    .await?
                    .is_some_and(|p| p.user.id == user);
            let sessions = if here {
                sessions
            } else {
                sign_in::open_web_session(&st, sessions, &headers, ip, user, Method::Oidc)
                    .await?
                    .0
            };
            Ok((jar, sessions, found(&st.config.page(&next))))
        }
    }
}
