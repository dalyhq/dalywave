//! «Сообщить о проблеме»: приём от людей (любая роль) и список администратора. Что уходит наружу —
//! [`crate::problems`].

use std::time::Duration;

use anyhow::Context;
use axum::{
    Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
    routing::{get, post},
};
use base64::{Engine, prelude::BASE64_STANDARD};
use dalywave_protocol::{
    ErrorBody,
    problems::{NewFailure, NewProblem, Problem, ProblemList, ProblemStep, ProblemsQuery},
};
use serde_json::json;
use sqlx::types;
use uuid::Uuid;

use crate::{
    audit,
    auth::Principal,
    devices,
    error::{AppError, AppResult, bad},
    extract::{Json, Path, Query},
    images,
    problems::{self, Place},
    routes::settings,
    state::AppState,
};

const LONGEST: usize = 2000;
const PAGE: i64 = 200;
/// Снимок экрана в base64 вместе с текстом
const MAX_BODY: usize = 12 << 20;
const MINUTE: Duration = Duration::from_secs(60);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/problems",
            post(tell).layer(DefaultBodyLimit::max(MAX_BODY)),
        )
        .route("/errors", post(failed))
}

pub fn admin_routes() -> Router<AppState> {
    Router::new()
        .route("/problems", get(list))
        .route("/problems/{id}/shot", get(shot))
        .route("/problems/{id}/resolve", post(resolve))
}

/// Короткое слово из своих: всё, что на него не похоже, не берём, чтобы сюда не попал адрес с названием.
fn word(s: Option<String>, ok: fn(char) -> bool) -> Option<String> {
    s.map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 60 && s.chars().all(ok))
}

/// «Safari, iPhone» по User-Agent. Сам он длинный и выдаёт устройство точнее, чем нужно.
fn browser(headers: &HeaderMap) -> Option<String> {
    let ua = headers.get(header::USER_AGENT)?.to_str().ok()?;
    let find = |known: &[(&str, &'static str)]| {
        known.iter().find(|(k, _)| ua.contains(k)).map(|(_, v)| *v)
    };
    let name = find(&[
        ("Edg/", "Edge"),
        ("OPR/", "Opera"),
        ("YaBrowser", "Yandex Browser"),
        ("Firefox/", "Firefox"),
        ("FxiOS", "Firefox"),
        ("Chrome/", "Chrome"),
        ("CriOS", "Chrome"),
        ("Safari/", "Safari"),
    ]);
    let system = find(&[
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Android", "Android"),
        ("Mac OS X", "Mac"),
        ("Windows", "Windows"),
        ("Linux", "Linux"),
    ]);
    let both: Vec<_> = [name, system].into_iter().flatten().collect();
    (!both.is_empty()).then(|| both.join(", "))
}

/// Приложение, система и шаги — только то, что похоже на себя.
async fn place(
    st: &AppState,
    principal: &Principal,
    headers: &HeaderMap,
    screen: Option<String>,
    app: Option<String>,
    system: Option<String>,
    trail: Vec<ProblemStep>,
) -> AppResult<Place> {
    let device = match principal.device_id {
        Some(id) => devices::get(&st.db, id).await?,
        None => None,
    };
    let app = word(app, |c| c.is_ascii_alphanumeric() || ".-+ ()".contains(c));
    let (platform, app, system) = match device {
        Some(d) => (
            d.platform,
            app.or(d.app_version),
            word(system, |c| {
                c.is_ascii_alphanumeric() || " .,()-_".contains(c)
            }),
        ),
        None => ("web".into(), app, browser(headers)),
    };
    Ok(Place {
        screen: word(screen, |c| c.is_ascii_lowercase() || c == '-'),
        platform,
        app: app.unwrap_or_else(|| env!("CARGO_PKG_VERSION").into()),
        system,
        trail: problems::steps(trail),
    })
}

/// Снимок из base64 — в JPEG без метаданных.
async fn picture(raw: String) -> AppResult<Vec<u8>> {
    tokio::task::spawn_blocking(move || images::screenshot(&BASE64_STANDARD.decode(raw)?))
        .await
        .context("screenshot task")?
        .map_err(|_| bad("не получилось прочитать картинку"))
}

#[utoipa::path(
    post,
    path = "/api/problems",
    tag = "system",
    security(("session" = []), ("device" = [])),
    request_body = NewProblem,
    responses(
        (status = 204, description = "Принято: увидит администратор, а разработчикам уйдёт текст без личного"),
        (status = 400, description = "Текст пустой или длиннее 2000 знаков, снимок — не картинка", body = ErrorBody),
        (status = 403, description = "Демо-аккаунт (`demo_account`) или человек без ролей", body = ErrorBody),
        (status = 429, description = "Больше трёх сообщений в минуту", body = ErrorBody),
    ),
)]
pub async fn tell(
    State(st): State<AppState>,
    principal: Principal,
    headers: HeaderMap,
    Json(new): Json<NewProblem>,
) -> AppResult<StatusCode> {
    principal.not_demo()?;
    let text = new.text.trim();
    if text.is_empty() {
        return Err(bad("напишите, что случилось"));
    }
    if text.chars().count() > LONGEST {
        return Err(bad(format!("не больше {LONGEST} знаков")));
    }
    if !st.limiter.check_id("problem", principal.user.id, 3, MINUTE) {
        return Err(AppError::TooManyRequests);
    }
    let shot = match new.shot {
        Some(raw) => Some(picture(raw).await?),
        None => None,
    };
    let at = place(
        &st, &principal, &headers, new.screen, new.app, new.system, new.trail,
    )
    .await?;
    let leaves = problems::leaves(&st).await?
        && settings::of(&st.db, principal.user.id)
            .await?
            .share_problems;
    sqlx::query!(
        "INSERT INTO problems (user_id, text, outgoing, screen, platform, app, system, server, send_at, trail, shot)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, CASE WHEN $9::boolean THEN now() END, $10, $11)",
        principal.user.id,
        text,
        problems::outgoing(&st.db, text).await?,
        at.screen,
        at.platform,
        at.app,
        at.system,
        env!("CARGO_PKG_VERSION"),
        leaves,
        types::Json(at.trail) as _,
        shot,
    )
    .execute(&st.db)
    .await?;
    // Человек не ждёт чужой службы: не ушло сейчас — уйдёт позже
    tokio::spawn(async move {
        if let Err(e) = problems::send(&st).await {
            tracing::warn!(error = %e, "send problem reports");
        }
    });
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/api/errors",
    tag = "system",
    security(("session" = []), ("device" = [])),
    request_body = NewFailure,
    responses(
        (status = 204, description = "Принято. Отправка выключена администратором или человеком — ошибка забыта"),
        (status = 403, description = "Человек без ролей", body = ErrorBody),
        (status = 429, description = "Больше десяти ошибок в минуту", body = ErrorBody),
    ),
)]
pub async fn failed(
    State(st): State<AppState>,
    principal: Principal,
    headers: HeaderMap,
    Json(mut new): Json<NewFailure>,
) -> AppResult<StatusCode> {
    // Выключено — молчим, а не отказываем: приложение могло не узнать об этом вовремя
    let on = problems::errors(&st, &principal.roles, principal.demo).await?
        && settings::of(&st.db, principal.user.id)
            .await?
            .share_problems;
    if !on {
        return Ok(StatusCode::NO_CONTENT);
    }
    if !st.limiter.check_id("error", principal.user.id, 10, MINUTE) {
        return Err(AppError::TooManyRequests);
    }
    let at = place(
        &st,
        &principal,
        &headers,
        new.screen.take(),
        new.app.take(),
        new.system.take(),
        std::mem::take(&mut new.trail),
    )
    .await?;
    tokio::spawn(async move {
        let Some(dsn) = &st.config.problems else {
            return;
        };
        if let Err(e) = problems::failure(&st, dsn, new, at).await {
            tracing::warn!(error = %e, "send app error");
        }
    });
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/api/admin/problems/{id}/shot",
    tag = "admin",
    security(("session" = []), ("device" = [])),
    params(("id" = Uuid, Path, description = "id сообщения")),
    responses(
        (status = 200, description = "Снимок экрана", content_type = "image/jpeg", body = Vec<u8>),
        (status = 403, description = "Нет права admin", body = ErrorBody),
        (status = 404, description = "Нет такого сообщения или снимка", body = ErrorBody),
    ),
)]
pub async fn shot(
    State(st): State<AppState>,
    Path(id): Path<Uuid>,
) -> AppResult<impl IntoResponse> {
    let data = sqlx::query_scalar!("SELECT shot FROM problems WHERE id = $1", id)
        .fetch_optional(&st.db)
        .await?
        .flatten()
        .ok_or(AppError::NotFound)?;
    Ok((
        [
            (header::CONTENT_TYPE, "image/jpeg"),
            (header::CACHE_CONTROL, "private, max-age=3600"),
        ],
        data,
    ))
}

#[utoipa::path(
    get,
    path = "/api/admin/problems",
    tag = "admin",
    security(("session" = []), ("device" = [])),
    params(ProblemsQuery),
    responses(
        (status = 200, description = "Сообщения о проблемах: открытые, с `all=true` — и решённые", body = ProblemList),
        (status = 403, description = "Нет права admin", body = ErrorBody),
    ),
)]
pub async fn list(
    State(st): State<AppState>,
    Query(q): Query<ProblemsQuery>,
) -> AppResult<Json<ProblemList>> {
    let items = sqlx::query!(
        r#"SELECT p.id, p.user_id, u.name AS user_name, p.text, p.outgoing, p.screen, p.platform, p.app, p.system,
                  p.server, p.trail AS "trail: types::Json<Vec<ProblemStep>>", p.shot IS NOT NULL AS "shot!", p.created_at, p.sent_at, p.send_at IS NOT NULL AS "waiting!", p.resolved_at
           FROM problems p JOIN users u ON u.id = p.user_id
           WHERE $1 OR p.resolved_at IS NULL
           ORDER BY p.resolved_at IS NOT NULL, p.created_at DESC, p.id LIMIT $2"#,
        q.all,
        PAGE,
    )
    .fetch_all(&st.db)
    .await?
    .into_iter()
    .map(|p| Problem {
        id: p.id,
        user_id: p.user_id,
        user_name: p.user_name,
        text: p.text,
        outgoing: p.outgoing,
        screen: p.screen,
        platform: p.platform,
        app: p.app,
        system: p.system,
        server: p.server,
        trail: p.trail.0,
        shot: p.shot,
        created_at: p.created_at,
        sent_at: p.sent_at,
        waiting: p.waiting,
        resolved_at: p.resolved_at,
    })
    .collect();
    Ok(Json(ProblemList {
        items,
        repository: st.config.apps.repo.clone(),
    }))
}

#[utoipa::path(
    post,
    path = "/api/admin/problems/{id}/resolve",
    tag = "admin",
    security(("session" = []), ("device" = [])),
    params(("id" = Uuid, Path, description = "id сообщения")),
    responses(
        (status = 204, description = "Решено; повтор ничего не меняет"),
        (status = 403, description = "Нет права admin", body = ErrorBody),
        (status = 404, description = "Нет такого сообщения", body = ErrorBody),
    ),
)]
pub async fn resolve(
    State(st): State<AppState>,
    principal: Principal,
    Path(id): Path<Uuid>,
) -> AppResult<StatusCode> {
    let fresh = sqlx::query_scalar!(
        r#"UPDATE problems SET resolved_at = COALESCE(resolved_at, now()), resolved_by = COALESCE(resolved_by, $2)
           WHERE id = $1 RETURNING old.resolved_at IS NULL AS "fresh!""#,
        id,
        principal.user.id,
    )
    .fetch_optional(&st.db)
    .await?
    .ok_or(AppError::NotFound)?;
    if fresh {
        audit::record(
            &st.db,
            Some(principal.user.id),
            audit::PROBLEM_RESOLVED,
            Some(id.to_string()),
            json!({}),
        )
        .await?;
    }
    Ok(StatusCode::NO_CONTENT)
}
