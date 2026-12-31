//! DalyHub для приложений: подключён ли сервер, какой домашний компьютер у человека, привязка компьютера и вход
//! телевизора кодом Хаба. Токена моста у приложений нет — в Хаб за них ходит сервер.

use std::time::Duration;

use axum::{
    Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use dalyhub_protocol::{
    agent::{Ready, Register, Registered},
    tv,
};
use dalywave_protocol::{ErrorBody, auth::Platform};
use serde::{Deserialize, Serialize};
use serde_json::json;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    audit,
    auth::Principal,
    crypto::valid_pkce,
    dalyhub::{self, PATIENCE, Trouble, link::unreachable, people::no_hub, sub_of},
    devices,
    error::{AppError, AppResult, bad},
    extract::Json,
    oidc::OidcError,
    routes::auth::user_agent,
    session::{self, Method, NewSession},
    state::{AppState, ClientIp},
    users::{self, Intent, SignInError},
};

/// Экран приложения ждёт Хаб не дольше.
const WAIT: Duration = Duration::from_secs(1);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me/hub", get(mine))
        .route("/me/hub/computer", post(computer))
        .route("/auth/hub/code", post(code))
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MyHub {
    pub connected: bool,
    /// Как хозяин назвал дом
    #[schema(required = true)]
    pub name: Option<String>,
    #[schema(required = true)]
    pub url: Option<String>,
    /// Этот человек входит через Хаб
    pub account: bool,
    /// `sub` человека в Хабе: по нему приложение узнаёт, чей агент уже привязан на этом компьютере
    #[schema(required = true)]
    pub sub: Option<Uuid>,
    /// Домашний компьютер человека и общий; `null` — Хаб не ответил
    #[schema(required = true)]
    pub agent: Option<Ready>,
}

#[utoipa::path(
    get,
    path = "/api/me/hub",
    tag = "hub",
    operation_id = "my_hub",
    security(("session" = []), ("device" = [])),
    responses(
        (status = 200, description = "Подключён ли сервер к DalyHub, вход человека и его домашний компьютер", body = MyHub),
        (status = 401, description = "Нет сессии", body = ErrorBody),
    ),
)]
pub async fn mine(State(st): State<AppState>, principal: Principal) -> AppResult<Json<MyHub>> {
    let Some(link) = st.home.link() else {
        return Ok(Json(MyHub {
            connected: false,
            name: None,
            url: None,
            account: false,
            sub: None,
            agent: None,
        }));
    };
    let sub = sub_of(&st.db, &link, principal.user.id).await?;
    // Имя чужого компьютера — не для гостя демо и не для того, кто ещё ждёт доступа
    let agent = if principal.demo || principal.roles.is_empty() {
        None
    } else {
        st.home.agent(sub, WAIT).await
    };
    Ok(Json(MyHub {
        connected: true,
        name: Some(link.name.clone()),
        url: Some(link.url.clone()),
        account: sub.is_some(),
        sub,
        agent,
    }))
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HubComputerRequest {
    /// Постоянный номер установки: повторная привязка обновит компьютер, а не добавит второй
    pub fingerprint: String,
    pub name: String,
    pub os: String,
}

#[derive(Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HubComputer {
    pub machine_id: Uuid,
    /// Токен агента; показывается один раз
    pub token: String,
    pub hub_url: String,
    pub tunnel_url: String,
    pub sub: Uuid,
}

#[utoipa::path(
    post,
    path = "/api/me/hub/computer",
    tag = "hub",
    operation_id = "bind_computer",
    security(("session" = []), ("device" = [])),
    request_body = HubComputerRequest,
    responses(
        (status = 201, description = "Компьютер привязан к человеку в DalyHub", body = HubComputer),
        (status = 400, description = "Хаб не принял имя или номер компьютера", body = ErrorBody),
        (status = 401, description = "Нет сессии", body = ErrorBody),
        (status = 409, description = "Сервер не подключён (`no_hub`) или человек входит не через Хаб (`no_hub_account`)", body = ErrorBody),
        (status = 502, description = "Хаб не отвечает (`hub_unreachable`)", body = ErrorBody),
    ),
)]
pub async fn computer(
    State(st): State<AppState>,
    principal: Principal,
    Json(body): Json<HubComputerRequest>,
) -> AppResult<(StatusCode, Json<HubComputer>)> {
    principal.not_demo()?;
    let link = st.home.link().ok_or_else(no_hub)?;
    let stranger = || AppError::Conflict {
        code: "no_hub_account",
        message: "домашний компьютер привязывается к аккаунту DalyHub: войдите через него".into(),
    };
    let sub = sub_of(&st.db, &link, principal.user.id)
        .await?
        .ok_or_else(stranger)?;
    let register = Register {
        fingerprint: body.fingerprint,
        name: body.name,
        os: body.os,
        sub: Some(sub),
    };
    let made: Registered = st
        .home
        .ask(
            &link,
            reqwest::Method::POST,
            "/api/bridge/agent/machines",
            &[],
            Some(json!(register)),
            PATIENCE,
        )
        .await
        .map_err(|e| match e {
            Trouble::Refused(400) => bad("нужны имя, система и постоянный номер компьютера"),
            // Хаб человека не знает или доступ у него уже забрали
            Trouble::Missing => stranger(),
            _ => unreachable(),
        })?;
    st.home.forget_agent();
    Ok((
        StatusCode::CREATED,
        Json(HubComputer {
            machine_id: made.machine_id,
            token: made.token,
            hub_url: made.hub_url,
            tunnel_url: made.tunnel_url,
            sub,
        }),
    ))
}

#[derive(Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HubCodeRequest {
    /// Код авторизации, который телевизор получил от Хаба
    pub code: String,
    pub code_verifier: String,
    /// Имя устройства в «Доступе»
    pub name: String,
    pub platform: Platform,
}

#[derive(Serialize, ToSchema)]
pub struct HubToken {
    /// `dwd_…`; показывается один раз
    pub token: String,
}

#[utoipa::path(
    post,
    path = "/api/auth/hub/code",
    tag = "auth",
    operation_id = "hub_code",
    request_body = HubCodeRequest,
    responses(
        (status = 200, description = "Токен устройства: телевизор вошёл кодом Хаба", body = HubToken),
        (status = 401, description = "Хаб не принял код, или доступа нет (`denied`)", body = ErrorBody),
        (status = 409, description = "Сервер не подключён к DalyHub (`no_hub`)", body = ErrorBody),
        (status = 429, description = "Слишком много попыток", body = ErrorBody),
        (status = 502, description = "Хаб не отвечает (`hub_unreachable`)", body = ErrorBody),
    ),
)]
pub async fn code(
    State(st): State<AppState>,
    ClientIp(ip): ClientIp,
    headers: HeaderMap,
    Json(body): Json<HubCodeRequest>,
) -> AppResult<Json<HubToken>> {
    if !st
        .limiter
        .check("hub-code", ip, 20, Duration::from_secs(60))
    {
        return Err(AppError::TooManyRequests);
    }
    let link = st.home.link().ok_or_else(no_hub)?;
    let oidc = st.provider_by_issuer(&link.issuer).ok_or_else(no_hub)?;
    let denied = || AppError::Refused {
        status: StatusCode::UNAUTHORIZED,
        code: "denied",
        message: "DalyHub не подтвердил вход".into(),
    };
    if !valid_pkce(&body.code_verifier) {
        return Err(denied());
    }
    // Не дозвались — не отказ: код ещё жив, и телевизор попробует его снова
    if let Err(e) = oidc.discovery().await {
        tracing::warn!(error = %e, "DalyHub discovery failed");
        return Err(unreachable());
    }
    let identity = oidc
        .exchange(&body.code, &body.code_verifier, tv::REDIRECT, None)
        .await
        .map_err(|e| {
            if let OidcError::Provider(e) = e {
                tracing::warn!(error = %e, "DalyHub TV code exchange failed");
            }
            denied()
        })?;
    let private = identity.private_session;
    let user = users::sign_in(&st, &oidc.config, identity, Intent::default())
        .await
        .map_err(|e| match e {
            SignInError::App(e) => e,
            SignInError::NotRegistered | SignInError::LinkedElsewhere => denied(),
        })?;
    if user.disabled {
        audit::record(
            &st.db,
            None,
            audit::SIGN_IN_DENIED,
            Some(user.id.to_string()),
            json!({ "via": "oidc", "reason": "disabled", "ip": ip.to_string() }),
        )
        .await?;
        return Err(denied());
    }
    dalyhub::signed_in(&st, &oidc.config.issuer, user.id, private).await;
    crate::friends::signed_in(&st, user.id);

    let name: String = body.name.trim().chars().take(64).collect();
    let name = if name.is_empty() {
        devices::default_name(body.platform).to_string()
    } else {
        name
    };
    let mut tx = st.db.begin().await?;
    let device = devices::create(&mut tx, user.id, &name, body.platform.as_str(), None).await?;
    let new = NewSession {
        user_id: user.id,
        device_id: Some(device.id),
        method: Method::Oidc,
        user_agent: user_agent(&headers),
        ip,
        guest: None,
    };
    let (session_id, token) = session::create(&mut tx, new).await?;
    audit::record(
        &mut *tx,
        Some(user.id),
        audit::SIGN_IN,
        Some(user.id.to_string()),
        json!({
            "via": "device",
            "sessionId": session_id,
            "deviceId": device.id,
            "platform": body.platform,
            "ip": ip.to_string(),
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(HubToken { token }))
}
