//! Версии играющей песни: «Оригинал», «Slowed», «Super slowed», «Sped up» — те, что выпустил сам
//! исполнитель. Переключение — с той же доли песни. Версию, которой ещё нет на сервере, он качает вне
//! очереди: плеер переключится, когда она будет готова.
//!
//! Выбор запоминается по исполнителю: следующий его трек в очереди заранее заменяется той же версией.

use std::collections::{HashMap, HashSet};

use dalywave_protocol::{
    catalog::{AudioStatus, Track},
    connect::QueueSource,
    versions::{TrackVersion, TrackVersions, VersionKind},
};
use serde_json::{Value, json};
use uuid::Uuid;

use super::{App, Source, Toast};

#[derive(Default)]
pub(super) struct Versions {
    /// Найденное по id трека (у всех треков песни — одна и та же запись).
    known: HashMap<Uuid, TrackVersions>,
    loading: HashSet<Uuid>,
    /// Выбор слушателя: исполнитель → версия (оригинал — нет записи).
    choices: Option<HashMap<Uuid, VersionKind>>,
    /// Версия качается: трек, с которого переключаемся, и она сама.
    waiting: Option<(Uuid, TrackVersion)>,
    last_current: Option<Uuid>,
    last_next: Option<String>,
}

impl Versions {
    /// Для экрана: варианты играющей песни; одного варианта нет смысла показывать.
    pub fn view(&self, track: Uuid) -> Value {
        let Some(v) = self.known.get(&track).filter(|v| v.items.len() > 1) else {
            return Value::Null;
        };
        let mut kinds: Vec<VersionKind> = v.items.iter().map(|i| i.kind).collect();
        kinds.sort();
        json!({
            "kind": v.kind,
            "options": kinds,
            "waiting": self.waiting.as_ref().map(|w| w.1.kind),
        })
    }
}

impl App {
    async fn load_versions(&self, track: Uuid) -> Option<TrackVersions> {
        {
            let mut v = self.0.vers.borrow_mut();
            if let Some(known) = v.known.get(&track) {
                return Some(known.clone());
            }
            if !v.loading.insert(track) {
                return None;
            }
        }
        let got = self.be().versions(track).await;
        let mut v = self.0.vers.borrow_mut();
        v.loading.remove(&track);
        let found = got.ok()?;
        for item in &found.items {
            v.known.insert(
                item.track.id,
                TrackVersions {
                    track_id: item.track.id,
                    kind: item.kind,
                    ..found.clone()
                },
            );
        }
        let out = v.known.get(&track).cloned().or(Some(found));
        drop(v);
        self.touch();
        out
    }

    async fn version_choice(&self, artist: Uuid) -> Option<VersionKind> {
        if self.0.vers.borrow().choices.is_none() {
            // Не ответил — спросим в следующий раз
            let list = self.be().version_choices().await.ok()?;
            self.0.vers.borrow_mut().choices = Some(list.into_iter().collect());
        }
        self.0.vers.borrow().choices.as_ref()?.get(&artist).copied()
    }

    fn on_server(&self, t: &Track) -> bool {
        let status = self.0.lib.borrow().status.get(&t.id).copied();
        status.unwrap_or(t.audio_status) == AudioStatus::Ready
    }

    /// Сменилась играющая песня или следующая — узнать версии.
    pub(super) fn follow_versions(&self) {
        let (current, next) = {
            let s = self.state();
            if s.mirrored {
                return;
            }
            (
                s.current.as_ref().map(|e| e.track.id),
                s.next_entry().cloned(),
            )
        };
        let mut v = self.0.vers.borrow_mut();
        if v.last_current != current {
            v.last_current = current;
            let gone = v
                .waiting
                .as_ref()
                .is_some_and(|(from, to)| Some(*from) != current && Some(to.track.id) != current);
            if gone {
                v.waiting = None;
            }
            if let Some(id) = current {
                let app = self.clone();
                self.spawn(async move {
                    app.load_versions(id).await;
                });
            }
        }
        let next_uid = next.as_ref().map(|e| e.uid.clone());
        if v.last_next == next_uid {
            return;
        }
        v.last_next = next_uid;
        let Some(entry) = next.filter(|e| e.source != QueueSource::Manual) else {
            return;
        };
        let app = self.clone();
        self.spawn(async move {
            let Some(artist) = entry.track.artists.first().map(|a| a.id) else {
                return;
            };
            let Some(wanted) = app.version_choice(artist).await else {
                return;
            };
            let Some(v) = app.load_versions(entry.track.id).await else {
                return;
            };
            let version = v.items.into_iter().find(|i| i.kind == wanted);
            let still = app.state().next_entry().is_some_and(|e| e.uid == entry.uid);
            if let Some(version) = version
                && v.kind != wanted
                && app.on_server(&version.track)
                && still
            {
                app.replace_queued(&entry.uid, version.track);
            }
        });
    }

    /// Переключить играющий трек на версию.
    pub async fn switch_version(&self, kind: VersionKind) {
        let Some(from) = self.state().current.as_ref().map(|e| e.track.clone()) else {
            return;
        };
        let version = {
            let mut v = self.0.vers.borrow_mut();
            v.waiting = None;
            let items = v.known.get(&from.id).map(|k| k.items.clone());
            items
                .into_iter()
                .flatten()
                .find(|i| i.kind == kind && i.track.id != from.id)
        };
        self.touch();
        let Some(version) = version else { return };
        self.be().choose_version(from.id, kind);
        if let Some(artist) = from.artists.first()
            && let Some(c) = &mut self.0.vers.borrow_mut().choices
        {
            if kind == VersionKind::Original {
                c.remove(&artist.id);
            } else {
                c.insert(artist.id, kind);
            }
        }
        if self.on_server(&version.track) {
            return self.swap_current(version.track).await;
        }
        // Нет на сервере: он качает её вне очереди (как при обычном включении), а пока играет эта
        self.0.vers.borrow_mut().waiting = Some((from.id, version.clone()));
        self.touch();
        let result = self.be().source(version.track.clone()).await;
        let waits = self
            .0
            .vers
            .borrow()
            .waiting
            .as_ref()
            .is_some_and(|w| w.1.track.id == version.track.id);
        if !waits {
            return;
        }
        match result {
            Ok(Source::Ready(_)) => self.version_status(version.track.id, AudioStatus::Ready),
            Ok(Source::Pending { .. }) => {
                self.toast(Toast::new(
                    "versions.soon",
                    json!({ "kind": kind }),
                    "hourglass",
                ));
            }
            _ => self.version_status(version.track.id, AudioStatus::Unavailable),
        }
    }

    /// Ожидаемая версия скачана или не нашлась.
    pub(super) fn version_status(&self, track: Uuid, status: AudioStatus) {
        let settled = matches!(
            status,
            AudioStatus::Ready | AudioStatus::Unavailable | AudioStatus::Failed
        );
        let Some((from, version)) = self
            .0
            .vers
            .borrow_mut()
            .waiting
            .take_if(|w| settled && w.1.track.id == track)
        else {
            return;
        };
        self.touch();
        if status != AudioStatus::Ready {
            self.toast(Toast::error(
                "versions.unavailable",
                json!({ "kind": version.kind }),
            ));
            return;
        }
        // Человек уже ушёл с этой песни — не трогаем
        let still = self
            .state()
            .current
            .as_ref()
            .is_some_and(|e| e.track.id == from);
        if still {
            let app = self.clone();
            self.spawn(async move { app.swap_current(version.track).await });
        }
    }
}
