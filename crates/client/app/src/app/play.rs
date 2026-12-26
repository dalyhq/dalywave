//! Воспроизведение: запуск трека, переходы движка, прослушивания, превью.

use chrono::Utc;
use dalywave_audio::{ChangeReason, Event, PlaybackState as Engine};
use dalywave_protocol::{
    catalog::Track,
    connect::{
        PendingStatus, PlayContext, QueueSource, RemoteCommand, RemotePlayTracks, RemoteQueueItem,
        RemoteSeek, RemoteTrack, RepeatMode, TransitionMode,
    },
    events::EndReason,
};
use serde_json::json;
use tokio::time::Instant;
use uuid::Uuid;

use super::{App, AudioItem, Fut, Listen, Pending, SavedPreview, Source, SourceInfo, Toast};
use crate::{
    peaks,
    queue::{self, Entry},
};

/// Сколько треков «играть там» передаётся другому устройству.
const REMOTE_MAX: usize = 500;
/// Новый трек открывается дольше — прежний замолкает: на экране уже не он.
const QUIET_AFTER: std::time::Duration = std::time::Duration::from_millis(350);
/// Позиция приходит четыре раза в секунду: две секунды не того трека — расхождение.
const STRAYS: u8 = 8;

impl App {
    // ---------- Прослушивания ----------

    fn begin_listen(&self, track: Track, start_ms: u64) {
        self.st().listen = Some(Listen {
            track,
            started_at: Utc::now(),
            start_ms,
            played_ms: 0,
            last_pos: start_ms,
            last_at: std::time::Instant::now(),
        });
    }

    pub(super) fn finish_listen(&self, reason: EndReason) {
        let event = {
            let mut s = self.st();
            let Some(l) = s.listen.take() else { return };
            if l.played_ms < 500 {
                return;
            }
            let duration = if s.duration_ms > 0 {
                s.duration_ms
            } else {
                l.track.duration_ms.max(0) as u64
            };
            // Сессия волны без сети серверу неизвестна
            let wave = s
                .wave_session
                .as_deref()
                .filter(|_| s.wave_active())
                .and_then(|id| id.parse::<Uuid>().ok());
            let offline = s.source.as_ref().is_some_and(|x| x.file.is_some());
            json!({
                "trackId": l.track.id,
                "startedAt": l.started_at,
                "playedMs": l.played_ms,
                "positionStartMs": l.start_ms,
                "durationMs": duration,
                "endReason": reason,
                "contextType": s.context.as_ref().map(|c| c.kind),
                "contextId": s.context.as_ref().and_then(|c| c.id.clone()),
                "waveSessionId": wave,
                "source": if offline { "offline" } else { "stream" },
                "transition": match s.transition {
                    TransitionMode::Gapless => "gapless",
                    TransitionMode::Smooth => "crossfade",
                    TransitionMode::Smart => "smart",
                    TransitionMode::Dj => "dj",
                },
            })
        };
        self.be().play_event(event);
    }

    /// Трек начался заново: прошлое прослушивание закрыто как дослушанное, новое — с нуля.
    fn replayed(&self) {
        let Some(cur) = self.state().current.clone() else {
            return;
        };
        self.finish_listen(EndReason::Completed);
        let at = self.state().position();
        self.wave_outcome(Some(&cur), EndReason::Completed, at);
        self.with(|s| s.set_position(0));
        self.begin_listen(cur.track, 0);
        self.emit_position();
    }

    // ---------- Источники ----------

    async fn source_for(&self, e: &Entry) -> Source {
        if let Some((uid, known @ Source::Ready(_))) = &self.state().prefetched
            && *uid == e.uid
        {
            return known.clone();
        }
        match self.be().source(e.track.clone()).await {
            Ok(s) => s,
            Err(err) => {
                log::info!("no source for {}: {err}", e.track.id);
                Source::Unavailable
            }
        }
    }

    /// Готовая ссылка и громкость следующего трека — заранее: меньше запросов в фоне, а трек, которого
    /// нет на сервере, начнёт скачиваться.
    pub(super) fn prefetch_next(&self) {
        let next = {
            let mut s = self.st();
            if s.mirrored {
                return;
            }
            let Some(next) = s.next_entry().cloned() else {
                return;
            };
            let known = s.prefetched.as_ref().is_some_and(|p| p.0 == next.uid);
            if known || s.prefetching.as_ref() == Some(&next.uid) {
                return;
            }
            s.prefetching = Some(next.uid.clone());
            next
        };
        let app = self.clone();
        self.spawn(async move {
            let result = app.be().source(next.track).await;
            app.with(|s| {
                if s.prefetching.as_ref() == Some(&next.uid) {
                    s.prefetching = None;
                }
                if let Ok(r) = result
                    && s.next_entry().is_some_and(|e| e.uid == next.uid)
                {
                    s.prefetched = Some((next.uid, r));
                }
            });
        });
    }

    // ---------- Запуск ----------

    pub(super) fn load_audio(&self, item: AudioItem, start_ms: u64) {
        self.st().expect = Some(item.uid.clone());
        self.0.sent.borrow_mut().upcoming = None;
        self.audio().load(item, start_ms);
    }

    pub(super) fn stop_audio(&self) {
        self.st().expect = None;
        self.0.sent.borrow_mut().upcoming = None;
        self.audio().stop();
    }

    /// Играть элемент очереди (сам элемент из очереди уже взят).
    pub(super) fn start_entry(&self, entry: Entry, start_ms: u64, autoplay: bool) -> Fut<()> {
        let app = self.clone();
        Box::pin(async move { app.start_entry_now(entry, start_ms, autoplay).await })
    }

    async fn start_entry_now(&self, entry: Entry, start_ms: u64, autoplay: bool) {
        let uid = entry.uid.clone();
        let track = entry.track.clone();
        self.with(|s| {
            // Включили своё — отрывок больше не звучит и событий не заслоняет
            if s.preview.take().is_some() {
                s.preview_saved = None;
                s.preview_run += 1;
                s.preview_gain = 1.0;
            }
            s.current = Some(entry.clone());
            s.pending = None;
            s.duration_ms = track.duration_ms.max(0) as u64;
            s.set_position(start_ms);
            s.loading = Some(uid.clone());
        });
        let asked = Instant::now();
        let source = {
            let found = self.source_for(&entry);
            tokio::pin!(found);
            tokio::select! {
                biased;
                s = &mut found => s,
                // Сервер думает долго: на экране уже новый трек — прежний замолкает
                () = tokio::time::sleep(QUIET_AFTER) => {
                    if self.state().is_current(&uid) && !self.state().mirrored {
                        self.audio().pause();
                        self.with(|s| s.buffering = autoplay);
                    }
                    found.await
                }
            }
        };
        log::info!(
            "«{}»: {} за {} мс, с {} мс",
            track.title,
            match &source {
                Source::Ready(i) if i.file.is_some() => "файл с устройства",
                Source::Ready(_) => "ссылка с сервера",
                Source::Pending { .. } => "сервер ещё скачивает",
                Source::Unavailable => "звука нет",
            },
            asked.elapsed().as_millis(),
            start_ms
        );
        self.with(|s| {
            if s.loading.as_ref() == Some(&uid) {
                s.loading = None;
                s.buffering = false;
            }
        });
        if !self.state().is_current(&uid) || self.state().mirrored {
            log::info!("«{}»: пока открывался, включили другое", track.title);
            return;
        }
        match source {
            Source::Unavailable => {
                self.toast(Toast::error(
                    "player.unavailable",
                    json!({ "title": track.title }),
                ));
                let (has_next, wave) = {
                    let s = self.state();
                    (s.next_entry().is_some(), s.wave_active())
                };
                if has_next || wave {
                    if !has_next {
                        self.refill_wave().await;
                    }
                    let next = self.with(|s| {
                        s.remember(Some(entry));
                        s.take_next()
                    });
                    if let Some(next) = next {
                        return self.start_entry(next, 0, autoplay).await;
                    }
                }
                self.stop_audio();
                self.with(|s| s.playing = false);
            }
            Source::Pending {
                status,
                queue_position,
            } => {
                if let Some(next) = self.defer_wave_track(&entry) {
                    return self.start_entry(next, 0, autoplay).await;
                }
                self.stop_audio();
                self.with(|s| {
                    s.pending = Some(Pending {
                        uid,
                        status,
                        queue_position,
                    });
                    s.source = None;
                    s.playing = false;
                    s.peaks.clear();
                });
            }
            Source::Ready(info) => {
                self.with(|s| {
                    s.duration_ms = info.duration_ms.unwrap_or(track.duration_ms.max(0) as u64);
                    s.peaks = shape(&info, &track);
                    s.source = Some(info.clone());
                    s.playing = false;
                    s.buffering = false;
                    s.set_position(start_ms);
                });
                self.load_audio(
                    AudioItem {
                        uid,
                        track: track.clone(),
                        source: Some(info),
                    },
                    start_ms,
                );
                self.begin_listen(track, start_ms);
                if autoplay {
                    self.audio().play();
                    self.with(|s| {
                        s.set_position(start_ms);
                        s.playing = true;
                    });
                }
                self.prefetch_next();
                self.refill_wave_soon();
            }
        }
        self.emit_position();
    }

    /// В волне не ждём: трек подобран под настройки и докачивается — он сыграет через пару треков, а
    /// пока — следующий. Не успел и во второй раз — мимо.
    fn defer_wave_track(&self, entry: &Entry) -> Option<Entry> {
        self.with(|s| {
            if !s.wave_active() || entry.source != QueueSource::Wave || s.next_entry().is_none() {
                return None;
            }
            if s.deferred.insert(entry.uid.clone()) {
                let at = s.upcoming.len().min(2);
                s.upcoming.insert(at, entry.clone());
            } else {
                s.remember(Some(entry.clone()));
            }
            s.take_next()
        })
    }

    // ---------- Управление ----------

    pub async fn play(&self) {
        if self.routed(RemoteCommand::Play, None) {
            return;
        }
        // Звучал отрывок («Открытия», «Итоги»): «играть» — это про трек в плеере
        if self.state().preview.is_some() {
            let saved = {
                let mut s = self.st();
                s.preview_saved.as_mut().map(|p| p.playing = true).is_some()
            };
            Box::pin(self.stop_preview(true)).await;
            if saved {
                return;
            }
        }
        let (empty, pending) = {
            let s = self.state();
            (s.current.is_none(), s.pending.is_some())
        };
        if empty {
            return self.start_wave(None, None).await;
        }
        if pending {
            return;
        }
        // Трек не открылся раньше (не было связи) — движку играть нечего: загружаем заново
        let reload = {
            let s = self.state();
            s.source
                .is_none()
                .then(|| (s.current.clone(), s.position()))
        };
        if let Some((Some(cur), at)) = reload {
            return self.start_entry(cur, at, true).await;
        }
        self.audio().play();
        self.with(|s| {
            let at = s.position();
            s.set_position(at);
            s.playing = true;
        });
        self.emit_position();
    }

    pub fn pause(&self) {
        if self.routed(RemoteCommand::Pause, None) {
            return;
        }
        if self.state().preview.is_some() {
            let app = self.clone();
            return self.spawn(async move { app.stop_preview(false).await });
        }
        self.pause_here();
    }

    pub(super) fn pause_here(&self) {
        self.audio().pause();
        self.with(|s| {
            let at = s.position();
            s.set_position(at);
            s.playing = false;
        });
        self.emit_position();
    }

    pub async fn toggle(&self) {
        if self.routed(RemoteCommand::Toggle, None) {
            return;
        }
        let playing = self.state().playing;
        if playing {
            self.pause();
        } else {
            self.play().await;
        }
    }

    pub fn next(&self, reason: EndReason) -> Fut<()> {
        let app = self.clone();
        Box::pin(async move {
            let again = app.clone();
            let local = move || again.spawn_next(reason);
            if app.routed(RemoteCommand::Next, Some(Box::new(local))) {
                return;
            }
            app.finish_listen(reason);
            let (prev, at) = {
                let s = app.state();
                (s.current.clone(), s.position())
            };
            app.wave_outcome(prev.as_ref(), reason, at);
            let mut entry = app.with(|s| s.take_next());
            if entry.is_none() && app.state().wave_active() {
                app.refill_wave().await;
                entry = app.with(|s| s.take_next());
            }
            if entry.is_none() && app.wrap_repeat() {
                entry = app.with(|s| s.take_next());
            }
            // Пока ждали волну, человек включил другое
            let same = app.state().current.as_ref().map(|e| e.uid.clone())
                == prev.as_ref().map(|e| e.uid.clone());
            if !same {
                return;
            }
            match entry {
                Some(e) => {
                    app.with(|s| s.remember(prev));
                    app.start_entry(e, 0, true).await;
                }
                None => app.rewind_current().await,
            }
        })
    }

    fn spawn_next(&self, reason: EndReason) {
        let f = self.next(reason);
        self.spawn(f);
    }

    /// Очередь кончилась: текущий трек — в начале и на паузе; «играть» начнёт его снова.
    async fn rewind_current(&self) {
        let cur = self.state().current.clone();
        match cur {
            Some(cur) => self.start_entry(cur, 0, false).await,
            None => self.pause_here(),
        }
    }

    pub fn prev(&self) -> Fut<()> {
        let app = self.clone();
        Box::pin(async move {
            let again = app.clone();
            let local = move || {
                let f = again.prev();
                again.spawn(f);
            };
            if app.routed(RemoteCommand::Previous, Some(Box::new(local))) {
                return;
            }
            let restart = {
                let s = app.state();
                queue::back_restarts(s.position(), !s.history.is_empty())
            };
            if restart {
                return app.seek(0);
            }
            app.finish_listen(EndReason::Previous);
            let back = app.with(|s| {
                let back = s.history.pop();
                if let Some(cur) = s.current.take() {
                    s.manual.insert(0, cur);
                }
                back
            });
            if let Some(back) = back {
                app.start_entry(back, 0, true).await;
            }
        })
    }

    pub fn seek(&self, ms: u64) {
        let app = self.clone();
        let position_ms = u32::try_from(ms).unwrap_or(u32::MAX);
        if self.routed(
            RemoteCommand::Seek(RemoteSeek { position_ms }),
            Some(Box::new(move || app.seek(ms))),
        ) {
            return;
        }
        let to = self.with(|s| {
            let to = ms.min(s.duration_ms);
            s.set_position(to);
            if let Some(l) = &mut s.listen {
                l.last_pos = to;
                l.last_at = std::time::Instant::now();
            }
            to
        });
        self.audio().seek(to);
        self.emit_position();
        self.publish_if_jumped();
    }

    /// Играть список (альбом, плейлист, подборку) с позиции.
    pub fn play_tracks(
        &self,
        tracks: Vec<Track>,
        index: usize,
        ctx: PlayContext,
        shuffle: bool,
    ) -> Fut<()> {
        let app = self.clone();
        Box::pin(async move {
            if tracks.is_empty() {
                return;
            }
            // «Без нецензурного»: чистые версии вместо explicit, без них — мимо
            let Some((tracks, index)) = app.clean(tracks, index, !shuffle).await else {
                return;
            };
            let from = if shuffle {
                0
            } else {
                index.min(tracks.len() - 1)
            };
            let there = RemoteCommand::PlayTracks(RemotePlayTracks {
                track_ids: tracks[from..]
                    .iter()
                    .take(REMOTE_MAX)
                    .map(|t| t.id)
                    .collect(),
                index: 0,
                context: ctx.clone(),
                shuffle,
            });
            let local = {
                let (app, tracks, ctx) = (app.clone(), tracks.clone(), ctx.clone());
                move || app.spawn(app.clone().play_here(tracks, index, ctx, shuffle))
            };
            if app.routed(there, Some(Box::new(local))) {
                return;
            }
            app.play_here(tracks, index, ctx, shuffle).await;
        })
    }

    async fn play_here(self, tracks: Vec<Track>, index: usize, ctx: PlayContext, shuffle: bool) {
        self.finish_listen(EndReason::Skipped);
        let start = self.with(|s| {
            s.prep_run += 1;
            s.wave_prep = None;
            s.wave_loading = false;
            s.wave_starting = None;
            // «Перемешать» включает перемешивание насовсем, как в Spotify: со случайного трека
            if shuffle {
                s.shuffle = true;
            }
            let entries: Vec<Entry> = tracks
                .iter()
                .map(|t| Entry::new(t.clone(), QueueSource::Context, None))
                .collect();
            let at = if shuffle {
                (queue::random() * entries.len() as f64) as usize
            } else {
                index
            }
            .min(entries.len() - 1);
            let cur = s.current.take();
            s.remember(cur);
            if s.context.as_ref().map(|c| (c.kind, &c.id)) != Some((ctx.kind, &ctx.id)) {
                s.smart_dropped.clear();
            }
            s.context = Some(ctx);
            s.wave_session = None;
            s.context_tracks = tracks;
            s.round = 0;
            if s.shuffle {
                // Выбранный трек — первым, остальное (и то, что было до него) — вразброс
                let mut rest = entries.clone();
                rest.remove(at);
                s.upcoming = queue::shuffled(rest, &mut queue::random);
                s.original = Some(entries.clone());
            } else {
                s.upcoming = entries[at + 1..].to_vec();
                s.original = None;
            }
            s.prefetched = None;
            s.smart_run += 1;
            entries[at].clone()
        });
        self.start_entry(start, 0, true).await;
        self.mix_in_suggestions();
    }

    /// Нажатие на трек в очереди: играть его сейчас. Пропущенное из волны или списка уходит.
    pub fn jump_to(&self, uid: String) -> Fut<()> {
        let app = self.clone();
        Box::pin(async move {
            let local = {
                let (app, uid) = (app.clone(), uid.clone());
                move || app.spawn(app.jump_to(uid))
            };
            let cmd = RemoteCommand::JumpTo(RemoteQueueItem { uid: uid.clone() });
            if app.routed(cmd, Some(Box::new(local))) {
                return;
            }
            let (entry, prev, at) = app.with(|s| {
                let found = if let Some(i) = s.manual.iter().position(|e| e.uid == uid) {
                    Some(s.manual.remove(i))
                } else {
                    let i = s.upcoming.iter().position(|e| e.uid == uid);
                    i.and_then(|i| s.upcoming.drain(..=i).next_back())
                };
                (found, s.current.clone(), s.position())
            });
            let Some(entry) = entry else { return };
            app.finish_listen(EndReason::Skipped);
            app.wave_outcome(prev.as_ref(), EndReason::Skipped, at);
            app.with(|s| s.remember(prev));
            app.start_entry(entry, 0, true).await;
        })
    }

    /// Заменить играющий трек другой версией той же песни — с той же доли песни (у slowed она длиннее).
    /// Очередь и история не меняются.
    pub(super) async fn swap_current(&self, track: Track) {
        let (entry, start_ms, playing) = {
            let s = self.state();
            let Some(cur) = &s.current else { return };
            if cur.track.id == track.id || s.mirrored || s.preview.is_some() {
                return;
            }
            let share = s.position() as f64 / s.duration_ms.max(1) as f64;
            let entry = Entry {
                uid: Uuid::new_v4().to_string(),
                track: track.clone(),
                ..cur.clone()
            };
            let at = share.min(1.0) * f64::from(track.duration_ms.max(0));
            (entry, at.round() as u64, s.playing)
        };
        self.finish_listen(EndReason::Stopped);
        self.start_entry(entry, start_ms, playing).await;
    }

    // ---------- Очередь руками ----------

    pub fn play_next(&self, track: Track) -> Fut<()> {
        let app = self.clone();
        Box::pin(async move {
            let Some((mut one, _)) = app.clean(vec![track], 0, true).await else {
                return;
            };
            let track = one.remove(0);
            let local = {
                let (app, track) = (app.clone(), track.clone());
                move || app.spawn(app.play_next(track))
            };
            let cmd = RemoteCommand::PlayNext(RemoteTrack {
                track: track.clone(),
            });
            if app.routed(cmd, Some(Box::new(local))) {
                return;
            }
            let entry = Entry::new(track.clone(), QueueSource::Manual, None);
            let uid = entry.uid.clone();
            app.with(|s| s.manual.insert(0, entry));
            app.prefetch_next();
            app.queue_feedback(track.id);
            app.toast(
                Toast::new(
                    "player.playNextDone",
                    json!({ "title": track.title }),
                    "arrow-bend-down-right",
                )
                .undo(move |a| a.with(|s| s.manual.retain(|e| e.uid != uid))),
            );
        })
    }

    /// В конец очереди: трек, альбом или плейлист целиком — одним уведомлением.
    pub fn enqueue(&self, tracks: Vec<Track>, title: Option<String>) -> Fut<()> {
        let app = self.clone();
        Box::pin(async move {
            let strict = tracks.len() == 1;
            if tracks.is_empty() {
                return;
            }
            let Some((tracks, _)) = app.clean(tracks, 0, strict).await else {
                return;
            };
            let title = match title {
                Some(t) if tracks.len() > 1 => t,
                _ => tracks[0].title.clone(),
            };
            let one = tracks.len() == 1;
            for t in tracks {
                let local = one.then(|| {
                    let (app, t) = (app.clone(), t.clone());
                    Box::new(move || app.spawn(app.enqueue(vec![t], None))) as Box<dyn FnOnce()>
                });
                let cmd = RemoteCommand::Enqueue(RemoteTrack { track: t.clone() });
                if app.routed(cmd, local) {
                    if one {
                        return;
                    }
                    continue;
                }
                app.queue_feedback(t.id);
                app.with(|s| s.manual.push(Entry::new(t, QueueSource::Manual, None)));
            }
            app.prefetch_next();
            app.toast(Toast::new(
                "player.enqueued",
                json!({ "title": title }),
                "list-plus",
            ));
        })
    }

    fn queue_feedback(&self, track: Uuid) {
        self.be()
            .feedback_event(json!({ "kind": "queue_add", "trackId": track }));
    }

    pub fn remove(&self, uid: &str) {
        let cmd = RemoteCommand::Remove(RemoteQueueItem { uid: uid.into() });
        if self.routed(cmd, None) {
            return;
        }
        let removed = self.with(|s| {
            for manual in [true, false] {
                let list = if manual {
                    &mut s.manual
                } else {
                    &mut s.upcoming
                };
                if let Some(i) = list.iter().position(|e| e.uid == uid) {
                    return Some((manual, i, list.remove(i)));
                }
            }
            None
        });
        let Some((manual, i, entry)) = removed else {
            return;
        };
        self.prefetch_next();
        self.toast(
            Toast::new(
                "player.removed",
                json!({ "title": entry.track.title }),
                "trash",
            )
            .undo(move |a| {
                a.with(|s| {
                    let list = if manual {
                        &mut s.manual
                    } else {
                        &mut s.upcoming
                    };
                    let at = i.min(list.len());
                    list.insert(at, entry);
                });
            }),
        );
    }

    pub fn clear_manual(&self) {
        if self.routed(RemoteCommand::ClearManual, None) {
            return;
        }
        let was = self.with(|s| std::mem::take(&mut s.manual));
        if was.is_empty() {
            return;
        }
        self.prefetch_next();
        self.toast(
            Toast::new("player.manualCleared", json!({}), "trash").undo(move |a| {
                a.with(|s| {
                    s.manual.splice(0..0, was);
                });
            }),
        );
    }

    /// Перетаскивание в очереди «добавлено вручную».
    pub fn move_manual(&self, from: usize, to: usize) {
        let cmd = RemoteCommand::MoveManual(dalywave_protocol::connect::RemoteMove {
            from: from as u32,
            to: to as u32,
        });
        if self.routed(cmd, None) {
            return;
        }
        self.with(|s| {
            if from < s.manual.len() {
                let e = s.manual.remove(from);
                let to = to.min(s.manual.len());
                s.manual.insert(to, e);
            }
        });
        self.prefetch_next();
    }

    // ---------- Громкость и переходы этого устройства ----------

    pub(super) fn set_volume_here(&self, v: f32) {
        self.with(|s| {
            s.volume = v.clamp(0.0, 1.0);
            if s.volume > 0.0 {
                s.muted = false;
            }
        });
    }

    pub fn set_normalize(&self, on: bool) {
        self.with(|s| s.normalize = on);
    }

    pub fn set_expressiveness(&self, v: f32) {
        self.with(|s| s.expressiveness = v.clamp(0.0, 1.0));
    }

    // ---------- События движка ----------

    pub fn on_audio(&self, ev: &Event) {
        // Событие прежней очереди: движку уже отдано другое
        let expected = self.state().expect.clone();
        if let Some(want) = expected {
            match ev {
                Event::TrackChanged { track, .. } if track.id == want => {
                    self.st().expect = None;
                    return;
                }
                Event::OutputStalled { .. } | Event::OutputRecovered => {}
                _ => return,
            }
        }
        let away = self.state().mirrored;
        match ev {
            Event::OutputStalled { .. } => self.set_sound_lost(true),
            Event::OutputRecovered => self.set_sound_lost(false),
            _ if self.state().preview.is_some() => {}
            // Звук на другом устройстве, а движок здесь не замолчал
            Event::Position { id, .. } if away => {
                if self.stray(id) {
                    self.stop_audio();
                }
            }
            _ if away => {}
            Event::Position { .. }
            | Event::State(_)
            | Event::Buffering(_)
            | Event::TrackChanged { .. }
            | Event::QueueEnded
                if self.state().loading.is_some() => {}
            Event::State(state) => self.on_engine_state(*state),
            Event::Buffering(b) => self.with(|s| {
                let at = s.position();
                s.set_position(at);
                s.buffering = *b;
            }),
            Event::Position {
                id,
                position_ms,
                duration_ms,
                ..
            } => self.on_position(id, *position_ms, *duration_ms),
            Event::TrackChanged { track, reason, .. } => {
                self.on_advance(&track.id, *reason, track.duration_ms);
            }
            Event::QueueEnded => {
                let f = self.next(EndReason::Completed);
                self.spawn(f);
            }
            Event::Error { id, message, .. } => {
                log::warn!("player: {message}");
                let title = {
                    let s = self.st();
                    s.current
                        .as_ref()
                        .filter(|c| id.as_ref().is_none_or(|i| *i == c.uid))
                        .map(|c| c.track.title.clone())
                };
                if let Some(title) = title {
                    self.toast(Toast::error(
                        "player.trackFailed",
                        json!({ "title": title }),
                    ));
                }
            }
            _ => {}
        }
    }

    fn set_sound_lost(&self, lost: bool) {
        self.with(|s| {
            if s.sound_lost != lost {
                let at = s.position();
                s.set_position(at);
                s.sound_lost = lost;
            }
        });
        self.emit_position();
    }

    fn on_engine_state(&self, state: Engine) {
        self.with(|s| {
            // Загрузка следующего трека — не пауза
            let playing = match state {
                Engine::Playing => true,
                Engine::Loading => s.playing,
                _ => false,
            };
            if playing != s.playing {
                let at = s.position();
                s.set_position(at);
            }
            s.playing = playing;
            s.buffering = state == Engine::Loading;
        });
        self.emit_position();
    }

    /// Звучит не то, что на экране. Один-два раза — опоздавшее событие, несколько подряд — расхождение.
    fn stray(&self, uid: &str) -> bool {
        let mut s = self.st();
        s.strays += 1;
        if s.strays < STRAYS {
            return false;
        }
        s.strays = 0;
        let shown = s.current.as_ref().map_or("—", |e| e.track.title.as_str());
        log::error!("РАСХОЖДЕНИЕ: звучит [{uid}], на экране «{shown}»");
        true
    }

    /// Экран догоняет движок, а если трека в очереди нет — движок возвращается к показанному.
    fn heal(&self, uid: &str, duration: Option<u64>) {
        let known = {
            let s = self.state();
            let mut all = s.manual.iter().chain(&s.upcoming).chain(&s.history);
            all.any(|e| e.uid == uid)
        };
        if known {
            return self.on_advance(uid, ChangeReason::Auto, duration);
        }
        let (cur, at, playing) = {
            let s = self.state();
            (s.current.clone(), s.position(), s.playing)
        };
        match cur {
            Some(cur) => {
                let f = self.start_entry(cur, at, playing);
                self.spawn(f);
            }
            None => self.stop_audio(),
        }
    }

    fn on_position(&self, uid: &str, ms: u64, duration: Option<u64>) {
        if !self.state().is_current(uid) {
            if self.stray(uid) {
                self.heal(uid, duration);
            }
            return;
        }
        {
            let mut s = self.st();
            s.strays = 0;
            s.set_position(ms);
            if let Some(d) = duration.filter(|d| *d > 0) {
                s.duration_ms = d;
            }
            if let Some(l) = &mut s.listen {
                // Скачок — перемотка, а не прослушивание. Но позиция может и опоздать (телефон занят,
                // приложение в фоне) — тогда на столько же ушли и часы
                let d = ms.saturating_sub(l.last_pos);
                let passed = l.last_at.elapsed().as_millis() as u64;
                if d < passed + 1500 {
                    l.played_ms += d;
                }
                l.last_pos = ms;
                l.last_at = std::time::Instant::now();
            }
        }
        self.emit_position();
        self.publish_if_jumped();
    }

    /// Движок сам перешёл к другому элементу очереди — догоняем очередь и историю.
    fn on_advance(&self, uid: &str, reason: ChangeReason, duration: Option<u64>) {
        let auto = reason == ChangeReason::Auto;
        if self.state().is_current(uid) {
            // Повтор одного трека: движок сам начал его заново
            if auto {
                self.replayed();
            }
            return;
        }
        // Очередь поменяли в тот самый миг, когда движок перешёл дальше: этого трека в ней уже нет
        let known = {
            let s = self.state();
            let mut all = s.manual.iter().chain(&s.upcoming).chain(&s.history);
            all.any(|e| e.uid == uid)
        };
        if !known {
            log::warn!("движок начал [{uid}], а в очереди его уже нет — играем по очереди");
            return self.spawn_next(EndReason::Completed);
        }
        let (prev, at) = {
            let s = self.st();
            (s.current.clone(), s.position())
        };
        let ahead = {
            let s = self.st();
            s.manual.iter().chain(&s.upcoming).any(|e| e.uid == uid)
        };
        if ahead {
            let end = if auto {
                EndReason::Completed
            } else {
                EndReason::Skipped
            };
            self.finish_listen(end);
            self.wave_outcome(prev.as_ref(), end, at);
        } else {
            self.finish_listen(EndReason::Previous);
        }
        let entry = self.with(|s| {
            let entry = if let Some(i) = s.manual.iter().position(|e| e.uid == uid) {
                s.remember(prev);
                s.manual.drain(..=i).next_back()
            } else if let Some(i) = s.upcoming.iter().position(|e| e.uid == uid) {
                s.remember(prev);
                s.manual.clear();
                s.upcoming.drain(..=i).next_back()
            } else {
                // «Предыдущий» с пульта
                let i = s.history.iter().position(|e| e.uid == uid)?;
                if let Some(p) = prev {
                    s.manual.insert(0, p);
                }
                Some(s.history.remove(i))
            }?;
            s.current = Some(entry.clone());
            s.pending = None;
            s.duration_ms = duration.unwrap_or(entry.track.duration_ms.max(0) as u64);
            s.set_position(0);
            s.source = None;
            s.peaks = peaks::synthetic(&entry.track.id.to_string(), peaks::BARS);
            Some(entry)
        });
        let Some(entry) = entry else { return };
        self.begin_listen(entry.track.clone(), 0);
        self.emit_position();
        // Огибающая и сведения о файле — из ответа сервера (тот же, что у движка)
        let app = self.clone();
        self.spawn(async move {
            let known = app.source_for(&entry).await;
            if let Source::Ready(info) = known {
                app.with(|s| {
                    if s.is_current(&entry.uid) {
                        s.peaks = shape(&info, &entry.track);
                        s.source = Some(info);
                    }
                });
            }
            app.prefetch_next();
            app.refill_wave().await;
        });
    }

    // ---------- Превью («Итоги года») ----------
    // Кусок трека через тот же движок, без истории: прослушивания не пишутся, очередь не меняется.

    /// `true` — звучит. Текущее прослушивание закрывается, после [`App::stop_preview`] плеер вернётся.
    pub async fn start_preview(&self, track: Track, start_ms: u64) -> bool {
        let (run, first, mirrored, playing) = self.with(|s| {
            s.preview_run += 1;
            let first = s.preview.is_none();
            if first {
                s.preview_gain = 1.0;
                s.preview_remote_resume = s.mirrored && s.playing;
                s.preview_saved = match (&s.current, &s.pending, s.mirrored) {
                    (Some(e), None, false) => Some(SavedPreview {
                        entry: e.clone(),
                        position_ms: s.position(),
                        playing: s.playing,
                    }),
                    _ => None,
                };
            }
            (s.preview_run, first, s.mirrored, s.playing)
        });
        if first && mirrored && playing {
            // Пульт: звук историй — здесь, активное устройство ждёт на паузе
            self.pause();
        } else if first && !mirrored {
            self.finish_listen(EndReason::Stopped);
            self.pause_here();
        }
        self.with(|s| s.preview = Some(track.clone()));
        let result = self.be().source(track.clone()).await;
        if self.st().preview_run != run {
            return false;
        }
        let Ok(Source::Ready(info)) = result else {
            log::info!("отрывок «{}» не открылся", track.title);
            self.audio().pause();
            return false;
        };
        let length = info.duration_ms.unwrap_or(track.duration_ms.max(0) as u64);
        let at = start_ms.min(length.saturating_sub(5000));
        self.load_audio(
            AudioItem {
                uid: format!("preview:{}", track.id),
                track,
                source: Some(info),
            },
            at,
        );
        self.audio().play();
        true
    }

    /// Пауза и продолжение превью; `gain` — приглушение поверх общей громкости.
    pub fn control_preview(&self, playing: Option<bool>, gain: Option<f32>) {
        if self.st().preview.is_none() {
            return;
        }
        if let Some(g) = gain {
            self.with(|s| s.preview_gain = g.clamp(0.0, 1.0));
        }
        match playing {
            Some(true) => self.audio().play(),
            Some(false) => self.audio().pause(),
            None => {}
        }
    }

    /// Плеер возвращается к своему треку на том же месте и играет, если играл. `resume: false` —
    /// человек сразу включает другое: прежнее встаёт на паузе.
    pub async fn stop_preview(&self, resume: bool) {
        let (saved, mirrored, remote) = {
            let mut s = self.st();
            if s.preview.take().is_none() {
                return;
            }
            s.preview_run += 1;
            s.preview_gain = 1.0;
            (
                s.preview_saved.take(),
                s.mirrored,
                std::mem::take(&mut s.preview_remote_resume),
            )
        };
        self.touch();
        match saved {
            Some(p) if !mirrored => {
                self.start_entry(p.entry, p.position_ms, p.playing && resume)
                    .await;
            }
            _ => {
                self.stop_audio();
                if remote && resume {
                    self.play().await;
                }
            }
        }
    }

    /// Приложение закрывается: дослушанное до этой секунды не теряется.
    pub fn closing(&self) {
        self.finish_listen(EndReason::Stopped);
    }

    /// Свои изменения движка для «Сейчас играет»: есть ли куда нажать «следующий» и «предыдущий».
    pub fn can_skip(&self) -> (bool, bool) {
        let s = self.state();
        let wraps = s.repeat == RepeatMode::All && !s.context_tracks.is_empty();
        (
            s.next_entry().is_some() || s.wave_active() || wraps,
            s.current.is_some(),
        )
    }

    pub fn position_now(&self) -> u64 {
        self.state().position()
    }

    pub(super) fn waiting(status: Option<PendingStatus>, uid: &str) -> Option<Pending> {
        status.map(|status| Pending {
            uid: uid.into(),
            status,
            queue_position: None,
        })
    }

    pub(super) fn now() -> Instant {
        Instant::now()
    }
}

/// Полоса прокрутки: настоящая огибающая, если сервер её посчитал.
pub(super) fn shape(info: &SourceInfo, track: &Track) -> Vec<f32> {
    match &info.peaks {
        Some(p) if !p.is_empty() => peaks::resample(p, peaks::BARS),
        _ => peaks::synthetic(&track.id.to_string(), peaks::BARS),
    }
}
