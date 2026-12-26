//! Звуковой движок приложения: `dalywave-audio` за очередью команд. Движок создаётся в своём потоке (на
//! iPhone открытие вывода занимает до секунды), команды до этого ждут; не вышло — повторяем.

use std::{
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use crossbeam_channel::{Receiver, Sender};
use dalywave_audio::{
    Analysis, AnalysisSource, EQ_BANDS, Engine, EngineConfig, EqPreset, EqSettings, Event,
    OutputConfig, Resolved, Resolver, SleepStatus, SleepTimer, SourceSpec, TrackSpec, Transition,
};
use dalywave_protocol::{connect::TransitionMode, stream::TrackStream};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    app::{Audio, AudioItem},
    client::Shared,
    error::{AppError, AppResult},
    lock,
    settings::StoredEq,
};

type Cmd = Box<dyn FnOnce(&Engine) + Send>;

/// Пока системный вывод не открывается (нет звуковой карты, аудиосервер завис) — пробуем снова.
const RETRY: Duration = Duration::from_secs(5);

pub struct Player {
    tx: Sender<Cmd>,
    engine: OnceLock<Engine>,
    cap: f32,
    /// Громкость плеера до множителей.
    volume: Mutex<f32>,
    /// Android: другое приложение говорит — на время тише.
    ducked: AtomicBool,
}

impl Player {
    pub fn start(sh: &Arc<Shared>, sink: impl Fn(Event) + Send + 'static) -> Arc<Self> {
        let (tx, rx) = crossbeam_channel::unbounded();
        let player = Arc::new(Self {
            tx,
            engine: OnceLock::new(),
            cap: sh.cfg.volume_cap.unwrap_or(1.0).clamp(0.0, 1.0),
            volume: Mutex::new(sh.settings.prefs().volume),
            ducked: AtomicBool::new(false),
        });
        let (p, sh) = (Arc::downgrade(&player), sh.clone());
        let spawned = std::thread::Builder::new()
            .name("dw-player".into())
            .spawn(move || {
                let Some((engine, events)) = open(&sh, || p.upgrade().map(|p| p.engine_volume()))
                else {
                    return;
                };
                if let Some(p) = p.upgrade() {
                    let _ = p.engine.set(engine.clone());
                }
                let _ = std::thread::Builder::new()
                    .name("dw-player-events".into())
                    .spawn(move || events.iter().for_each(sink));
                for cmd in rx {
                    cmd(&engine);
                }
            });
        if let Err(e) = spawned {
            log::error!("player: could not start the engine thread: {e}");
        }
        player
    }

    pub fn engine(&self) -> Option<&Engine> {
        self.engine.get()
    }

    pub fn send(&self, f: impl FnOnce(&Engine) + Send + 'static) {
        let _ = self.tx.send(Box::new(f));
    }

    fn engine_volume(&self) -> f32 {
        let duck = if self.ducked.load(Ordering::Relaxed) {
            0.25
        } else {
            1.0
        };
        *lock(&self.volume) * self.cap * duck
    }

    fn apply_volume(&self) {
        let v = self.engine_volume();
        self.send(move |e| e.set_volume(v));
    }

    pub fn duck(&self, on: bool) {
        self.ducked.store(on, Ordering::Relaxed);
        self.apply_volume();
    }
}

/// Открыть движок; `None` — приложение закрылось раньше.
fn open(sh: &Arc<Shared>, volume: impl Fn() -> Option<f32>) -> Option<(Engine, Receiver<Event>)> {
    #[cfg(target_os = "ios")]
    match dalywave_audio::apple::activate_audio_session() {
        Ok((rate, io)) => log::info!("audio session: {rate} Hz, IO {:.1} ms", io * 1000.0),
        Err(e) => log::error!("audio session: {e}"),
    }
    loop {
        let stored = sh.settings.stored();
        let mut cfg = EngineConfig {
            volume: volume()?,
            user_agent: sh.cfg.user_agent(),
            resolver: Some(resolver(sh)),
            analysis: Some(analysis(sh)),
            eq: stored.eq.as_ref().and_then(eq_settings),
            ..EngineConfig::default()
        };
        if sh.cfg.silent {
            cfg.output = OutputConfig::Capture {
                sample_rate: 48_000,
            };
            cfg.capture_speed = 1.0;
        } else if !sh.cfg.mobile() {
            cfg.output = OutputConfig::Device {
                buffer_frames: None,
                device: stored.audio_output,
            };
        }
        match Engine::new(cfg) {
            Ok(e) => return Some(e),
            Err(e) => {
                log::error!("player: could not open the audio output: {e}");
                sh.emit("audio.unavailable", &json!({ "message": e.to_string() }));
                std::thread::sleep(RETRY);
            }
        }
    }
}

/// Ссылка на файл с сервера: для очереди без ссылок и когда ссылка истекла. Вызывается в потоках движка.
fn resolver(sh: &Arc<Shared>) -> Resolver {
    let sh = Arc::downgrade(sh);
    Resolver::new(move |t: &TrackSpec| {
        let sh = sh.upgrade().ok_or("приложение закрывается")?;
        let id = stream_id(t)?;
        // Без сети ссылку не получить: не ждать таймаута, следующий трек — из скачанного
        if sh.offline.offline_now() {
            return Err("нет сети".into());
        }
        match sh.rt.block_on(sh.stream(id)).map_err(|e| e.to_string())? {
            Some(TrackStream::Ready(r)) => Ok(Resolved {
                url: sh.url(&r.url),
                loudness_lufs: r.loudness_lufs,
                peak_db: r.true_peak_db,
                duration_ms: u64::try_from(r.duration_ms).ok(),
            }),
            Some(_) => Err("трек ещё скачивается на сервер".into()),
            None => Err("трека нет на сервере".into()),
        }
    })
}

/// Анализ трека для «Диджея»: движок берёт его заранее — для текущего и следующего трека; нет анализа —
/// переход будет «Умным».
fn analysis(sh: &Arc<Shared>) -> AnalysisSource {
    let sh = Arc::downgrade(sh);
    AnalysisSource::new(move |t: &TrackSpec| {
        let sh = sh.upgrade().ok_or("приложение закрывается")?;
        let id = stream_id(t)?;
        let found = sh.rt.block_on(sh.analysis(id)).map_err(|e| e.to_string())?;
        let parsed = found.map(|b| serde_json::from_slice::<Analysis>(&b));
        parsed.transpose().map_err(|e| e.to_string())
    })
}

fn stream_id(t: &TrackSpec) -> Result<Uuid, String> {
    let id = t.stream_id.as_deref().and_then(|s| s.parse().ok());
    id.ok_or_else(|| "у трека нет id на сервере".into())
}

/// Трек для движка: скачанное — из файла, иначе ссылка; нет ни того, ни другого — движок спросит сам.
fn spec(i: AudioItem) -> TrackSpec {
    let s = i.source.unwrap_or_default();
    let t = i.track;
    TrackSpec {
        id: i.uid,
        source: match (s.file, s.url) {
            (Some(f), _) => SourceSpec::File(f),
            (None, Some(u)) => SourceSpec::Url(u),
            _ => SourceSpec::Deferred,
        },
        stream_id: Some(t.id.to_string()),
        artist: t
            .artists
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        title: t.title,
        album: t.album.map(|a| a.title).unwrap_or_default(),
        artwork_url: None,
        duration_ms: s
            .duration_ms
            .or_else(|| u64::try_from(t.duration_ms).ok().filter(|d| *d > 0)),
        loudness_lufs: s.loudness_lufs,
        peak_db: s.true_peak_db,
        analysis: None,
    }
}

/// Движок глазами плеера: скачанное, о котором плеер ещё не спрашивал, подставляется здесь.
pub struct Sound {
    pub player: Arc<Player>,
    pub sh: Arc<Shared>,
}

impl Sound {
    fn local(&self, mut i: AudioItem) -> TrackSpec {
        if i.source.as_ref().is_none_or(|s| s.file.is_none())
            && let Some(l) = self.sh.offline.source(i.track.id)
        {
            i.source = Some(l);
        }
        // Обложка — для заставки
        let image = i.track.album.as_ref().and_then(|a| a.image.as_ref());
        let artwork_url = image.map(|i| self.sh.url(&i.large));
        TrackSpec {
            artwork_url,
            ..spec(i)
        }
    }
}

impl Audio for Sound {
    fn load(&self, item: AudioItem, start_ms: u64) {
        let t = self.local(item);
        self.player
            .send(move |e| e.load_queue_at(vec![t], 0, start_ms, false));
    }
    fn stop(&self) {
        self.player.send(Engine::stop);
    }
    fn play(&self) {
        self.player.send(Engine::play);
    }
    fn pause(&self) {
        self.player.send(Engine::pause);
    }
    fn seek(&self, ms: u64) {
        self.player.send(move |e| e.seek(ms));
    }
    fn set_upcoming(&self, items: Vec<AudioItem>) {
        let t = items.into_iter().map(|i| self.local(i)).collect();
        self.player.send(move |e| e.set_upcoming(t));
    }
    fn set_volume(&self, v: f32) {
        *lock(&self.player.volume) = v.clamp(0.0, 1.0);
        self.player.apply_volume();
    }
    fn configure(&self, mode: TransitionMode, expressiveness: f32, normalize: bool) {
        let t = match mode {
            TransitionMode::Gapless => Transition::Gapless,
            TransitionMode::Smooth => Transition::Crossfade { ms: 6000 },
            TransitionMode::Smart => Transition::Crossfade { ms: 4000 },
            TransitionMode::Dj => Transition::Dj {
                expressiveness: (expressiveness.clamp(0.0, 1.0) * 100.0).round() as u8,
            },
        };
        self.player.send(move |e| {
            e.set_transition(t);
            e.set_normalize(normalize);
        });
    }
    fn set_repeat_one(&self, on: bool) {
        self.player.send(move |e| e.set_repeat_one(on));
    }
}

// ---------- Эквалайзер и таймер сна ----------

/// Пресет — его таблица, «Свой» — полосы как есть, `off` — ничего.
fn eq_settings(eq: &StoredEq) -> Option<EqSettings> {
    if eq.preset == "custom" {
        let mut gains = [0.0; EQ_BANDS];
        for (g, v) in gains.iter_mut().zip(&eq.gains) {
            *g = *v;
        }
        return Some(EqSettings::new(gains)).filter(|s| !s.is_flat());
    }
    EqPreset::from_id(&eq.preset)
        .filter(|p| *p != EqPreset::Off)
        .map(EqSettings::preset)
}

/// Эквалайзер этого устройства: запоминается и действует сразу.
pub fn set_eq(sh: &Shared, player: &Player, mut eq: StoredEq) -> AppResult<()> {
    if eq.preset != "custom" && EqPreset::from_id(&eq.preset).is_none() {
        return Err(AppError::invalid(format!("нет пресета «{}»", eq.preset)));
    }
    eq.gains.truncate(EQ_BANDS);
    let now = eq_settings(&eq);
    sh.settings.update(|s| s.eq = Some(eq));
    player.send(move |e| e.set_eq(now));
    Ok(())
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum Sleep {
    /// Через `ms` миллисекунд.
    Minutes { ms: u64 },
    /// В конце текущего трека.
    Track,
}

impl From<Sleep> for SleepTimer {
    fn from(s: Sleep) -> Self {
        match s {
            Sleep::Minutes { ms } => Self::After {
                ms: ms.clamp(1000, 24 * 3_600_000),
            },
            Sleep::Track => Self::EndOfTrack,
        }
    }
}

/// Таймер сна для экранов: `endsAtMs` — когда пауза, мс от эпохи Unix.
pub fn sleep_view(s: Option<SleepStatus>) -> Value {
    let Some(s) = s else {
        return json!({ "timer": null, "fading": false, "finished": false });
    };
    let now = chrono::Utc::now().timestamp_millis() as u64;
    json!({
        "timer": s.timer.map(|t| match t {
            SleepTimer::After { .. } => "minutes",
            SleepTimer::EndOfTrack => "track",
        }),
        "endsAtMs": s.remaining_ms.map(|r| now + r),
        "fading": s.fading,
        "finished": s.finished,
    })
}

// ---------- Куда идёт звук (компьютеры; на телефонах маршрут показывает система) ----------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputRow {
    pub id: String,
    pub name: String,
    /// `builtin`, `headphones`, `bluetooth`, `airplay`, `usb`, `hdmi`, `other`
    pub kind: &'static str,
    pub current: bool,
}

/// Все устройства вывода; текущее — то, к которому привязан поток, или системное по умолчанию.
pub fn outputs(player: &Player) -> AppResult<Vec<OutputRow>> {
    let devices = dalywave_audio::devices::output_devices().map_err(AppError::internal)?;
    let pinned = player.engine().and_then(|e| e.snapshot().output_device);
    Ok(devices
        .into_iter()
        .map(|d| OutputRow {
            current: match &pinned {
                Some(id) => *id == d.id,
                None => d.is_default,
            },
            kind: d.kind.as_str(),
            name: d.name,
            id: d.id,
        })
        .collect())
}
