//! Умный офлайн: локальная база медиатеки, загрузки на устройство и волна без сети.
//!
//! - **База** (`dalywave-store`, SQLite) — своя на каждый сервер: медиатека приходит синхронизацией
//!   (`dalywave-sync`), экраны читают её первой.
//! - **Загрузки** (`dalywave-downloads`): закреплённое человеком и умный запас (набор волны устройства с
//!   сервера) в пределах места. Компьютер и Android качают сами с докачкой, iPhone — фоновой сессией
//!   системы ([`Host::system_downloads`]): загрузка идёт и когда приложение усыплено.
//! - **Волна без сети** (`dalywave-core`): подбор из скачанного по настройкам и пропускам.
//!
//! Плеер играет скачанное первым: ссылка на сервер не нужна вовсе. База и файлы лежат там же, где у
//! прежнего приложения, — скачанное остаётся.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use chrono::{DateTime, Utc};
use dalywave_core::wave::{Candidate, Reaction, Session as WaveSession};
use dalywave_downloads::{ESTIMATED_TRACK_BYTES, FetchError, PlanInput, part_path};
use dalywave_protocol::{
    catalog::Track,
    offline::FileLink,
    wave::{WaveFeedbackKind, WaveSettings},
};
use dalywave_store::{FileState, LocalSearch, NewFile, PinState, PlayRecord, Store};
use dalywave_sync::{Client, SyncError};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Notify;
use uuid::Uuid;

use crate::{
    app::SourceInfo,
    auth::Auth,
    config::{Config, Host, NetKind},
    error::{AppError, AppResult},
    lock,
    net::Net,
    settings::Settings,
};

const GB: u64 = 1024 * 1024 * 1024;
const MIN_LIMIT: u64 = 512 * 1024 * 1024;
/// Синхронизация без поводов — раз в 10 минут; поводы (вход, лайк, закрепление) будят сразу.
const SYNC_EVERY: Duration = Duration::from_secs(600);
/// Набор волны пересобирается так часто, а сыгранное новое — сразу, как его наберётся столько.
const SET_EVERY_HOURS: i64 = 12;
const SET_PLAYED_FRESH: usize = 8;
/// Ссылок за запрос.
const LINK_BATCH: usize = 20;
/// Сколько файлов одновременно качает система.
const SYSTEM_PARALLEL: usize = 4;
/// Ход загрузки трека экрану — не чаще.
const PROGRESS_EVERY: Duration = Duration::from_millis(250);

/// Настройки загрузок этого устройства (хранятся в базе сервера).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OfflineSettings {
    pub limit_bytes: u64,
    /// Качать только по Wi-Fi (на компьютере сотовой сети нет — не влияет).
    pub wifi_only: bool,
    /// Умный запас: набор волны с сервера докачивается сам.
    pub reserve_enabled: bool,
    /// «Без сети»: приложение не ходит на сервер — медиатека, плеер и волна только из скачанного.
    pub force_offline: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub limit_bytes: Option<u64>,
    pub wifi_only: Option<bool>,
    pub reserve_enabled: Option<bool>,
    pub force_offline: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageView {
    pub pinned_bytes: u64,
    pub reserve_bytes: u64,
    pub cache_bytes: u64,
    pub total_bytes: u64,
    pub files: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsView {
    /// Качается сейчас.
    pub active: usize,
    /// Ждёт очереди.
    pub queued: usize,
    pub failed: usize,
    /// Закреплённое, которое не помещается в предел.
    pub over_limit: usize,
    /// Ждёт Wi-Fi (включено «только по Wi-Fi», а сеть сотовая).
    pub waiting_for_wifi: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReserveView {
    pub tracks: usize,
    pub ready: usize,
    pub built_at: Option<String>,
}

/// Всё о загрузках и офлайне для экранов.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineStatus {
    pub online: bool,
    /// `wifi` | `cellular` | `none` | `unknown`
    pub network: &'static str,
    pub synced: bool,
    pub synced_at: Option<String>,
    pub syncing: bool,
    pub settings: OfflineSettings,
    pub usage: UsageView,
    pub downloads: DownloadsView,
    pub pins: Vec<PinState>,
    pub reserve: ReserveView,
}

/// Состояние загрузки трека.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackDownload {
    pub track_id: Uuid,
    /// `queued` | `downloading` | `ready` | `failed`
    pub state: &'static str,
    pub received: u64,
    pub total: u64,
}

/// Умный запас волны: какие треки в нём и какие уже на устройстве.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReserveList {
    /// В порядке загрузки: любимое и новое через одно, лучшие первыми.
    pub track_ids: Vec<Uuid>,
    pub ready_ids: Vec<Uuid>,
    pub built_at: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Read {
    /// `overview` | `liked` | `albums` | `artists` | `playlists` | `playlist` | `album` | `artist` |
    /// `search` | `tracks`
    pub what: String,
    pub id: Option<Uuid>,
    pub ids: Vec<Uuid>,
    pub cursor: Option<String>,
    pub limit: Option<usize>,
    pub q: Option<String>,
}

/// Что сообщила система о файле, который качала сама.
#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "event",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum SystemDownload {
    /// Уже качалось до запуска приложения.
    InFlight {
        track_id: Uuid,
    },
    Progress {
        track_id: Uuid,
        received: u64,
        total: u64,
    },
    /// Файл лежит в `<путь>.part`: проверить и переименовать.
    Finished {
        track_id: Uuid,
    },
    Failed {
        track_id: Uuid,
        error: String,
    },
}

/// База и папка файлов сервера.
struct Ctx {
    server: String,
    store: Mutex<Store>,
    files: PathBuf,
    mobile: bool,
}

impl Ctx {
    fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }

    fn settings(&self) -> OfflineSettings {
        let saved = self.store().meta("settings.offline").ok().flatten();
        saved
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(OfflineSettings {
                limit_bytes: if self.mobile { 4 * GB } else { 20 * GB },
                wifi_only: self.mobile,
                reserve_enabled: true,
                force_offline: false,
            })
    }

    fn save_settings(&self, s: &OfflineSettings) -> AppResult<()> {
        let s = serde_json::to_string(s)?;
        Ok(self.store().set_meta("settings.offline", Some(&s))?)
    }

    fn abs(&self, rel: &str) -> PathBuf {
        self.files.join(rel)
    }

    fn remove(&self, rel: &str) {
        let path = self.abs(rel);
        for p in [
            part_path(&path),
            path.with_extension("resume"),
            path.with_extension("analysis.json"),
            path,
        ] {
            let _ = std::fs::remove_file(p);
        }
    }

    /// Пора пересобрать набор волны: не собирался, устарел или новое из него уже сыграно.
    fn set_due(&self) -> bool {
        let store = self.store();
        let built = store.meta("set.built_at").ok().flatten();
        let built = built.and_then(|s| DateTime::parse_from_rfc3339(&s).ok());
        built.is_none_or(|at| {
            Utc::now() - at.with_timezone(&Utc) > chrono::Duration::hours(SET_EVERY_HOURS)
                || store.played_fresh().unwrap_or(0) >= SET_PLAYED_FRESH
        })
    }

    /// Сколько любимого и нового поместится в запас: место за вычетом закреплённого, треком по ~6 МБ.
    fn set_size(&self, s: &OfflineSettings) -> (u32, u32) {
        let pinned = self.store().usage().map(|u| u.pinned).unwrap_or(0);
        let tracks =
            (s.limit_bytes.saturating_sub(pinned) / ESTIMATED_TRACK_BYTES).min(2000) as u32;
        let fresh = (tracks * 2 / 5).min(400);
        (tracks - fresh, fresh)
    }

    fn candidates(&self) -> AppResult<Vec<Candidate>> {
        Ok(self
            .store()
            .playable_features()?
            .into_iter()
            .map(|f| Candidate {
                track_id: f.track_id,
                title: f.title,
                artist_ids: f.artist_ids,
                artist_names: f.artist_names,
                energy: f.energy,
                valence: f.valence,
                danceability: f.danceability,
                bpm: f.bpm,
                key_camelot: f.key_camelot,
                voice: f.voice,
                language: f.language,
                approachability: f.approachability,
                liked: f.liked,
                set_kind: f.set_kind,
                set_score: f.set_score,
                plays_30d: f.plays_30d,
                skips_30d: f.skips_30d,
                completed: f.completed,
                last_played: f.last_played,
                blocked: f.blocked,
            })
            .collect())
    }
}

/// Имя папки сервера: только буквы, цифры и точки.
fn server_key(server: &str) -> String {
    server
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn extension(container: &str) -> &str {
    match container {
        "mp4" => "m4a",
        "ogg" | "webm" | "mp3" | "flac" | "wav" => container,
        _ => "bin",
    }
}

fn file_path(link: &FileLink) -> String {
    let t = link.track_id.to_string();
    let ext = extension(link.container.as_str());
    format!("{}/{t}.{ext}", &t[t.len() - 2..])
}

pub struct Offline {
    net: Arc<Net>,
    settings: Arc<Settings>,
    auth: Arc<Auth>,
    host: Arc<dyn Host>,
    user_agent: String,
    root: PathBuf,
    mobile: bool,
    ctx: Mutex<Option<Arc<Ctx>>>,
    wake_sync: Notify,
    wake_downloads: Notify,
    sync_lock: tokio::sync::Mutex<()>,
    /// Сервер отвечал при последней попытке.
    reachable: AtomicBool,
    syncing: AtomicBool,
    /// Остановить текущую загрузку (откреплено, «Удалить всё», «Без сети»).
    cancel: AtomicBool,
    /// Что качается сейчас: получено и всего.
    active: Mutex<HashMap<Uuid, (u64, u64)>>,
    /// Отдано системе (iPhone): заново не начинать.
    in_flight: Mutex<HashSet<Uuid>>,
    over_limit: Mutex<usize>,
    waves: Mutex<HashMap<String, WaveSession>>,
    last_state: Mutex<Option<Instant>>,
}

impl Offline {
    pub fn new(
        cfg: &Config,
        net: Arc<Net>,
        settings: Arc<Settings>,
        auth: Arc<Auth>,
        host: Arc<dyn Host>,
    ) -> Self {
        Self {
            net,
            settings,
            auth,
            host,
            user_agent: cfg.user_agent(),
            root: cfg.data_dir.join("offline"),
            mobile: cfg.mobile(),
            ctx: Mutex::new(None),
            wake_sync: Notify::new(),
            wake_downloads: Notify::new(),
            sync_lock: tokio::sync::Mutex::new(()),
            reachable: AtomicBool::new(true),
            syncing: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            active: Mutex::default(),
            in_flight: Mutex::default(),
            over_limit: Mutex::default(),
            waves: Mutex::default(),
            last_state: Mutex::default(),
        }
    }

    /// База текущего сервера; другой сервер — другая база.
    fn ctx(&self) -> AppResult<Arc<Ctx>> {
        let server = self.settings.server_url();
        let mut slot = lock(&self.ctx);
        if let Some(c) = slot.as_ref()
            && c.server == server
        {
            return Ok(c.clone());
        }
        std::fs::create_dir_all(&self.root).map_err(AppError::internal)?;
        self.host.exclude_from_backup(&self.root);
        let key = server_key(&server);
        let store = Store::open(&self.root.join(format!("{key}.sqlite")))?;
        let _ = store.retry_failed(dalywave_downloads::MAX_ATTEMPTS);
        let device = self.auth.device_id(&server);
        if device.is_some() {
            let _ = store.set_device_id(device);
        }
        let ctx = Arc::new(Ctx {
            server,
            store: Mutex::new(store),
            files: self.root.join("files").join(key),
            mobile: self.mobile,
        });
        *slot = Some(ctx.clone());
        Ok(ctx)
    }

    pub fn network(&self) -> NetKind {
        self.host.network().unwrap_or_else(crate::network::kind)
    }

    /// Сейчас без сети: «Без сети» включено, сети нет или сервер не отвечает.
    pub fn offline_now(&self) -> bool {
        self.forced() || self.network() == NetKind::None || !self.reachable.load(Ordering::Relaxed)
    }

    pub fn forced(&self) -> bool {
        self.ctx().is_ok_and(|c| c.settings().force_offline)
    }

    /// Сервер ответил (или перестал): по этому приложение переходит на скачанное и обратно.
    pub fn set_reachable(&self, on: bool) {
        if self.reachable.swap(on, Ordering::Relaxed) != on {
            log::info!("server is {}", if on { "back" } else { "unreachable" });
            self.emit_state(true);
            if on {
                self.poke();
                self.wake_downloads.notify_one();
            }
        }
    }

    pub fn status(&self) -> AppResult<OfflineStatus> {
        let ctx = self.ctx()?;
        let settings = ctx.settings();
        let kind = self.network();
        let store = ctx.store();
        let (usage, files) = (store.usage()?, store.files()?);
        let reserve = store.reserve()?;
        let count = |f: &dyn Fn(FileState) -> bool| files.iter().filter(|x| f(x.state)).count();
        let ready: HashSet<Uuid> = files
            .iter()
            .filter(|f| f.state == FileState::Ready)
            .map(|f| f.track_id)
            .collect();
        let active = lock(&self.active).len();
        let queued = count(&|s| matches!(s, FileState::Queued | FileState::Downloading));
        Ok(OfflineStatus {
            online: !settings.force_offline
                && kind != NetKind::None
                && self.reachable.load(Ordering::Relaxed),
            network: kind.as_str(),
            synced: store.synced().unwrap_or(false),
            synced_at: store.meta("sync.completed_at").ok().flatten(),
            syncing: self.syncing.load(Ordering::Relaxed),
            usage: UsageView {
                pinned_bytes: usage.pinned,
                reserve_bytes: usage.reserve,
                cache_bytes: usage.cache,
                total_bytes: usage.total(),
                files: usage.files,
            },
            downloads: DownloadsView {
                active,
                queued: queued.saturating_sub(active),
                failed: count(&|s| s == FileState::Failed),
                over_limit: *lock(&self.over_limit),
                waiting_for_wifi: settings.wifi_only && kind == NetKind::Cellular && queued > 0,
            },
            pins: store.pin_states()?,
            reserve: ReserveView {
                tracks: reserve.len(),
                ready: reserve
                    .iter()
                    .filter(|r| ready.contains(&r.track_id))
                    .count(),
                built_at: store.meta("set.built_at").ok().flatten(),
            },
            settings,
        })
    }

    fn emit(&self, name: &str, v: &impl Serialize) {
        if let Ok(json) = serde_json::to_string(v) {
            self.host.event(name, &json);
        }
    }

    /// Состояние — экранам; частые перемены (ход загрузки) — не чаще раза в секунду.
    pub fn emit_state(&self, force: bool) {
        {
            let mut last = lock(&self.last_state);
            if !force && last.is_some_and(|t| t.elapsed() < Duration::from_secs(1)) {
                return;
            }
            *last = Some(Instant::now());
        }
        if let Ok(s) = self.status() {
            self.emit("offline.state", &s);
        }
    }

    fn emit_progress(&self, track_id: Uuid, state: FileState, received: u64, total: u64) {
        let d = TrackDownload {
            track_id,
            state: state.as_str(),
            received,
            total,
        };
        self.emit("offline.progress", &d);
    }

    /// Разбудить синхронизацию (после изменения медиатеки, входа, закрепления).
    pub fn poke(&self) {
        self.wake_sync.notify_one();
    }

    /// Вошёл другой человек — чужая медиатека не должна мелькнуть до первой синхронизации.
    pub fn account_changed(&self) {
        let Ok(ctx) = self.ctx() else { return };
        if let Some(user) = self.auth.user_id(&ctx.server)
            && let Err(e) = ctx.store().set_owner(&user)
        {
            log::warn!("offline: could not switch the account: {e}");
        }
        self.poke();
    }

    // ---------- Синхронизация ----------

    pub fn start(self: &Arc<Self>, rt: &tokio::runtime::Handle) {
        let off = self.clone();
        rt.spawn(async move {
            loop {
                if let Err(e) = off.sync_once().await {
                    log::warn!("offline: sync failed: {e}");
                }
                tokio::select! {
                    _ = off.wake_sync.notified() => {}
                    _ = tokio::time::sleep(SYNC_EVERY) => {}
                }
            }
        });
        let off = self.clone();
        rt.spawn(async move {
            tokio::time::sleep(Duration::from_secs(3)).await;
            loop {
                let more = off.downloads_once().await.unwrap_or_else(|e| {
                    log::warn!("offline: downloads: {e}");
                    false
                });
                let wait = Duration::from_secs(if more { 20 } else { 300 });
                tokio::select! {
                    _ = off.wake_downloads.notified() => {}
                    _ = tokio::time::sleep(wait) => {}
                }
            }
        });
    }

    /// Синхронизировать сейчас (после изменения медиатеки): ждёт не дольше 10 с.
    pub async fn sync_now(&self) {
        let _ = tokio::time::timeout(Duration::from_secs(10), self.sync_once()).await;
    }

    async fn sync_once(&self) -> AppResult<()> {
        let _one = self.sync_lock.lock().await;
        let ctx = self.ctx()?;
        let settings = ctx.settings();
        if settings.force_offline || self.network() == NetKind::None {
            self.emit_state(true);
            return Ok(());
        }
        let Some(token) = self.net.token(&ctx.server) else {
            return Ok(());
        };
        // Устройство могло появиться после входа
        if ctx.store().device_id().ok().flatten().is_none()
            && let Some(d) = self.auth.device_id(&ctx.server)
        {
            let _ = ctx.store().set_device_id(Some(d));
        }
        let user = self.auth.user_id(&ctx.server);
        if let Some(user) = &user {
            ctx.store().set_owner(user)?;
        }
        let client = Client::new(self.net.http.clone(), &ctx.server, &token);
        self.syncing.store(true, Ordering::Relaxed);
        self.emit_state(true);
        let started = Instant::now();
        let result = Self::pull(&client, &ctx, &settings).await;
        self.syncing.store(false, Ordering::Relaxed);
        // Пока ответ шёл, вошёл другой: это медиатека прежнего
        if user.is_some() && self.auth.user_id(&ctx.server) != user {
            ctx.store().reset_library()?;
            self.poke();
            return Ok(());
        }
        match result {
            Ok((library, downloads)) => {
                self.reachable.store(true, Ordering::Relaxed);
                log::info!("offline: synced in {} ms", started.elapsed().as_millis());
                if library {
                    self.emit("offline.synced", &Value::Null);
                }
                if downloads || library {
                    self.wake_downloads.notify_one();
                }
            }
            Err(SyncError::Network(e)) => {
                self.reachable.store(false, Ordering::Relaxed);
                log::info!("offline: server unreachable: {e}");
            }
            Err(SyncError::Unauthorized) => self.net.forget_token(),
            Err(e) => log::warn!("offline: sync error: {e}"),
        }
        self.emit_state(true);
        Ok(())
    }

    /// Ответ: изменилась ли медиатека и есть ли что качать.
    async fn pull(
        client: &Client,
        ctx: &Ctx,
        settings: &OfflineSettings,
    ) -> Result<(bool, bool), SyncError> {
        client.push_pins(&ctx.store).await?;
        let c = client.pull(&ctx.store).await?.changes;
        if settings.reserve_enabled && ctx.set_due() {
            let (favorites, fresh) = ctx.set_size(settings);
            match client.rebuild_set(favorites, fresh).await {
                Ok(set) => {
                    let at = set.built_at.to_rfc3339();
                    let _ = ctx.store().set_meta("set.built_at", Some(&at));
                    let more = client.pull(&ctx.store).await?;
                    return Ok((c.library || more.changes.library, true));
                }
                Err(e) => log::warn!("offline: wave set not rebuilt: {e}"),
            }
        }
        Ok((c.library, c.reserve || c.pins))
    }

    // ---------- Загрузки ----------

    /// Один проход: вытеснить лишнее, получить ссылки и качать. `true` — осталось что качать.
    async fn downloads_once(self: &Arc<Self>) -> AppResult<bool> {
        let ctx = self.ctx()?;
        let settings = ctx.settings();
        let plan = {
            let store = ctx.store();
            let reserve: Vec<Uuid> = store.reserve()?.into_iter().map(|r| r.track_id).collect();
            dalywave_downloads::plan(PlanInput {
                pinned: &store.pinned_tracks()?,
                reserve: &reserve,
                files: &store.files()?,
                limit: settings.limit_bytes,
                reserve_enabled: settings.reserve_enabled,
            })
        };
        *lock(&self.over_limit) = plan.over_limit.len();
        if !plan.evict.is_empty() {
            for id in &plan.evict {
                self.stop_system(*id);
                let store = ctx.store();
                if let Ok(Some(f)) = store.file(*id) {
                    ctx.remove(&f.path);
                    let _ = store.delete_file(*id);
                }
            }
            log::info!("offline: evicted {} files", plan.evict.len());
            self.emit_state(true);
        }
        let kind = self.network();
        let allowed = !self.offline_now() && !(settings.wifi_only && kind == NetKind::Cellular);
        if plan.fetch.is_empty() || !allowed {
            self.emit_state(!plan.fetch.is_empty());
            return Ok(false);
        }
        let Some(token) = self.net.token(&ctx.server) else {
            return Ok(false);
        };
        let client = Client::new(self.net.http.clone(), &ctx.server, &token);
        self.cancel.store(false, Ordering::Relaxed);
        let system = self.host.system_downloads();
        let todo: Vec<Uuid> = if system {
            let busy = lock(&self.in_flight).clone();
            let room = SYSTEM_PARALLEL.saturating_sub(busy.len());
            plan.fetch
                .iter()
                .filter(|id| !busy.contains(id))
                .take(room)
                .copied()
                .collect()
        } else {
            plan.fetch
        };
        for chunk in todo.chunks(LINK_BATCH) {
            let links = match client.files(chunk).await {
                Ok(l) => l,
                Err(SyncError::Network(e)) => {
                    log::info!("offline: no links, server unreachable: {e}");
                    self.set_reachable(false);
                    return Ok(true);
                }
                Err(e) => return Err(AppError::internal(e)),
            };
            for link in links.items {
                let (rel, size) = (file_path(&link), link.size_bytes.max(0) as u64);
                {
                    let store = ctx.store();
                    // Другой файл записи (сервер заменил копию лучшей) — недокачанное старое не годится
                    if let Ok(Some(old)) = store.file(link.track_id)
                        && old.file_id != Some(link.file_id)
                    {
                        ctx.remove(&old.path);
                    }
                    store.queue_file(&NewFile {
                        track_id: link.track_id,
                        recording_id: link.recording_id,
                        file_id: link.file_id,
                        path: rel.clone(),
                        size_bytes: size,
                        sha256: link.sha256.clone(),
                        codec: link.codec.as_str().into(),
                        container: link.container.as_str().into(),
                        duration_ms: i64::from(link.duration_ms),
                        loudness_lufs: link.loudness_lufs,
                        true_peak_db: link.true_peak_db,
                        waveform: link.waveform.clone(),
                    })?;
                    store.set_file_state(link.track_id, FileState::Downloading, 0, None)?;
                }
                self.emit_progress(link.track_id, FileState::Downloading, 0, size);
                if system {
                    lock(&self.in_flight).insert(link.track_id);
                    let dest = ctx.abs(&rel);
                    let cellular = !settings.wifi_only;
                    self.host
                        .start_download(link.track_id, &link.url, &dest, cellular);
                } else if !self.fetch(&ctx, link, &rel, size).await {
                    return Ok(true);
                }
            }
            self.emit_state(true);
        }
        Ok(true)
    }

    /// Скачать один файл. `false` — дальше не качать (сеть пропала, остановлено).
    async fn fetch(self: &Arc<Self>, ctx: &Arc<Ctx>, link: FileLink, rel: &str, size: u64) -> bool {
        let id = link.track_id;
        lock(&self.active).insert(id, (0, size));
        let (off, dest) = (self.clone(), ctx.abs(rel));
        let result = tokio::task::spawn_blocking(move || {
            let mut last: Option<Instant> = None;
            let req = dalywave_downloads::Request {
                url: &link.url,
                dest: &dest,
                size,
                sha256: link.sha256.as_deref(),
                user_agent: &off.user_agent,
            };
            dalywave_downloads::fetch(&req, &off.cancel, |got, total| {
                if last.is_none_or(|t| t.elapsed() >= PROGRESS_EVERY) {
                    last = Some(Instant::now());
                    lock(&off.active).insert(id, (got, total));
                    off.emit_progress(id, FileState::Downloading, got, total);
                    off.emit_state(false);
                }
            })
        })
        .await
        .unwrap_or_else(|e| Err(FetchError::Network(e.to_string())));
        lock(&self.active).remove(&id);
        match result {
            Ok(n) => {
                self.settle(ctx, id, FileState::Ready, n, None);
                self.fetch_analysis(ctx, id);
                true
            }
            Err(FetchError::Cancelled) => {
                self.settle(ctx, id, FileState::Queued, size, None);
                false
            }
            Err(e @ FetchError::Network(_)) => {
                log::info!("offline: download of {id} interrupted: {e}");
                self.settle(ctx, id, FileState::Queued, size, Some(e.to_string()));
                false
            }
            Err(e @ FetchError::Expired(_)) => {
                self.settle(ctx, id, FileState::Queued, size, Some(e.to_string()));
                true
            }
            Err(e) => {
                log::warn!("offline: download of {id} failed: {e}");
                self.settle(ctx, id, FileState::Failed, size, Some(e.to_string()));
                true
            }
        }
    }

    fn settle(&self, ctx: &Ctx, id: Uuid, state: FileState, size: u64, error: Option<String>) {
        let got = if state == FileState::Ready { size } else { 0 };
        let _ = ctx.store().set_file_state(id, state, got, error.as_deref());
        self.emit_progress(id, state, got, size);
    }

    fn stop_system(&self, id: Uuid) {
        if lock(&self.in_flight).remove(&id) {
            self.host.cancel_download(id);
        }
    }

    /// iPhone: система сообщает о файле, который качает сама.
    pub fn system_download(self: &Arc<Self>, ev: SystemDownload) -> AppResult<()> {
        let ctx = self.ctx()?;
        match ev {
            SystemDownload::InFlight { track_id } => {
                lock(&self.in_flight).insert(track_id);
            }
            SystemDownload::Progress {
                track_id,
                received,
                total,
            } => {
                lock(&self.active).insert(track_id, (received, total));
                self.emit_progress(track_id, FileState::Downloading, received, total);
                self.emit_state(false);
            }
            SystemDownload::Finished { track_id } => {
                lock(&self.active).remove(&track_id);
                lock(&self.in_flight).remove(&track_id);
                let Some(f) = ctx.store().file(track_id)? else {
                    return Ok(());
                };
                let dest = ctx.abs(&f.path);
                let part = part_path(&dest);
                let ok = dalywave_downloads::verify(&part, f.size_bytes, f.sha256.as_deref())
                    .and_then(|()| std::fs::rename(&part, &dest).map_err(FetchError::from));
                match ok {
                    Ok(()) => {
                        self.settle(&ctx, track_id, FileState::Ready, f.size_bytes, None);
                        self.fetch_analysis(&ctx, track_id);
                    }
                    Err(e) => {
                        let _ = std::fs::remove_file(&part);
                        log::warn!("offline: file of {track_id} failed the check: {e}");
                        let error = Some(e.to_string());
                        self.settle(&ctx, track_id, FileState::Failed, f.size_bytes, error);
                    }
                }
                self.emit_state(true);
                self.wake_downloads.notify_one();
            }
            SystemDownload::Failed { track_id, error } => {
                lock(&self.active).remove(&track_id);
                lock(&self.in_flight).remove(&track_id);
                log::info!("offline: system download of {track_id}: {error}");
                if ctx.store().file(track_id)?.is_some() {
                    self.settle(&ctx, track_id, FileState::Queued, 0, Some(error));
                }
                self.emit_state(true);
            }
        }
        Ok(())
    }

    /// Анализ трека для «Диджея» — рядом с файлом: переходы по долям работают и без сети.
    fn fetch_analysis(self: &Arc<Self>, ctx: &Arc<Ctx>, track_id: Uuid) {
        let Ok(Some(f)) = ctx.store().file(track_id) else {
            return;
        };
        let dest = ctx.abs(&f.path).with_extension("analysis.json");
        let Ok(rt) = tokio::runtime::Handle::try_current() else {
            return;
        };
        if dest.exists() {
            return;
        }
        let (net, server) = (self.net.clone(), ctx.server.clone());
        rt.spawn(async move {
            let path = format!("/api/tracks/{track_id}/analysis");
            if let Ok((_, b)) = net.send(&server, reqwest::Method::GET, &path, None).await {
                let _ = std::fs::write(dest, b);
            }
        });
    }

    // ---------- Для плеера ----------

    /// Скачанный трек: файл, громкость и огибающая; `None` — не скачан.
    pub fn source(&self, track_id: Uuid) -> Option<SourceInfo> {
        let ctx = self.ctx().ok()?;
        let store = ctx.store();
        let f = store.ready_file(track_id).ok().flatten()?;
        let path = Some(ctx.abs(&f.path)).filter(|p| p.exists())?;
        let codec = store.file(track_id).ok().flatten().and_then(|r| r.codec);
        let _ = store.touch_file(track_id);
        Some(SourceInfo {
            file: Some(path),
            url: None,
            duration_ms: f.duration_ms.and_then(|d| u64::try_from(d).ok()),
            loudness_lufs: f.loudness_lufs,
            true_peak_db: f.true_peak_db,
            peaks: f
                .waveform
                .map(|w| w.into_iter().map(|v| f32::from(v) / 1000.0).collect()),
            lossless: matches!(codec.as_deref(), Some("flac" | "alac" | "pcm")),
            codec,
            bitrate_kbps: None,
        })
    }

    pub fn analysis(&self, track_id: Uuid) -> Option<Vec<u8>> {
        let ctx = self.ctx().ok()?;
        let f = ctx.store().ready_file(track_id).ok().flatten()?;
        std::fs::read(ctx.abs(&f.path).with_extension("analysis.json")).ok()
    }

    /// Следующие треки волны из скачанного. Новая сессия — по новому `session`.
    pub fn wave_next(
        &self,
        session: &str,
        settings: WaveSettings,
        count: usize,
        exclude: Vec<Uuid>,
    ) -> AppResult<Vec<(Track, String)>> {
        let ctx = self.ctx()?;
        let cands = ctx.candidates()?;
        let picks = {
            let mut waves = lock(&self.waves);
            let s = waves.entry(session.into()).or_insert_with(|| {
                WaveSession::new(settings.clone(), Uuid::new_v4().as_u128() as u64)
            });
            // Настройки сменились посреди сессии — подбор по новым, сыгранное не повторяется
            if s.settings != settings {
                s.settings = settings;
            }
            s.exclude(exclude);
            s.next(&cands, count.clamp(1, 30), Utc::now())
        };
        let ids: Vec<Uuid> = picks.iter().map(|p| p.track_id).collect();
        let tracks = ctx.store().tracks(&ids)?;
        let by_id: HashMap<Uuid, &Track> = tracks.iter().map(|t| (t.id, t)).collect();
        Ok(picks
            .into_iter()
            .filter_map(|p| Some(((*by_id.get(&p.track_id)?).clone(), p.reason)))
            .collect())
    }

    /// Реакция в волне без сети: пропуск, лайк, «не нравится», дослушан.
    pub fn wave_react(&self, session: &str, track: Uuid, kind: WaveFeedbackKind, at_ms: u64) {
        // Волна с сервера без пропаж связи здесь не ведётся — реагировать не на что
        if !lock(&self.waves).contains_key(session) {
            return;
        }
        let reaction = match kind {
            WaveFeedbackKind::Like | WaveFeedbackKind::MoreLikeThis => Reaction::Like,
            WaveFeedbackKind::Dislike => Reaction::Dislike,
            WaveFeedbackKind::Skip => Reaction::Skip {
                position_ms: at_ms as i64,
            },
            WaveFeedbackKind::Completed => Reaction::Completed,
            _ => Reaction::NotNow,
        };
        let cands = self.ctx().and_then(|c| c.candidates()).unwrap_or_default();
        if let Some(c) = cands.iter().find(|c| c.track_id == track)
            && let Some(s) = lock(&self.waves).get_mut(session)
        {
            s.react(c, reaction);
        }
    }

    /// Прослушивание — в историю устройства: волна без сети учитывает пропуски и отдых заслушанного.
    pub fn played(&self, e: &Value) {
        let ms = |k: &str| e[k].as_i64().unwrap_or(0);
        let (played_ms, duration_ms) = (ms("playedMs"), ms("durationMs"));
        let id = e["trackId"].as_str().and_then(|s| s.parse().ok());
        let (Some(track_id), Ok(ctx), true) = (id, self.ctx(), played_ms >= 1000) else {
            return;
        };
        let saved = ctx.store().record_play(&PlayRecord {
            track_id,
            at: Utc::now(),
            played_ms,
            duration_ms,
            skipped: e["endReason"] != "completed" && played_ms < duration_ms * 8 / 10,
            wave: !e["waveSessionId"].is_null(),
        });
        if let Err(e) = saved {
            log::warn!("offline: play not recorded: {e}");
        }
        // Новое из запаса сыграно — набор пора освежить
        if ctx.store().played_fresh().unwrap_or(0) >= SET_PLAYED_FRESH {
            self.poke();
        }
    }

    // ---------- Для экранов ----------

    /// Медиатека из локальной базы в типах API. `None` — в базе этого нет или она ещё не синхронизирована.
    pub fn read(&self, q: &Read) -> AppResult<Option<Value>> {
        let ctx = self.ctx()?;
        let store = ctx.store();
        if q.what == "tracks" {
            return Ok(Some(json!({ "items": store.tracks(&q.ids)? })));
        }
        if !store.synced().unwrap_or(false) {
            return Ok(None);
        }
        let v = match (q.what.as_str(), q.id) {
            ("overview", _) => serde_json::to_value(store.overview()?)?,
            ("liked", _) => {
                serde_json::to_value(store.liked(q.cursor.as_deref(), q.limit.unwrap_or(200))?)?
            }
            ("albums", _) => serde_json::to_value(store.saved_albums()?)?,
            ("artists", _) => serde_json::to_value(store.followed()?)?,
            ("playlists", _) => serde_json::to_value(store.playlists()?)?,
            ("playlist", Some(id)) => serde_json::to_value(store.playlist(id)?)?,
            ("album", Some(id)) => serde_json::to_value(store.album(id)?)?,
            ("artist", Some(id)) => serde_json::to_value(store.artist(id)?)?,
            ("search", _) => serde_json::to_value(store.search(LocalSearch {
                q: q.q.as_deref().unwrap_or(""),
                limit: q.limit.unwrap_or(20),
            })?)?,
            _ => Value::Null,
        };
        Ok(Some(v).filter(|v| !v.is_null()))
    }

    fn changed(&self) -> AppResult<OfflineStatus> {
        self.wake_downloads.notify_one();
        let s = self.status()?;
        self.emit("offline.state", &s);
        Ok(s)
    }

    pub fn set_settings(&self, patch: &SettingsPatch) -> AppResult<OfflineStatus> {
        let ctx = self.ctx()?;
        let mut s = ctx.settings();
        let was_forced = s.force_offline;
        s.limit_bytes = patch
            .limit_bytes
            .map_or(s.limit_bytes, |l| l.max(MIN_LIMIT));
        s.wifi_only = patch.wifi_only.unwrap_or(s.wifi_only);
        s.reserve_enabled = patch.reserve_enabled.unwrap_or(s.reserve_enabled);
        s.force_offline = patch.force_offline.unwrap_or(s.force_offline);
        ctx.save_settings(&s)?;
        if s.force_offline {
            self.cancel.store(true, Ordering::Relaxed);
        } else if was_forced {
            self.reachable.store(true, Ordering::Relaxed);
            self.poke();
        }
        // Другой предел — другой запас
        if patch.limit_bytes.is_some() || patch.reserve_enabled == Some(true) {
            let _ = ctx.store().set_meta("set.built_at", None);
            self.poke();
        }
        self.changed()
    }

    /// Закрепить на устройстве (или открепить): альбом, плейлист, трек, все лайки, артиста из подписок.
    pub fn pin(&self, kind: &str, id: Option<Uuid>, on: bool) -> AppResult<OfflineStatus> {
        if !matches!(kind, "track" | "album" | "playlist" | "artist" | "liked") {
            return Err(AppError::invalid(format!("нельзя закрепить «{kind}»")));
        }
        let id = id.filter(|_| kind != "liked");
        let ctx = self.ctx()?;
        if on {
            ctx.store().add_pin(kind, id)?;
        } else {
            ctx.store().remove_pin(kind, id)?;
            self.cancel.store(true, Ordering::Relaxed);
        }
        // Треков альбома или артиста может ещё не быть в базе: синхронизация приведёт их
        self.poke();
        self.changed()
    }

    /// «Удалить всё»: файлы, закреплённое и запас. Запас выключается: человек хотел освободить место.
    pub fn clear(&self) -> AppResult<OfflineStatus> {
        self.erase()?;
        let ctx = self.ctx()?;
        ctx.save_settings(&OfflineSettings {
            reserve_enabled: false,
            ..ctx.settings()
        })?;
        self.poke();
        self.changed()
    }

    /// Стереть скачанное и закреплённое; настройки остаются.
    pub fn erase(&self) -> AppResult<()> {
        let ctx = self.ctx()?;
        self.cancel.store(true, Ordering::Relaxed);
        let files = ctx.store().files()?;
        for f in &files {
            self.stop_system(f.track_id);
        }
        let store = ctx.store();
        store.clear_pins()?;
        for f in &files {
            let _ = store.delete_file(f.track_id);
        }
        drop(store);
        let _ = std::fs::remove_dir_all(&ctx.files);
        Ok(())
    }

    /// Состояние загрузки всех треков на устройстве — для значков в списках.
    pub fn downloads(&self) -> AppResult<Vec<TrackDownload>> {
        let ctx = self.ctx()?;
        let active = lock(&self.active).clone();
        let files = ctx.store().files()?;
        Ok(files
            .into_iter()
            .map(|f| {
                let got = if f.state == FileState::Ready {
                    f.size_bytes
                } else {
                    f.received
                };
                let (received, total) = active
                    .get(&f.track_id)
                    .copied()
                    .unwrap_or((got, f.size_bytes));
                TrackDownload {
                    track_id: f.track_id,
                    state: f.state.as_str(),
                    received,
                    total,
                }
            })
            .collect())
    }

    pub fn reserve(&self) -> AppResult<ReserveList> {
        let ctx = self.ctx()?;
        let store = ctx.store();
        let files = store.files()?;
        let ready: HashSet<Uuid> = files
            .into_iter()
            .filter(|f| f.state == FileState::Ready)
            .map(|f| f.track_id)
            .collect();
        let track_ids: Vec<Uuid> = store.reserve()?.into_iter().map(|r| r.track_id).collect();
        Ok(ReserveList {
            ready_ids: track_ids
                .iter()
                .copied()
                .filter(|id| ready.contains(id))
                .collect(),
            track_ids,
            built_at: store.meta("set.built_at").ok().flatten(),
        })
    }
}
