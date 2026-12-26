//! Плеер на поддельных движке и сервере: время ведёт tokio, событий ждать не нужно.

use std::{collections::HashMap, time::Duration};

use dalywave_audio::{ChangeReason, Event, PlaybackState as Engine, TrackSpec};
use dalywave_protocol::{
    connect::{
        ConnectAck, ConnectActive, ConnectCommand, ConnectDevice, ConnectPlaced, ConnectState,
        PlaceReason, PlayChoice, QueueSource, RemoteCommand,
    },
    realtime::ServerEvent,
};

use super::*;
use crate::{error::AppError, settings::test_config};

#[derive(Default)]
struct FakeAudio(RefCell<Vec<String>>);

impl FakeAudio {
    fn log(&self, s: impl Into<String>) {
        self.0.borrow_mut().push(s.into());
    }
}

impl Audio for FakeAudio {
    fn load(&self, i: AudioItem, start_ms: u64) {
        self.log(format!("load {}@{start_ms}", i.track.title));
    }
    fn stop(&self) {
        self.log("stop");
    }
    fn play(&self) {
        self.log("play");
    }
    fn pause(&self) {
        self.log("pause");
    }
    fn seek(&self, ms: u64) {
        self.log(format!("seek {ms}"));
    }
    fn set_upcoming(&self, items: Vec<AudioItem>) {
        let t: Vec<_> = items.iter().map(|i| i.track.title.as_str()).collect();
        self.log(format!("ahead {}", t.join(" ")));
    }
    fn set_volume(&self, v: f32) {
        self.log(format!("volume {v}"));
    }
    fn configure(&self, m: TransitionMode, e: f32, n: bool) {
        self.log(format!("configure {m:?} {e} {n}"));
    }
    fn set_repeat_one(&self, on: bool) {
        self.log(format!("repeat {on}"));
    }
}

#[derive(Default)]
struct FakeServer {
    /// Треки, которых нет на сервере: `true` — качается, `false` — не найти.
    missing: RefCell<HashMap<String, bool>>,
    waves: RefCell<Vec<WaveStart>>,
    next: RefCell<Vec<Track>>,
    plays: RefCell<Vec<Value>>,
    feedback: RefCell<Vec<String>>,
    sent: RefCell<Vec<ClientMessage>>,
    events: RefCell<Vec<(String, Value)>>,
    catalog: RefCell<Vec<Track>>,
    versions: RefCell<Option<TrackVersions>>,
    fail_changes: Cell<bool>,
    offline: Cell<bool>,
}

fn ready<T: 'static>(v: T) -> Fut<AppResult<T>> {
    Box::pin(async move {
        tokio::task::yield_now().await;
        Ok(v)
    })
}

impl Backend for FakeServer {
    fn source(&self, t: Track) -> Fut<AppResult<Source>> {
        ready(match self.missing.borrow().get(&t.title) {
            Some(true) => Source::Pending {
                status: PendingStatus::Acquiring,
                queue_position: Some(1),
            },
            Some(false) => Source::Unavailable,
            None => Source::Ready(SourceInfo::default()),
        })
    }
    fn wave_start(&self, _: WaveSettings) -> Fut<AppResult<WaveStart>> {
        if self.waves.borrow().is_empty() {
            return Box::pin(async { Err(AppError::offline()) });
        }
        ready(self.waves.borrow_mut().remove(0))
    }
    fn wave_session(&self, _: String) -> Fut<AppResult<WaveStart>> {
        self.wave_start(WaveSettings::default())
    }
    fn wave_next(
        &self,
        _: String,
        _: WaveSettings,
        count: usize,
        exclude: Vec<Uuid>,
    ) -> Fut<AppResult<Vec<(Track, String)>>> {
        let mut pool = self.next.borrow_mut();
        pool.retain(|t| !exclude.contains(&t.id));
        let n = count.min(pool.len());
        ready(pool.drain(..n).map(|t| (t, "похоже".into())).collect())
    }
    fn wave_feedback(&self, _: String, t: Uuid, kind: WaveFeedbackKind, _: u64) {
        let title = &self.title(t);
        self.feedback.borrow_mut().push(format!("{kind} {title}"));
    }
    fn suggest(&self, _: Vec<Uuid>, _: Vec<Uuid>, n: usize) -> Fut<AppResult<Vec<Track>>> {
        ready((0..n).map(|i| track(&format!("+{i}"))).collect())
    }
    fn lookup(&self, ids: Vec<Uuid>) -> Fut<AppResult<Vec<Track>>> {
        let all = self.catalog.borrow();
        ready(
            all.iter()
                .filter(|t| ids.contains(&t.id))
                .cloned()
                .collect(),
        )
    }
    fn versions(&self, _: Uuid) -> Fut<AppResult<TrackVersions>> {
        match self.versions.borrow().clone() {
            Some(v) => ready(v),
            None => Box::pin(async { Err(AppError::offline()) }),
        }
    }
    fn version_choices(&self) -> Fut<AppResult<Vec<(Uuid, VersionKind)>>> {
        ready(vec![])
    }
    fn choose_version(&self, _: Uuid, _: VersionKind) {}
    fn update_device(&self, _: String, _: ConnectDevicePatch) -> Fut<AppResult<ConnectDevices>> {
        Box::pin(async { Err(AppError::offline()) })
    }
    fn change(&self, _: bool, _: String) -> Fut<AppResult<()>> {
        if self.fail_changes.get() {
            return Box::pin(async { Err(AppError::offline()) });
        }
        ready(())
    }
    fn play_event(&self, e: Value) {
        self.plays.borrow_mut().push(e);
    }
    fn feedback_event(&self, e: Value) {
        let kind = e["kind"].as_str().unwrap_or_default().to_string();
        self.feedback.borrow_mut().push(kind);
    }
    fn live(&self, m: ClientMessage) -> bool {
        if self.offline.get() {
            return false;
        }
        self.sent.borrow_mut().push(m);
        true
    }
    fn headphones(&self) -> bool {
        false
    }
    fn system_idle_ms(&self) -> Option<u64> {
        None
    }
    fn emit(&self, name: &str, payload: Value) {
        self.events.borrow_mut().push((name.into(), payload));
    }
}

impl FakeServer {
    fn title(&self, id: Uuid) -> String {
        let all = self.catalog.borrow();
        all.iter()
            .find(|t| t.id == id)
            .map_or_else(String::new, |t| t.title.clone())
    }
    fn toasts(&self) -> Vec<String> {
        let all = self.events.borrow();
        all.iter()
            .filter(|e| e.0 == "toast")
            .map(|e| e.1["key"].as_str().unwrap_or_default().to_string())
            .collect()
    }
}

fn track(title: &str) -> Track {
    let mut id = [0u8; 16];
    for (i, b) in title.bytes().enumerate() {
        id[i % 16] = id[i % 16].wrapping_mul(31).wrapping_add(b);
    }
    serde_json::from_value(json!({
        "id": Uuid::from_bytes(id), "deezerId": null, "title": title, "version": "", "durationMs": 200_000,
        "explicit": false, "discNumber": 1, "trackPosition": 1, "artists": [], "album": null,
        "recordingId": null, "isrc": null, "audioStatus": "ready", "liked": false,
    }))
    .unwrap()
}

fn tracks(names: &str) -> Vec<Track> {
    names.split(' ').map(track).collect()
}

fn album() -> PlayContext {
    PlayContext {
        kind: ContextType::Album,
        id: Some("альбом".into()),
        title: "Альбом".into(),
    }
}

struct Rig {
    app: App,
    audio: Rc<FakeAudio>,
    be: Rc<FakeServer>,
    _dir: tempfile::TempDir,
}

impl Rig {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let settings = Arc::new(Settings::load(&test_config(dir.path())));
        settings.set_prefs(|p| p.device_id = "me".into());
        let audio = Rc::new(FakeAudio::default());
        let be = Rc::new(FakeServer::default());
        be.catalog
            .replace(tracks("a b c d e f g h w1 w2 w3 w4 w5 w6"));
        let me = Me {
            platform: Platform::Ios,
            kind: ConnectKind::Phone,
            version: "1".into(),
            mobile: true,
        };
        let strings = Strings {
            wave: "Моя волна".into(),
            suggested: "Подобрано".into(),
            app_name: "DalyWave".into(),
        };
        let app = App::new(me, strings, settings, audio.clone(), be.clone());
        settle().await;
        Self {
            app,
            audio,
            be,
            _dir: dir,
        }
    }

    async fn album(names: &str) -> Self {
        let r = Self::new().await;
        r.app.play_tracks(tracks(names), 0, album(), false).await;
        r.loaded().await;
        r
    }

    fn uid(&self, title: &str) -> String {
        let s = self.app.state();
        s.current
            .iter()
            .chain(&s.manual)
            .chain(&s.upcoming)
            .chain(&s.history)
            .find(|e| e.track.title == title)
            .unwrap_or_else(|| panic!("нет {title}"))
            .uid
            .clone()
    }

    fn changed(&self, title: &str, reason: ChangeReason) {
        self.app.on_audio(&Event::TrackChanged {
            index: 0,
            track: TrackSpec::url(self.uid(title), ""),
            reason,
        });
    }

    /// Движок подтвердил загрузку текущего трека и заиграл.
    async fn loaded(&self) {
        let title = self.now();
        self.changed(&title, ChangeReason::User);
        self.app.on_audio(&Event::State(Engine::Playing));
        settle().await;
    }

    async fn listen(&self, from: u64, to: u64) {
        let uid = self.app.state().current.as_ref().unwrap().uid.clone();
        for ms in (from..=to).step_by(1000) {
            self.app.on_audio(&Event::Position {
                index: 0,
                id: uid.clone(),
                position_ms: ms,
                duration_ms: Some(200_000),
            });
        }
        settle().await;
    }

    fn now(&self) -> String {
        let s = self.app.state();
        s.current
            .as_ref()
            .map_or_else(|| "—".into(), |e| e.track.title.clone())
    }

    fn ahead(&self) -> String {
        let s = self.app.state();
        let all = s.manual.iter().chain(&s.upcoming);
        all.map(|e| e.track.title.clone())
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn audio(&self) -> Vec<String> {
        std::mem::take(&mut *self.audio.0.borrow_mut())
    }

    fn sent(&self) -> Vec<ClientMessage> {
        std::mem::take(&mut *self.be.sent.borrow_mut())
    }

    fn device(id: &str, online: bool, active: bool) -> ConnectDevice {
        ConnectDevice {
            id: id.into(),
            name: format!("Имя {id}"),
            kind: ConnectKind::Laptop,
            platform: Platform::Macos,
            app_version: None,
            capabilities: Default::default(),
            online,
            active,
            last_seen_at: Utc::now(),
            choice: PlayChoice::Auto,
            media_player: false,
        }
    }

    /// Музыка играет на ноутбуке, здесь — пульт.
    async fn remote() -> Self {
        let r = Self::new().await;
        r.app.on_live(ServerEvent::ConnectDevices(ConnectDevices {
            devices: vec![
                Self::device("mac", true, true),
                Self::device("me", true, false),
            ],
            active_device_id: Some("mac".into()),
        }));
        let mut state: PlaybackState = serde_json::from_str("{}").unwrap();
        state.current = Some(Entry::new(track("a"), QueueSource::Context, None).item());
        state.upcoming = vec![Entry::new(track("b"), QueueSource::Context, None).item()];
        state.playing = true;
        state.duration_ms = 200_000;
        state.position_ms = 10_000;
        state.at = Some(Utc::now());
        r.app.on_live(ServerEvent::ConnectActive(ConnectActive {
            device_id: Some("mac".into()),
            from: None,
            transfer: false,
            state: Some(Box::new(state)),
        }));
        settle().await;
        r.audio();
        r.sent();
        r
    }

    fn command_id(&self) -> String {
        self.sent()
            .into_iter()
            .find_map(|m| match m {
                ClientMessage::ConnectCommand(c) => Some(c.id),
                _ => None,
            })
            .expect("команда не ушла")
    }

    fn ack(&self, id: String, ok: bool) {
        self.app.on_live(ServerEvent::ConnectAck(ConnectAck {
            id,
            to: None,
            from: Some("mac".into()),
            ok,
            error: (!ok).then(|| "failed".into()),
        }));
    }
}

async fn settle() {
    for _ in 0..40 {
        tokio::task::yield_now().await;
    }
}

/// Проверка в одном потоке с остановленным временем.
fn run(f: impl Future<Output = ()>) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&rt, f);
}

// ---------- Очередь и движок ----------

#[test]
fn album_plays_and_engine_knows_what_is_next() {
    run(async {
        let r = Rig::album("a b c").await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("a", "b c"));
        let log = r.audio();
        assert!(log.contains(&"load a@0".into()) && log.contains(&"play".into()));
        assert!(log.contains(&"ahead b c".into()), "{log:?}");
        assert!(r.app.state().playing);
    });
}

#[test]
fn engine_moves_on_and_listens_are_counted() {
    run(async {
        let r = Rig::album("a b c").await;
        r.listen(0, 30_000).await;
        r.changed("b", ChangeReason::Auto);
        settle().await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("b", "c"));
        r.listen(0, 5000).await;
        // Перемотка — не прослушивание
        r.app.seek(100_000);
        r.listen(100_000, 102_000).await;
        r.changed("c", ChangeReason::User);
        settle().await;
        let plays = r.be.plays.borrow().clone();
        assert_eq!(plays[0]["playedMs"], 30_000);
        assert_eq!(plays[0]["endReason"], "completed");
        assert_eq!(plays[1]["playedMs"], 7000);
        assert_eq!(plays[1]["endReason"], "skipped");
        for p in plays.iter() {
            let mut p = p.clone();
            p["clientEventId"] = json!(Uuid::now_v7());
            serde_json::from_value::<dalywave_protocol::events::PlayEvent>(p)
                .expect("сервер поймёт событие");
        }
        // «Предыдущий» с пульта: движок вернулся к прежнему треку
        r.changed("b", ChangeReason::User);
        settle().await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("b", "c"));
    });
}

#[test]
fn stale_engine_events_do_not_confuse_the_queue() {
    run(async {
        let r = Rig::album("a b c d").await;
        let c = r.uid("c");
        let b = r.uid("b");
        r.app.play_next(track("x")).await;
        r.app.jump_to(c).await;
        // Движок успел перейти сам, пока ему отдавали другой трек
        r.app.on_audio(&Event::TrackChanged {
            index: 1,
            track: TrackSpec::url(b, ""),
            reason: ChangeReason::Auto,
        });
        r.app.on_audio(&Event::QueueEnded);
        settle().await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("c", "x d"));
        r.loaded().await;
        assert!(r.app.state().playing);
    });
}

#[test]
fn previous_restarts_then_goes_back() {
    run(async {
        let r = Rig::album("a b").await;
        r.app.next(EndReason::Skipped).await;
        r.loaded().await;
        r.listen(0, 5000).await;
        r.app.prev().await;
        assert_eq!(r.now(), "b", "дальше 3 с — трек сначала");
        r.app.prev().await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("a", "b"));
    });
}

#[test]
fn queue_end_leaves_the_last_track_ready_to_play_again() {
    run(async {
        let r = Rig::album("a").await;
        r.audio();
        r.app.on_audio(&Event::QueueEnded);
        settle().await;
        assert_eq!(r.now(), "a");
        assert!(!r.app.state().playing);
        assert_eq!(r.audio(), ["load a@0", "ahead "]);
        r.app.play().await;
        assert!(r.app.state().playing);
    });
}

#[test]
fn missing_tracks_are_skipped_and_awaited() {
    run(async {
        let r = Rig::new().await;
        r.be.missing.borrow_mut().insert("a".into(), false);
        r.be.missing.borrow_mut().insert("b".into(), true);
        r.app.play_tracks(tracks("a b c"), 0, album(), false).await;
        assert_eq!(r.now(), "b", "a не найти — дальше");
        assert_eq!(r.be.toasts(), ["player.unavailable"]);
        assert!(r.app.state().pending.is_some() && !r.app.state().playing);
        r.be.missing.borrow_mut().clear();
        r.app.on_acquisition(track("b").id, AudioStatus::Ready);
        settle().await;
        assert!(r.app.state().pending.is_none());
        assert!(r.app.state().playing, "скачался — заиграл сам");
    });
}

#[test]
fn removed_track_comes_back_on_undo() {
    run(async {
        let r = Rig::album("a b c d").await;
        r.app.remove(&r.uid("c"));
        assert_eq!(r.ahead(), "b d");
        let undo = {
            let e = r.be.events.borrow();
            e.iter().rfind(|e| e.0 == "toast").unwrap().1["undo"].as_u64()
        };
        r.app.act(undo.unwrap());
        assert_eq!(r.ahead(), "b c d");
        r.app.enqueue(tracks("x y"), Some("Альбом".into())).await;
        r.app.move_manual(0, 1);
        assert_eq!(r.ahead(), "y x b c d");
        r.app.clear_manual();
        assert_eq!(r.ahead(), "b c d");
        assert_eq!(*r.be.feedback.borrow(), ["queue_add", "queue_add"]);
    });
}

#[test]
fn explicit_filter_uses_clean_versions() {
    run(async {
        let r = Rig::new().await;
        let mut account = r.app.account();
        account.hide_explicit = true;
        r.app.set_account(account);
        let mut list = tracks("a b c");
        list[0].explicit = true;
        list[1].explicit = true;
        list[1].clean_id = Some(track("d").id);
        r.app.play_tracks(list.clone(), 0, album(), false).await;
        assert_eq!(r.now(), "—");
        assert_eq!(r.be.toasts(), ["settingsSync.hidden"]);
        r.app.play_tracks(list, 1, album(), false).await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("d", "c"));
    });
}

// ---------- Перемешивание и повтор ----------

#[test]
fn shuffle_goes_on_and_comes_back() {
    run(async {
        let r = Rig::album("a b c d e f g h").await;
        r.app.set_shuffle(true);
        let mut mixed: Vec<_> = r.ahead().split(' ').map(String::from).collect();
        mixed.sort();
        assert_eq!(mixed.join(" "), "b c d e f g h");
        r.app.set_shuffle(false);
        assert_eq!(r.ahead(), "b c d e f g h");
        // Третье состояние кнопки — «умное»: подобранное после каждых трёх своих
        r.app.cycle_shuffle();
        r.app.cycle_shuffle();
        settle().await;
        assert_eq!(r.app.state().shuffle_mode(), order::ShuffleMode::Smart);
        let s: Vec<_> = r.app.state().upcoming.iter().map(|e| e.suggested).collect();
        assert_eq!(s.iter().filter(|x| **x).count(), 2);
        assert!(s[3], "{s:?}");
        r.app.cycle_shuffle();
        assert_eq!(r.ahead(), "b c d e f g h", "подобранное ушло");
    });
}

#[test]
fn repeat_all_keeps_rounds_ahead() {
    run(async {
        let r = Rig::album("a b c").await;
        r.app.set_repeat(RepeatMode::All);
        settle().await;
        assert_eq!(r.ahead(), "b c a b c a b c a b c");
        r.app.set_repeat(RepeatMode::Off);
        settle().await;
        assert_eq!(r.ahead(), "b c");
    });
}

#[test]
fn repeat_one_counts_every_listen() {
    run(async {
        let r = Rig::album("a b").await;
        r.app.set_repeat(RepeatMode::One);
        settle().await;
        assert!(r.audio().contains(&"repeat true".into()));
        r.listen(0, 10_000).await;
        r.changed("a", ChangeReason::Auto);
        r.listen(0, 4000).await;
        r.changed("a", ChangeReason::Auto);
        let played: Vec<_> =
            r.be.plays
                .borrow()
                .iter()
                .map(|p| p["playedMs"].clone())
                .collect();
        assert_eq!(played, [10_000, 4000]);
        assert_eq!(r.now(), "a");
    });
}

// ---------- Волна ----------

fn wave(id: &str, names: &str, preparing: bool) -> WaveStart {
    WaveStart {
        id: id.into(),
        preparing,
        ready: 1,
        need: 3,
        queue: tracks(names)
            .into_iter()
            .map(|t| (t, "потому".into()))
            .collect(),
    }
}

#[test]
fn wave_prepares_refills_and_learns() {
    run(async {
        let r = Rig::album("a b").await;
        let id = Uuid::new_v4().to_string();
        r.be.waves
            .replace(vec![wave(&id, "w1 w2", true), wave(&id, "w1 w2 w3", false)]);
        r.be.next.replace(tracks("w4 w5 w6 g h"));
        let app = r.app.clone();
        tokio::task::spawn_local(async move { app.start_wave(None, None).await });
        settle().await;
        assert_eq!(r.now(), "a", "пока волна готовится, играет прежнее");
        assert!(r.app.state().wave_prep.is_some());
        tokio::time::sleep(Duration::from_secs(3)).await;
        settle().await;
        r.loaded().await;
        assert_eq!(r.now(), "w1");
        assert!(r.app.state().wave_prep.is_none());
        assert!(r.app.state().upcoming.len() >= 5, "{}", r.ahead());
        r.listen(0, 60_000).await;
        r.changed("w2", ChangeReason::Auto);
        r.app.not_now().await;
        r.app.dislike(None).await;
        assert_eq!(
            *r.be.feedback.borrow(),
            ["completed w1", "not_now w2", "dislike w3"],
            "явная реакция — без отдельного «пропустил»"
        );
        assert_eq!(
            r.be.plays.borrow().last().unwrap()["waveSessionId"],
            json!(id)
        );
    });
}

#[test]
fn wave_does_not_wait_for_missing_tracks() {
    run(async {
        let r = Rig::new().await;
        r.be.missing.borrow_mut().insert("w1".into(), true);
        r.be.waves
            .replace(vec![wave("offline:1", "w1 w2 w3 w4", false)]);
        r.app.start_wave(None, None).await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("w2", "w3 w1 w4"));
        r.app.next(EndReason::Skipped).await;
        r.app.next(EndReason::Skipped).await;
        assert_eq!(r.now(), "w4", "не успел и во второй раз — мимо");
    });
}

#[test]
fn new_settings_retune_the_wave() {
    run(async {
        let r = Rig::new().await;
        r.be.waves.replace(vec![
            wave("s1", "w1 w2", false),
            wave("s2", "w1 w5 w6", false),
        ]);
        r.app.start_wave(None, None).await;
        let mut set = r.app.state().wave.clone();
        set.mood = dalywave_protocol::wave::WaveMood::Calm;
        r.app.set_wave(set);
        settle().await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("w1", "w5 w6"));
        assert_eq!(r.app.state().wave_session.as_deref(), Some("s2"));
        // Не вышло запустить — сказали и ничего не сломали
        r.app.start_wave(None, None).await;
        assert_eq!(r.be.toasts(), ["player.waveFailed"]);
        assert_eq!(r.now(), "w1");
    });
}

// ---------- Медиатека и версии ----------

#[test]
fn failed_like_is_rolled_back() {
    run(async {
        let r = Rig::album("a").await;
        let id = track("a").id;
        r.app.toggle_like(None).await;
        assert!(r.app.is_marked(library::Kind::Track, id, false));
        r.be.fail_changes.set(true);
        r.app.toggle_like(None).await;
        assert!(
            r.app.is_marked(library::Kind::Track, id, false),
            "сбой — лайк остался"
        );
        assert_eq!(r.be.toasts(), ["library.liked", "library.failed"]);
    });
}

#[test]
fn version_switch_keeps_the_place_in_the_song() {
    run(async {
        let r = Rig::new().await;
        let mut slow = track("slow");
        slow.duration_ms = 300_000;
        slow.audio_status = AudioStatus::None;
        let item = |kind, track| dalywave_protocol::versions::TrackVersion { kind, track };
        r.be.versions.replace(Some(TrackVersions {
            track_id: track("a").id,
            kind: VersionKind::Original,
            items: vec![
                item(VersionKind::Slowed, slow.clone()),
                item(VersionKind::Original, track("a")),
            ],
            preferred: None,
        }));
        r.app.play_tracks(tracks("a b"), 0, album(), false).await;
        r.loaded().await;
        r.app.seek(100_000);
        r.be.missing.borrow_mut().insert("slow".into(), true);
        r.app.switch_version(VersionKind::Slowed).await;
        assert_eq!(r.now(), "a", "версия качается — играет прежняя");
        r.be.missing.borrow_mut().clear();
        r.audio();
        r.app.on_acquisition(slow.id, AudioStatus::Ready);
        settle().await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("slow", "b"));
        assert!(r.audio().contains(&"load slow@150000".into()));
    });
}

/// «Играть» в плеере во время отрывка — это показанный трек, а не отрывок.
#[test]
fn play_during_a_preview_plays_what_is_shown() {
    run(async {
        let r = Rig::album("a b").await;
        r.listen(0, 20_000).await;
        assert!(r.app.start_preview(track("x"), 30_000).await);
        r.audio();
        r.app.toggle().await;
        assert!(r.audio().contains(&"load a@20000".into()));
        assert!(r.app.state().preview.is_none() && r.app.state().playing);
    });
}

/// Включили другое, не закрыв отрывок: плеер снова слушает движок.
#[test]
fn a_new_track_ends_the_preview() {
    run(async {
        let r = Rig::album("a b").await;
        assert!(r.app.start_preview(track("x"), 0).await);
        r.app.next(EndReason::Skipped).await;
        assert_eq!(r.now(), "b");
        assert!(r.app.state().preview.is_none());
        r.loaded().await;
        r.listen(0, 3000).await;
        assert!(r.app.state().position() >= 3000);
    });
}

/// Движок упорно играет не то, что на экране, — возвращается к показанному.
#[test]
fn the_engine_returns_to_the_shown_track() {
    run(async {
        let r = Rig::album("a b").await;
        r.listen(0, 5000).await;
        r.audio();
        for _ in 0..8 {
            r.app.on_audio(&Event::Position {
                index: 0,
                id: "чужой".into(),
                position_ms: 100,
                duration_ms: None,
            });
        }
        settle().await;
        assert_eq!(r.now(), "a");
        assert!(r.audio().iter().any(|l| l.starts_with("load a@")));
    });
}

#[test]
fn preview_returns_the_player_to_its_place() {
    run(async {
        let r = Rig::album("a b").await;
        r.listen(0, 20_000).await;
        assert!(r.app.start_preview(track("x"), 30_000).await);
        assert_eq!(r.now(), "a");
        r.audio();
        r.app.stop_preview(true).await;
        assert!(r.audio().contains(&"load a@20000".into()));
        assert!(r.app.state().playing);
        assert_eq!(r.be.plays.borrow().len(), 1, "превью — не прослушивание");
    });
}

// ---------- «Где играть» ----------

#[test]
fn playing_here_claims_and_publishes() {
    run(async {
        let r = Rig::album("a b").await;
        tokio::time::sleep(Duration::from_millis(200)).await;
        settle().await;
        let sent = r.sent();
        assert!(
            sent.iter()
                .any(|m| matches!(m, ClientMessage::ConnectClaim(_)))
        );
        let state = sent.iter().rev().find_map(|m| match m {
            ClientMessage::ConnectState(s) => Some(s.state.clone()),
            _ => None,
        });
        let state = state.expect("снимок не ушёл");
        assert!(state.playing && state.upcoming.len() == 1);
        // Другое устройство забрало звук
        let mut other: PlaybackState = serde_json::from_str("{}").unwrap();
        other.current = Some(Entry::new(track("z"), QueueSource::Context, None).item());
        r.listen(0, 5000).await;
        r.app.on_live(ServerEvent::ConnectActive(ConnectActive {
            device_id: Some("mac".into()),
            from: Some("me".into()),
            transfer: true,
            state: Some(Box::new(other)),
        }));
        assert!(r.app.state().mirrored);
        assert_eq!(r.now(), "z");
        assert!(r.audio().contains(&"stop".into()));
        assert_eq!(r.be.plays.borrow()[0]["endReason"], "transferred");
    });
}

#[test]
fn remote_commands_show_at_once_and_roll_back() {
    run(async {
        let r = Rig::remote().await;
        assert_eq!((r.now().as_str(), r.app.state().playing), ("a", true));
        tokio::time::sleep(Duration::from_secs(2)).await;
        let pos = r.app.state().position();
        assert!((11_900..=12_400).contains(&pos), "позиция идёт сама: {pos}");
        r.app.pause();
        assert!(!r.app.state().playing, "видно сразу");
        assert!(!r.audio().contains(&"pause".into()), "здесь звука нет");
        r.ack(r.command_id(), false);
        assert!(r.app.state().playing, "не вышло — как было");
        r.app.pause();
        tokio::time::sleep(Duration::from_secs(6)).await;
        assert!(r.app.state().playing);
        assert_eq!(r.be.toasts(), ["connect.failed", "connect.noAnswer"]);
    });
}

#[test]
fn server_decides_where_new_music_plays() {
    run(async {
        let r = Rig::remote().await;
        r.app.play_tracks(tracks("c d"), 0, album(), false).await;
        assert_eq!(r.now(), "a", "ждём решения сервера");
        let id = r.command_id();
        r.app.on_live(ServerEvent::ConnectPlaced(ConnectPlaced {
            id,
            here: true,
            device_id: "me".into(),
            other: "mac".into(),
            reason: PlaceReason::InUse,
        }));
        settle().await;
        assert_eq!((r.now().as_str(), r.ahead().as_str()), ("c", "d"));
        assert!(!r.app.state().mirrored);
        assert_eq!(r.be.toasts(), ["connect.placedHere"]);
    });
}

#[test]
fn lost_device_can_be_continued_here() {
    run(async {
        let r = Rig::remote().await;
        r.app.on_live(ServerEvent::ConnectDevices(ConnectDevices {
            devices: vec![Rig::device("mac", false, true)],
            active_device_id: Some("mac".into()),
        }));
        settle().await;
        assert!(!r.app.state().playing, "пульт показывает паузу");
        assert_eq!(r.app.now_view()["device"]["orphaned"], true);
        r.app.play().await;
        settle().await;
        assert!(!r.app.state().mirrored && r.app.state().playing);
        let log = r.audio();
        assert!(log.iter().any(|l| l.starts_with("load a@100")), "{log:?}");
        assert!(
            r.sent()
                .iter()
                .any(|m| matches!(m, ClientMessage::ConnectTransfer(t) if t.to == "me"))
        );
    });
}

#[test]
fn commands_from_other_devices_are_run() {
    run(async {
        let r = Rig::album("a b").await;
        r.sent();
        let command = |c| {
            ServerEvent::ConnectCommand(ConnectCommand {
                id: "1".into(),
                from: "mac".into(),
                command: Box::new(c),
            })
        };
        r.app.on_live(command(RemoteCommand::Next));
        settle().await;
        assert_eq!(r.now(), "b");
        let ok = r.sent().into_iter().find_map(|m| match m {
            ClientMessage::ConnectAck(a) => Some(a.ok),
            _ => None,
        });
        assert_eq!(ok, Some(true));
    });
}

#[test]
fn old_installs_are_hidden_from_the_list() {
    run(async {
        let r = Rig::new().await;
        let mut old = Rig::device("old", true, false);
        let mut new = Rig::device("new", true, false);
        old.name = "Мак".into();
        new.name = "мак ".into();
        old.last_seen_at = Utc::now() - chrono::Duration::hours(1);
        r.app.on_live(ServerEvent::ConnectDevices(ConnectDevices {
            devices: vec![
                old,
                new,
                Rig::device("off", false, false),
                Rig::device("me", true, false),
            ],
            active_device_id: None,
        }));
        let ids: Vec<_> = r.app.devices().into_iter().map(|d| d.id).collect();
        assert_eq!(ids, ["new", "me"]);
        let _ = ConnectState {
            device_id: String::new(),
            state: Box::new(r.app.snapshot()),
        };
    });
}
