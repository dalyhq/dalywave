//! Домашний агент: DalyHub ходит через этот компьютер на сайты, которые пускают только с домашнего адреса.
//!
//! Сам агент — `vendor/dalyhub/agent`. Он один на компьютер и общий с DalyCinema: работает в том из открытых
//! приложений, которое успело первым, а когда оно закрывается, место занимает другое. Здесь — привязка
//! компьютера через свой сервер (`/api/me/hub`) и снимок для экранов, событие `home.state`.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use daly_agent::{Agent, Link, Reason, Registered, State, Status};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{Notify, watch};
use uuid::Uuid;

use crate::{Core, Error, Result, blocking, computer_name, device_token, lock};

/// Под этим именем приложение видно соседям и в Хабе.
const APP: &str = "DalyWave";
const OS: &str = if cfg!(target_os = "macos") {
    "macOS"
} else {
    "Windows"
};
/// Хаб могли подключить к серверу или отключить, пока приложение открыто.
const LOOK: Duration = Duration::from_secs(10 * 60);
/// Сервер не ответил — спросить снова.
const RETRY: Duration = Duration::from_secs(30);
/// Имя компьютера в Хабе — до 60 символов.
const NAME_MAX: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Вход не выполнен, или сервер не подключён к Хабу — показывать нечего
    NoHub,
    /// Человек входит не через Хаб: сначала нужен такой вход
    NoAccount,
    /// Не включён на этом компьютере
    Off,
    Connecting,
    Active,
    /// Работает другой компьютер этого человека — он в `primary`
    Standby,
    /// Хаб не отвечает; агент пробует снова сам
    Offline,
    /// Само не пройдёт: причина — в `reason`
    Refused,
}

/// Всё об агенте для экранов — событие `home.state` и ответ вызовов.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub phase: Phase,
    pub reason: Option<Reason>,
    /// Имя и адрес Хаба для человека
    pub hub: Option<String>,
    pub url: Option<String>,
    /// Положение переключателя
    pub enabled: bool,
    /// Агент работает в соседнем приложении — вот в каком
    pub through: Option<String>,
    pub primary: Option<String>,
    /// Этот компьютер привязан к другому человеку: включить — значит забрать его себе
    pub foreign: bool,
    pub home_network: bool,
    pub this_computer: bool,
}

/// Ответ `GET /api/me/hub`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
struct Hub {
    connected: bool,
    name: Option<String>,
    url: Option<String>,
    account: bool,
    sub: Option<Uuid>,
}

/// Ответ `POST /api/me/hub/computer`.
#[derive(Deserialize)]
struct Tied {
    #[serde(flatten)]
    registered: Registered,
    sub: Option<Uuid>,
}

pub struct Home {
    core: Arc<dyn Core>,
    http: reqwest::Client,
    agent: Agent,
    status: watch::Receiver<Status>,
    hub: Mutex<Hub>,
    wake: Notify,
}

impl Home {
    /// Зовётся внутри tokio. Нет папки — нет и службы.
    pub fn start(core: Arc<dyn Core>, http: reqwest::Client, dir: PathBuf) -> Option<Arc<Self>> {
        let agent = Agent::start(dir, APP)
            .inspect_err(|e| log::warn!("home: {e:#}"))
            .ok()?;
        Some(Arc::new(Self {
            status: agent.status(),
            core,
            http,
            agent,
            hub: Mutex::default(),
            wake: Notify::new(),
        }))
    }

    pub async fn supervise(self: Arc<Self>) {
        let mut status = self.status.clone();
        let mut delay = Duration::ZERO;
        loop {
            tokio::select! {
                () = tokio::time::sleep(delay) => {}
                () = self.wake.notified() => {}
                // Агент уходит только вместе с этой службой
                r = status.changed() => {
                    if r.is_err() {
                        return;
                    }
                    self.publish();
                    continue;
                }
            }
            delay = match self.look().await {
                Ok(()) => LOOK,
                Err(e) => {
                    log::debug!("home: {e}");
                    RETRY
                }
            };
        }
    }

    /// Чей вход в приложении и подключён ли сервер к Хабу. Не ответил — остаётся прежнее: из-за пропавшей на минуту
    /// сети компьютер не отвязывают.
    async fn look(&self) -> Result<()> {
        let server = self.core.server();
        let hub = match device_token(&self.core, &server).await? {
            Some(token) => {
                let ask = self.http.get(format!("{server}/api/me/hub"));
                let ask = ask.bearer_auth(token).timeout(Duration::from_secs(20));
                let res = ask.send().await?;
                match res.status().as_u16() {
                    200 => res.json().await?,
                    // Вход отозвали, или сервер ещё не знает о Хабе
                    401 | 404 => Hub::default(),
                    code => return Err(Error::new(code, "internal", "сервер не ответил о Хабе")),
                }
            }
            None => Hub::default(),
        };
        let mine = hub.account && hub.sub.is_some() && hub.sub == self.status.borrow().sub;
        *lock(&self.hub) = hub;
        // Вышли — компьютер остаётся привязан, только пока тот же человек вошёл в соседнем приложении
        let done = if mine {
            self.agent.join()
        } else {
            self.agent.leave()
        };
        self.publish();
        done.map_err(Error::internal)
    }

    pub fn changed(&self) {
        self.wake.notify_one();
    }

    pub fn snapshot(&self) -> Snapshot {
        let hub = lock(&self.hub).clone();
        describe(&hub, &self.status.borrow())
    }

    fn publish(&self) {
        if let Ok(v) = serde_json::to_value(self.snapshot()) {
            self.core.emit("home.state", v);
        }
    }

    pub async fn set_enabled(&self, on: bool) -> Result<Snapshot> {
        let s = self.snapshot();
        let tied = self.status.borrow().sub.is_some() && !s.foreign;
        // Отказ сам не пройдёт — привязываем заново
        if on && (!tied || s.phase == Phase::Refused) {
            self.tie().await?;
        } else if s.foreign {
            return Ok(s);
        } else {
            self.edit(move |c| c.enabled = on)?;
        }
        self.settled(|s| s.sub.is_some() && s.enabled == on && s.state != State::Refused)
            .await
    }

    pub async fn allow(&self, home: Option<bool>, this: Option<bool>) -> Result<Snapshot> {
        if self.snapshot().foreign {
            return Err(Error::invalid("компьютер привязан к другому человеку"));
        }
        self.edit(move |c| {
            c.home_network = home.unwrap_or(c.home_network);
            c.this_computer = this.unwrap_or(c.this_computer);
        })?;
        let done = |s: &Status| {
            home.is_none_or(|on| s.home_network == on)
                && this.is_none_or(|on| s.this_computer == on)
        };
        self.settled(done).await
    }

    fn edit(&self, f: impl FnOnce(&mut daly_agent::Config)) -> Result<()> {
        self.agent.change(f).map(drop).map_err(Error::internal)
    }

    /// Агент читает настройки сам, чуть позже: ответ экрану — уже с ними, иначе переключатель дёрнется назад.
    async fn settled(&self, done: impl Fn(&Status) -> bool) -> Result<Snapshot> {
        let mut status = self.status.clone();
        let wait = status.wait_for(|s| done(s));
        let _ = tokio::time::timeout(Duration::from_millis(500), wait).await;
        Ok(self.snapshot())
    }

    /// Привязывает компьютер к Хабу от имени вошедшего человека: токен моста есть только у сервера.
    async fn tie(&self) -> Result<()> {
        let server = self.core.server();
        let signed_out = || Error::new(401, "signed-out", "вход не выполнен");
        let token = device_token(&self.core, &server).await?;
        let token = token.ok_or_else(signed_out)?;
        let name = blocking(|| Ok(computer_name())).await?;
        let name = if name.trim().is_empty() {
            OS
        } else {
            name.trim()
        };
        let name: String = name.chars().take(NAME_MAX).collect();
        let me = self.agent.register(&name, OS).map_err(Error::internal)?;
        let body = json!({ "fingerprint": me.fingerprint, "name": me.name, "os": me.os });
        let ask = self.http.post(format!("{server}/api/me/hub/computer"));
        let ask = ask
            .bearer_auth(token)
            .json(&body)
            .timeout(Duration::from_secs(20));
        let res = ask.send().await?;
        let status = res.status().as_u16();
        if !res.status().is_success() {
            let told: Value = res.json().await.unwrap_or_default();
            let code = match told["error"]["code"].as_str() {
                Some("no_hub") => "no_hub",
                Some("no_hub_account") => "no_hub_account",
                Some("hub_unreachable") => "hub_unreachable",
                _ => "internal",
            };
            let text = told["error"]["message"].as_str().unwrap_or("отказ");
            return Err(Error::new(status, code, format!("привязка: {text}")));
        }
        // Текст ошибки разбора показал бы кусок ответа, а в нём токен
        let tied: Tied = res
            .json()
            .await
            .map_err(|_| Error::internal("непонятный ответ на привязку"))?;
        let link = Link::new(tied.registered, tied.sub);
        self.agent.link(link).map(drop).map_err(Error::internal)?;
        self.changed();
        Ok(())
    }
}

fn describe(hub: &Hub, s: &Status) -> Snapshot {
    let foreign = s.sub.is_some() && s.sub != hub.sub;
    let phase = if !hub.connected {
        Phase::NoHub
    } else if !hub.account {
        Phase::NoAccount
    } else if foreign {
        Phase::Off
    } else {
        match s.state {
            State::Unlinked | State::Off => Phase::Off,
            State::Connecting => Phase::Connecting,
            State::Active => Phase::Active,
            State::Standby => Phase::Standby,
            State::Offline => Phase::Offline,
            State::Refused => Phase::Refused,
        }
    };
    let shown = !matches!(phase, Phase::NoHub | Phase::NoAccount | Phase::Off);
    // Отвязанный компьютер — это выключенный: включить заново и значит привязать
    let lost = matches!(s.reason, Some(Reason::Unlinked | Reason::Broken));
    let on = shown && !(phase == Phase::Refused && lost);
    Snapshot {
        phase,
        reason: s.reason.filter(|_| shown),
        hub: hub.name.clone(),
        url: hub.url.clone(),
        enabled: on,
        through: (on && !s.here && !s.host_app.is_empty()).then(|| s.host_app.clone()),
        primary: s.primary.clone().filter(|_| shown),
        foreign,
        home_network: s.home_network && !foreign,
        this_computer: s.this_computer && !foreign,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{Fake, serve};

    const MIRA: &str = "00000000-0000-0000-0000-000000000001";

    fn server(hub: Value) -> impl Fn(&str, &str, &[u8]) -> (u16, Vec<u8>) + Send + Sync + 'static {
        move |line, _, body| match line {
            "GET /api/me/hub" => (200, hub.to_string().into_bytes()),
            "POST /api/me/hub/computer" => {
                let me: Value = serde_json::from_slice(body).unwrap();
                assert!(me["fingerprint"].as_str().is_some_and(|f| f.len() > 10));
                let tied = json!({
                    "machineId": MIRA, "token": "dham_test", "hubUrl": "https://hub.example",
                    // Никто не слушает: агенту хватит и того, чтобы сказать «нет связи»
                    "tunnelUrl": "ws://127.0.0.1:9/api/agent/tunnel", "sub": MIRA,
                });
                (201, tied.to_string().into_bytes())
            }
            _ => (404, vec![]),
        }
    }

    async fn home(hub: Value, dir: &std::path::Path) -> (Arc<Fake>, Arc<Home>) {
        let core = Fake::new(&serve(server(hub)).await);
        let home = Home::start(core.clone(), reqwest::Client::new(), dir.join("daly")).unwrap();
        tokio::spawn(home.clone().supervise());
        (core, home)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn one_switch_ties_the_computer() {
        let dir = tempfile::tempdir().unwrap();
        let hub = json!({ "connected": true, "name": "Дом", "url": "https://hub.example", "account": true, "sub": MIRA, "agent": null });
        let (core, home) = home(hub, dir.path()).await;
        let off = core.wait("home.state", |v| v["phase"] == "off").await;
        assert_eq!(
            (&off["hub"], &off["enabled"]),
            (&json!("Дом"), &json!(false))
        );

        assert!(home.set_enabled(true).await.unwrap().enabled);
        core.wait("home.state", |v| v["phase"] == "offline").await;
        let s = home.allow(Some(true), None).await.unwrap();
        assert!(s.home_network && !s.this_computer);
        assert!(!home.set_enabled(false).await.unwrap().enabled);

        // Вышли, и больше этого человека на компьютере нет — привязки тоже
        *lock(&core.device) = None;
        home.changed();
        let left = || daly_agent::load(&dir.path().join("daly")).unwrap().unwrap();
        for _ in 0..500 {
            if left().link.is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(left().link.is_none() && !left().home_network);
        assert_eq!(home.snapshot().phase, Phase::NoHub);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_server_without_a_hub_has_nothing_to_show() {
        let dir = tempfile::tempdir().unwrap();
        let (core, home) = home(json!({ "connected": false, "account": false }), dir.path()).await;
        core.wait("home.state", |v| v["phase"] == "no-hub").await;
        assert!(!home.snapshot().enabled);
    }

    #[test]
    fn someone_elses_computer_is_not_shown_as_mine() {
        let hub = Hub {
            connected: true,
            account: true,
            sub: Some(Uuid::from_u128(2)),
            ..Hub::default()
        };
        let mut s = Status {
            state: State::Active,
            sub: Some(Uuid::from_u128(1)),
            host_app: "DalyCinema".into(),
            home_network: true,
            ..Status::default()
        };
        let seen = describe(&hub, &s);
        assert_eq!(
            (seen.phase, seen.foreign, seen.home_network),
            (Phase::Off, true, false)
        );
        s.sub = hub.sub;
        let seen = describe(&hub, &s);
        assert_eq!(
            (seen.phase, seen.through.as_deref()),
            (Phase::Active, Some("DalyCinema"))
        );
        (s.state, s.reason) = (State::Refused, Some(Reason::Unlinked));
        let seen = describe(&hub, &s);
        assert_eq!((seen.phase, seen.enabled), (Phase::Refused, false));
    }
}
