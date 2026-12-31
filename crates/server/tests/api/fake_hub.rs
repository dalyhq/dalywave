//! Подставной DalyHub: вход, как у настоящего, и та часть моста, которой пользуется DalyWave. Коды ошибок и вид
//! ответов — как в `crates/server/src/{services,bridge,agent}.rs` DalyHub.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json, Router,
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{Next, from_fn_with_state},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use dalyhub_protocol::pair;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    common::{Auth, PUBLIC_URL, TestApp},
    mock::{CLIENT_ID, CLIENT_SECRET, MockOptions, MockProvider, Person},
};

pub const TOKEN: &str = "dhb_test-bridge-token";
pub const CODE: &str = "PAIR-7KQM-4X9T";
pub const HOME: &str = "Дом у реки";

#[derive(Default)]
pub struct Inner {
    issuer: String,
    /// Что пришло: путь и тело, по порядку
    pub calls: Vec<(String, Value)>,
    /// Кого Хаб знает
    pub known: HashSet<Uuid>,
    /// Хаб постарше: `people/known` ещё нет
    pub old: bool,
    /// Мост отвечает этим вместо обычного
    pub broken: Option<StatusCode>,
    /// Компьютер привязать не даёт: у человека нет доступа
    pub no_access: bool,
}

#[derive(Clone)]
pub struct FakeHub {
    pub url: String,
    pub provider: MockProvider,
    pub inner: Arc<Mutex<Inner>>,
}

type Shared = State<Arc<Mutex<Inner>>>;

fn error(status: StatusCode, code: &str) -> Response {
    (
        status,
        Json(json!({ "error": { "code": code, "message": "" } })),
    )
        .into_response()
}

async fn paired(State(s): Shared, Json(body): Json<Value>) -> Response {
    let mut s = s.lock().unwrap();
    s.calls.push((pair::PATH.into(), body.clone()));
    if body["code"] != CODE {
        return error(StatusCode::BAD_REQUEST, "bad_code");
    }
    if body["manifest"]["kind"] != "dalywave" {
        return error(StatusCode::BAD_REQUEST, "other_kind");
    }
    let public = body["manifest"]["publicUrl"].as_str().unwrap_or_default();
    let ours = |u: &Value| u.as_str().is_some_and(|u| u.starts_with(public));
    if !body["redirectUris"]
        .as_array()
        .is_some_and(|u| u.iter().all(ours))
    {
        return error(StatusCode::BAD_REQUEST, "bad_redirect");
    }
    Json(json!({
        "serviceId": Uuid::from_u128(500),
        "hubName": HOME,
        "hubUrl": s.issuer,
        "oidcIssuer": s.issuer,
        "oidcClientId": CLIENT_ID,
        "oidcClientSecret": CLIENT_SECRET,
        "friendsEndpoint": format!("{}/oauth/friends", s.issuer),
        "bridgeToken": TOKEN,
    }))
    .into_response()
}

async fn guard(State(s): Shared, headers: HeaderMap, req: Request, next: Next) -> Response {
    let broken = s.lock().unwrap().broken;
    if let Some(status) = broken {
        return error(status, "broken");
    }
    if headers.get(header::AUTHORIZATION).map(|h| h.as_bytes())
        != Some(format!("Bearer {TOKEN}").as_bytes())
    {
        return error(StatusCode::UNAUTHORIZED, "unauthorized");
    }
    next.run(req).await
}

async fn known(State(s): Shared, Json(body): Json<Value>) -> Response {
    let mut s = s.lock().unwrap();
    s.calls.push(("people/known".into(), body.clone()));
    if s.old {
        return error(StatusCode::NOT_FOUND, "not_found");
    }
    let subs: Vec<Value> = body["subs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| s.known.contains(&v.as_str().unwrap().parse().unwrap()))
        .cloned()
        .collect();
    Json(json!({ "subs": subs })).into_response()
}

fn ready(sub: Option<&str>) -> Value {
    json!({
        "own": sub.map(|_| json!({ "name": "Ноутбук Анны", "online": true, "homeNetwork": false })),
        "shared": { "name": "Мини-сервер", "online": true, "homeNetwork": true },
    })
}

async fn agent_status(
    State(s): Shared,
    axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Json<Value> {
    s.lock()
        .unwrap()
        .calls
        .push(("agent/status".into(), json!(q)));
    Json(ready(q.get("sub").map(String::as_str)))
}

async fn machines(State(s): Shared, Json(body): Json<Value>) -> Response {
    let mut s = s.lock().unwrap();
    s.calls.push(("agent/machines".into(), body.clone()));
    if s.no_access {
        return error(StatusCode::NOT_FOUND, "not_found");
    }
    if body["fingerprint"].as_str().unwrap_or_default().len() < 8 {
        return error(StatusCode::BAD_REQUEST, "bad_machine");
    }
    Json(json!({
        "machineId": Uuid::from_u128(700),
        "token": "dham_test",
        "hubUrl": s.issuer,
        "tunnelUrl": format!("{}/api/agent/tunnel", s.issuer),
    }))
    .into_response()
}

async fn told(State(s): Shared, uri: axum::http::Uri, Json(body): Json<Value>) -> StatusCode {
    let path = uri.path().trim_start_matches("/api/bridge/").to_string();
    s.lock().unwrap().calls.push((path, body));
    StatusCode::NO_CONTENT
}

impl FakeHub {
    pub async fn start() -> Self {
        let inner = Arc::new(Mutex::new(Inner::default()));
        let bridge = Router::new()
            .route("/api/bridge/people/known", post(known))
            .route("/api/bridge/agent/status", get(agent_status))
            .route("/api/bridge/agent/machines", post(machines))
            .route("/api/bridge/presence", post(told))
            .route("/api/bridge/notify", post(told))
            .route("/api/bridge/changed", post(told))
            .route("/api/bridge/private", post(told))
            .route("/api/bridge/address", post(told))
            .route_layer(from_fn_with_state(inner.clone(), guard))
            .route(pair::PATH, post(paired))
            .with_state(inner.clone());
        let provider = MockProvider::start_beside(MockOptions::default(), bridge).await;
        inner.lock().unwrap().issuer = provider.issuer.clone();
        Self {
            url: provider.issuer.clone(),
            provider,
            inner,
        }
    }

    pub fn set(&self, f: impl FnOnce(&mut Inner)) {
        f(&mut self.inner.lock().unwrap());
    }

    pub fn knows(&self, subs: &[Uuid]) {
        self.set(|s| s.known.extend(subs));
    }

    /// Все сообщения по этому пути.
    pub fn heard(&self, path: &str) -> Vec<Value> {
        self.inner
            .lock()
            .unwrap()
            .calls
            .iter()
            .filter(|(p, _)| p == path)
            .map(|(_, b)| b.clone())
            .collect()
    }

    /// Ждёт, пока сообщений по пути станет столько.
    pub async fn wait(&self, path: &str, n: usize) -> Vec<Value> {
        for _ in 0..200 {
            let got = self.heard(path);
            if got.len() >= n {
                return got;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{path}: ждали {n}, пришло {:?}", self.heard(path));
    }

    /// Подключает сервер по коду, как администратор на странице «DalyHub».
    pub async fn pair(&self, app: &TestApp, admin: &Auth) {
        let res = app
            .post(
                "/api/admin/hub/pair",
                json!({ "url": self.url, "code": CODE }),
                admin,
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
        assert_eq!(res.body["connected"], true);
    }

    /// Вход через Хаб; роль выдаётся сразу, чтобы человек не ждал доступа.
    pub async fn sign_in(&self, app: &TestApp, person: &Person) -> Auth {
        let (url, cookie) = app.start("/api/auth/oidc/hub/start").await;
        let (code, state) = self.provider.approve(&url, person);
        let res = crate::accounts::get_with(
            app,
            &format!("/api/auth/oidc/hub/callback?code={code}&state={state}"),
            &[&cookie],
        )
        .await;
        assert_eq!(res.location(), format!("{PUBLIC_URL}/"), "sign-in failed");
        Auth::Cookie(res.cookie("dw_session").expect("dw_session"))
    }

    /// Слушатель, который входит через Хаб.
    pub async fn listener(&self, app: &TestApp, sub: Uuid) -> (Uuid, Auth) {
        let auth = self.sign_in(app, &Person::new(&sub.to_string())).await;
        let id: Uuid = app.user_id(&auth).await.parse().unwrap();
        sqlx::query("UPDATE users SET roles = '{listener}' WHERE id = $1")
            .bind(id)
            .execute(&app.state.db)
            .await
            .unwrap();
        (id, auth)
    }
}

/// Сервер, подключённый к Хабу, и его администратор (входит через прежний центр).
pub async fn connected(db: PgPool) -> (TestApp, FakeHub, Auth) {
    let hub = FakeHub::start().await;
    let app = TestApp::new(db).await;
    let (_, admin) = app.admin("boss").await;
    hub.pair(&app, &admin).await;
    (app, hub, admin)
}

pub fn bridge() -> Auth {
    Auth::Bearer(TOKEN.into())
}
