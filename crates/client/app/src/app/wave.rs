//! «Моя волна» и радио: подготовка начала, пополнение, смена настроек, реакции.

use std::{collections::HashMap, time::Duration};

use dalywave_protocol::{
    catalog::Track,
    connect::{PlayContext, QueueSource, RemoteCommand, RemoteWave},
    events::{ContextType, EndReason},
    wave::{WaveFeedbackKind, WaveSeed, WaveSettings},
};
use serde_json::json;
use uuid::Uuid;

use super::{App, Fut, State, Toast, WavePrep, WaveStart};
use crate::queue::Entry;

const BUFFER: usize = 5;
/// Подготовка волны: как часто спрашивать сервер, если событий о скачивании нет.
const POLL: Duration = Duration::from_millis(2500);
/// Сервер сам начинает с готового через полторы минуты; это — на случай, если он замолчал.
const GIVE_UP: Duration = Duration::from_secs(110);

/// Радио от трека, артиста, альбома, слов.
#[derive(Debug, Clone)]
pub struct Radio {
    pub seed: WaveSeed,
    pub title: String,
}

fn entries(queue: Vec<(Track, String)>) -> impl Iterator<Item = Entry> {
    queue
        .into_iter()
        .map(|(t, why)| Entry::new(t, QueueSource::Wave, Some(why)))
}

impl State {
    /// Что уже играло или стоит в очереди.
    fn known_ids(&self) -> Vec<Uuid> {
        let from = self.history.len().saturating_sub(50);
        self.current
            .iter()
            .chain(&self.history[from..])
            .chain(&self.upcoming)
            .chain(&self.manual)
            .map(|e| e.track.id)
            .collect()
    }
}

impl App {
    pub(super) fn refill_wave_soon(&self) {
        let app = self.clone();
        self.spawn(async move { app.refill_wave().await });
    }

    pub(super) async fn refill_wave(&self) {
        let ask = {
            let mut s = self.st();
            if !s.wave_active() || s.wave_loading || s.mirrored || s.upcoming.len() >= BUFFER {
                return;
            }
            let Some(session) = s.wave_session.clone() else {
                return;
            };
            s.wave_loading = true;
            let count = BUFFER + 1 - s.upcoming.len();
            (session, s.wave.clone(), count, s.known_ids())
        };
        self.touch();
        let session = ask.0.clone();
        let more = self.be().wave_next(ask.0, ask.1, ask.2, ask.3).await;
        self.with(|s| {
            s.wave_loading = false;
            // Пока ждали, настройки сменились: выдача прежней сессии уже не к месту
            if s.wave_session.as_ref() != Some(&session) {
                return;
            }
            match more {
                Ok(q) => s.upcoming.extend(entries(q)),
                Err(e) => log::info!("wave goes on with what is queued: {e}"),
            }
        });
        self.prefetch_next();
    }

    /// Ждёт, пока сервер подготовит начало. `show` — показывать «Готовим волну…» (не нужно, если музыка
    /// волны уже играет). `None` — подготовку отменили или начали новую.
    async fn await_prepared(&self, mut w: WaveStart, run: u64, show: bool) -> Option<WaveStart> {
        let began = App::now();
        while w.preparing && began.elapsed() < GIVE_UP {
            self.with(|s| {
                s.prep_ids.extend(w.queue.iter().map(|(t, _)| t.id));
                if show {
                    s.wave_prep = Some(WavePrep {
                        session: w.id.clone(),
                        ready: w.ready,
                        need: w.need,
                    });
                }
            });
            tokio::select! {
                _ = tokio::time::sleep(POLL) => {}
                _ = self.0.prep_wake.notified() => {}
            }
            if self.state().prep_run != run {
                return None;
            }
            // Сеть моргнула — спросим ещё раз
            if let Ok(fresh) = self.be().wave_session(w.id.clone()).await {
                w = fresh;
            }
            if self.state().prep_run != run {
                return None;
            }
        }
        self.with(|s| {
            s.prep_ids.clear();
            if show {
                s.wave_prep = None;
            }
        });
        Some(w)
    }

    /// «Отменить» на «Готовим волну…»: что играло — играет дальше.
    pub fn cancel_wave(&self) {
        self.with(|s| {
            s.prep_run += 1;
            s.wave_prep = None;
            s.wave_loading = false;
            s.wave_starting = None;
            s.prep_ids.clear();
        });
        self.0.prep_wake.notify_waiters();
    }

    /// «Моя волна»: бесконечный поток под текущие настройки. Начало сервер подбирает и, если надо,
    /// скачивает: до тех пор — «Готовим волну…», а то, что играло, играет.
    pub fn start_wave(&self, settings: Option<WaveSettings>, radio: Option<Radio>) -> Fut<()> {
        let app = self.clone();
        Box::pin(async move { app.start_wave_now(settings, radio).await })
    }

    async fn start_wave_now(&self, settings: Option<WaveSettings>, radio: Option<Radio>) {
        // Радио от затравки пульт пока не передаёт — оно запускается здесь
        if radio.is_none() {
            let cmd = RemoteCommand::StartWave(RemoteWave {
                settings: settings.clone(),
            });
            let local = {
                let (app, settings) = (self.clone(), settings.clone());
                move || app.spawn(app.start_wave(settings, None))
            };
            if self.routed(cmd, Some(Box::new(local))) {
                return;
            }
        }
        let title = match &radio {
            Some(r) => r.title.clone(),
            None => self.0.strings.borrow().wave.clone(),
        };
        let (run, ask) = self.with(|s| {
            if let Some(w) = settings {
                s.wave = w;
            }
            s.prep_run += 1;
            s.wave_prep = None;
            s.wave_loading = true;
            s.wave_starting = Some(title.clone());
            let mut ask = s.wave.clone();
            ask.seed = radio.as_ref().map(|r| r.seed.clone());
            (s.prep_run, ask)
        });
        let started = match self.be().wave_start(ask).await {
            Ok(w) if self.state().prep_run == run => self.await_prepared(w, run, true).await,
            Ok(_) => None,
            Err(e) => {
                log::warn!("wave: {e}");
                if self.state().prep_run == run {
                    self.toast(Toast::error("player.waveFailed", json!({})));
                }
                None
            }
        };
        if self.state().prep_run != run {
            return;
        }
        self.with(|s| {
            s.wave_loading = false;
            s.wave_prep = None;
            s.wave_starting = None;
        });
        let Some(w) = started else { return };
        if w.queue.is_empty() {
            self.toast(Toast::new("player.waveEmpty", json!({}), "heart"));
            return;
        }
        // Радио включили на пульте: звук переходит сюда
        if self.state().mirrored {
            self.leave();
        }
        self.finish_listen(EndReason::Skipped);
        let first = self.with(|s| {
            let cur = s.current.take();
            s.remember(cur);
            s.reset_order();
            s.wave_session = Some(w.id.clone());
            s.context = Some(PlayContext {
                kind: ContextType::Wave,
                id: Some(w.id),
                title,
            });
            s.upcoming = entries(w.queue).collect();
            s.prefetched = None;
            s.upcoming.remove(0)
        });
        self.start_entry(first, 0, true).await;
    }

    // ---------- Настройки ----------

    /// Сменить настройки волны. Волна играет — дальше идёт под новые, нет — только запоминаются.
    pub fn set_wave(&self, w: WaveSettings) {
        let (mirrored_wave, before, active, preparing) = {
            let s = self.state();
            (
                s.mirrored && s.wave_active(),
                s.wave.clone(),
                s.wave_active(),
                s.wave_prep.is_some() || s.wave_loading,
            )
        };
        // Пульт: новые настройки — волне на активном устройстве (свои не трогаем)
        let cmd = RemoteCommand::SetWave(RemoteWave {
            settings: Some(w.clone()),
        });
        if mirrored_wave && self.routed(cmd, None) {
            return;
        }
        if before == w {
            return;
        }
        let quiet = WaveSettings {
            mood: before.mood,
            ..w.clone()
        } == before;
        self.with(|s| s.wave = w);
        if active {
            // Уже сыгранное остаётся, дальше волна идёт под новые настройки — новой сессией
            self.with(|s| {
                s.upcoming.clear();
                s.prefetched = None;
            });
            let app = self.clone();
            self.spawn(async move { app.retune().await });
            if !quiet {
                self.toast(Toast::new("player.waveRetuned", json!({}), "waveform"));
            }
        } else if preparing {
            // Волна ещё готовится — готовим заново под новые настройки
            let f = self.start_wave(None, None);
            self.spawn(f);
        }
    }

    /// Сохранённое сочетание: волна играет — меняются настройки, нет — волна стартует с ними.
    pub async fn apply_wave(&self, w: WaveSettings) {
        if self.state().wave_active() {
            self.set_wave(w);
        } else {
            self.start_wave(Some(w), None).await;
        }
    }

    /// Новые настройки посреди волны: текущий трек доигрывает, дальше — начало, подобранное под них.
    /// Пока оно докачивается, очередь держит то, что уже готово.
    async fn retune(&self) {
        let (run, ask) = self.with(|s| {
            s.prep_run += 1;
            s.wave_loading = false;
            (s.prep_run, s.wave.clone())
        });
        let w = match self.be().wave_start(ask).await {
            Ok(w) => w,
            Err(e) => {
                // Сервер не ответил: волна продолжит прежней сессией
                log::info!("wave keeps the previous session: {e}");
                return self.refill_wave().await;
            }
        };
        if self.state().prep_run != run {
            return;
        }
        self.with(|s| {
            s.wave_session = Some(w.id.clone());
            if let Some(c) = s.context.as_mut().filter(|c| c.kind == ContextType::Wave) {
                c.id = Some(w.id.clone());
            }
            s.upcoming = entries(w.queue.clone()).collect();
            s.prefetched = None;
        });
        self.prefetch_next();
        let Some(w) = self.await_prepared(w, run, false).await else {
            return;
        };
        self.with(|s| {
            if s.wave_session.as_ref() != Some(&w.id) {
                return;
            }
            // Готовое — вперёд; что из начала уже сыграно, не повторяется
            let played: Vec<Uuid> = s
                .current
                .iter()
                .chain(&s.history)
                .map(|e| e.track.id)
                .collect();
            let order: HashMap<Uuid, usize> = w
                .queue
                .iter()
                .enumerate()
                .map(|(i, (t, _))| (t.id, i))
                .collect();
            s.upcoming.retain(|e| !played.contains(&e.track.id));
            s.upcoming
                .sort_by_key(|e| order.get(&e.track.id).copied().unwrap_or(usize::MAX));
            s.prefetched = None;
        });
        self.prefetch_next();
        self.refill_wave().await;
    }

    // ---------- Реакции ----------

    /// Реакция на трек волны — её сессии: сервер учтёт её в следующей выдаче и сам запишет событие.
    fn wave_feedback(&self, entry: &Entry, kind: WaveFeedbackKind, at_ms: u64) -> bool {
        let Some(session) = self.state().wave_session.clone() else {
            return false;
        };
        if entry.source != QueueSource::Wave {
            return false;
        }
        self.be()
            .wave_feedback(session, entry.track.id, kind, at_ms);
        true
    }

    /// Чем кончился трек волны: дослушан или пропущен (если до этого не было явной реакции).
    pub(super) fn wave_outcome(&self, entry: Option<&Entry>, reason: EndReason, at_ms: u64) {
        let Some(e) = entry else { return };
        if self.state().reacted.contains(&e.uid) {
            return;
        }
        match reason {
            EndReason::Completed => self.wave_feedback(e, WaveFeedbackKind::Completed, at_ms),
            EndReason::Skipped => self.wave_feedback(e, WaveFeedbackKind::Skip, at_ms),
            _ => false,
        };
    }

    /// Трек волны в очереди: текущий или следующие.
    fn wave_entry(&self, track: Uuid) -> Option<Entry> {
        let s = self.state();
        s.current
            .iter()
            .chain(&s.upcoming)
            .find(|e| e.source == QueueSource::Wave && e.track.id == track)
            .cloned()
    }

    fn react(&self, kind: &'static str, wave: Option<WaveFeedbackKind>, track: Uuid) {
        if let Some(k) = wave
            && let Some(e) = self.wave_entry(track)
            && self.wave_feedback(&e, k, self.position_now())
        {
            if k != WaveFeedbackKind::MoreLikeThis {
                self.st().reacted.insert(e.uid);
            }
            return;
        }
        let event = {
            let s = self.state();
            let session = s.wave_session.as_deref().filter(|_| s.wave_active());
            json!({
                "kind": kind,
                "trackId": track,
                "contextType": s.context.as_ref().map(|c| c.kind),
                "contextId": s.context.as_ref().and_then(|c| c.id.clone()),
                "waveSessionId": session.and_then(|id| id.parse::<Uuid>().ok()),
            })
        };
        self.be().feedback_event(event);
    }

    /// «Не нравится»: `None` — текущему треку.
    pub async fn dislike(&self, track: Option<Track>) {
        let current = self.state().current.as_ref().map(|e| e.track.clone());
        let Some(track) = track.or_else(|| current.clone()) else {
            return;
        };
        let is_current = current.is_some_and(|c| c.id == track.id);
        if is_current && self.routed(RemoteCommand::Dislike, None) {
            return;
        }
        self.react("dislike", Some(WaveFeedbackKind::Dislike), track.id);
        let id = track.id;
        self.toast(
            Toast::new(
                "player.disliked",
                json!({ "title": track.title }),
                "prohibit",
            )
            .undo(move |a| a.react("undislike", None, id)),
        );
        if is_current {
            self.next(EndReason::Skipped).await;
        } else {
            self.with(|s| {
                if let Some(i) = s.upcoming.iter().position(|e| e.track.id == id) {
                    s.upcoming.remove(i);
                }
            });
        }
    }

    pub async fn not_now(&self) {
        if self.routed(RemoteCommand::NotNow, None) {
            return;
        }
        let Some(track) = self.state().current.as_ref().map(|e| e.track.id) else {
            return;
        };
        self.react("not_now", Some(WaveFeedbackKind::NotNow), track);
        self.toast(Toast::new(
            "player.notNow",
            json!({}),
            "arrow-bend-up-right",
        ));
        self.next(EndReason::Skipped).await;
    }

    pub fn more_like_this(&self) {
        if self.routed(RemoteCommand::MoreLikeThis, None) {
            return;
        }
        let Some(track) = self.state().current.as_ref().map(|e| e.track.clone()) else {
            return;
        };
        self.react(
            "more_like_this",
            Some(WaveFeedbackKind::MoreLikeThis),
            track.id,
        );
        self.toast(Toast::new(
            "player.moreLikeThis",
            json!({ "title": track.title }),
            "sparkle",
        ));
    }

    /// Лайк в волне — ещё и сигнал её сессии: «что сейчас заходит» сдвигается к этому треку.
    pub(super) fn wave_liked(&self, track: Uuid) {
        if let Some(e) = self.wave_entry(track) {
            self.wave_feedback(&e, WaveFeedbackKind::Like, self.position_now());
        }
    }
}
