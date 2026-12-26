//! Общий список друзей у подставного провайдера: те же ответы и правила, что у daly.rest
//! (`api/src/friends.rs` его сайта). Правки «из профиля» и «из другого приложения» тест делает сам.

use std::collections::{HashMap, HashSet};

use axum::{
    Json, Router,
    extract::{Path, State},
    http::{HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};

use crate::mock::{CLIENT_ID, CLIENT_SECRET, MockProvider, Person, basic_client, oauth_error};

#[derive(Default)]
pub struct Friends {
    names: HashMap<String, String>,
    granted: HashSet<String>,
    /// Обе стороны каждой дружбы
    pairs: HashMap<(String, String), DateTime<Utc>>,
    /// (кто, кого) → (когда, отклонён)
    requests: HashMap<(String, String), (DateTime<Utc>, bool)>,
    codes: HashMap<String, u32>,
    down: bool,
    calls: Vec<String>,
}

impl Friends {
    fn pair(&mut self, a: &str, b: &str) {
        let now = Utc::now();
        for (x, y) in [(a, b), (b, a)] {
            self.pairs.entry((x.into(), y.into())).or_insert(now);
            self.requests.remove(&(x.to_string(), y.to_string()));
        }
    }

    fn add(&mut self, me: &str, other: &str) -> &'static str {
        let key = |a: &str, b: &str| (a.to_string(), b.to_string());
        if self.pairs.contains_key(&key(me, other)) {
            return "friend";
        }
        if self.requests.contains_key(&key(other, me)) {
            self.pair(me, other);
            return "friend";
        }
        self.requests
            .entry(key(me, other))
            .or_insert((Utc::now(), false));
        "outgoing"
    }

    fn remove(&mut self, me: &str, other: &str) {
        let key = |a: &str, b: &str| (a.to_string(), b.to_string());
        self.pairs.remove(&key(me, other));
        self.pairs.remove(&key(other, me));
        self.requests.remove(&key(me, other));
        if let Some(r) = self.requests.get_mut(&key(other, me)) {
            r.1 = true;
        }
    }

    fn list(&self, me: &str) -> Value {
        let person = |sub: &String, since: &DateTime<Utc>| json!({ "sub": sub, "name": self.names.get(sub), "picture": null, "since": since });
        let friends: Vec<Value> = self
            .pairs
            .iter()
            .filter(|((a, _), _)| a == me)
            .map(|((_, b), since)| person(b, since))
            .collect();
        let incoming: Vec<Value> = self
            .requests
            .iter()
            .filter(|((_, to), (_, declined))| to == me && !declined)
            .map(|((from, _), (since, _))| person(from, since))
            .collect();
        // Отказ отправителю не виден
        let outgoing: Vec<Value> = self
            .requests
            .iter()
            .filter(|((from, _), _)| from == me)
            .map(|((_, to), (since, _))| person(to, since))
            .collect();
        json!({ "friends": friends, "incoming": incoming, "outgoing": outgoing })
    }
}

/// Что происходит у провайдера помимо DalyWave.
impl MockProvider {
    fn with_friends<T>(&self, f: impl FnOnce(&mut Friends) -> T) -> T {
        f(&mut self.inner.lock().unwrap().friends)
    }

    pub fn friends_signed_in(&self, person: &Person, scope: &str) {
        self.with_friends(|f| {
            f.names.insert(person.sub.clone(), person.name.clone());
            if scope.split(' ').any(|s| s == "friends") {
                f.granted.insert(person.sub.clone());
            }
        });
    }

    /// Аккаунт, который в DalyWave не входил.
    pub fn stranger(&self, sub: &str) {
        self.with_friends(|f| f.names.insert(sub.into(), format!("Person {sub}")));
    }

    /// Как будто человек вошёл раньше, чем DalyWave стал просить друзей.
    pub fn revoke(&self, sub: &str) {
        self.with_friends(|f| f.granted.remove(sub));
    }

    pub fn consent(&self, sub: &str) {
        self.with_friends(|f| f.granted.insert(sub.into()));
    }

    pub fn friends_down(&self, down: bool) {
        self.with_friends(|f| f.down = down);
    }

    pub fn ask(&self, from: &str, to: &str) -> &'static str {
        self.with_friends(|f| f.add(from, to))
    }

    /// Дружба по ссылке на странице провайдера.
    pub fn befriend(&self, a: &str, b: &str) {
        self.with_friends(|f| f.pair(a, b));
    }

    pub fn unfriend(&self, me: &str, other: &str) {
        self.with_friends(|f| f.remove(me, other));
    }

    /// Чем второй приходится первому: `friend`, `outgoing`, `incoming`, `declined` (мой отказ) или `none`.
    pub fn tie(&self, me: &str, other: &str) -> &'static str {
        let key = |a: &str, b: &str| (a.to_string(), b.to_string());
        self.with_friends(|f| {
            if f.pairs.contains_key(&key(me, other)) {
                "friend"
            } else if let Some((_, declined)) = f.requests.get(&key(other, me)) {
                if *declined { "declined" } else { "incoming" }
            } else if f.requests.contains_key(&key(me, other)) {
                "outgoing"
            } else {
                "none"
            }
        })
    }

    /// Запросы к списку с прошлого раза: `GET ann`, `PUT ann/bob`…
    pub fn friend_calls(&self) -> Vec<String> {
        self.with_friends(|f| std::mem::take(&mut f.calls))
    }
}

pub fn routes() -> Router<MockProvider> {
    Router::new()
        .route("/friends/{sub}", get(list))
        .route("/friends/{sub}/invite", any(invite))
        .route("/friends/{sub}/{other}", any(change))
}

/// Приложение, согласие и сам человек — как у daly.rest; `Err` — готовый отказ.
#[allow(clippy::result_large_err)]
fn access<T>(
    p: &MockProvider,
    headers: &HeaderMap,
    sub: &str,
    call: String,
    f: impl FnOnce(&mut Friends) -> T,
) -> Result<T, Response> {
    if basic_client(headers) != Some((CLIENT_ID.into(), CLIENT_SECRET.into())) {
        return Err(oauth_error(StatusCode::UNAUTHORIZED, "invalid_client"));
    }
    p.with_friends(|friends| {
        friends.calls.push(call);
        if friends.down {
            return Err(oauth_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "server_error",
            ));
        }
        if !friends.names.contains_key(sub) {
            return Err(oauth_error(StatusCode::NOT_FOUND, "not_found"));
        }
        if !friends.granted.contains(sub) {
            return Err(oauth_error(StatusCode::FORBIDDEN, "insufficient_scope"));
        }
        Ok(f(friends))
    })
}

async fn list(
    State(p): State<MockProvider>,
    headers: HeaderMap,
    Path(sub): Path<String>,
) -> Response {
    match access(&p, &headers, &sub, format!("GET {sub}"), |f| f.list(&sub)) {
        Ok(v) => Json(v).into_response(),
        Err(e) => e,
    }
}

async fn change(
    State(p): State<MockProvider>,
    method: Method,
    headers: HeaderMap,
    Path((sub, other)): Path<(String, String)>,
) -> Response {
    let call = format!("{method} {sub}/{other}");
    let done = access(&p, &headers, &sub, call, |f| {
        if !f.names.contains_key(&other) {
            return oauth_error(StatusCode::NOT_FOUND, "not_found");
        }
        if method == Method::PUT {
            Json(json!({ "relation": f.add(&sub, &other) })).into_response()
        } else {
            f.remove(&sub, &other);
            StatusCode::NO_CONTENT.into_response()
        }
    });
    done.unwrap_or_else(|e| e)
}

async fn invite(
    State(p): State<MockProvider>,
    method: Method,
    headers: HeaderMap,
    Path(sub): Path<String>,
) -> Response {
    let url = format!("{}/invite", p.issuer);
    let call = format!("{method} {sub}/invite");
    let done = access(&p, &headers, &sub, call, |f| {
        let n = f.codes.entry(sub.clone()).or_default();
        if method == Method::POST {
            *n += 1;
        }
        let code = format!("{sub}-{n}");
        json!({ "url": format!("{url}/{code}"), "code": code })
    });
    match done {
        Ok(v) => Json(v).into_response(),
        Err(e) => e,
    }
}
