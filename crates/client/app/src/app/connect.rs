//! Управление между устройствами, как Spotify Connect (сервер — `crates/server/src/connect.rs`).
//!
//! Звук играет одно активное устройство: оно владеет очередью и публикует снимки. Остальные — пульты:
//! показывают снимок (позицию досчитывают по времени сервера) и шлют команды; изменение видно сразу и
//! откатывается, если устройство не ответило. Активное пропало — «Продолжить здесь» с того же места.
//!
//! Где заиграет новая музыка, выбранная на пульте, решает сервер: команда уходит с `pick`, ответ
//! `connect.placed` — там или здесь.

use std::{collections::HashMap, time::Duration};

use chrono::{DateTime, Utc};
use dalywave_protocol::{
    auth::Platform,
    connect::{
        ConnectAck, ConnectActive, ConnectCapabilities, ConnectCommand, ConnectDevice,
        ConnectDevicePatch, ConnectDevices, ConnectEmpty, ConnectHello, ConnectKind,
        ConnectLearned, ConnectPick, ConnectPlaced, ConnectPresence, ConnectPublish, ConnectSend,
        ConnectState, ConnectTransfer, PlaceReason, PlayChoice, PlaybackState, RemoteCommand,
        RemoteMuted, RemoteTransition, RemoteVolume, TransitionMode,
    },
    events::EndReason,
    realtime::{ClientMessage, ServerEvent},
};
use serde::Serialize;
use serde_json::json;
use tokio::time::Instant;
use uuid::Uuid;

use super::{App, Toast};
use crate::queue::Entry;

const HEARTBEAT: Duration = Duration::from_millis(5000);
const ACK_TIMEOUT: Duration = Duration::from_millis(5000);
const PUBLISH_DEBOUNCE: Duration = Duration::from_millis(120);
const VOLUME_EVERY: Duration = Duration::from_millis(120);
/// Позиция ушла от ожидаемой больше чем на столько — была перемотка: снимок сразу.
const SEEK_JUMP_MS: u64 = 1500;
const TICK: Duration = Duration::from_millis(250);
const PRESENCE: Duration = Duration::from_secs(30);
/// Уведомление «Играет на … · Включить здесь».
const PLACED_TOAST_MS: u64 = 6000;

/// Что сделать здесь, когда плеер снова свой.
pub(super) type Local = Box<dyn FnOnce()>;

struct Published {
    at: Instant,
    pos: u64,
    playing: bool,
}

pub(super) struct Conn {
    pub device_id: String,
    pub list: Vec<ConnectDevice>,
    pub active_id: Option<String>,
    /// Сервер уже сказал, кто играет (первый ответ на hello).
    ready: bool,
    /// Снимок, который показывает пульт (с оптимистичными правками)…
    pub shown: Option<PlaybackState>,
    /// …и последний подтверждённый сервером.
    confirmed: Option<PlaybackState>,
    /// Команды, ждущие ответа: что сказать при успехе.
    pending: HashMap<String, Option<String>>,
    /// Музыка выбрана на пульте, ждём `connect.placed`.
    picks: HashMap<String, Local>,
    /// Время сервера минус время здесь, мс.
    offset_ms: i64,
    published: Option<Published>,
    publish_queued: bool,
    /// Звук заиграл здесь, сервер ещё не подтвердил: прежнее «активно другое» уже не в счёт.
    claiming: bool,
    volume_queued: Option<f32>,
    volume_busy: bool,
    pub last_input: Instant,
    pub was_orphaned: bool,
}

impl Conn {
    pub fn new(device_id: String) -> Self {
        Self {
            device_id,
            list: vec![],
            active_id: None,
            ready: false,
            shown: None,
            confirmed: None,
            pending: HashMap::new(),
            picks: HashMap::new(),
            offset_ms: 0,
            published: None,
            publish_queued: false,
            claiming: false,
            volume_queued: None,
            volume_busy: false,
            last_input: Instant::now(),
            was_orphaned: false,
        }
    }

    /// Другой сервер или другой человек: устройства там свои.
    pub fn forget(&mut self) {
        *self = Self::new(std::mem::take(&mut self.device_id));
    }

    fn device(&self, id: &str) -> Option<&ConnectDevice> {
        self.list.iter().find(|d| d.id == id)
    }

    pub fn active(&self) -> Option<&ConnectDevice> {
        self.device(self.active_id.as_deref()?)
    }

    pub fn is_active(&self) -> bool {
        self.active_id.as_ref() == Some(&self.device_id)
    }

    /// Звук играет на другом устройстве, и оно на связи: здесь пульт.
    pub fn remote(&self) -> bool {
        !self.is_active() && self.active().is_some_and(|d| d.online)
    }

    /// Активное устройство пропало, а снимок остался: «Продолжить здесь».
    pub fn orphaned(&self) -> bool {
        self.active_id.is_some()
            && !self.is_active()
            && !self.active().is_some_and(|d| d.online)
            && self.shown.as_ref().is_some_and(|s| s.current.is_some())
    }

    pub fn active_name(&self) -> String {
        self.active().map(|d| d.name.clone()).unwrap_or_default()
    }

    pub fn name_of(&self, id: &str) -> String {
        self.device(id).map(|d| d.name.clone()).unwrap_or_default()
    }

    fn now(&self) -> DateTime<Utc> {
        // Часы ядра: в проверках время ведёт tokio
        clock() + chrono::Duration::milliseconds(self.offset_ms)
    }

    /// Позиция снимка на сейчас: пока играет, время идёт.
    fn position(&self, s: &PlaybackState) -> u64 {
        u64::from(s.position_at(self.now()))
    }
}

/// Текущее время; идёт вместе с часами tokio, чтобы проверки управляли и тем и другим.
fn clock() -> DateTime<Utc> {
    thread_local! {
        static START: (DateTime<Utc>, Instant) = (Utc::now(), Instant::now());
    }
    if cfg!(test) {
        START.with(|(utc, at)| *utc + at.elapsed())
    } else {
        Utc::now()
    }
}

/// Строка списка «Где играть».
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRow {
    pub id: String,
    pub name: String,
    pub kind: ConnectKind,
    pub platform: Platform,
    /// Это устройство.
    pub current: bool,
    pub online: bool,
    pub active: bool,
    pub last_seen_at: Option<DateTime<Utc>>,
    /// Громкость меняется с других устройств.
    pub volume: bool,
    /// Только пульт (часы): звук там не играет.
    pub remote: bool,
    pub choice: PlayChoice,
    pub media_player: bool,
}

/// Список без старых записей: переустановленное приложение регистрируется заново, и прежний «iPhone»
/// висит рядом с новым. Из записей с тем же именем и видом остаётся одна — это устройство, иначе то, что
/// в сети, иначе последнее увиденное. Не в сети — не показываются; это устройство и активное видны всегда.
fn without_stale(rows: Vec<DeviceRow>) -> Vec<DeviceRow> {
    let rank = |r: &DeviceRow| (r.current, r.online, r.last_seen_at);
    let same = |a: &DeviceRow, b: &DeviceRow| {
        a.kind == b.kind && a.name.trim().to_lowercase() == b.name.trim().to_lowercase()
    };
    let best: Vec<bool> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            !rows.iter().enumerate().any(|(j, o)| {
                i != j && same(r, o) && (rank(o) > rank(r) || (rank(o) == rank(r) && j < i))
            })
        })
        .collect();
    rows.into_iter()
        .zip(best)
        .filter(|(r, best)| r.current || r.active || (r.online && *best))
        .map(|(r, _)| r)
        .collect()
}

/// Имя команды для журнала.
fn name_of(c: &RemoteCommand) -> String {
    let v = serde_json::to_value(c).unwrap_or_default();
    v["action"].as_str().unwrap_or("?").to_owned()
}

impl App {
    pub(super) fn start_connect(&self) {
        let app = self.clone();
        self.spawn(async move {
            let mut beat = tokio::time::interval(HEARTBEAT);
            let mut tick = tokio::time::interval(TICK);
            let mut presence = tokio::time::interval(PRESENCE);
            loop {
                tokio::select! {
                    _ = beat.tick() => {
                        app.be().live(ClientMessage::ConnectHeartbeat(ConnectEmpty::default()));
                        if app.0.conn.borrow().is_active() {
                            app.publish();
                        }
                    }
                    // Пульт: позиция активного идёт сама
                    _ = tick.tick() => app.mirror_tick(),
                    _ = presence.tick() => {
                        if app.playing_here() {
                            app.send_presence();
                        }
                    }
                }
            }
        });
    }

    pub(super) fn playing_here(&self) -> bool {
        let here = {
            let s = self.state();
            s.playing && !s.mirrored
        };
        here && self.0.conn.borrow().is_active()
    }

    fn device_name(&self) -> String {
        self.0.strings.borrow().app_name.clone()
    }

    fn send_hello(&self) {
        let me = &self.0.me;
        let hello = ConnectHello {
            device_id: self.0.conn.borrow().device_id.clone(),
            name: self.device_name(),
            kind: me.kind,
            platform: me.platform,
            app_version: Some(me.version.clone()),
            capabilities: ConnectCapabilities {
                volume: true,
                dj: true,
                remote: false,
            },
        };
        self.be().live(ClientMessage::ConnectHello(hello));
    }

    /// Звук играет здесь: это устройство — активное.
    pub(super) fn claim(&self) {
        {
            let mut c = self.0.conn.borrow_mut();
            c.active_id = Some(c.device_id.clone());
            c.claiming = true;
        }
        self.touch();
        self.be()
            .live(ClientMessage::ConnectClaim(ConnectEmpty::default()));
    }

    /// Приложение вернулось из фона или его тронули: сразу на связи.
    pub fn foreground(&self) {
        self.touched();
        self.be()
            .live(ClientMessage::ConnectHeartbeat(ConnectEmpty::default()));
        if self.0.conn.borrow().is_active() {
            self.publish();
        }
        self.signal_foreground();
    }

    pub(super) fn send_presence(&self) {
        let (idle_ms, source) = self.idle();
        self.be()
            .live(ClientMessage::ConnectPresence(ConnectPresence {
                idle_ms,
                source,
                headphones: self.be().headphones(),
            }));
    }

    // ---------- Активное устройство: снимки ----------

    /// Снимок для пультов: очередь — окном, чтобы сообщение было небольшим.
    pub(super) fn connect_snapshot(&self) -> PlaybackState {
        let s = self.state();
        let window = |l: &[Entry], n: usize| l.iter().take(n).map(Entry::item).collect();
        let from = s.history.len().saturating_sub(20);
        let ms = |v: u64| u32::try_from(v).unwrap_or(u32::MAX);
        let session = s.wave_session.as_deref().filter(|_| s.wave_active());
        PlaybackState {
            current: s.current.as_ref().map(Entry::item),
            manual: window(&s.manual, 50),
            upcoming: window(&s.upcoming, 100),
            history: window(&s.history[from..], 20),
            context: s.context.clone(),
            playing: s.playing,
            pending: s.pending.as_ref().map(|p| p.status),
            position_ms: ms(s.position()),
            duration_ms: ms(s.duration_ms),
            volume: s.volume,
            muted: s.muted,
            transition: s.transition,
            shuffle: s.shuffle,
            repeat: s.repeat,
            wave_session_id: session.and_then(|id| id.parse().ok()),
            wave: s.wave_active().then(|| s.wave.clone()),
            peaks: s
                .peaks
                .iter()
                .map(|p| (p * 100.0).round() / 100.0)
                .collect(),
            at: None,
        }
    }

    pub(super) fn publish(&self) {
        self.0.conn.borrow_mut().publish_queued = false;
        if !self.0.conn.borrow().is_active() || self.state().mirrored {
            return;
        }
        let state = self.connect_snapshot();
        let published = Published {
            at: Instant::now(),
            pos: u64::from(state.position_ms),
            playing: state.playing,
        };
        let m = ClientMessage::ConnectState(ConnectPublish {
            state: Box::new(state),
        });
        if self.be().live(m) {
            self.0.conn.borrow_mut().published = Some(published);
        }
    }

    /// Снимок чуть позже. Уже назначенный не откладываем: иначе при частых изменениях он не ушёл бы вовсе.
    pub(super) fn schedule_publish(&self) {
        {
            let mut c = self.0.conn.borrow_mut();
            if c.publish_queued || !c.is_active() {
                return;
            }
            c.publish_queued = true;
        }
        let app = self.clone();
        self.spawn(async move {
            tokio::time::sleep(PUBLISH_DEBOUNCE).await;
            if app.0.conn.borrow().publish_queued {
                app.publish();
            }
        });
    }

    /// Перемотка: позиция ушла от ожидаемой — снимок сразу, не ждём пяти секунд.
    pub(super) fn publish_if_jumped(&self) {
        let pos = self.position_now();
        let jumped = {
            let c = self.0.conn.borrow();
            let Some(p) = &c.published else { return };
            let gone = if p.playing {
                p.at.elapsed().as_millis() as u64
            } else {
                0
            };
            pos.abs_diff(p.pos + gone) > SEEK_JUMP_MS
        };
        if jumped {
            self.schedule_publish();
        }
    }

    // ---------- Пульт ----------

    fn mirror_tick(&self) {
        let pos = {
            let c = self.0.conn.borrow();
            match &c.shown {
                Some(s) if s.playing && s.pending.is_none() => c.position(s),
                _ => return,
            }
        };
        {
            let mut s = self.st();
            if !s.mirrored {
                return;
            }
            s.set_position(pos);
        }
        self.emit_position();
    }

    /// Показать снимок активного устройства.
    fn mirror(&self) {
        let (s, at) = {
            let c = self.0.conn.borrow();
            let Some(s) = c.shown.clone() else { return };
            let at = c.position(&s);
            (s, at)
        };
        self.connect_yield();
        self.with(|st| {
            let cur = s.current.map(Entry::from);
            let changed =
                st.current.as_ref().map(|e| e.track.id) != cur.as_ref().map(|e| e.track.id);
            let list = |l: Vec<_>| l.into_iter().map(Entry::from).collect::<Vec<_>>();
            st.manual = list(s.manual);
            st.upcoming = list(s.upcoming);
            st.history = list(s.history);
            st.context = s.context;
            st.pending = cur.as_ref().and_then(|c| App::waiting(s.pending, &c.uid));
            st.playing = s.playing;
            st.buffering = false;
            st.duration_ms = u64::from(s.duration_ms);
            st.set_position(at);
            st.wave_session = s.wave_session_id.map(|id| id.to_string());
            st.remote_modes = Some((s.shuffle, s.repeat));
            st.source = None;
            if !s.peaks.is_empty() {
                st.peaks = s.peaks;
            } else if changed {
                st.peaks = cur.as_ref().map_or_else(Vec::new, |c| {
                    crate::peaks::synthetic(&c.track.id.to_string(), crate::peaks::BARS)
                });
            }
            st.current = cur;
        });
        self.emit_position();
    }

    /// Снимок с сервера. Пока команда ждёт ответа, он снят ещё до неё: показ остаётся оптимистичным.
    fn adopt(&self, state: PlaybackState) {
        {
            let mut c = self.0.conn.borrow_mut();
            c.confirmed = Some(state.clone());
            if !c.pending.is_empty() {
                return;
            }
            c.shown = Some(state);
        }
        self.mirror();
    }

    /// Пульт сразу показывает результат команды; ответ его подтвердит или откатит.
    fn optimistic(&self, cmd: &RemoteCommand) {
        {
            let mut c = self.0.conn.borrow_mut();
            let now = c.now();
            let Some(s) = &mut c.shown else { return };
            let frozen = s.clone().advanced(now);
            match cmd {
                RemoteCommand::Play => {
                    *s = PlaybackState {
                        playing: true,
                        ..frozen
                    }
                }
                RemoteCommand::Pause => {
                    *s = PlaybackState {
                        playing: false,
                        ..frozen
                    }
                }
                RemoteCommand::Toggle => {
                    *s = PlaybackState {
                        playing: !s.playing,
                        ..frozen
                    }
                }
                RemoteCommand::Seek(p) => {
                    s.position_ms = p.position_ms;
                    s.at = Some(now);
                }
                RemoteCommand::SetVolume(v) => s.volume = v.volume,
                RemoteCommand::SetMuted(m) => s.muted = m.muted,
                RemoteCommand::SetTransition(t) => s.transition = t.mode,
                RemoteCommand::SetShuffle(v) => s.shuffle = v.shuffle,
                RemoteCommand::SetRepeat(r) => s.repeat = r.mode,
                _ => return,
            }
        }
        self.mirror();
    }

    fn fail(&self, key: &'static str, name: &str) {
        self.toast(Toast::error(key, json!({ "name": name })));
        {
            let mut c = self.0.conn.borrow_mut();
            c.shown = c.confirmed.clone();
        }
        if self.state().mirrored {
            self.mirror();
        }
    }

    fn no_link(&self) {
        self.toast(Toast::error("connect.noLink", json!({})));
    }

    /// Ждать подтверждения; `moved_to` — имя устройства, куда перенесли.
    fn track(&self, id: String, moved_to: Option<String>) {
        let name = moved_to
            .clone()
            .unwrap_or_else(|| self.0.conn.borrow().active_name());
        self.0
            .conn
            .borrow_mut()
            .pending
            .insert(id.clone(), moved_to);
        let app = self.clone();
        self.spawn(async move {
            tokio::time::sleep(ACK_TIMEOUT).await;
            let waited = app.0.conn.borrow_mut().pending.remove(&id).is_some();
            if waited {
                app.fail("connect.noAnswer", &name);
            }
        });
    }

    /// Команда активному устройству. `true` — ушла (или показана ошибка), `false` — некому.
    fn command(&self, cmd: RemoteCommand) -> bool {
        let Some(to) = self.0.conn.borrow().active_id.clone() else {
            return false;
        };
        let id = Uuid::new_v4().to_string();
        let sent = self.be().live(ClientMessage::ConnectCommand(ConnectSend {
            id: id.clone(),
            to,
            command: Box::new(cmd.clone()),
            pick: None,
        }));
        if !sent {
            self.no_link();
            return true;
        }
        self.optimistic(&cmd);
        self.track(id, None);
        true
    }

    /// Маршрут действий плеера, пока он показывает другое устройство. `true` — действие ушло туда.
    pub(super) fn routed(&self, cmd: RemoteCommand, local: Option<Local>) -> bool {
        if !self.state().mirrored {
            return false;
        }
        let shown_playing = self
            .0
            .conn
            .borrow()
            .shown
            .as_ref()
            .is_some_and(|s| s.playing);
        let play = matches!(cmd, RemoteCommand::Play)
            || (matches!(cmd, RemoteCommand::Toggle) && !shown_playing);
        // «Играть» (с наушников, экрана блокировки), пока ждёт «Продолжить здесь?» — это «да»
        if play && self.take_handoff() {
            return true;
        }
        let new_music = matches!(
            cmd,
            RemoteCommand::PlayTracks(_) | RemoteCommand::StartWave(_)
        );
        let remote = self.0.conn.borrow().remote();
        if remote {
            return match local {
                Some(local) if new_music => self.pick(cmd, local),
                _ => self.command(cmd),
            };
        }
        // Активного нет в сети. Новое (альбом, волна) — просто играем здесь
        if new_music {
            self.leave();
            return false;
        }
        if matches!(cmd, RemoteCommand::Pause) {
            return true;
        }
        let play = matches!(cmd, RemoteCommand::Play | RemoteCommand::Toggle);
        let app = self.clone();
        self.spawn(async move {
            app.continue_here(play.then_some(true)).await;
            if !play && let Some(f) = local {
                f();
            }
        });
        true
    }

    /// Плеер снова свой: здесь включают другое.
    pub(super) fn leave(&self) {
        {
            let mut c = self.0.conn.borrow_mut();
            c.shown = None;
            c.confirmed = None;
        }
        self.with(|s| {
            s.mirrored = false;
            s.remote_modes = None;
            s.playing = false;
            s.pending = None;
        });
    }

    /// Звук переходит на другое устройство: здесь всё останавливается, плеер становится пультом.
    fn connect_yield(&self) {
        if self.state().mirrored {
            return;
        }
        log::info!("звук уходит на другое устройство");
        self.cancel_wave();
        self.finish_listen(EndReason::Transferred);
        self.stop_audio();
        self.with(|s| {
            s.prefetched = None;
            s.mirrored = true;
            s.playing = false;
            s.buffering = false;
        });
    }

    /// Играть здесь: с того же места с той же очередью; прежнее активное остановится.
    pub async fn continue_here(&self, play: Option<bool>) {
        let (state, pos, me) = {
            let mut c = self.0.conn.borrow_mut();
            let s = c.shown.take();
            c.confirmed = None;
            c.active_id = Some(c.device_id.clone());
            let pos = s.as_ref().map_or(0, |s| c.position(s));
            (s, pos, c.device_id.clone())
        };
        self.be()
            .live(ClientMessage::ConnectTransfer(ConnectTransfer {
                id: None,
                to: me,
                play,
            }));
        let play = play.unwrap_or_else(|| state.as_ref().is_some_and(|s| s.playing));
        self.take_over(state, pos, play).await;
    }

    async fn take_over(&self, state: Option<PlaybackState>, at_ms: u64, autoplay: bool) {
        let cur = self.with(|st| {
            st.mirrored = false;
            st.remote_modes = None;
            st.playing = false;
            st.reset_order();
            st.prefetched = None;
            let Some(s) = state else {
                st.current = None;
                st.manual.clear();
                st.upcoming.clear();
                st.history.clear();
                st.context = None;
                st.wave_session = None;
                st.pending = None;
                st.duration_ms = 0;
                st.set_position(0);
                st.peaks.clear();
                return None;
            };
            let list = |l: Vec<_>| l.into_iter().map(Entry::from).collect::<Vec<_>>();
            st.manual = list(s.manual);
            st.upcoming = list(s.upcoming);
            st.history = list(s.history);
            st.context = s.context;
            st.wave_session = s.wave_session_id.map(|id| id.to_string());
            // Режимы — как были на прежнем устройстве
            st.shuffle = s.shuffle;
            st.repeat = s.repeat;
            if let Some(w) = s.wave {
                st.wave = w;
            }
            st.current = s.current.map(Entry::from);
            st.current.clone()
        });
        match cur {
            Some(cur) => self.start_entry(cur, at_ms, autoplay).await,
            None => self.stop_audio(),
        }
    }

    pub fn transfer_to(&self, id: &str) {
        let name = self.0.conn.borrow().name_of(id);
        let msg = Uuid::new_v4().to_string();
        let sent = self
            .be()
            .live(ClientMessage::ConnectTransfer(ConnectTransfer {
                id: Some(msg.clone()),
                to: id.into(),
                play: None,
            }));
        if !sent {
            return self.no_link();
        }
        // Здесь звук остановится, когда сервер подтвердит: тогда же придёт новое активное
        self.track(msg, Some(name));
    }

    /// Выбор в списке «Где играть».
    pub async fn select_device(&self, id: &str) {
        let (me, same, known) = {
            let c = self.0.conn.borrow();
            let d = c.device(id);
            (
                c.device_id == id,
                c.active_id.as_deref() == Some(id),
                d.map(|d| (d.online, d.capabilities.remote, d.name.clone())),
            )
        };
        if me {
            if self.state().mirrored {
                self.continue_here(None).await;
            }
            return;
        }
        // Часы — пульт: звук там не играет
        let Some((online, false, name)) = known else {
            return;
        };
        if !online {
            self.toast(Toast::new(
                "connect.offline",
                json!({ "name": name }),
                "wifi-slash",
            ));
        } else if !same {
            self.transfer_to(id);
        }
    }

    /// Новая музыка на пульте: сервер решит, где ей играть. `local` — включить её здесь.
    fn pick(&self, cmd: RemoteCommand, local: Local) -> bool {
        let Some(to) = self.0.conn.borrow().active_id.clone() else {
            return false;
        };
        let id = Uuid::new_v4().to_string();
        let headphones = self.0.me.mobile && self.be().headphones();
        let sent = self.be().live(ClientMessage::ConnectCommand(ConnectSend {
            id: id.clone(),
            to,
            command: Box::new(cmd),
            pick: Some(ConnectPick { headphones }),
        }));
        if !sent {
            self.no_link();
            return true;
        }
        let name = self.0.conn.borrow().active_name();
        self.0.conn.borrow_mut().picks.insert(id.clone(), local);
        let app = self.clone();
        self.spawn(async move {
            tokio::time::sleep(ACK_TIMEOUT).await;
            let waited = app.0.conn.borrow_mut().picks.remove(&id).is_some();
            if waited {
                app.fail("connect.noAnswer", &name);
            }
        });
        true
    }

    /// Перенести сюда то, что играет там: продолжит, когда придёт `connect.active`.
    fn bring_here(&self) {
        let id = Uuid::new_v4().to_string();
        let me = self.0.conn.borrow().device_id.clone();
        let sent = self
            .be()
            .live(ClientMessage::ConnectTransfer(ConnectTransfer {
                id: Some(id.clone()),
                to: me,
                play: Some(true),
            }));
        if sent {
            self.track(id, None);
        } else {
            self.no_link();
        }
    }

    // ---------- События сервера ----------

    pub fn on_live(&self, e: ServerEvent) {
        match e {
            ServerEvent::Hello(h) => {
                self.0.conn.borrow_mut().offset_ms = (h.server_time - clock()).num_milliseconds();
                self.send_hello();
                // Пока связи не было, здесь начали играть — заявляем о себе
                let here = {
                    let s = self.state();
                    s.playing && !s.mirrored
                };
                if here {
                    self.claim();
                }
                self.signal_hello();
            }
            ServerEvent::ConnectDevices(d) => {
                {
                    let mut c = self.0.conn.borrow_mut();
                    c.list = d.devices;
                    if !c.claiming {
                        c.active_id = d.active_device_id;
                    }
                }
                self.touch();
            }
            ServerEvent::ConnectActive(a) => self.on_active(a),
            ServerEvent::ConnectState(s) => self.on_state(s),
            ServerEvent::ConnectCommand(c) => {
                let app = self.clone();
                self.spawn(async move { app.on_command(c).await });
            }
            ServerEvent::ConnectAck(a) => self.on_ack(a),
            ServerEvent::ConnectPlaced(p) => self.on_placed(p),
            ServerEvent::ConnectLearned(l) => self.on_learned(l),
            ServerEvent::ConnectHandoff(h) => self.on_handoff(h),
            ServerEvent::AcquisitionUpdated(a) => self.on_acquisition(a.track_id, a.audio_status),
            _ => {}
        }
    }

    fn on_active(&self, e: ConnectActive) {
        let (mirrored, has_track, playing) = {
            let s = self.state();
            (s.mirrored, s.current.is_some(), s.playing)
        };
        let me = self.0.conn.borrow().device_id.clone();
        let here = e.device_id.as_ref() == Some(&me);
        {
            let mut c = self.0.conn.borrow_mut();
            // Первый ответ после запуска, а здесь уже успели включить музыку: это свежий выбор человека
            let first = !std::mem::replace(&mut c.ready, true);
            if first && e.device_id.is_some() && !here && !e.transfer && !mirrored && has_track {
                drop(c);
                return self.claim();
            }
            // Сервер решил играть выбранное здесь: музыку включит `on_placed`, прежнюю очередь не переносим
            if here && !e.transfer && e.state.is_none() && !c.picks.is_empty() {
                c.active_id = e.device_id;
                return;
            }
            // Ответ пришёл позже, чем здесь включили музыку: наша заявка — следом, не уступаем
            if !here && c.claiming && !e.transfer && !mirrored && playing {
                return;
            }
            c.claiming = false;
            c.active_id = e.device_id.clone();
        }
        self.touch();
        if e.device_id.is_none() {
            return;
        }
        if here {
            // Сюда перенесли воспроизведение — или после перезапуска устройство всё ещё активное: очередь
            // возвращается (на паузе, если это не перенос). Уже играем сами — не трогаем
            let restore = !has_track && e.state.as_ref().is_some_and(|s| s.current.is_some());
            if mirrored || restore {
                let pos = {
                    let mut c = self.0.conn.borrow_mut();
                    c.shown = None;
                    c.confirmed = None;
                    e.state.as_ref().map_or(0, |s| c.position(s))
                };
                let app = self.clone();
                self.spawn(async move {
                    let play = e.transfer && e.state.as_ref().is_some_and(|s| s.playing);
                    app.take_over(e.state.map(|s| *s), pos, play).await;
                });
            } else {
                self.schedule_publish();
            }
            return;
        }
        // Активно другое: звук здесь останавливается, плеер — пульт
        self.connect_yield();
        if let Some(s) = e.state {
            self.adopt(*s);
        }
    }

    fn on_state(&self, e: ConnectState) {
        let other = {
            let mut c = self.0.conn.borrow_mut();
            if e.device_id == c.device_id {
                return;
            }
            // Здесь только что включили музыку, а это — снимок прежнего устройства до нашей заявки
            if c.claiming && self.state().playing {
                return;
            }
            let other = c.active_id.as_ref() != Some(&e.device_id);
            c.active_id = Some(e.device_id);
            other
        };
        if other {
            self.connect_yield();
        }
        self.adopt(*e.state);
    }

    async fn on_command(&self, e: ConnectCommand) {
        let ack = |ok: bool, error: Option<&str>| {
            self.be().live(ClientMessage::ConnectAck(ConnectAck {
                id: e.id.clone(),
                to: Some(e.from.clone()),
                from: None,
                ok,
                error: error.map(Into::into),
            }));
        };
        // Команда опоздала: звук уже не здесь
        if !self.0.conn.borrow().is_active() || self.state().mirrored {
            return ack(false, Some("inactive"));
        }
        log::info!("команда с другого устройства: {}", name_of(&e.command));
        if self.run(*e.command.clone()).await {
            ack(true, None);
            self.schedule_publish();
        } else {
            ack(false, Some("failed"));
        }
    }

    /// Исполнить команду другого устройства. `false` — не вышло.
    async fn run(&self, cmd: RemoteCommand) -> bool {
        match cmd {
            RemoteCommand::Play => self.play().await,
            RemoteCommand::Pause => self.pause(),
            RemoteCommand::Toggle => self.toggle().await,
            RemoteCommand::Next => self.next(EndReason::Skipped).await,
            RemoteCommand::Previous => self.prev().await,
            RemoteCommand::Seek(p) => self.seek(u64::from(p.position_ms)),
            RemoteCommand::SetVolume(v) => self.set_volume_here(v.volume),
            RemoteCommand::SetMuted(m) => self.with(|s| s.muted = m.muted),
            RemoteCommand::SetTransition(t) => self.with(|s| s.transition = t.mode),
            RemoteCommand::SetShuffle(v) => self.set_shuffle(v.shuffle),
            RemoteCommand::SetRepeat(r) => self.set_repeat(r.mode),
            RemoteCommand::Dislike => self.dislike(None).await,
            RemoteCommand::NotNow => self.not_now().await,
            RemoteCommand::MoreLikeThis => self.more_like_this(),
            RemoteCommand::PlayTracks(p) => {
                let Ok(found) = self.be().lookup(p.track_ids.clone()).await else {
                    return false;
                };
                let by_id: HashMap<Uuid, _> = found.into_iter().map(|t| (t.id, t)).collect();
                let tracks: Vec<_> = p
                    .track_ids
                    .iter()
                    .filter_map(|id| by_id.get(id).cloned())
                    .collect();
                if tracks.is_empty() {
                    return false;
                }
                let index = p.index as usize;
                self.play_tracks(tracks, index, p.context, p.shuffle).await;
            }
            RemoteCommand::StartWave(w) => self.start_wave(w.settings, None).await,
            RemoteCommand::SetWave(w) => {
                if let Some(w) = w.settings {
                    self.set_wave(w);
                }
            }
            RemoteCommand::JumpTo(q) => self.jump_to(q.uid).await,
            RemoteCommand::Remove(q) => self.remove(&q.uid),
            RemoteCommand::PlayNext(t) => self.play_next(t.track).await,
            RemoteCommand::Enqueue(t) => self.enqueue(vec![t.track], None).await,
            RemoteCommand::ClearManual => self.clear_manual(),
            RemoteCommand::MoveManual(m) => self.move_manual(m.from as usize, m.to as usize),
        }
        true
    }

    fn on_ack(&self, e: ConnectAck) {
        let Some(moved_to) = self.0.conn.borrow_mut().pending.remove(&e.id) else {
            return;
        };
        if e.ok {
            if let Some(name) = moved_to {
                self.toast(Toast::new(
                    "connect.movedTo",
                    json!({ "name": name }),
                    "speaker-hifi",
                ));
            }
            return;
        }
        let name = {
            let c = self.0.conn.borrow();
            let from = e.from.as_deref().and_then(|id| c.device(id));
            from.map_or_else(|| c.active_name(), |d| d.name.clone())
        };
        let offline = e.error.as_deref() == Some("offline");
        self.fail(
            if offline {
                "connect.offline"
            } else {
                "connect.failed"
            },
            &name,
        );
    }

    fn on_placed(&self, e: ConnectPlaced) {
        let (local, other) = {
            let mut c = self.0.conn.borrow_mut();
            let Some(local) = c.picks.remove(&e.id) else {
                return;
            };
            // Второе устройство пары. Своя настройка («Всегда здесь») — без уведомления
            let id = if e.here { &e.other } else { &e.device_id };
            let other = c
                .device(id)
                .filter(|d| d.online && d.id != c.device_id && e.reason != PlaceReason::Setting)
                .map(|d| (d.id.clone(), d.name.clone()));
            (local, other)
        };
        if e.here {
            // Сервер уже сделал это устройство активным: прежнее остановится, музыка включается здесь
            self.leave();
            {
                let mut c = self.0.conn.borrow_mut();
                c.active_id = Some(c.device_id.clone());
                c.claiming = true;
            }
            local();
            if let Some((id, name)) = other {
                self.toast(
                    Toast::new("connect.placedHere", json!({}), "speaker-hifi").action(
                        "connect.moveTo",
                        json!({ "name": name }),
                        PLACED_TOAST_MS,
                        move |a| a.transfer_to(&id),
                    ),
                );
            }
            return;
        }
        // Там: ждём подтверждения устройства, как у любой команды
        self.track(e.id, None);
        if let Some((_, name)) = other {
            self.toast(
                Toast::new("connect.placed", json!({ "name": name }), "speaker-hifi").action(
                    "connect.moveHere",
                    json!({}),
                    PLACED_TOAST_MS,
                    |a| a.bring_here(),
                ),
            );
        }
    }

    fn on_learned(&self, e: ConnectLearned) {
        let (from, to) = {
            let c = self.0.conn.borrow();
            (c.name_of(&e.from), c.name_of(&e.to))
        };
        // «Запомнил: с ноутбука — на ПК» или «выбранное на ноутбуке играет на нём»
        let key = if e.here {
            "connect.learnedSame"
        } else {
            "connect.learned"
        };
        let mut t = Toast::new(key, json!({ "from": from, "to": to }), "check-circle");
        t.duration_ms = Some(PLACED_TOAST_MS);
        self.toast(t);
    }

    // ---------- Для экранов ----------

    /// Громкость: на пульте — активного устройства. Ползунок шлёт много значений — на устройство уходит
    /// не чаще раза в 120 мс и последнее.
    pub fn set_volume(&self, v: f32) {
        let v = v.clamp(0.0, 1.0);
        if !(self.state().mirrored && self.0.conn.borrow().remote()) {
            return self.set_volume_here(v);
        }
        {
            let mut c = self.0.conn.borrow_mut();
            if let Some(s) = &mut c.shown {
                s.volume = v;
            }
            c.volume_queued = Some(v);
            if std::mem::replace(&mut c.volume_busy, true) {
                drop(c);
                return self.touch();
            }
        }
        let app = self.clone();
        self.spawn(async move {
            loop {
                let next = app.0.conn.borrow_mut().volume_queued.take();
                let Some(volume) = next else { break };
                app.command(RemoteCommand::SetVolume(RemoteVolume { volume }));
                tokio::time::sleep(VOLUME_EVERY).await;
            }
            app.0.conn.borrow_mut().volume_busy = false;
        });
    }

    pub fn set_muted(&self, muted: bool) {
        if self.state().mirrored && self.0.conn.borrow().remote() {
            self.command(RemoteCommand::SetMuted(RemoteMuted { muted }));
        } else {
            self.with(|s| s.muted = muted);
        }
    }

    pub fn set_transition(&self, mode: TransitionMode) {
        if self.state().mirrored && self.0.conn.borrow().remote() {
            self.command(RemoteCommand::SetTransition(RemoteTransition { mode }));
        } else {
            self.with(|s| s.transition = mode);
        }
    }

    /// Настройки устройства (этого или любого из списка): сразу в списке, ошибка — откат.
    pub async fn update_device(&self, id: String, patch: ConnectDevicePatch) {
        let before = {
            let mut c = self.0.conn.borrow_mut();
            let before = c.list.clone();
            if let Some(d) = c.list.iter_mut().find(|d| d.id == id) {
                d.choice = patch.choice.unwrap_or(d.choice);
                d.media_player = patch.media_player.unwrap_or(d.media_player);
            }
            before
        };
        self.touch();
        match self.be().update_device(id, patch).await {
            Ok(ConnectDevices { devices, .. }) => self.0.conn.borrow_mut().list = devices,
            Err(_) => {
                self.0.conn.borrow_mut().list = before;
                self.toast(Toast::error("connect.saveFailed", json!({})));
            }
        }
        self.touch();
    }

    pub fn devices(&self) -> Vec<DeviceRow> {
        let c = self.0.conn.borrow();
        let mut rows: Vec<DeviceRow> = c
            .list
            .iter()
            .map(|d| DeviceRow {
                id: d.id.clone(),
                name: d.name.clone(),
                kind: d.kind,
                platform: d.platform,
                current: d.id == c.device_id,
                online: d.online,
                active: Some(&d.id) == c.active_id.as_ref(),
                last_seen_at: Some(d.last_seen_at),
                volume: d.capabilities.volume,
                remote: d.capabilities.remote,
                choice: d.choice,
                media_player: d.media_player,
            })
            .collect();
        // Связи с сервером ещё нет — само устройство в списке всё равно есть
        if !rows.iter().any(|r| r.current) {
            rows.insert(
                0,
                DeviceRow {
                    id: c.device_id.clone(),
                    name: self.device_name(),
                    kind: self.0.me.kind,
                    platform: self.0.me.platform,
                    current: true,
                    online: true,
                    active: c.is_active(),
                    last_seen_at: None,
                    volume: true,
                    remote: false,
                    choice: PlayChoice::Auto,
                    media_player: false,
                },
            );
        }
        without_stale(rows)
    }

    /// Активное пропало: звук там уже не идёт для нас — пульт показывает паузу на последней позиции.
    pub(super) fn check_orphaned(&self) {
        let paused = {
            let mut c = self.0.conn.borrow_mut();
            let lost = c.orphaned();
            let was = std::mem::replace(&mut c.was_orphaned, lost);
            let now = c.now();
            match &mut c.shown {
                Some(s) if lost && !was && s.playing => {
                    *s = s.clone().advanced(now);
                    s.playing = false;
                    true
                }
                _ => false,
            }
        };
        if paused {
            self.mirror();
        }
    }
}
