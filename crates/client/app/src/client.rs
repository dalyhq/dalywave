//! Ядро приложения целиком: вход, сервер, медиатека, плеер. Экраны зовут [`Client::call`] и слушают
//! события [`Host::event`](crate::config::Host::event).
//!
//! Потоки: сеть и база — на общих потоках tokio; плеер — в своём (`dw-core`), туда уходят задания; звук —
//! в потоках движка.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use dalywave_audio::Event;
use dalywave_protocol::{
    catalog::Track,
    connect::{ConnectDevicePatch, PlayContext, RepeatMode, TransitionMode},
    events::EndReason,
    realtime::ServerEvent,
    settings::UserSettings,
    stream::TrackStream,
    sync::SyncEntity,
    versions::VersionKind,
    wave::{WaveSeed, WaveSettings},
};
use reqwest::Method;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tokio::{runtime::Handle, sync::mpsc};
use uuid::Uuid;

use crate::{
    app::{App, Fut, Kind, Me, Output, Radio, Strings},
    auth::{Auth, Session},
    backend::Server,
    config::{Config, Host, Secrets},
    engine::{self, Player, Sound},
    error::{AppError, AppResult},
    live::{Incoming, Live},
    mixes::Mixes,
    net::Net,
    offline::{Offline, Read, SettingsPatch, SystemDownload},
    outbox::Outbox,
    server,
    settings::{DEMO_SERVER, Settings, StoredEq},
};

/// Копию файла в играемом формате сервер делает за пару секунд — столько раз спросить снова.
const PREPARE_TRIES: usize = 30;

pub type Reply = AppResult<Vec<u8>>;
type Job = Box<dyn FnOnce(App) -> Fut<()> + Send>;

/// Общее для всех потоков.
pub struct Shared {
    pub cfg: Config,
    pub settings: Arc<Settings>,
    pub net: Arc<Net>,
    pub auth: Arc<Auth>,
    pub offline: Arc<Offline>,
    pub outbox: Arc<Outbox>,
    pub host: Arc<dyn Host>,
    pub live: OnceLock<Live>,
    pub rt: Handle,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub desktop: crate::desktop::Desktop,
    visible: AtomicBool,
    /// Последняя позиция, о которой узнали экраны: когда, где, длительность, идёт ли.
    shown_position: Mutex<Option<(Instant, i64, i64, bool)>>,
    jobs: mpsc::UnboundedSender<Job>,
}

/// Что из медиатеки можно взять с устройства.
#[derive(Debug)]
enum Local {
    /// Сначала с устройства: база синхронизирована с сервером в фоне.
    First(Read),
    /// С сервера (там полнее), а без сети — с устройства.
    Fallback(Read),
    No,
}

fn read(what: &str) -> Read {
    Read {
        what: what.into(),
        ..Read::default()
    }
}

/// Чему в локальной базе соответствует запрос.
fn local(method: &Method, path: &str, body: Option<&Value>) -> Local {
    let (bare, query) = path.split_once('?').unwrap_or((path, ""));
    let query: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();
    let get = |k: &str| query.iter().find(|q| q.0 == k).map(|q| q.1.clone());
    let only = |keys: &[&str]| query.iter().all(|q| keys.contains(&q.0.as_str()));
    let parts: Vec<&str> = bare.trim_start_matches("/api/").split('/').collect();
    let id = parts.get(1).and_then(|s| s.parse::<Uuid>().ok());
    let one = |what: &str| Read { id, ..read(what) };
    if *method == Method::POST && bare == "/api/tracks/lookup" {
        let ids = body.and_then(|b| serde_json::from_value(b["ids"].clone()).ok());
        return ids.map_or(Local::No, |ids| {
            Local::Fallback(Read {
                ids,
                ..read("tracks")
            })
        });
    }
    if *method != Method::GET {
        return Local::No;
    }
    match (parts.as_slice(), id) {
        (["library"], _) => Local::First(read("overview")),
        (["library", "tracks"], _) if only(&["cursor", "limit"]) => Local::First(Read {
            cursor: get("cursor"),
            limit: get("limit").and_then(|l| l.parse().ok()),
            ..read("liked")
        }),
        (["library", "albums"], _) if only(&["limit"]) => Local::First(read("albums")),
        (["library", "artists"], _) if only(&["limit"]) => Local::First(read("artists")),
        (["playlists"], _) => Local::First(read("playlists")),
        (["playlists", _], Some(_)) => Local::First(one("playlist")),
        (["albums", _], Some(_)) => Local::Fallback(one("album")),
        (["artists", _], Some(_)) => Local::Fallback(one("artist")),
        (["tracks", _], Some(id)) => Local::Fallback(Read {
            id: Some(id),
            ids: vec![id],
            ..read("tracks")
        }),
        (["search"], _) => Local::Fallback(Read {
            q: get("q"),
            limit: get("limit").and_then(|l| l.parse().ok()),
            ..read("search")
        }),
        _ => Local::No,
    }
}

/// После такого запроса базу надо синхронизировать, чтобы экраны сразу видели перемену.
fn changes_library(method: &Method, path: &str) -> bool {
    let bare = path.split('?').next().unwrap_or(path);
    let quiet = [
        "/describe",
        "/describe/more",
        "/set/preview",
        "/invite",
        "/embed",
    ];
    *method != Method::GET
        && ["/api/library", "/api/playlists", "/api/playlist-folders"]
            .iter()
            .any(|p| bare.starts_with(p))
        && !quiet.iter().any(|q| bare.ends_with(q))
}

impl Shared {
    /// Позиция не там, где её досчитает экран: другая песня, перемотка, пауза. Запоминает новую.
    pub fn position_jumped(&self, p: &Value) -> bool {
        let num = |k: &str| p[k].as_i64().unwrap_or(0);
        let (at, length, moving) = (num("positionMs"), num("durationMs"), p["moving"] == true);
        let mut shown = crate::lock(&self.shown_position);
        let same = shown.is_some_and(|(when, from, len, went)| {
            let passed = if went {
                when.elapsed().as_millis() as i64
            } else {
                0
            };
            len == length && went == moving && (from + passed - at).abs() < 1000
        });
        if !same {
            *shown = Some((Instant::now(), at, length, moving));
        }
        !same
    }

    pub fn forget_position(&self) {
        *crate::lock(&self.shown_position) = None;
    }

    pub fn visible(&self) -> bool {
        self.visible.load(Ordering::Relaxed)
    }

    pub fn server(&self) -> String {
        self.settings.server_url()
    }

    /// Адрес из ответа сервера: полный или от корня.
    pub fn url(&self, path: &str) -> String {
        if path.starts_with('/') {
            format!("{}{path}", self.server())
        } else {
            path.into()
        }
    }

    pub fn emit(&self, name: &str, v: &impl Serialize) {
        if let Ok(json) = serde_json::to_string(v) {
            self.host.event(name, &json);
        }
    }

    /// Задание потоку плеера.
    fn job(&self, f: impl FnOnce(App) -> Fut<()> + Send + 'static) {
        let _ = self.jobs.send(Box::new(f));
    }

    fn quick(&self, f: impl FnOnce(&App) + Send + 'static) {
        self.job(move |a| {
            f(&a);
            Box::pin(async {})
        });
    }

    /// Запрос к серверу как есть.
    async fn send(&self, method: Method, path: &str, body: Option<&Value>) -> Reply {
        if self.offline.forced() {
            return Err(AppError::offline());
        }
        let expired = self.net.expired();
        let r = self
            .net
            .send(&self.server(), method.clone(), path, body)
            .await;
        match &r {
            Ok(_) => self.offline.set_reachable(true),
            // Один сорвавшийся запрос ещё не «нет сети»: это решит синхронизация
            Err(e) if e.is_network() => self.offline.poke(),
            Err(_) => {}
        }
        if let Err(e) = &r {
            let path = path.split('?').next().unwrap_or(path);
            log::info!("{method} {path}: {} {e}", e.status);
        }
        if self.net.expired() != expired {
            self.emit("auth.expired", &Value::Null);
        }
        Ok(r?.1)
    }

    pub async fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> AppResult<T> {
        let reply = self.send(method, path, body.as_ref()).await?;
        // `204`: ответа нет
        let reply: &[u8] = if reply.is_empty() { b"null" } else { &reply };
        serde_json::from_slice(reply).map_err(AppError::internal)
    }

    /// Запрос экрана: медиатека — из базы устройства, каталог без сети — тоже.
    pub async fn api(self: &Arc<Self>, method: Method, path: &str, body: Option<Value>) -> Reply {
        let from_store = |q: Read| {
            let sh = self.clone();
            async move {
                let single = q.what == "tracks" && q.id.is_some();
                let found = sh.rt.spawn_blocking({
                    let sh = sh.clone();
                    move || sh.offline.read(&q)
                });
                let mut found = found.await.ok()?.ok()??;
                if single {
                    found = found["items"].get(0)?.clone();
                }
                Some(found)
            }
        };
        let mut reply = match local(&method, path, body.as_ref()) {
            Local::First(q) => match from_store(q).await {
                Some(v) => serde_json::to_vec(&v)?,
                None => self.send(method.clone(), path, body.as_ref()).await?,
            },
            Local::Fallback(q) => {
                let r = if self.offline.offline_now() {
                    Err(AppError::offline())
                } else {
                    self.send(method.clone(), path, body.as_ref()).await
                };
                match r {
                    Err(e) if e.is_network() => serde_json::to_vec(&from_store(q).await.ok_or(e)?)?,
                    r => r?,
                }
            }
            Local::No => self.send(method.clone(), path, body.as_ref()).await?,
        };
        if changes_library(&method, path) {
            self.offline.sync_now().await;
        }
        if path.split('?').next() == Some("/api/settings") {
            self.adopt_settings(&reply);
        }
        // Удалил аккаунт — его музыка не остаётся на устройстве
        if method == Method::DELETE && path == "/api/auth/me" {
            let _ = self
                .offline
                .erase()
                .inspect_err(|e| log::warn!("offline: could not erase: {e}"));
        }
        if self.cfg.strings.contains_key("mix.dailyMix")
            && let Ok(mut v) = serde_json::from_slice::<Value>(&reply)
        {
            Mixes(&self.cfg.strings).translate(&mut v, 0);
            reply = serde_json::to_vec(&v)?;
        }
        Ok(reply)
    }

    fn adopt_settings(&self, reply: &[u8]) {
        if let Ok(s) = serde_json::from_slice::<UserSettings>(reply) {
            self.quick(move |a| a.set_account(s));
        }
    }

    async fn load_settings(&self) {
        match self.send(Method::GET, "/api/settings", None).await {
            Ok(r) => self.adopt_settings(&r),
            Err(e) => log::info!("settings not loaded: {e}"),
        }
    }

    /// Поток трека; `None` — на сервере его нет. Качество — по сети устройства и настройкам слушателя.
    pub async fn stream(&self, track: Uuid) -> AppResult<Option<TrackStream>> {
        let cellular = self.offline.network() == crate::config::NetKind::Cellular;
        let network = if cellular { "cellular" } else { "wifi" };
        let path = format!("/api/tracks/{track}/stream?network={network}");
        for _ in 0..=PREPARE_TRIES {
            match self.json::<TrackStream>(Method::GET, &path, None).await {
                Ok(TrackStream::Preparing(p)) => {
                    let wait = u64::from(p.retry_after_ms).clamp(500, 5000);
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                }
                Ok(s) => return Ok(Some(s)),
                Err(e) if e.status == 404 => return Ok(None),
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }

    /// Анализ трека для «Диджея»: у скачанного — с устройства.
    pub async fn analysis(&self, track: Uuid) -> AppResult<Option<Vec<u8>>> {
        if let Some(a) = self.offline.analysis(track) {
            return Ok(Some(a));
        }
        if self.offline.offline_now() {
            return Ok(None);
        }
        let path = format!("/api/tracks/{track}/analysis");
        match self.send(Method::GET, &path, None).await {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.status == 404 => Ok(None),
            Err(e) => Err(e),
        }
    }

    fn session(&self) -> Option<Session> {
        self.auth.session(&self.net, &self.server())
    }

    fn server_view(&self) -> Value {
        json!({
            "url": self.server(),
            "chosen": self.settings.server_chosen(self.net.token(&self.server()).is_some()),
            "recent": self.settings.stored().recent_servers,
            "demo": self.cfg.demo_server.as_deref().unwrap_or(DEMO_SERVER),
        })
    }

    /// Вошли, вышли или сменили сервер.
    fn account_changed(&self) {
        self.net.forget_token();
        if let Some(l) = self.live.get() {
            l.reconnect();
        }
        self.offline.account_changed();
        self.emit(
            "session",
            &json!({ "server": self.server_view(), "session": self.session() }),
        );
        self.offline.emit_state(true);
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(d) = self.desktop.get() {
            d.account_changed();
        }
    }

    fn on_live(self: &Arc<Self>, i: Incoming) {
        match i {
            Incoming::Open { again } => {
                self.offline.set_reachable(true);
                self.emit("live.open", &json!({ "again": again }));
                self.outbox.flush_soon();
                let sh = self.clone();
                self.rt.spawn(async move { sh.load_settings().await });
            }
            Incoming::Closed => self.emit("live.closed", &Value::Null),
            Incoming::Event(parsed, raw) => {
                if let Some(ServerEvent::LibraryChanged(c)) = parsed.as_deref() {
                    // Чужие изменения медиатеки — сначала в базу: экраны перечитают её по `offline.synced`
                    self.offline.poke();
                    if c.entities.contains(&SyncEntity::Settings) {
                        let sh = self.clone();
                        self.rt.spawn(async move { sh.load_settings().await });
                    }
                }
                self.emit("live", &raw);
                if let Some(e) = parsed {
                    self.quick(move |a| a.on_live(*e));
                }
            }
        }
    }
}

pub struct Client {
    sh: Arc<Shared>,
    player: Arc<Player>,
    #[cfg(target_os = "macos")]
    _outputs: Option<dalywave_audio::devices::DeviceWatch>,
    /// Последним: при закрытии ждать висящие запросы незачем.
    rt: Option<tokio::runtime::Runtime>,
}

impl Drop for Client {
    fn drop(&mut self) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        self.sh.desktop.stop();
        if let Some(rt) = self.rt.take() {
            rt.shutdown_background();
        }
    }
}

fn args<T: DeserializeOwned>(v: &Value) -> AppResult<T> {
    serde_json::from_value(v.clone()).map_err(AppError::invalid)
}

fn arg<T: DeserializeOwned>(v: &Value, key: &str) -> AppResult<T> {
    serde_json::from_value(v[key].clone()).map_err(|e| AppError::invalid(format!("«{key}»: {e}")))
}

fn ok(v: impl Serialize) -> Reply {
    Ok(serde_json::to_vec(&v)?)
}

/// Нажатие — в журнал; громкость едет за пальцем, её не пишем.
fn note(name: &str, b: &Value) {
    if matches!(name, "player.volume" | "player.previewControl") {
        return;
    }
    let shown: Vec<String> = b
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(_, v)| !v.is_null())
        .map(|(k, v)| match (v, v.get("title").and_then(Value::as_str)) {
            (Value::Array(a), _) => format!("{k}: {} шт.", a.len()),
            (_, Some(title)) => format!("{k}: «{title}»"),
            _ => format!(
                "{k}: {}",
                v.to_string().chars().take(80).collect::<String>()
            ),
        })
        .collect();
    log::info!("нажато: {name} {}", shown.join(", "));
}

fn done() -> Reply {
    Ok(b"null".to_vec())
}

impl Client {
    pub fn start(cfg: Config, host: Arc<dyn Host>, secrets: Arc<dyn Secrets>) -> AppResult<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("dw-net")
            .enable_all()
            .build()
            .map_err(AppError::internal)?;
        crate::journal::start(
            &cfg.log_dir
                .clone()
                .unwrap_or_else(|| cfg.data_dir.join("logs")),
        );
        log::info!(
            "---- DalyWave {} на {} ----",
            cfg.version,
            cfg.platform.as_str()
        );
        let settings = Arc::new(Settings::load(&cfg));
        let outbox = Arc::new(Outbox::new(cfg.data_dir.join("events.json")));
        if let Some(events) = settings.import_legacy(&cfg.legacy) {
            outbox.adopt(events);
        }
        let net = Arc::new(Net::new(&cfg.user_agent(), secrets));
        let auth = Arc::new(Auth::new(&cfg));
        let offline = Arc::new(Offline::new(
            &cfg,
            net.clone(),
            settings.clone(),
            auth.clone(),
            host.clone(),
        ));
        let (jobs, mut rx) = mpsc::unbounded_channel::<Job>();
        let sh = Arc::new(Shared {
            settings,
            net,
            auth,
            offline,
            outbox,
            host,
            live: OnceLock::new(),
            rt: rt.handle().clone(),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            desktop: Default::default(),
            visible: AtomicBool::new(true),
            shown_position: Mutex::new(None),
            jobs,
            cfg,
        });
        let s = sh.clone();
        let player = Player::start(&sh, move |e| on_audio(&s, e));

        let me = Me {
            platform: sh.cfg.platform,
            kind: sh.cfg.kind,
            version: sh.cfg.version.clone(),
            mobile: sh.cfg.mobile(),
        };
        let (s, p) = (sh.clone(), player.clone());
        std::thread::Builder::new()
            .name("dw-core".into())
            .spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_time()
                    .build()
                    .expect("поток плеера");
                let strings = Strings::from_map(&s.cfg.strings);
                tokio::task::LocalSet::new().block_on(&rt, async move {
                    let sound = Sound {
                        player: p,
                        sh: s.clone(),
                    };
                    let app = App::new(
                        me,
                        strings,
                        s.settings.clone(),
                        std::rc::Rc::new(sound),
                        std::rc::Rc::new(Server(s.clone())),
                    );
                    drop(s);
                    while let Some(job) = rx.recv().await {
                        // Задания начинаются по порядку; дальше каждое живёт своей жизнью
                        tokio::task::spawn_local(job(app.clone()));
                    }
                });
            })
            .map_err(AppError::internal)?;

        let s = Arc::downgrade(&sh);
        let target: crate::live::Target = Arc::new(move || {
            let sh = s.upgrade()?;
            let server = sh.server();
            let token = sh.net.token(&server).filter(|_| !sh.offline.forced())?;
            Some((server, token))
        });
        let s = sh.clone();
        let _ = sh
            .live
            .set(Live::start(rt.handle(), target, move |i| s.on_live(i)));
        sh.offline.start(rt.handle());
        let s = sh.clone();
        rt.spawn(async move {
            let outbox = s.outbox.clone();
            let send = |batch: Value| {
                let s = s.clone();
                async move {
                    if s.net.token(&s.server()).is_none() {
                        return Err(AppError::offline());
                    }
                    let r = s.send(Method::POST, "/api/events", Some(&batch)).await;
                    r.map(|_| ())
                }
            };
            outbox.run(send).await;
        });
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        sh.desktop.start(&sh);
        Ok(Self {
            #[cfg(target_os = "macos")]
            _outputs: watch_outputs(&sh, &player),
            sh,
            player,
            rt: Some(rt),
        })
    }

    /// Команда плееру, ответа которой экран не ждёт.
    fn play(&self, f: impl FnOnce(App) -> Fut<()> + Send + 'static) -> Reply {
        self.sh.job(f);
        done()
    }

    fn quick(&self, f: impl FnOnce(&App) + Send + 'static) -> Reply {
        self.sh.quick(f);
        done()
    }

    /// Вызов экрана: ответ придёт в `reply` — сразу или из потока ядра.
    pub fn call(&self, name: &str, body: Value, reply: impl FnOnce(Reply) + Send + 'static) {
        match name {
            "state" => {
                let (sh, p) = (self.sh.clone(), self.player.clone());
                self.sh.job(move |app| {
                    let v = json!({
                        "server": sh.server_view(),
                        "session": sh.session(),
                        "offline": sh.offline.status().ok(),
                        "player": app.view(),
                        "eq": sh.settings.stored().eq,
                        "sleep": engine::sleep_view(p.engine().and_then(|e| e.snapshot().sleep)),
                        "account": app.account(),
                    });
                    reply(ok(v));
                    Box::pin(async {})
                });
            }
            "player.preview" => match (arg(&body, "track"), arg::<Option<u64>>(&body, "startMs")) {
                (Ok(t), Ok(at)) => self.sh.job(move |a| {
                    Box::pin(async move { reply(ok(a.start_preview(t, at.unwrap_or(0)).await)) })
                }),
                (Err(e), _) | (_, Err(e)) => reply(Err(e)),
            },
            _ if name.starts_with("player.")
                || name.starts_with("queue.")
                || name.starts_with("wave.")
                || name.starts_with("connect.")
                || name.starts_with("library.") =>
            {
                let r = self.control(name, &body);
                if let Err(e) = &r {
                    // Экран отказ не показывает: без записи нажатие просто «ничего не делает»
                    log::warn!("отказ: {name}: {e}");
                }
                reply(r);
            }
            _ => {
                let (sh, p, name) = (self.sh.clone(), self.player.clone(), name.to_string());
                self.sh
                    .rt
                    .spawn(async move { reply(request(&sh, &p, &name, body).await) });
            }
        }
    }

    fn control(&self, name: &str, b: &Value) -> Reply {
        note(name, b);
        match name {
            "player.play" => self.play(|a| Box::pin(async move { a.play().await })),
            "player.pause" => self.quick(|a| a.pause()),
            "player.toggle" => self.play(|a| Box::pin(async move { a.toggle().await })),
            "player.next" => self.play(|a| a.next(EndReason::Skipped)),
            "player.prev" => self.play(|a| a.prev()),
            "player.seek" => {
                let ms = arg(b, "positionMs")?;
                self.quick(move |a| a.seek(ms))
            }
            "player.seekBy" => {
                let by: i64 = arg(b, "offsetMs")?;
                self.quick(move |a| a.seek(a.position_now().saturating_add_signed(by)))
            }
            "player.playTracks" => {
                let tracks: Vec<Track> = arg(b, "tracks")?;
                let context: PlayContext = arg(b, "context")?;
                let index = arg::<Option<usize>>(b, "index")?.unwrap_or(0);
                let shuffle = arg::<Option<bool>>(b, "shuffle")?.unwrap_or(false);
                self.play(move |a| a.play_tracks(tracks, index, context, shuffle))
            }
            "player.volume" => {
                let v = arg(b, "volume")?;
                self.quick(move |a| a.set_volume(v))
            }
            "player.muted" => {
                let v = arg(b, "muted")?;
                self.quick(move |a| a.set_muted(v))
            }
            "player.transition" => {
                let v: TransitionMode = arg(b, "mode")?;
                self.quick(move |a| a.set_transition(v))
            }
            "player.expressiveness" => {
                let v = arg(b, "value")?;
                self.quick(move |a| a.set_expressiveness(v))
            }
            "player.normalize" => {
                let v = arg(b, "on")?;
                self.quick(move |a| a.set_normalize(v))
            }
            "player.shuffle" => match arg(b, "on")? {
                Some(on) => self.quick(move |a| a.set_shuffle(on)),
                None => self.quick(|a| a.cycle_shuffle()),
            },
            "player.repeat" => match arg::<Option<RepeatMode>>(b, "mode")? {
                Some(m) => self.quick(move |a| a.set_repeat(m)),
                None => self.quick(|a| a.cycle_repeat()),
            },
            "player.version" => {
                let kind: VersionKind = arg(b, "kind")?;
                self.play(move |a| Box::pin(async move { a.switch_version(kind).await }))
            }
            "player.previewControl" => {
                let (playing, gain) = (arg(b, "playing")?, arg(b, "gain")?);
                self.quick(move |a| a.control_preview(playing, gain))
            }
            "player.previewStop" => {
                let resume = arg::<Option<bool>>(b, "resume")?.unwrap_or(true);
                self.play(move |a| Box::pin(async move { a.stop_preview(resume).await }))
            }
            "queue.jump" => {
                let uid = arg(b, "uid")?;
                self.play(move |a| a.jump_to(uid))
            }
            "queue.playNext" => {
                let t = arg(b, "track")?;
                self.play(move |a| a.play_next(t))
            }
            "queue.add" => {
                let (tracks, title) = (arg(b, "tracks")?, arg(b, "title")?);
                self.play(move |a| a.enqueue(tracks, title))
            }
            "queue.remove" => {
                let uid: String = arg(b, "uid")?;
                self.quick(move |a| a.remove(&uid))
            }
            "queue.clear" => self.quick(|a| a.clear_manual()),
            "queue.move" => {
                let (from, to) = (arg(b, "from")?, arg(b, "to")?);
                self.quick(move |a| a.move_manual(from, to))
            }
            "queue.keep" | "queue.drop" => {
                let (uid, keep): (String, _) = (arg(b, "uid")?, name == "queue.keep");
                self.quick(move |a| {
                    if keep {
                        a.keep_suggestion(&uid)
                    } else {
                        a.drop_suggestion(&uid)
                    }
                })
            }
            "wave.start" => {
                let settings: Option<WaveSettings> = arg(b, "settings")?;
                let radio = match arg::<Option<WaveSeed>>(b, "seed")? {
                    Some(seed) => Some(Radio {
                        seed,
                        title: arg::<Option<String>>(b, "title")?.unwrap_or_default(),
                    }),
                    None => None,
                };
                self.play(move |a| a.start_wave(settings, radio))
            }
            "wave.set" => {
                let w = arg(b, "settings")?;
                self.quick(move |a| a.set_wave(w))
            }
            "wave.cancel" => self.quick(|a| a.cancel_wave()),
            "wave.dislike" => {
                let t: Option<Track> = arg(b, "track")?;
                self.play(move |a| Box::pin(async move { a.dislike(t).await }))
            }
            "wave.notNow" => self.play(|a| Box::pin(async move { a.not_now().await })),
            "wave.more" => self.quick(|a| a.more_like_this()),
            "library.like" => {
                let t: Option<Track> = arg(b, "track")?;
                self.play(move |a| Box::pin(async move { a.toggle_like(t).await }))
            }
            "library.mark" => {
                let (kind, id): (Kind, Uuid) = (arg(b, "kind")?, arg(b, "id")?);
                let (title, on): (Option<String>, bool) = (arg(b, "title")?, arg(b, "on")?);
                self.play(move |a| {
                    Box::pin(async move {
                        a.mark(kind, id, title.unwrap_or_default(), on, false).await;
                    })
                })
            }
            "connect.select" => {
                let id: String = arg(b, "id")?;
                self.play(move |a| Box::pin(async move { a.select_device(&id).await }))
            }
            "connect.here" => {
                let play = arg(b, "play")?;
                self.play(move |a| Box::pin(async move { a.continue_here(play).await }))
            }
            "connect.update" => {
                let (id, patch): (String, ConnectDevicePatch) = (arg(b, "id")?, arg(b, "patch")?);
                self.play(move |a| Box::pin(async move { a.update_device(id, patch).await }))
            }
            "connect.outputs" => {
                let list: Vec<Output> = arg(b, "outputs")?;
                self.quick(move |a| a.outputs_changed(list))
            }
            "connect.locked" => {
                let on = arg(b, "on")?;
                self.quick(move |a| a.screen_locked(on))
            }
            other => Err(AppError::invalid(format!("нет команды «{other}»"))),
        }
    }

    /// Нажали кнопку уведомления.
    pub fn act(&self, id: u64) {
        self.sh.quick(move |a| a.act(id));
    }

    /// Человек коснулся приложения.
    pub fn touched(&self) {
        self.sh.quick(|a| a.touched());
    }

    /// Приложение на экране или ушло с него.
    pub fn set_visible(&self, on: bool) {
        self.sh.visible.store(on, Ordering::Relaxed);
        if on {
            if let Some(l) = self.sh.live.get().filter(|l| !l.is_open()) {
                l.reconnect();
            }
            self.sh.offline.poke();
        } else {
            self.sh.outbox.flush_soon();
        }
        self.sh.quick(move |a| {
            a.set_visible(on);
            if on {
                a.show_position();
            }
        });
    }

    /// Сеть сменилась: Wi-Fi, сотовая, пропала или появилась.
    pub fn network_changed(&self) {
        if let Some(l) = self.sh.live.get() {
            l.reconnect();
        }
        self.sh.offline.poke();
        self.sh.offline.emit_state(true);
    }

    /// iPhone: система сообщает о загрузке, которую ведёт сама.
    pub fn system_download(&self, ev: Value) {
        let _in = self.sh.rt.enter();
        let done = args(&ev).and_then(|e: SystemDownload| self.sh.offline.system_download(e));
        if let Err(e) = done {
            log::warn!("offline: {e}");
        }
    }

    /// Звук: система сменила маршрут, перезапустила аудиосервер, просит играть тише.
    pub fn route_changed(&self) {
        self.player.send(|e| e.route_changed());
    }

    pub fn reopen_output(&self) {
        self.player.send(|e| {
            #[cfg(target_os = "ios")]
            if let Err(err) = dalywave_audio::apple::activate_audio_session() {
                log::error!("audio session: {err}");
            }
            e.reopen_output("система перезапустила звук");
        });
    }

    pub fn duck(&self, on: bool) {
        self.player.duck(on);
    }

    /// Уровень звука для визуализации — только пока её видно.
    pub fn set_levels(&self, on: bool) {
        self.player.send(move |e| e.set_levels(on));
    }

    /// Приложение закрывается: досчитать прослушивание и сохранить.
    pub fn close(&self) {
        let (tx, rx) = crossbeam_channel::bounded::<()>(1);
        self.sh.quick(move |a| {
            a.closing();
            let _ = tx.send(());
        });
        let _ = rx.recv_timeout(Duration::from_millis(1500));
        let sh = self.sh.clone();
        let sent = self.sh.rt.spawn(async move {
            let s = sh.clone();
            let send = async move |b: Value| {
                let r = s.send(Method::POST, "/api/events", Some(&b)).await;
                r.map(|_| ())
            };
            let _ = sh.outbox.flush(send).await;
        });
        let _ = self
            .sh
            .rt
            .block_on(async { tokio::time::timeout(Duration::from_secs(2), sent).await });
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(d) = self.sh.desktop.get() {
            d.close();
        }
    }
}

/// Запросы, которым плеер не нужен.
async fn request(sh: &Arc<Shared>, p: &Arc<Player>, name: &str, b: Value) -> Reply {
    match name {
        "api" => {
            let method: String = arg(&b, "method")?;
            let method = Method::from_bytes(method.as_bytes()).map_err(AppError::invalid)?;
            let body = Some(b["body"].clone()).filter(|v| !v.is_null());
            sh.api(method, &arg::<String>(&b, "path")?, body).await
        }
        "upload" => {
            let (path, file): (String, PathBuf) = (arg(&b, "path")?, arg(&b, "file")?);
            let method = arg::<Option<String>>(&b, "method")?.unwrap_or_else(|| "POST".into());
            let method = Method::from_bytes(method.as_bytes()).map_err(AppError::invalid)?;
            let (id, s) = (b["id"].clone(), sh.clone());
            let progress =
                move |v: f64| s.emit("upload.progress", &json!({ "id": id, "progress": v }));
            let reply = sh
                .net
                .upload(
                    &sh.server(),
                    method.clone(),
                    &path,
                    &file,
                    &arg::<String>(&b, "mime")?,
                    progress,
                )
                .await?;
            if changes_library(&method, &path) {
                sh.offline.sync_now().await;
            }
            Ok(reply)
        }
        "download" => {
            let (path, to): (String, PathBuf) = (arg(&b, "path")?, arg(&b, "to")?);
            sh.net.download(&sh.server(), &path, &to).await?;
            done()
        }
        "server.check" => ok(server::check(&sh.net.http, &arg::<String>(&b, "url")?).await?),
        "server.set" => {
            let (url, title): (Option<String>, Option<String>) =
                (arg(&b, "url")?, arg(&b, "name")?);
            let before = sh.server();
            let now = sh
                .settings
                .set_server_url(url.as_deref(), title.as_deref())?;
            if before != now {
                sh.quick(|a| a.reset());
            }
            sh.account_changed();
            ok(sh.server_view())
        }
        "server.forget" => {
            let url: String = arg(&b, "url")?;
            sh.settings
                .update(|s| s.recent_servers.retain(|r| r.url != url));
            ok(sh.server_view())
        }
        "auth.begin" => {
            let demo = arg::<Option<bool>>(&b, "demo")?.unwrap_or(false);
            let redirect: String = arg(&b, "redirect")?;
            ok(sh.auth.begin(&sh.cfg, &sh.server(), &redirect, demo)?)
        }
        "auth.complete" => {
            let url: String = arg(&b, "url")?;
            let session = sh.auth.complete(&sh.cfg, &sh.net, &url).await?;
            if session.is_some() {
                sh.account_changed();
                sh.load_settings().await;
            }
            ok(session)
        }
        "auth.cancel" => {
            sh.auth.cancel();
            done()
        }
        "auth.logout" => {
            sh.quick(|a| a.reset());
            sh.auth.logout(&sh.net, &sh.server()).await?;
            sh.account_changed();
            done()
        }
        "auth.save" => {
            // Свежие сведения о человеке из `/api/auth/me`
            let session = sh.session().map(|s| Session {
                user: b["user"].clone(),
                ..s
            });
            if let Some(s) = &session {
                sh.auth.save(s);
                sh.offline.account_changed();
            }
            ok(session)
        }
        "analysis" => {
            let found = sh.analysis(arg(&b, "trackId")?).await?;
            Ok(found.unwrap_or_else(|| b"null".to_vec()))
        }
        "offline.status" => ok(sh.offline.status()?),
        "offline.settings" => ok(sh
            .offline
            .set_settings(&args::<SettingsPatch>(&b)?)
            .inspect(|_| {
                // «Без сети» рвёт и связь: пульты не должны видеть это устройство
                if let Some(l) = sh.live.get() {
                    l.reconnect();
                }
            })?),
        "offline.sync" => {
            sh.offline.sync_now().await;
            done()
        }
        "offline.pin" => {
            let (kind, id, on): (String, _, _) = (arg(&b, "kind")?, arg(&b, "id")?, arg(&b, "on")?);
            ok(sh.offline.pin(&kind, id, on)?)
        }
        "offline.clear" => ok(sh.offline.clear()?),
        "offline.downloads" => ok(sh.offline.downloads()?),
        "offline.reserve" => ok(sh.offline.reserve()?),
        "audio.eq" => {
            engine::set_eq(sh, p, args::<StoredEq>(&b)?)?;
            done()
        }
        "audio.sleep" => {
            let t: Option<engine::Sleep> = arg(&b, "timer")?;
            p.send(move |e| e.set_sleep(t.map(Into::into)));
            done()
        }
        "audio.outputs" => ok(engine::outputs(p)?),
        "audio.output" => {
            let id: Option<String> = arg(&b, "id")?;
            sh.settings.update(|s| s.audio_output = id.clone());
            p.send(move |e| e.set_output_device(id));
            done()
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        _ if dalywave_desktop::Services::owns(name) => {
            let services = sh.desktop.get();
            let services = services.ok_or_else(|| AppError::internal("ядро остановлено"))?;
            ok(services.call(name, &b).await?)
        }
        other => Err(AppError::invalid(format!("нет вызова «{other}»"))),
    }
}

/// Событие движка: позиция и смены — плееру, уровни и вывод — сразу экранам.
fn on_audio(sh: &Arc<Shared>, e: Event) {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    if let Some(d) = sh.desktop.get() {
        d.on_audio(&e);
    }
    match &e {
        Event::Level(l) => {
            if sh.visible() {
                sh.emit(
                    "player.level",
                    &json!({ "rms": l.rms, "peak": l.peak, "bands": l.bands }),
                );
            }
            return;
        }
        Event::Sleep(s) => return sh.emit("audio.sleep", &engine::sleep_view(Some(*s))),
        Event::Output {
            sample_rate,
            channels,
            reason,
        } => {
            log::info!("player: output {sample_rate} Hz {channels} ch ({reason})");
            return sh.emit("audio.outputs", &Value::Null);
        }
        Event::Error { id, message, .. } => {
            log::warn!("player: {}: {message}", id.as_deref().unwrap_or("?"));
        }
        Event::TrackChanged { track, reason, .. } => {
            log::info!(
                "движок: начал «{}» [{}] ({reason:?})",
                track.title,
                track.id
            );
        }
        Event::FirstAudio { latency_ms, .. } => {
            log::info!("player: sound in {latency_ms:.0} ms");
            return;
        }
        Event::TrackInfo { info, .. } => {
            log::info!("player: {info}");
            return;
        }
        Event::State(s) => log::info!("движок: {s:?}"),
        Event::Buffering(b) => log::info!("движок: ждёт данных — {b}"),
        Event::QueueEnded => log::info!("движок: очередь кончилась"),
        Event::OutputStalled { .. } => log::warn!("движок: вывод звука встал"),
        Event::OutputRecovered => log::info!("движок: вывод звука вернулся"),
        _ => {}
    }
    sh.quick(move |a| a.on_audio(&e));
}

/// Mac: устройства появились или пропали. Пропали наушники, пока играла музыка, — это «Где играть».
#[cfg(target_os = "macos")]
fn watch_outputs(
    sh: &Arc<Shared>,
    player: &Arc<Player>,
) -> Option<dalywave_audio::devices::DeviceWatch> {
    if sh.cfg.silent {
        return None;
    }
    let (tx, rx) = crossbeam_channel::unbounded::<()>();
    let (sh, player) = (Arc::downgrade(sh), Arc::downgrade(player));
    std::thread::Builder::new()
        .name("dw-outputs".into())
        .spawn(move || {
            while rx.recv().is_ok() {
                // Перемены приходят пачкой
                std::thread::sleep(Duration::from_millis(300));
                while rx.try_recv().is_ok() {}
                let (Some(sh), Some(p)) = (sh.upgrade(), player.upgrade()) else {
                    return;
                };
                p.send(|e| e.route_changed());
                let Ok(list) = engine::outputs(&p) else {
                    continue;
                };
                sh.emit("audio.outputs", &list);
                let list = serde_json::to_value(list).and_then(serde_json::from_value);
                if let Ok(list) = list {
                    sh.quick(move |a: &App| a.outputs_changed(list));
                }
            }
        })
        .ok()?;
    let _ = tx.send(());
    dalywave_audio::devices::watch_output_devices(move || {
        let _ = tx.send(());
    })
    .inspect_err(|e| log::warn!("audio outputs: {e}"))
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_requests_are_answered_from_the_device() {
        let id = Uuid::new_v4();
        let first = |p: &str| match local(&Method::GET, p, None) {
            Local::First(r) => r.what,
            _ => String::new(),
        };
        assert_eq!(first("/api/library"), "overview");
        assert_eq!(first("/api/library/tracks?limit=200&cursor=x"), "liked");
        assert_eq!(first("/api/library/albums?limit=200"), "albums");
        assert_eq!(first("/api/library/albums?cursor=x"), "", "дальше — сервер");
        assert_eq!(first("/api/library/upcoming"), "");
        assert_eq!(first(&format!("/api/playlists/{id}")), "playlist");
        assert_eq!(first(&format!("/api/playlists/{id}/invite")), "");
        let Local::Fallback(r) = local(&Method::GET, "/api/search?q=%D0%B0+b&limit=5", None) else {
            panic!("поиск без сети — с устройства");
        };
        assert_eq!((r.q.as_deref(), r.limit), (Some("а b"), Some(5)));
        let body = json!({ "ids": [id] });
        let Local::Fallback(r) = local(&Method::POST, "/api/tracks/lookup", Some(&body)) else {
            panic!("треки без сети — с устройства");
        };
        assert_eq!(r.ids, [id]);
    }

    #[test]
    fn library_changes_are_synced() {
        let c = |m: Method, p: &str| changes_library(&m, p);
        assert!(c(Method::PUT, "/api/library/tracks/1"));
        assert!(c(Method::POST, "/api/playlists/1/items"));
        assert!(!c(Method::GET, "/api/playlists/1"));
        assert!(!c(Method::POST, "/api/playlists/1/set/preview"));
        assert!(!c(Method::PATCH, "/api/settings"));
    }
}
