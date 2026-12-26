//! Плеер и всё, что вокруг него: очередь, волна, «Где играть», лайки, версии песен.
//!
//! Живёт в одном потоке (`LocalSet`): состояние — в `RefCell`, долгие запросы — локальные задачи.
//! Любое изменение помечает состояние [`App::touch`]; [`App::flush`] затем одним проходом доводит его
//! до движка, сервера и экранов — как наблюдатели `watch` на сайте (`apps/ui/app/stores/player.ts`).

mod connect;
mod flush;
mod handoff;
mod library;
mod order;
mod play;
#[cfg(test)]
mod tests;
mod versions;
mod wave;

use std::{
    cell::{Cell, RefCell, RefMut},
    collections::{HashMap, HashSet},
    path::PathBuf,
    pin::Pin,
    rc::Rc,
    sync::Arc,
};

use chrono::{DateTime, Utc};
use dalywave_protocol::{
    auth::Platform,
    catalog::{AudioStatus, Track},
    connect::{
        ConnectDevicePatch, ConnectDevices, ConnectKind, InputSource, PendingStatus, PlayContext,
        PlaybackState, RepeatMode, TransitionMode,
    },
    events::ContextType,
    realtime::ClientMessage,
    versions::{TrackVersions, VersionKind},
    wave::{WaveFeedbackKind, WaveSettings},
};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::{sync::Notify, time::Instant};
use uuid::Uuid;

use crate::{error::AppResult, queue::Entry, settings::Settings};

pub use connect::DeviceRow;
pub use handoff::Output;
pub use library::Kind;
pub use wave::Radio;

pub type Fut<T> = Pin<Box<dyn Future<Output = T>>>;

/// Файл или ссылка на звук трека и то, что известно о нём заранее.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SourceInfo {
    /// Скачан на устройство.
    pub file: Option<PathBuf>,
    /// Подписанная ссылка; нет ни её, ни файла — движок спросит сервер сам.
    pub url: Option<String>,
    pub duration_ms: Option<u64>,
    pub loudness_lufs: Option<f32>,
    pub true_peak_db: Option<f32>,
    /// Огибающая 0…1.
    pub peaks: Option<Vec<f32>>,
    /// Для подписи «Lossless» и сведений о треке.
    pub codec: Option<String>,
    pub bitrate_kbps: Option<i32>,
    pub lossless: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Ready(SourceInfo),
    /// Файла на сервере ещё нет: скачивается или ждёт загрузчик.
    Pending {
        status: PendingStatus,
        queue_position: Option<i64>,
    },
    Unavailable,
}

/// Начало волны: сессия и первые треки с подписью «почему».
#[derive(Debug, Clone, PartialEq)]
pub struct WaveStart {
    /// id сессии сервера или `offline:<uuid>`.
    pub id: String,
    pub preparing: bool,
    pub ready: u32,
    pub need: u32,
    pub queue: Vec<(Track, String)>,
}

/// Сервер и устройство глазами плеера. Без сети часть ответов берётся из скачанного — это решает
/// реализация, плеер о сети не знает.
pub trait Backend {
    fn source(&self, track: Track) -> Fut<AppResult<Source>>;
    fn wave_start(&self, settings: WaveSettings) -> Fut<AppResult<WaveStart>>;
    fn wave_session(&self, id: String) -> Fut<AppResult<WaveStart>>;
    fn wave_next(
        &self,
        id: String,
        settings: WaveSettings,
        count: usize,
        exclude: Vec<Uuid>,
    ) -> Fut<AppResult<Vec<(Track, String)>>>;
    fn wave_feedback(&self, id: String, track: Uuid, kind: WaveFeedbackKind, at_ms: u64);
    fn suggest(
        &self,
        tracks: Vec<Uuid>,
        exclude: Vec<Uuid>,
        limit: usize,
    ) -> Fut<AppResult<Vec<Track>>>;
    fn lookup(&self, ids: Vec<Uuid>) -> Fut<AppResult<Vec<Track>>>;
    fn versions(&self, track: Uuid) -> Fut<AppResult<TrackVersions>>;
    fn version_choices(&self) -> Fut<AppResult<Vec<(Uuid, VersionKind)>>>;
    fn choose_version(&self, track: Uuid, kind: VersionKind);
    fn update_device(
        &self,
        id: String,
        patch: ConnectDevicePatch,
    ) -> Fut<AppResult<ConnectDevices>>;
    /// Изменить медиатеку: `PUT` или `DELETE` по адресу.
    fn change(&self, on: bool, path: String) -> Fut<AppResult<()>>;
    fn play_event(&self, event: Value);
    fn feedback_event(&self, event: Value);
    /// `false` — связи нет.
    fn live(&self, m: ClientMessage) -> bool;
    /// Звук идёт в наушники.
    fn headphones(&self) -> bool;
    /// Сколько не трогали весь компьютер; `None` — система этого не говорит.
    fn system_idle_ms(&self) -> Option<u64>;
    /// Событие экранам.
    fn emit(&self, name: &str, payload: Value);
}

/// Элемент очереди для движка.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioItem {
    pub uid: String,
    pub track: Track,
    pub source: Option<SourceInfo>,
}

/// Звуковой движок. Отвечает событиями [`dalywave_audio::Event`] → [`App::on_audio`].
pub trait Audio {
    fn load(&self, item: AudioItem, start_ms: u64);
    fn stop(&self);
    fn play(&self);
    fn pause(&self);
    fn seek(&self, ms: u64);
    fn set_upcoming(&self, items: Vec<AudioItem>);
    fn set_volume(&self, v: f32);
    fn configure(&self, mode: TransitionMode, expressiveness: f32, normalize: bool);
    fn set_repeat_one(&self, on: bool);
}

/// Кто это устройство — для «Где играть» и вида подсказок.
#[derive(Debug, Clone)]
pub struct Me {
    pub platform: Platform,
    pub kind: ConnectKind,
    pub version: String,
    pub mobile: bool,
}

/// Подписи, которые ядро кладёт в данные (остальные тексты — на экранах, по ключам).
#[derive(Debug, Clone, Default)]
pub struct Strings {
    pub wave: String,
    pub suggested: String,
    pub app_name: String,
}

impl Strings {
    pub fn from_map(m: &HashMap<String, String>) -> Self {
        let get = |k: &str| m.get(k).cloned().unwrap_or_default();
        Self {
            wave: get("wave"),
            suggested: get("suggested"),
            app_name: get("appName"),
        }
    }
}

/// Трек выбран, но файла на сервере ещё нет.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pending {
    pub uid: String,
    pub status: PendingStatus,
    pub queue_position: Option<i64>,
}

/// Волна готовится: `ready` из `need` первых треков уже на сервере.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WavePrep {
    pub session: String,
    pub ready: u32,
    pub need: u32,
}

/// Текущее прослушивание.
struct Listen {
    track: Track,
    started_at: DateTime<Utc>,
    start_ms: u64,
    played_ms: u64,
    last_pos: u64,
    /// Когда пришла последняя позиция: опоздавшая позиция — не перемотка.
    last_at: std::time::Instant,
}

struct SavedPreview {
    entry: Entry,
    position_ms: u64,
    playing: bool,
}

pub struct State {
    pub current: Option<Entry>,
    pub manual: Vec<Entry>,
    pub upcoming: Vec<Entry>,
    pub history: Vec<Entry>,
    pub context: Option<PlayContext>,
    pub playing: bool,
    pub buffering: bool,
    /// Системный вывод звука не отвечает: движок ждёт и повторяет сам.
    pub sound_lost: bool,
    position_ms: u64,
    position_at: Instant,
    pub duration_ms: u64,
    pub source: Option<SourceInfo>,
    pub pending: Option<Pending>,
    pub volume: f32,
    pub muted: bool,
    pub transition: TransitionMode,
    pub expressiveness: f32,
    pub normalize: bool,
    pub wave: WaveSettings,
    pub wave_session: Option<String>,
    pub wave_loading: bool,
    pub wave_prep: Option<WavePrep>,
    /// Волна или радио запускается: что именно — для подписи.
    pub wave_starting: Option<String>,
    pub peaks: Vec<f32>,
    pub shuffle: bool,
    pub smart_shuffle: bool,
    pub repeat: RepeatMode,
    /// Плеер показывает другое устройство.
    pub mirrored: bool,
    /// Режимы активного устройства, пока здесь пульт.
    remote_modes: Option<(bool, RepeatMode)>,
    /// Кусок трека вне очереди («Итоги года»): прослушивания не пишутся.
    pub preview: Option<Track>,
    preview_gain: f32,
    preview_saved: Option<SavedPreview>,
    preview_remote_resume: bool,
    preview_run: u64,
    /// Этот трек уже показан, а звук к нему ещё получают: движок доигрывает прежнее — его события мимо.
    loading: Option<String>,
    /// Сколько раз подряд движок сообщил позицию не того трека, что на экране.
    strays: u8,

    listen: Option<Listen>,
    prefetched: Option<(String, Source)>,
    prefetching: Option<String>,
    /// Треки волны с явной реакцией: их пропуск — уже не отдельный сигнал.
    reacted: HashSet<String>,
    /// Треки волны, которые уже пропускали вперёд, пока они докачивались: второй раз — мимо.
    deferred: HashSet<String>,
    /// Номер подготовки волны: новая или «Отменить» делают прежнюю ненужной.
    prep_run: u64,
    prep_ids: HashSet<Uuid>,
    /// Порядок списка до перемешивания.
    original: Option<Vec<Entry>>,
    /// Весь список — для повтора всей очереди новыми кругами.
    context_tracks: Vec<Track>,
    /// Круг повтора текущего трека.
    round: u32,
    smart_dropped: HashSet<Uuid>,
    smart_run: u64,
    /// Движку отдан этот элемент, а подтверждения ещё нет: события прежней очереди — мимо.
    expect: Option<String>,
}

impl State {
    pub fn wave_active(&self) -> bool {
        self.context
            .as_ref()
            .is_some_and(|c| c.kind == ContextType::Wave)
    }

    fn next_entry(&self) -> Option<&Entry> {
        self.manual.first().or_else(|| self.upcoming.first())
    }

    fn take_next(&mut self) -> Option<Entry> {
        if !self.manual.is_empty() {
            Some(self.manual.remove(0))
        } else if !self.upcoming.is_empty() {
            Some(self.upcoming.remove(0))
        } else {
            None
        }
    }

    /// Позиция сейчас: между событиями движка (раз в 250 мс) время идёт само.
    pub fn position(&self) -> u64 {
        let p = if self.playing && !self.sound_lost && !self.buffering {
            self.position_ms + self.position_at.elapsed().as_millis() as u64
        } else {
            self.position_ms
        };
        if self.duration_ms > 0 {
            p.min(self.duration_ms)
        } else {
            p
        }
    }

    fn set_position(&mut self, ms: u64) {
        self.position_ms = ms;
        self.position_at = Instant::now();
    }

    fn remember(&mut self, e: Option<Entry>) {
        const HISTORY_MAX: usize = 500;
        self.history.extend(e);
        if self.history.len() > HISTORY_MAX {
            let extra = self.history.len() - HISTORY_MAX;
            self.history.drain(..extra);
        }
    }

    fn is_current(&self, uid: &str) -> bool {
        self.current.as_ref().is_some_and(|e| e.uid == uid)
    }
}

/// Действие кнопки в уведомлении.
type Act = Box<dyn FnOnce(&App)>;

/// Уведомление: тексты — ключи словаря, их подставляет экран.
struct Toast {
    key: &'static str,
    args: Value,
    icon: &'static str,
    error: bool,
    undo: Option<Act>,
    action: Option<(&'static str, Value, Act)>,
    duration_ms: Option<u64>,
}

impl Toast {
    fn new(key: &'static str, args: Value, icon: &'static str) -> Self {
        Self {
            key,
            args,
            icon,
            error: false,
            undo: None,
            action: None,
            duration_ms: None,
        }
    }

    fn error(key: &'static str, args: Value) -> Self {
        Self {
            error: true,
            ..Self::new(key, args, "cloud-slash")
        }
    }

    fn undo(mut self, f: impl FnOnce(&App) + 'static) -> Self {
        self.undo = Some(Box::new(f));
        self
    }

    fn action(
        mut self,
        key: &'static str,
        args: Value,
        ms: u64,
        f: impl FnOnce(&App) + 'static,
    ) -> Self {
        self.action = Some((key, args, Box::new(f)));
        self.duration_ms = Some(ms);
        self
    }
}

struct Inner {
    st: RefCell<State>,
    conn: RefCell<connect::Conn>,
    hand: RefCell<handoff::Handoff>,
    lib: RefCell<library::Library>,
    vers: RefCell<versions::Versions>,
    sent: RefCell<flush::Sent>,
    acts: RefCell<HashMap<u64, Act>>,
    next_id: Cell<u64>,
    strings: RefCell<Strings>,
    dirty: Notify,
    prep_wake: Notify,
    me: Me,
    settings: Arc<Settings>,
    audio: Rc<dyn Audio>,
    be: Rc<dyn Backend>,
}

#[derive(Clone)]
pub struct App(Rc<Inner>);

impl App {
    /// Создавать внутри `LocalSet`: сразу запускаются фоновые задачи.
    pub fn new(
        me: Me,
        strings: Strings,
        settings: Arc<Settings>,
        audio: Rc<dyn Audio>,
        be: Rc<dyn Backend>,
    ) -> Self {
        let p = settings.prefs();
        let st = State {
            current: None,
            manual: vec![],
            upcoming: vec![],
            history: vec![],
            context: None,
            playing: false,
            buffering: false,
            sound_lost: false,
            position_ms: 0,
            position_at: Instant::now(),
            duration_ms: 0,
            source: None,
            pending: None,
            volume: p.volume,
            muted: false,
            transition: p.transition,
            expressiveness: p.expressiveness,
            normalize: p.normalize,
            wave: p.wave.clone(),
            wave_session: None,
            wave_loading: false,
            wave_prep: None,
            wave_starting: None,
            peaks: vec![],
            shuffle: p.shuffle,
            smart_shuffle: p.smart_shuffle,
            repeat: p.repeat,
            mirrored: false,
            remote_modes: None,
            preview: None,
            preview_gain: 1.0,
            preview_saved: None,
            preview_remote_resume: false,
            preview_run: 0,
            loading: None,
            strays: 0,
            listen: None,
            prefetched: None,
            prefetching: None,
            reacted: HashSet::new(),
            deferred: HashSet::new(),
            prep_run: 0,
            prep_ids: HashSet::new(),
            original: None,
            context_tracks: vec![],
            round: 0,
            smart_dropped: HashSet::new(),
            smart_run: 0,
            expect: None,
        };
        let app = Self(Rc::new(Inner {
            st: RefCell::new(st),
            conn: RefCell::new(connect::Conn::new(p.device_id)),
            hand: RefCell::default(),
            lib: RefCell::new(library::Library::new(p.account)),
            vers: RefCell::default(),
            sent: RefCell::default(),
            acts: RefCell::default(),
            next_id: Cell::new(1),
            strings: RefCell::new(strings),
            dirty: Notify::new(),
            prep_wake: Notify::new(),
            me,
            settings,
            audio,
            be,
        }));
        let a = app.clone();
        app.spawn(async move {
            loop {
                a.0.dirty.notified().await;
                a.flush();
            }
        });
        app.start_connect();
        app.touch();
        app
    }

    pub fn state(&self) -> std::cell::Ref<'_, State> {
        self.0.st.borrow()
    }

    fn st(&self) -> RefMut<'_, State> {
        self.0.st.borrow_mut()
    }

    fn be(&self) -> &dyn Backend {
        &*self.0.be
    }

    fn audio(&self) -> &dyn Audio {
        &*self.0.audio
    }

    fn spawn(&self, f: impl Future<Output = ()> + 'static) {
        tokio::task::spawn_local(f);
    }

    /// Состояние изменилось: довести его до движка, сервера и экранов.
    fn touch(&self) {
        self.0.dirty.notify_one();
    }

    /// Изменить состояние плеера.
    fn with<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        let r = f(&mut self.st());
        self.touch();
        r
    }

    pub fn set_strings(&self, s: Strings) {
        *self.0.strings.borrow_mut() = s;
    }

    /// Нажали кнопку уведомления («Отменить», «Включить здесь»).
    pub fn act(&self, id: u64) {
        let act = self.0.acts.borrow_mut().remove(&id);
        if let Some(f) = act {
            f(self);
            self.touch();
        }
    }

    fn keep_act(&self, f: Act) -> u64 {
        let id = self.0.next_id.get();
        self.0.next_id.set(id + 1);
        let mut acts = self.0.acts.borrow_mut();
        // Уведомление живёт секунды: старые действия уже не нажать
        acts.retain(|k, _| k + 40 > id);
        acts.insert(id, f);
        id
    }

    /// Показать уведомление; ответ — его номер, чтобы убрать раньше времени.
    fn toast(&self, t: Toast) -> u64 {
        let id = self.0.next_id.get();
        self.0.next_id.set(id + 1);
        let undo = t.undo.map(|f| self.keep_act(f));
        let action = t
            .action
            .map(|(key, args, f)| json!({ "id": self.keep_act(f), "key": key, "args": args }));
        self.be().emit(
            "toast",
            json!({
                "id": id, "key": t.key, "args": t.args, "icon": t.icon, "error": t.error,
                "undo": undo, "action": action, "durationMs": t.duration_ms,
            }),
        );
        id
    }

    /// Человек коснулся приложения (для «давно ли трогали это устройство»).
    pub fn touched(&self) {
        self.0.conn.borrow_mut().last_input = Instant::now();
    }

    fn idle(&self) -> (u64, InputSource) {
        match self.be().system_idle_ms() {
            Some(ms) => (ms, InputSource::System),
            None => (
                self.0.conn.borrow().last_input.elapsed().as_millis() as u64,
                InputSource::Page,
            ),
        }
    }

    /// Сервер сообщил о треке: скачан, качается, не нашёлся.
    pub fn on_acquisition(&self, track: Uuid, status: AudioStatus) {
        self.be().emit(
            "track.status",
            json!({ "trackId": track, "audioStatus": status }),
        );
        self.0.lib.borrow_mut().status.insert(track, status);
        let settled = !matches!(status, AudioStatus::Queued | AudioStatus::Acquiring);
        if settled && self.state().prep_ids.contains(&track) {
            self.0.prep_wake.notify_waiters();
        }
        self.version_status(track, status);
        // Пульт: трек ждёт активное устройство, не мы
        let cur = {
            let s = self.state();
            if s.mirrored || s.pending.is_none() {
                return;
            }
            s.current.clone().filter(|e| e.track.id == track)
        };
        let Some(cur) = cur else { return };
        match status {
            AudioStatus::Ready => {
                let app = self.clone();
                self.spawn(async move { app.start_entry(cur, 0, true).await });
            }
            AudioStatus::Unavailable | AudioStatus::Failed => {
                self.with(|s| s.pending = None);
                self.toast(Toast::error(
                    "player.unavailable",
                    json!({ "title": cur.track.title }),
                ));
                let app = self.clone();
                self.spawn(async move { app.next(EndReason::Error).await });
            }
            _ => self.with(|s| {
                if let Some(p) = &mut s.pending {
                    p.status = PendingStatus::Acquiring;
                }
            }),
        }
    }

    /// Вышли из аккаунта или сменили сервер: музыка и всё, что известно о прежнем, уходит.
    pub fn reset(&self) {
        self.cancel_wave();
        self.finish_listen(EndReason::Stopped);
        self.stop_audio();
        self.0.conn.borrow_mut().forget();
        *self.0.vers.borrow_mut() = Default::default();
        let account = self.account();
        *self.0.lib.borrow_mut() = library::Library::new(account);
        self.with(|s| {
            s.reset_order();
            s.current = None;
            s.manual.clear();
            s.upcoming.clear();
            s.history.clear();
            s.context = None;
            s.wave_session = None;
            s.pending = None;
            s.playing = false;
            s.buffering = false;
            s.mirrored = false;
            s.remote_modes = None;
            s.preview = None;
            s.loading = None;
            s.preview_saved = None;
            s.source = None;
            s.prefetched = None;
            s.duration_ms = 0;
            s.set_position(0);
            s.peaks.clear();
        });
    }

    pub fn snapshot(&self) -> PlaybackState {
        self.connect_snapshot()
    }
}

pub use dalywave_protocol::events::EndReason;
