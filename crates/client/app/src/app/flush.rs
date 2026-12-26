//! Сверка: одним проходом довести изменённое состояние до движка, сервера, файла настроек и экранов.

use dalywave_protocol::connect::{QueueSource, RepeatMode, TransitionMode};
use serde_json::{Value, json};
use tokio::time::Instant;

use super::{App, AudioItem, Source};
use crate::queue::Entry;

/// Сколько треков очереди движок знает наперёд — доиграет их и в фоне, без приложения.
const ENGINE_AHEAD: usize = 20;
/// Окно очереди для экрана: дальше — только число.
const QUEUE_WINDOW: usize = 200;
const HISTORY_WINDOW: usize = 50;

/// Что уже отправлено — чтобы не слать одно и то же.
#[derive(Default)]
pub(super) struct Sent {
    pub upcoming: Option<Vec<(String, bool)>>,
    config: Option<(TransitionMode, u8, bool)>,
    volume: Option<f32>,
    repeat_one: Option<bool>,
    playing_here: Option<bool>,
    playing_claimed: bool,
    active: bool,
    signature: u64,
    /// Последняя строка о плеере в журнале.
    noted: String,
    now: Value,
    queue: Vec<String>,
    peaks: Vec<f32>,
    devices: Vec<super::DeviceRow>,
}

fn hash(v: impl std::hash::Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    v.hash(&mut h);
    h.finish()
}

impl App {
    pub(super) fn flush(&self) {
        self.order_rules();
        self.feed_engine();
        self.save_prefs();
        self.follow_connect();
        self.follow_versions();
        self.note();
        self.show();
    }

    /// Что сейчас с плеером — строкой в журнал, когда это меняется.
    fn note(&self) {
        let line = {
            let s = self.state();
            let what = s.current.as_ref().map_or("пусто".into(), |e| {
                format!("«{}» [{}]", e.track.title, e.uid)
            });
            let mut line = format!("плеер: {what}");
            let marks = [
                (s.playing, "играет"),
                (s.loading.is_some(), "открывается"),
                (s.pending.is_some(), "ждёт файл"),
                (s.mirrored, "звук на другом устройстве"),
                (s.sound_lost, "звук пропал"),
            ];
            for (on, word) in marks {
                if on {
                    line += ", ";
                    line += word;
                }
            }
            if let Some(p) = &s.preview {
                line += &format!(", отрывок «{}»", p.title);
            }
            line + &format!("; дальше {} + {}", s.manual.len(), s.upcoming.len())
        };
        let mut sent = self.0.sent.borrow_mut();
        if sent.noted != line {
            log::info!("{line}");
            sent.noted = line;
        }
    }

    fn order_rules(&self) {
        let refilled = {
            let mut s = self.st();
            // Круг текущего трека: по нему снимаются лишние круги, когда повтор всей выключают
            let round = s
                .current
                .as_ref()
                .filter(|e| e.source == QueueSource::Context)
                .map(|e| e.round);
            if let Some(r) = round {
                s.round = r;
            }
            s.refill_repeat()
        };
        if refilled {
            self.prefetch_next();
        }
    }

    fn feed_engine(&self) {
        let (config, volume, repeat_one, ahead) = {
            let s = self.state();
            // Выразительность — шагом 0,05, чтобы ползунок не дёргал движок
            let step = (s.expressiveness * 20.0).round() as u8;
            let gain = if s.preview.is_some() {
                s.preview_gain
            } else {
                1.0
            };
            let volume = if s.muted { 0.0 } else { s.volume * gain };
            let idle = s.current.is_none() || s.pending.is_some() || s.mirrored;
            let quiet = idle || s.preview.is_some() || s.source.is_none() && s.expect.is_none();
            let ahead: Option<Vec<AudioItem>> = (!quiet).then(|| {
                s.manual
                    .iter()
                    .chain(&s.upcoming)
                    .take(ENGINE_AHEAD)
                    .map(|e| AudioItem {
                        uid: e.uid.clone(),
                        track: e.track.clone(),
                        source: match &s.prefetched {
                            Some((uid, Source::Ready(i))) if *uid == e.uid => Some(i.clone()),
                            _ => None,
                        },
                    })
                    .collect()
            });
            (
                (s.transition, step, s.normalize),
                volume,
                s.repeat_here() == RepeatMode::One && s.preview.is_none(),
                ahead,
            )
        };
        let mut sent = self.0.sent.borrow_mut();
        if sent.config != Some(config) {
            sent.config = Some(config);
            self.audio()
                .configure(config.0, f32::from(config.1) / 20.0, config.2);
        }
        if sent.volume != Some(volume) {
            sent.volume = Some(volume);
            self.audio().set_volume(volume);
        }
        if sent.repeat_one != Some(repeat_one) {
            sent.repeat_one = Some(repeat_one);
            self.audio().set_repeat_one(repeat_one);
        }
        if let Some(items) = ahead {
            let key = items
                .iter()
                .map(|i| (i.uid.clone(), i.source.is_some()))
                .collect();
            if sent.upcoming.as_ref() != Some(&key) {
                sent.upcoming = Some(key);
                self.audio().set_upcoming(items);
            }
        }
    }

    fn save_prefs(&self) {
        let s = self.state();
        self.0.settings.set_prefs(|p| {
            p.volume = s.volume;
            p.transition = s.transition;
            p.expressiveness = s.expressiveness;
            p.normalize = s.normalize;
            p.shuffle = s.shuffle;
            p.smart_shuffle = s.smart_shuffle;
            p.repeat = s.repeat;
            p.wave = s.wave.clone();
        });
    }

    fn follow_connect(&self) {
        self.check_orphaned();
        let playing = {
            let s = self.state();
            s.playing && !s.mirrored
        };
        let started = {
            let mut sent = self.0.sent.borrow_mut();
            let was = std::mem::replace(&mut sent.playing_claimed, playing);
            if playing || was {
                self.0.hand.borrow_mut().last_playing = Some(Instant::now());
            }
            playing && !was
        };
        // Звук заиграл здесь — это устройство становится активным, прежнее остановится
        if started && !self.0.conn.borrow().is_active() {
            self.claim();
        }
        let here = self.playing_here();
        if self.0.sent.borrow_mut().playing_here.replace(here) != Some(here) {
            self.send_presence();
        }
        let active = self.0.conn.borrow().is_active() && !self.state().mirrored;
        let became = active && !std::mem::replace(&mut self.0.sent.borrow_mut().active, active);
        // Что видно пульту, кроме позиции: смена — повод для снимка
        let signature = {
            let s = self.state();
            let uids = |l: &[Entry]| {
                l.iter()
                    .take(100)
                    .map(|e| e.uid.clone())
                    .collect::<Vec<_>>()
            };
            hash((
                s.current.as_ref().map(|e| e.uid.clone()),
                (s.playing, s.muted, s.shuffle, s.pending.is_some()),
                s.context.as_ref().map(|c| (c.kind.as_str(), c.id.clone())),
                (uids(&s.manual), uids(&s.upcoming), s.history.len()),
                (s.volume.to_bits(), s.transition as u8, s.repeat as u8),
                (s.wave_session.clone(), s.duration_ms, s.peaks.len()),
            ))
        };
        let changed = {
            let mut sent = self.0.sent.borrow_mut();
            std::mem::replace(&mut sent.signature, signature) != signature
        };
        if active && (became || changed) {
            self.schedule_publish();
        }
    }

    // ---------- Экраны ----------

    /// Позиция: раз в 250 мс и при каждом скачке; между событиями экран досчитывает её сам.
    pub(super) fn emit_position(&self) {
        let payload = {
            let s = self.state();
            if s.preview.is_some() {
                return;
            }
            json!({
                "positionMs": s.position(),
                "durationMs": s.duration_ms,
                "moving": s.playing && !s.buffering && !s.sound_lost && s.pending.is_none(),
            })
        };
        self.be().emit("player.position", payload);
    }

    /// Приложение вернулось на экран: позиция сразу, не дожидаясь события движка.
    pub fn show_position(&self) {
        self.emit_position();
    }

    fn view_entry(&self, e: &Entry) -> Value {
        let mut v = serde_json::to_value(e).unwrap_or_default();
        let liked = self.is_marked(super::library::Kind::Track, e.track.id, e.track.liked);
        v["track"]["liked"] = json!(liked);
        v
    }

    /// Всё о плеере, кроме позиции, списков и формы волны.
    pub fn now_view(&self) -> Value {
        let s = self.state();
        let c = self.0.conn.borrow();
        let shown = c.shown.as_ref().filter(|_| s.mirrored);
        let remote = s.mirrored && c.remote();
        let versions = match &s.current {
            Some(e) if !s.mirrored && s.preview.is_none() => self.0.vers.borrow().view(e.track.id),
            _ => Value::Null,
        };
        let file = s.source.as_ref().map(|i| {
            json!({
                "codec": i.codec, "bitrateKbps": i.bitrate_kbps,
                "lossless": i.lossless, "offline": i.file.is_some(),
            })
        });
        json!({
            "current": s.current.as_ref().map(|e| self.view_entry(e)),
            "context": s.context,
            "playing": s.playing,
            "buffering": s.buffering,
            "soundLost": s.sound_lost,
            "durationMs": s.duration_ms,
            "pending": s.pending,
            "file": file,
            "volume": shown.map_or(s.volume, |x| x.volume),
            "muted": shown.map_or(s.muted, |x| x.muted),
            "transition": shown.map_or(s.transition, |x| x.transition),
            "expressiveness": s.expressiveness,
            "normalize": s.normalize,
            "shuffle": s.shuffle_mode(),
            "smartAvailable": s.smart_available(),
            "repeat": s.repeat_mode(),
            "hasNext": s.next_entry().is_some() || s.wave_active() || s.repeat_mode() == RepeatMode::All,
            "wave": {
                "settings": s.wave,
                "active": s.wave_active(),
                "session": s.wave_session,
                "loading": s.wave_loading,
                "prep": s.wave_prep,
                "starting": s.wave_starting,
            },
            "versions": versions,
            "device": {
                "mirrored": s.mirrored,
                "remote": remote,
                "orphaned": c.orphaned(),
                "name": if s.mirrored { c.active_name() } else { String::new() },
                "kind": c.active().filter(|_| s.mirrored).map(|d| d.kind),
                "volume": !remote || c.active().is_none_or(|d| d.capabilities.volume),
                "dj": !remote || c.active().is_some_and(|d| d.capabilities.dj),
            },
            "preview": s.preview.as_ref().map(|t| t.id),
        })
    }

    pub fn queue_view(&self) -> Value {
        let s = self.state();
        let list = |l: &[Entry]| l.iter().map(|e| self.view_entry(e)).collect::<Vec<_>>();
        let from = s.history.len().saturating_sub(HISTORY_WINDOW);
        json!({
            "manual": list(&s.manual),
            "upcoming": list(&s.upcoming[..s.upcoming.len().min(QUEUE_WINDOW)]),
            "upcomingTotal": s.upcoming.len(),
            "history": list(&s.history[from..]),
        })
    }

    /// Всё состояние разом — экранам при запуске.
    pub fn view(&self) -> Value {
        let (peaks, position) = {
            let s = self.state();
            (s.peaks.clone(), s.position())
        };
        json!({
            "now": self.now_view(),
            "queue": self.queue_view(),
            "peaks": peaks,
            "devices": self.devices(),
            "positionMs": position,
        })
    }

    fn show(&self) {
        let now = self.now_view();
        if self.0.sent.borrow().now != now {
            self.0.sent.borrow_mut().now = now.clone();
            self.be().emit("player.now", now);
        }
        let queue: Vec<String> = {
            let s = self.state();
            let mark = |e: &Entry| format!("{}{}", e.uid, u8::from(e.suggested));
            s.manual
                .iter()
                .map(mark)
                .chain(["|".into()])
                .chain(s.upcoming.iter().take(QUEUE_WINDOW).map(mark))
                .chain([format!("|{}|{}", s.upcoming.len(), s.history.len())])
                .chain(s.history.last().map(mark))
                .collect()
        };
        if self.0.sent.borrow().queue != queue {
            self.0.sent.borrow_mut().queue = queue;
            self.be().emit("player.queue", self.queue_view());
        }
        let peaks = self.st().peaks.clone();
        if self.0.sent.borrow().peaks != peaks {
            self.0.sent.borrow_mut().peaks = peaks.clone();
            self.be().emit("player.peaks", json!(peaks));
        }
        let devices = self.devices();
        if self.0.sent.borrow().devices != devices {
            self.be().emit("connect.devices", json!(devices));
            self.0.sent.borrow_mut().devices = devices;
        }
    }
}
