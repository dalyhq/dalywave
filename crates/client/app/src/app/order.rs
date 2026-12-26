//! Перемешивание, повтор и «Умное перемешивание». Перемешивается только остаток альбома или
//! плейлиста: добавленное вручную идёт первым и по порядку. Волна бесконечна — там их нет.

use dalywave_protocol::{
    connect::{QueueSource, RemoteCommand, RemoteRepeat, RemoteShuffle, RepeatMode},
    events::ContextType,
};
use serde::Serialize;
use uuid::Uuid;

use super::{App, State};
use crate::queue::{self, Entry};

/// Повтор всей: сколько треков держать впереди — движок доиграет их и в фоне.
const REPEAT_AHEAD: usize = 10;
/// Подобранное — после каждых стольких своих.
const SMART_EVERY: usize = 3;
const SMART_MAX: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShuffleMode {
    Off,
    On,
    Smart,
}

impl State {
    pub fn shuffle_on(&self) -> bool {
        match self.remote_modes {
            Some((shuffle, _)) if self.mirrored => shuffle,
            _ => self.shuffle,
        }
    }

    /// Режим повтора для кнопки: у волны «повторять всё» — то же, что выключено.
    pub fn repeat_mode(&self) -> RepeatMode {
        let mode = match self.remote_modes {
            Some((_, repeat)) if self.mirrored => repeat,
            _ => self.repeat,
        };
        if self.wave_active() && mode == RepeatMode::All {
            RepeatMode::Off
        } else {
            mode
        }
    }

    pub(super) fn repeat_here(&self) -> RepeatMode {
        if self.wave_active() && self.repeat == RepeatMode::All {
            RepeatMode::Off
        } else {
            self.repeat
        }
    }

    /// «Умное» — у альбома и плейлиста, когда играет это устройство.
    pub fn smart_available(&self) -> bool {
        !self.mirrored
            && self
                .context
                .as_ref()
                .is_some_and(|c| matches!(c.kind, ContextType::Album | ContextType::Playlist))
    }

    pub fn shuffle_mode(&self) -> ShuffleMode {
        if !self.shuffle_on() {
            ShuffleMode::Off
        } else if self.smart_shuffle && self.smart_available() {
            ShuffleMode::Smart
        } else {
            ShuffleMode::On
        }
    }

    pub(super) fn reset_order(&mut self) {
        self.original = None;
        self.context_tracks.clear();
        self.round = 0;
        self.smart_run += 1;
        self.smart_dropped.clear();
    }

    /// Новый круг списка в конец очереди (перемешанный, если перемешивание включено).
    fn append_round(&mut self) {
        let last = self.upcoming.iter().map(|e| e.round).max().unwrap_or(0);
        let round = last.max(self.round) + 1;
        let fresh: Vec<Entry> = self
            .context_tracks
            .iter()
            .map(|t| Entry {
                round,
                ..Entry::new(t.clone(), QueueSource::Context, None)
            })
            .collect();
        if self.shuffle {
            self.original
                .get_or_insert_default()
                .extend(fresh.iter().cloned());
            self.upcoming
                .extend(queue::shuffled(fresh, &mut queue::random));
        } else {
            self.upcoming.extend(fresh);
        }
    }

    /// Повтор всей: впереди всегда есть следующий круг — переход на начало списка без паузы.
    pub(super) fn refill_repeat(&mut self) -> bool {
        if self.repeat_here() != RepeatMode::All || self.mirrored || self.current.is_none() {
            return false;
        }
        let n = queue::rounds_needed(self.upcoming.len(), self.context_tracks.len(), REPEAT_AHEAD);
        (0..n).for_each(|_| self.append_round());
        n > 0
    }
}

impl App {
    /// Очередь кончилась: повтор всей начинает список заново. `true` — есть что играть.
    pub(super) fn wrap_repeat(&self) -> bool {
        self.with(|s| {
            if s.repeat_here() != RepeatMode::All || s.context_tracks.is_empty() {
                return false;
            }
            s.append_round();
            true
        })
    }

    /// Кнопка по кругу: выключено → перемешивать → умное (у альбома и плейлиста) → выключено.
    pub fn cycle_shuffle(&self) {
        let (mode, smart, wave) = {
            let s = self.state();
            (s.shuffle_mode(), s.smart_available(), s.wave_active())
        };
        if wave {
            return;
        }
        match mode {
            ShuffleMode::Off => {
                self.with(|s| s.smart_shuffle = false);
                self.set_shuffle(true);
            }
            ShuffleMode::On if smart => {
                self.with(|s| s.smart_shuffle = true);
                self.mix_in_suggestions();
            }
            _ => {
                self.with(|s| s.smart_shuffle = false);
                self.set_shuffle(false);
            }
        }
    }

    pub fn set_shuffle(&self, on: bool) {
        if self.routed(
            RemoteCommand::SetShuffle(RemoteShuffle { shuffle: on }),
            None,
        ) {
            return;
        }
        self.with(|s| {
            if s.shuffle == on {
                return;
            }
            s.shuffle = on;
            if s.wave_active() {
                return;
            }
            if on {
                s.original = Some(s.current.iter().chain(&s.upcoming).cloned().collect());
                let rest = std::mem::take(&mut s.upcoming);
                s.upcoming = queue::shuffled(rest, &mut queue::random);
            } else {
                s.smart_run += 1;
                s.upcoming.retain(|e| !e.suggested);
                if let Some(original) = s.original.take() {
                    s.upcoming = queue::restore(s.current.as_ref(), &s.upcoming, &original);
                }
            }
            s.prefetched = None;
        });
        self.prefetch_next();
    }

    pub fn set_repeat(&self, mode: RepeatMode) {
        if self.routed(RemoteCommand::SetRepeat(RemoteRepeat { mode }), None) {
            return;
        }
        self.with(|s| {
            s.repeat = mode;
            // Повтор всей сняли — новые круги списка уходят, текущий доигрывает
            if mode != RepeatMode::All {
                let round = s.round;
                s.upcoming.retain(|e| e.round <= round);
            }
        });
    }

    /// В волне повтор — только трека: выключен ↔ один трек.
    pub fn cycle_repeat(&self) {
        let (mode, wave) = {
            let s = self.state();
            (s.repeat_mode(), s.wave_active())
        };
        self.set_repeat(match (wave, mode) {
            (true, RepeatMode::One) => RepeatMode::Off,
            (true, _) => RepeatMode::One,
            _ => queue::next_repeat(mode),
        });
    }

    /// Подмешать подобранное: по одному на каждые три трека, что ещё впереди.
    pub(super) fn mix_in_suggestions(&self) {
        let ask = {
            let mut s = self.st();
            if s.shuffle_mode() != ShuffleMode::Smart || s.context_tracks.is_empty() {
                return;
            }
            s.smart_run += 1;
            let have: Vec<Uuid> = s
                .upcoming
                .iter()
                .filter(|e| e.suggested)
                .map(|e| e.track.id)
                .collect();
            let own = s.upcoming.len() - have.len();
            let need = (own / SMART_EVERY)
                .saturating_sub(have.len())
                .min(SMART_MAX);
            if need == 0 {
                return;
            }
            let ids = s.context_tracks.iter().take(500).map(|t| t.id).collect();
            let exclude = have.into_iter().chain(s.smart_dropped.iter().copied());
            let context = s.context.as_ref().and_then(|c| c.id.clone());
            (s.smart_run, ids, exclude.take(500).collect(), need, context)
        };
        let app = self.clone();
        self.spawn(async move {
            let (run, ids, exclude, need, context) = ask;
            let Ok(tracks) = app.be().suggest(ids, exclude, need).await else {
                return;
            };
            let reason = app.0.strings.borrow().suggested.clone();
            app.with(|s| {
                let same = s.context.as_ref().and_then(|c| c.id.clone()) == context;
                if s.smart_run != run || s.shuffle_mode() != ShuffleMode::Smart || !same {
                    return;
                }
                let picks = tracks
                    .into_iter()
                    .map(|t| Entry {
                        suggested: true,
                        ..Entry::new(t, QueueSource::Context, Some(reason.clone()))
                    })
                    .collect();
                s.upcoming = queue::mix_in(&s.upcoming, picks, SMART_EVERY);
                s.prefetched = None;
            });
            app.prefetch_next();
        });
    }

    /// Подобранное оставить в очереди как обычный трек (его добавили в плейлист).
    pub fn keep_suggestion(&self, uid: &str) {
        self.with(|s| {
            for e in s.upcoming.iter_mut().chain(s.current.as_mut()) {
                if e.uid == uid {
                    e.suggested = false;
                    e.reason = None;
                }
            }
        });
    }

    /// «Убрать» подобранное: из очереди и больше не предлагать в этом списке.
    pub fn drop_suggestion(&self, uid: &str) {
        self.with(|s| {
            if let Some(i) = s.upcoming.iter().position(|e| e.uid == uid) {
                let e = s.upcoming.remove(i);
                s.smart_dropped.insert(e.track.id);
            }
        });
        self.prefetch_next();
    }

    /// Трек в очереди (ещё не играл) заменить другой версией песни.
    pub(super) fn replace_queued(&self, uid: &str, track: dalywave_protocol::catalog::Track) {
        self.with(|s| {
            for e in s.manual.iter_mut().chain(&mut s.upcoming) {
                if e.uid == uid {
                    e.uid = Uuid::new_v4().to_string();
                    e.track = track;
                    return;
                }
            }
        });
        self.prefetch_next();
    }
}
