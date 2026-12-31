//! Домашний агент Daly.
//!
//! Отдельной программы у него нет: он живёт внутри открытых приложений для компьютера — DalyCinema, DalyWave. Работает
//! в одном из них: кто первым взял замок `agent.lock`, тот держит туннель к Хабу. Остальные подключены к нему через
//! `agent.sock` и видят его состояние. Приложение закрыли или оно упало — система отпускает замок, соединение рвётся, и
//! следующее приложение за доли секунды занимает место.
//!
//! Привязка и разрешения лежат в `agent.json` и общие на всех: включить агента достаточно в одном приложении.

mod hosts;
mod ipc;
mod net;
mod stdio;
mod step;
mod store;
mod tunnel;

use std::{
    fs::File,
    path::PathBuf,
    sync::Arc,
    time::{Duration, SystemTime},
};

use anyhow::{Context, Result};
pub use dalyhub_protocol::agent::{Register, Registered};
use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::{Notify, broadcast, watch},
    task::{JoinHandle, JoinSet},
    time::sleep,
};
use uuid::Uuid;

pub use stdio::stdio;
pub use store::{Config, Link, folder, load};
use tunnel::{About, Phase};

const LOCK: &str = "agent.lock";
/// Файл настроек могло поменять приложение, которое ещё не подключилось к агенту
const LOOK: Duration = Duration::from_secs(1);
/// Замок занят, а сокета нет: приложение ещё запускается или уже закрывается
const RETRY: Duration = Duration::from_millis(200);
/// Строка соседнего приложения длиннее быть не может
const LINE: u64 = 64 << 10;

/// Почему агент не работает. Это код: слова подбирает приложение на языке человека.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// Хаб не отвечает; агент пробует снова
    Unreachable,
    /// Компьютер отвязали в Хабе: привязать заново
    Unlinked,
    /// Этот же компьютер подключился откуда-то ещё
    Replaced,
    /// Хаб новее агента: обновить приложение
    OldAgent,
    /// Адрес Хаба без шифрования
    Insecure,
    /// Файл с привязкой не читается: привязать заново
    Broken,
    #[serde(other)]
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// Компьютер не привязан к Хабу
    #[default]
    Unlinked,
    /// Привязан, но хозяин его выключил
    Off,
    Connecting,
    /// Этот компьютер работает
    Active,
    /// Работает другой компьютер этого человека
    Standby,
    /// Хаб не отвечает
    Offline,
    /// Само не пройдёт
    Refused,
}

/// Что показать человеку. Одинаково во всех открытых приложениях.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Status {
    pub state: State,
    pub reason: Option<Reason>,
    /// Агент живёт в этом приложении
    pub here: bool,
    /// Приложение, в котором он живёт
    pub host_app: String,
    /// Остальные открытые приложения Daly, кроме того, где он живёт: одно из них его подхватит
    pub others: Vec<String>,
    /// Работающий компьютер, если это не этот
    pub primary: Option<String>,
    pub name: String,
    pub hub_url: Option<String>,
    /// Чей это компьютер в Хабе
    pub sub: Option<Uuid>,
    pub enabled: bool,
    pub home_network: bool,
    pub this_computer: bool,
}

/// Кто-то сходил по адресу через этот компьютер. Ни адреса страницы, ни cookie здесь нет.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    pub source: String,
    pub host: String,
    pub ok: bool,
}

/// От держателя агента соседу.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Told {
    Status(Status),
    Request(Request),
    #[serde(other)]
    Other,
}
/// От соседа держателю.
#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Said {
    Hello {
        app: String,
    },
    /// Сосед поменял `agent.json`
    Reload,
    #[serde(other)]
    Other,
}

struct Inner {
    dir: PathBuf,
    app: String,
    status: watch::Sender<Status>,
    requests: broadcast::Sender<Request>,
    changed: Notify,
}

/// Агент этого приложения. Живёт, пока жив этот объект: уронить его — то же, что закрыть приложение.
pub struct Agent {
    inner: Arc<Inner>,
    task: JoinHandle<()>,
}
impl Drop for Agent {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Agent {
    /// Запускает агента; нужен работающий tokio. `dir` — общая папка всех приложений Daly, `app` — как называется это.
    pub fn start(dir: PathBuf, app: &str) -> Result<Self> {
        store::prepare(&dir)?;
        let start = Status { state: State::Connecting, ..described(&store::load(&dir).unwrap_or_default().unwrap_or_default()) };
        let inner = Arc::new(Inner {
            dir,
            app: app.into(),
            status: watch::Sender::new(start),
            requests: broadcast::Sender::new(64),
            changed: Notify::new(),
        });
        let task = tokio::spawn(live(inner.clone()));
        Ok(Self { inner, task })
    }
    pub fn status(&self) -> watch::Receiver<Status> {
        self.inner.status.subscribe()
    }
    pub fn requests(&self) -> broadcast::Receiver<Request> {
        self.inner.requests.subscribe()
    }
    /// Меняет общие настройки; работающий агент узнаёт об этом сразу, в каком бы приложении он ни жил.
    pub fn change(&self, edit: impl FnOnce(&mut Config)) -> Result<Config> {
        let config = store::change(&self.inner.dir, edit)?;
        self.inner.changed.notify_one();
        Ok(config)
    }
    /// Что отправить серверу, чтобы привязать этот компьютер.
    pub fn register(&self, name: &str, os: &str) -> Result<Register> {
        let config = self.change(|c| c.name = name.into())?;
        Ok(Register { fingerprint: config.fingerprint, name: name.into(), os: os.into(), sub: None })
    }
    /// Привязывает компьютер. Разрешения, данные прежнему хозяину, новому не достаются.
    pub fn link(&self, link: Link) -> Result<Config> {
        self.change(|c| {
            if c.link.as_ref().is_none_or(|old| old.sub != link.sub || old.hub_url != link.hub_url) {
                forget(c);
            }
            (c.link, c.enabled) = (Some(link), true);
            join(c, &self.inner.app);
        })
    }
    pub fn unlink(&self) -> Result<Config> {
        self.change(forget)
    }
    /// В этом приложении вошёл хозяин привязки.
    pub fn join(&self) -> Result<()> {
        let known = store::load(&self.inner.dir)?.is_none_or(|c| c.link.is_none() || c.apps.contains(&self.inner.app));
        if known { Ok(()) } else { self.change(|c| join(c, &self.inner.app)).map(drop) }
    }
    /// Из этого приложения вышли. Пока тот же человек вошёл в соседнем, компьютер остаётся привязан.
    pub fn leave(&self) -> Result<()> {
        if store::load(&self.inner.dir)?.is_none_or(|c| c.link.is_none()) {
            return Ok(());
        }
        let left = |c: &mut Config| {
            c.apps.retain(|a| *a != self.inner.app);
            if c.apps.is_empty() {
                forget(c);
            }
        };
        self.change(left).map(drop)
    }
    /// Закрывает агента и ждёт, пока место освободится.
    pub async fn stop(mut self) {
        self.task.abort();
        let _ = (&mut self.task).await;
    }
}

fn join(c: &mut Config, app: &str) {
    if !c.apps.iter().any(|a| a == app) {
        c.apps.push(app.into());
    }
}
fn forget(c: &mut Config) {
    (c.link, c.home_network, c.this_computer, c.apps) = (None, false, false, vec![]);
}

fn described(c: &Config) -> Status {
    Status {
        state: if c.link.is_none() {
            State::Unlinked
        } else if c.enabled {
            State::Connecting
        } else {
            State::Off
        },
        name: c.name.clone(),
        hub_url: c.link.as_ref().map(|l| l.hub_url.clone()),
        sub: c.link.as_ref().and_then(|l| l.sub),
        enabled: c.enabled,
        home_network: c.home_network,
        this_computer: c.this_computer,
        ..Status::default()
    }
}

async fn live(me: Arc<Inner>) {
    loop {
        match take(&me) {
            Ok(Some(lock)) => {
                lead(&me).await;
                drop(lock);
            }
            // Диск мог быть занят или закончиться: агент не важнее самого приложения, просто пробуем снова
            Err(_) => sleep(LOOK).await,
            Ok(None) => {
                let _ = follow(&me).await;
            }
        }
        // Осиротевших приложений может быть несколько: пусть приходят не разом
        sleep(Duration::from_millis(20 + u64::from(getrandom::u32().unwrap_or(0) % 60))).await;
    }
}
/// `None` — агент уже живёт в другом приложении. Замок отпускает система, даже если приложение убили.
fn take(me: &Inner) -> Result<Option<File>> {
    store::prepare(&me.dir)?;
    let file = store::guard::file().create(true).truncate(false).write(true).open(me.dir.join(LOCK)).context("no lock file")?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e).context("cannot lock"),
    }
}

// ─── Держатель ───

/// Не возвращается: место держателя отдают, только закрываясь.
async fn lead(me: &Arc<Inner>) {
    let mut peers = JoinSet::new();
    let others = watch::Sender::new(Vec::<(u64, String)>::new());
    let mut heard = others.subscribe();
    let mut next = 0u64;
    // Без сокета соседи не увидят состояние, но место после нас всё равно займут: они пробуют и сам замок
    let mut door = ipc::Listener::bind(&me.dir).ok();
    let (phase, mut phases) = watch::channel(Phase::Connecting);
    let about = watch::Sender::new(About::default());
    let mut tunnel: Option<(Link, JoinSet<()>)> = None;
    let mut config = Err(anyhow::anyhow!("not read yet"));
    let mut seen = None;
    let mut look = tokio::time::interval(LOOK);
    let mut fresh = true;
    loop {
        if fresh || stamp(me) != seen {
            seen = stamp(me);
            config = store::load(&me.dir).map(Option::unwrap_or_default);
            fresh = false;
        }
        let names: Vec<String> = others.borrow().iter().map(|(_, n)| n.clone()).collect();
        let wanted = config.as_ref().ok().filter(|c| c.enabled).and_then(|c| c.link.clone());
        if let Ok(c) = &config {
            let allowed = step::Allowed { home_network: c.home_network, this_computer: c.this_computer };
            let now = About { app: me.app.clone(), others: names.clone(), name: c.name.clone(), allowed };
            about.send_if_modified(|a| {
                *a != now && {
                    *a = now;
                    true
                }
            });
        }
        if tunnel.as_ref().map(|t| &t.0) != wanted.as_ref() {
            // Сначала рвётся прежнее соединение, потом открывается новое
            drop(tunnel.take());
            phase.send_replace(Phase::Connecting);
            tunnel = wanted.map(|link| {
                let mut one = JoinSet::new();
                one.spawn(tunnel::run(link.clone(), about.subscribe(), phase.clone(), me.requests.clone()));
                (link, one)
            });
        }
        let mut now = match &config {
            Ok(c) => described(c),
            Err(_) => Status { state: State::Refused, reason: Some(Reason::Broken), ..Status::default() },
        };
        if tunnel.is_some() {
            (now.state, now.reason, now.primary) = match phases.borrow_and_update().clone() {
                Phase::Connecting => (State::Connecting, None, None),
                Phase::Active => (State::Active, None, None),
                Phase::Standby(name) => (State::Standby, None, name),
                Phase::Offline(why) => (State::Offline, Some(why), None),
                Phase::Refused(why) => (State::Refused, Some(why), None),
            };
        }
        (now.here, now.host_app, now.others) = (true, me.app.clone(), names);
        me.status.send_if_modified(|s| {
            *s != now && {
                *s = now;
                true
            }
        });

        tokio::select! {
            came = async { match &mut door { Some(d) => d.accept().await, None => std::future::pending().await } } => match came {
                Ok(stream) => {
                    next += 1;
                    peers.spawn(host(me.clone(), others.clone(), next, stream));
                }
                Err(_) => sleep(RETRY).await,
            },
            Some(_) = peers.join_next() => {}
            _ = heard.changed() => {}
            _ = phases.changed() => {}
            () = me.changed.notified() => fresh = true,
            _ = look.tick() => {}
        }
    }
}
fn stamp(me: &Inner) -> Option<(SystemTime, u64)> {
    let m = std::fs::metadata(me.dir.join("agent.json")).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Разговор с одним соседним приложением, пока оно открыто.
async fn host(me: Arc<Inner>, others: watch::Sender<Vec<(u64, String)>>, id: u64, stream: impl ipc::Stream) {
    /// Сосед пропадает из списка, как бы разговор ни кончился
    struct Seat(watch::Sender<Vec<(u64, String)>>, u64);
    impl Drop for Seat {
        fn drop(&mut self) {
            self.0.send_modify(|all| all.retain(|(id, _)| *id != self.1));
        }
    }
    let _seat = Seat(others.clone(), id);
    let (read, mut write) = tokio::io::split(stream);
    let mut lines = BufReader::new(tokio::io::AsyncReadExt::take(read, LINE)).lines();
    let (mut status, mut requests) = (me.status.subscribe(), me.requests.subscribe());
    status.mark_changed();
    loop {
        let told = tokio::select! {
            line = lines.next_line() => {
                let Ok(Some(line)) = line else { return };
                lines.get_mut().get_mut().set_limit(LINE);
                match serde_json::from_str(&line) {
                    Ok(Said::Hello { app }) => others.send_modify(|all| {
                        all.retain(|(i, _)| *i != id);
                        all.push((id, app.chars().filter(|c| !c.is_control()).take(40).collect()));
                    }),
                    Ok(Said::Reload) => me.changed.notify_one(),
                    _ => {}
                }
                continue;
            }
            Ok(()) = status.changed() => Told::Status(Status { here: false, ..status.borrow_and_update().clone() }),
            Ok(r) = requests.recv() => Told::Request(r),
        };
        if tell(&mut write, &told).await.is_err() {
            return;
        }
    }
}
async fn tell(to: &mut (impl tokio::io::AsyncWrite + Unpin), what: &impl Serialize) -> std::io::Result<()> {
    let mut line = serde_json::to_vec(what)?;
    line.push(b'\n');
    to.write_all(&line).await?;
    to.flush().await
}

// ─── Сосед ───

/// Слушает держателя, пока тот жив. Возвращается, когда место, похоже, освободилось.
async fn follow(me: &Inner) -> std::io::Result<()> {
    let stream = match ipc::connect(&me.dir).await {
        Ok(s) => s,
        Err(e) => {
            sleep(RETRY).await;
            return Err(e);
        }
    };
    let (read, mut write) = tokio::io::split(stream);
    let mut lines = BufReader::new(read).lines();
    tell(&mut write, &Said::Hello { app: me.app.clone() }).await?;
    loop {
        tokio::select! {
            line = lines.next_line() => match line? {
                Some(line) => match serde_json::from_str(&line) {
                    Ok(Told::Status(now)) => {
                        me.status.send_if_modified(|s| *s != now && { *s = now; true });
                    }
                    Ok(Told::Request(r)) => drop(me.requests.send(r)),
                    _ => {}
                },
                None => return Ok(()),
            },
            () = me.changed.notified() => tell(&mut write, &Said::Reload).await?,
        }
    }
}
