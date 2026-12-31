//! DalyHub — общий вход, друзья и дом для сервисов Daly. Без него сервер работает как раньше.
//!
//! [`Home`] помнит действующее подключение ([`link`]) и чьи кнопки входа показывать: и то и другое меняется на
//! ходу, поэтому провайдеров входа спрашивают у него, а не у настроек. Хаб ходит к нам по `/api/hub/v1/*`
//! ([`crate::routes::hub`]), мы к нему — отсюда: очередь сообщений [`outbox`] и слушатель событий [`watch`].

pub mod cli;
pub mod link;
pub mod manifest;
pub mod music;
pub mod ost;
pub mod outbox;
pub mod people;
pub mod private;
pub mod shelf;
pub mod watch;
pub mod words;

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, RwLock},
    time::{Duration, Instant},
};

use chrono::{DateTime, Utc};
use dalyhub_protocol::agent::Ready;
use reqwest::Method;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sqlx::PgPool;
use tokio::sync::{oneshot, watch as signal};
use uuid::Uuid;

use crate::{config::Config, oidc::Oidc, state::AppState};

pub use link::{Link, Source};

/// id провайдера входа: адрес возврата — `/api/auth/oidc/hub/callback`.
pub const PROVIDER_ID: &str = "hub";
/// Подключение сменили из другого процесса (`dalywave-api pair`).
pub const CHANNEL: &str = "dalywave_hub";

/// Хаб отвечает не дольше этого, иначе считаем, что молчит.
pub const PATIENCE: Duration = Duration::from_secs(8);
/// Домашний компьютер включают и выключают не каждую секунду.
const AGENT_FRESH: Duration = Duration::from_secs(10);

/// Как прошёл последний разговор с Хабом, в любую сторону.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "lowercase")]
#[schema(as = HubState)]
pub enum Talk {
    Ok,
    Silent,
    /// Хаб не принимает наш токен: сервис в нём удалили или подключили заново
    Denied,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Trouble {
    #[error("DalyHub does not answer")]
    Silent,
    #[error("DalyHub does not accept the bridge token")]
    Denied,
    #[error("DalyHub does not know this route")]
    Missing,
    #[error("DalyHub answered {0}")]
    Refused(u16),
}

struct Now {
    link: Option<Arc<Link>>,
    shown: Arc<Vec<Arc<Oidc>>>,
}

/// Ответ Хаба о домашнем компьютере и когда он пришёл; `None` — не дозвались.
type Answer = (Instant, Option<Ready>);

pub struct Home {
    /// Подключение из окружения: главнее базы
    env: Option<Arc<Link>>,
    /// Провайдеры из настроек, в порядке кнопок
    own: Vec<Arc<Oidc>>,
    http: reqwest::Client,
    now: RwLock<Now>,
    talk: Mutex<(Talk, Option<DateTime<Utc>>)>,
    agents: Mutex<HashMap<Option<Uuid>, Answer>>,
    changed: signal::Sender<u64>,
    pub(crate) outbox: outbox::Outbox,
    pub(crate) manifest: manifest::Memory,
}

fn issuer_of(p: &Oidc) -> &str {
    &p.config.issuer
}

impl Home {
    pub fn new(config: &Config, http: &reqwest::Client) -> Self {
        let env = config
            .hub
            .as_ref()
            .map(|h| Arc::new(Link::from_env(h, config)));
        let own: Vec<Arc<Oidc>> = config
            .oidc
            .iter()
            .map(|c| {
                let near = env
                    .as_ref()
                    .filter(|l| l.issuer == c.issuer)
                    .map(|l| l.base.clone());
                Arc::new(Oidc::new(c.clone(), http.clone()).via(near))
            })
            .collect();
        let shown = arrange(env.as_deref(), None, &own, &[]);
        Self {
            now: RwLock::new(Now {
                link: env.clone(),
                shown: Arc::new(shown),
            }),
            env,
            own,
            http: http.clone(),
            talk: Mutex::new((Talk::Ok, None)),
            agents: Mutex::default(),
            changed: signal::channel(0).0,
            outbox: outbox::Outbox::default(),
            manifest: manifest::Memory::default(),
        }
    }

    pub fn link(&self) -> Option<Arc<Link>> {
        self.now
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .link
            .clone()
    }

    pub fn providers(&self) -> Arc<Vec<Arc<Oidc>>> {
        self.now
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .shown
            .clone()
    }

    /// Подключение задано в окружении: отсюда его не сменить и не отключить.
    pub fn by_env(&self) -> bool {
        self.env.is_some()
    }

    /// Перечитывает подключение из базы и заново решает, чьи кнопки показывать.
    pub async fn reload(&self, db: &PgPool, secret_key: &[u8; 32]) -> Result<(), sqlx::Error> {
        let link = match &self.env {
            Some(link) => Some(link.clone()),
            None => link::read(db, secret_key).await?.map(Arc::new),
        };
        let emptied = match &link {
            Some(_) => people::emptied(db).await?,
            None => Vec::new(),
        };
        let same = {
            let mut now = self.now.write().unwrap_or_else(|e| e.into_inner());
            let hub = match &link {
                Some(l) if l.source == Source::Code => {
                    let old = now.shown.iter().find(|p| p.id() == PROVIDER_ID);
                    Some(l.provider(old, &self.http))
                }
                _ => None,
            };
            let same = now.link == link;
            now.shown = Arc::new(arrange(link.as_deref(), hub, &self.own, &emptied));
            now.link = link;
            same
        };
        if !same {
            *self.talk.lock().unwrap_or_else(|e| e.into_inner()) = (Talk::Ok, None);
            self.agents
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clear();
            self.outbox.clear();
            self.changed.send_modify(|n| *n += 1);
        }
        Ok(())
    }

    /// Сигнал «подключили, отключили, сменили».
    pub fn changed(&self) -> signal::Receiver<u64> {
        self.changed.subscribe()
    }

    pub fn talk(&self) -> (Talk, Option<DateTime<Utc>>) {
        *self.talk.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Хаб ответил или спросил сам: он жив и токен верный.
    pub fn heard(&self) {
        let before = {
            let mut talk = self.talk.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::replace(&mut *talk, (Talk::Ok, Some(Utc::now()))).0
        };
        if before != Talk::Ok {
            self.outbox.hurry();
        }
    }

    fn trouble(&self, state: Talk) {
        self.talk.lock().unwrap_or_else(|e| e.into_inner()).0 = state;
    }

    /// Один разговор с Хабом. Токен — только в заголовке: ни в журнал, ни в ошибку он не попадает.
    pub async fn call(
        &self,
        link: &Link,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<Value>,
        wait: Duration,
    ) -> Result<Value, Trouble> {
        let Ok(mut url) = url::Url::parse(&format!("{}{path}", link.base)) else {
            return Err(Trouble::Silent);
        };
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        let mut req = self
            .http
            .request(method, url)
            .bearer_auth(link.token())
            .timeout(wait);
        if let Some(body) = body {
            req = req.json(&body);
        }
        let Ok(res) = req.send().await else {
            self.trouble(Talk::Silent);
            return Err(Trouble::Silent);
        };
        let trouble = match res.status().as_u16() {
            200..=299 => {
                self.heard();
                return Ok(res.json().await.unwrap_or(Value::Null));
            }
            401 => {
                self.trouble(Talk::Denied);
                return Err(Trouble::Denied);
            }
            500.. | 300..=399 => {
                self.trouble(Talk::Silent);
                return Err(Trouble::Silent);
            }
            404 | 405 => Trouble::Missing,
            s => Trouble::Refused(s),
        };
        self.heard();
        Err(trouble)
    }

    pub async fn ask<T: DeserializeOwned>(
        &self,
        link: &Link,
        method: Method,
        path: &str,
        query: &[(&str, String)],
        body: Option<Value>,
        wait: Duration,
    ) -> Result<T, Trouble> {
        let v = self.call(link, method, path, query, body, wait).await?;
        serde_json::from_value(v).map_err(|_| Trouble::Refused(200))
    }

    /// Домашний компьютер человека и общий (`sub` нет — только общий). `None` — Хаб не успел ответить.
    pub async fn agent(self: &Arc<Self>, sub: Option<Uuid>, wait: Duration) -> Option<Ready> {
        let link = self.link()?;
        {
            let mut known = self.agents.lock().unwrap_or_else(|e| e.into_inner());
            known.retain(|_, (at, _)| at.elapsed() < AGENT_FRESH);
            if let Some((_, ready)) = known.get(&sub) {
                return ready.clone();
            }
        }
        if self.talk().0 == Talk::Denied && sub.is_some() {
            return None;
        }
        // Спрашивает отдельная задача: человек уйдёт через секунду, а ответ пригодится следующему
        let (tx, rx) = oneshot::channel();
        let home = Arc::clone(self);
        tokio::spawn(async move {
            let query: Vec<(&str, String)> = sub.iter().map(|s| ("sub", s.to_string())).collect();
            let ready: Option<Ready> = home
                .ask(
                    &link,
                    Method::GET,
                    "/api/bridge/agent/status",
                    &query,
                    None,
                    PATIENCE,
                )
                .await
                .ok();
            home.agents
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(sub, (Instant::now(), ready.clone()));
            let _ = tx.send(ready);
        });
        tokio::time::timeout(wait, rx).await.ok()?.ok()?
    }

    /// Компьютер только что привязали: прежний ответ «его нет» больше не верен.
    pub fn forget_agent(&self) {
        self.agents
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }
}

/// Кнопки входа: Хаб первым, прежние — ниже, пока кому-то нужны.
fn arrange(
    link: Option<&Link>,
    paired: Option<Arc<Oidc>>,
    own: &[Arc<Oidc>],
    emptied: &[String],
) -> Vec<Arc<Oidc>> {
    let Some(link) = link else {
        return own.to_vec();
    };
    let is_hub = |p: &&Arc<Oidc>| p.id() == PROVIDER_ID || issuer_of(p) == link.issuer;
    let hub = paired.or_else(|| own.iter().find(is_hub).cloned());
    let rest = own
        .iter()
        .filter(|p| !is_hub(p) && !emptied.iter().any(|e| e == issuer_of(p)))
        .cloned();
    hub.into_iter().chain(rest).collect()
}

/// `sub` человека в Хабе; `None` — входит не через него.
pub async fn sub_of(db: &PgPool, link: &Link, user: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    Ok(sqlx::query_scalar!(
        "SELECT subject FROM user_identities WHERE user_id = $1 AND rtrim(issuer, '/') = $2
         ORDER BY last_login_at DESC NULLS LAST LIMIT 1",
        user,
        link.issuer
    )
    .fetch_optional(db)
    .await?
    .and_then(|s| s.parse().ok()))
}

/// Человек по `sub` из Хаба. Незнакомый — не ошибка: он мог ещё не заходить.
pub async fn user_of(db: &PgPool, link: &Link, sub: Uuid) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT user_id FROM user_identities WHERE rtrim(issuer, '/') = $1 AND subject = $2",
        link.issuer,
        sub.to_string()
    )
    .fetch_optional(db)
    .await
}

/// Этот провайдер входа — подключённый Хаб.
pub fn is_hub(st: &AppState, issuer: &str) -> bool {
    st.home
        .link()
        .is_some_and(|l| l.issuer == issuer.trim_end_matches('/'))
}

/// Человек вошёл через провайдера `issuer`; если это Хаб — применяем приватную сессию, которую он прислал.
pub async fn signed_in(st: &AppState, issuer: &str, user: Uuid, private: Option<bool>) {
    let Some(on) = private.filter(|_| is_hub(st, issuer)) else {
        return;
    };
    // Вход важнее: не вышло — Хаб пришлёт её ещё раз
    if let Err(e) = private::from_hub(st, user, on).await {
        tracing::warn!(error = %e, "could not apply the private session from DalyHub");
    }
}

/// Запускает всё, что работает само: очередь к Хабу, слушателя событий и перечитывание подключения.
pub fn spawn(st: AppState) {
    tokio::spawn(outbox::run(st.clone()));
    tokio::spawn(watch::run(st));
}
