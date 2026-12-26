//! Лайки, сохранённые альбомы, подписки и настройки слушателя: действие видно сразу, при ошибке
//! откатывается, у удалений есть «Отменить».

use std::collections::HashMap;

use dalywave_protocol::{
    catalog::{AudioStatus, Track},
    settings::UserSettings,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use super::{App, Toast};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Любимый трек.
    Track,
    /// Альбом в медиатеке.
    Album,
    /// Подписка на артиста.
    Artist,
}

impl Kind {
    fn path(self, id: Uuid) -> String {
        match self {
            Self::Track => format!("/api/library/tracks/{id}"),
            Self::Album => format!("/api/library/albums/{id}"),
            Self::Artist => format!("/api/library/artists/{id}"),
        }
    }

    fn done(self, on: bool) -> (&'static str, &'static str) {
        match (self, on) {
            (Self::Track, true) => ("library.liked", "heart"),
            (Self::Track, false) => ("library.unliked", "heart-break"),
            (Self::Album, true) => ("library.saved", "check-circle"),
            (Self::Album, false) => ("library.unsaved", "trash"),
            (Self::Artist, true) => ("library.followed", "bell-ringing"),
            (Self::Artist, false) => ("library.unfollowed", "bell-slash"),
        }
    }
}

pub(super) struct Library {
    /// Изменённое здесь: списки сервера могли быть загружены раньше.
    marks: HashMap<(Kind, Uuid), bool>,
    pub status: HashMap<Uuid, AudioStatus>,
    pub account: UserSettings,
}

impl Library {
    pub fn new(account: UserSettings) -> Self {
        Self {
            marks: HashMap::new(),
            status: HashMap::new(),
            account,
        }
    }
}

impl App {
    pub fn account(&self) -> UserSettings {
        self.0.lib.borrow().account.clone()
    }

    /// Настройки слушателя пришли с сервера.
    pub fn set_account(&self, s: UserSettings) {
        self.0.settings.set_prefs(|p| p.account = s.clone());
        self.0.lib.borrow_mut().account = s;
    }

    /// `was` — что показывает экран (из ответа сервера); свежие правки отсюда важнее.
    pub fn is_marked(&self, kind: Kind, id: Uuid, was: bool) -> bool {
        self.0
            .lib
            .borrow()
            .marks
            .get(&(kind, id))
            .copied()
            .unwrap_or(was)
    }

    fn set_mark(&self, kind: Kind, id: Uuid, on: bool) {
        self.0.lib.borrow_mut().marks.insert((kind, id), on);
        self.be()
            .emit("library.mark", json!({ "kind": kind, "id": id, "on": on }));
        self.touch();
    }

    pub async fn mark(&self, kind: Kind, id: Uuid, title: String, on: bool, silent: bool) {
        self.set_mark(kind, id, on);
        if self.be().change(on, kind.path(id)).await.is_err() {
            // Пока ждали, человек мог передумать — его последнее слово не трогаем
            if self.is_marked(kind, id, !on) == on {
                self.set_mark(kind, id, !on);
            }
            self.toast(Toast::error("library.failed", json!({})));
            return;
        }
        if kind == Kind::Track {
            let what = if on { "like" } else { "unlike" };
            self.be()
                .feedback_event(json!({ "kind": what, "trackId": id }));
            // Лайк в волне — ещё и сигнал её сессии
            if on {
                self.wave_liked(id);
            }
        }
        if silent {
            return;
        }
        let (key, icon) = kind.done(on);
        let mut toast = Toast::new(key, json!({ "title": title }), icon);
        if !on {
            toast = toast.undo(move |a| {
                let app = a.clone();
                a.spawn(async move { app.mark(kind, id, title, true, true).await });
            });
        }
        self.toast(toast);
    }

    /// Лайк трека; `None` — текущего.
    pub async fn toggle_like(&self, track: Option<Track>) {
        let current = self.state().current.as_ref().map(|e| e.track.clone());
        let Some(t) = track.or(current) else { return };
        let on = !self.is_marked(Kind::Track, t.id, t.liked);
        self.mark(Kind::Track, t.id, t.title, on, false).await;
    }

    /// Очередь без нецензурного: explicit с чистой версией заменяется ею, без неё — выпадает.
    /// `None` — нажатый трек скрыт фильтром (и показано «Скрыто фильтром»).
    pub(super) async fn clean(
        &self,
        tracks: Vec<Track>,
        index: usize,
        strict: bool,
    ) -> Option<(Vec<Track>, usize)> {
        let index = index.min(tracks.len().saturating_sub(1));
        if !self.0.lib.borrow().account.hide_explicit || !tracks.iter().any(|t| t.explicit) {
            return Some((tracks, index));
        }
        let mut want: Vec<Uuid> = tracks
            .iter()
            .filter(|t| t.explicit)
            .filter_map(|t| t.clean_id)
            .collect();
        want.sort_unstable();
        want.dedup();
        let found = if want.is_empty() {
            vec![]
        } else {
            self.be().lookup(want).await.unwrap_or_default()
        };
        let by_id: HashMap<Uuid, Track> = found.into_iter().map(|t| (t.id, t)).collect();
        let mut out = Vec::with_capacity(tracks.len());
        let mut at = None;
        for (i, t) in tracks.into_iter().enumerate() {
            let usable = if t.explicit {
                t.clean_id.and_then(|id| by_id.get(&id).cloned())
            } else {
                Some(t)
            };
            if let Some(t) = usable {
                if i == index {
                    at = Some(out.len());
                }
                out.push(t);
            }
        }
        if out.is_empty() || (strict && at.is_none()) {
            self.toast(Toast::new("settingsSync.hidden", json!({}), "eye-slash"));
            return None;
        }
        Some((out, at.unwrap_or(0)))
    }
}
