//! Сервер и скачанное глазами плеера. Без сети волна, поиск треков и звук берутся с устройства.

use std::sync::Arc;

use dalywave_protocol::{
    catalog::{AudioStatus, Track, TrackList},
    connect::{ConnectDevicePatch, ConnectDevices, PendingStatus},
    realtime::ClientMessage,
    stream::TrackStream,
    versions::{TrackVersions, VersionChoices, VersionKind},
    wave::{WaveFeedbackKind, WaveItem, WaveItems, WavePrepState, WaveSession, WaveSettings},
};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::{
    app::{Backend, Fut, Source, SourceInfo, WaveStart},
    client::Shared,
    error::{AppError, AppResult},
};

/// Сессия волны без сети: живёт на устройстве, сервер о ней не знает.
const OFFLINE: &str = "offline:";

pub struct Server(pub Arc<Shared>);

fn queue(items: Vec<WaveItem>) -> Vec<(Track, String)> {
    items
        .into_iter()
        .map(|i| (i.track, i.reason.text))
        .collect()
}

fn started(s: WaveSession) -> WaveStart {
    WaveStart {
        id: s.id.to_string(),
        preparing: s.state == WavePrepState::Preparing,
        ready: s.ready,
        need: s.need,
        queue: queue(s.queue),
    }
}

fn offline_wave(sh: &Shared, settings: WaveSettings) -> AppResult<WaveStart> {
    let id = format!("{OFFLINE}{}", Uuid::new_v4());
    let queue = sh.offline.wave_next(&id, settings, 6, vec![])?;
    Ok(WaveStart {
        id,
        preparing: false,
        ready: queue.len() as u32,
        need: 0,
        queue,
    })
}

impl Server {
    /// Выполнить запрос на общих потоках: поток плеера не ждёт ни сети, ни базы.
    fn run<T: Send + 'static, F>(&self, f: impl FnOnce(Arc<Shared>) -> F) -> Fut<AppResult<T>>
    where
        F: Future<Output = AppResult<T>> + Send + 'static,
    {
        let task = self.0.rt.spawn(f(self.0.clone()));
        Box::pin(async move { task.await.map_err(AppError::internal)? })
    }

    /// Запрос, ответа которого плеер не ждёт.
    fn tell(&self, method: Method, path: String, body: Value) {
        let sh = self.0.clone();
        self.0.rt.spawn(async move {
            if let Err(e) = sh.json::<Value>(method, &path, Some(body)).await {
                log::info!("{path}: {e}");
            }
        });
    }
}

impl Backend for Server {
    fn source(&self, track: Track) -> Fut<AppResult<Source>> {
        self.run(|sh| async move {
            if let Some(s) = sh.offline.source(track.id) {
                return Ok(Source::Ready(s));
            }
            if track.audio_status == AudioStatus::Unavailable || sh.offline.offline_now() {
                return Ok(Source::Unavailable);
            }
            Ok(match sh.stream(track.id).await? {
                Some(TrackStream::Ready(r)) => Source::Ready(SourceInfo {
                    file: None,
                    url: Some(sh.url(&r.url)),
                    duration_ms: u64::try_from(r.duration_ms).ok(),
                    loudness_lufs: r.loudness_lufs,
                    true_peak_db: r.true_peak_db,
                    peaks: r
                        .waveform
                        .map(|w| w.into_iter().map(|v| f32::from(v) / 1000.0).collect()),
                    codec: Some(r.codec.as_str().into()),
                    bitrate_kbps: r.bitrate_kbps,
                    lossless: r.lossless,
                }),
                Some(TrackStream::Acquiring(p)) => Source::Pending {
                    status: PendingStatus::Acquiring,
                    queue_position: Some(p.queue_position),
                },
                Some(TrackStream::WaitingForDownloader(p)) => Source::Pending {
                    status: PendingStatus::WaitingForDownloader,
                    queue_position: Some(p.queue_position),
                },
                Some(TrackStream::Preparing(_)) | None => Source::Unavailable,
            })
        })
    }

    fn wave_start(&self, settings: WaveSettings) -> Fut<AppResult<WaveStart>> {
        self.run(|sh| async move {
            if sh.offline.offline_now() {
                return offline_wave(&sh, settings);
            }
            let body = json!({ "settings": settings });
            match sh
                .json::<WaveSession>(Method::POST, "/api/wave/sessions", Some(body))
                .await
            {
                Ok(s) => Ok(started(s)),
                Err(e) if e.is_network() => offline_wave(&sh, settings),
                Err(e) => Err(e),
            }
        })
    }

    fn wave_session(&self, id: String) -> Fut<AppResult<WaveStart>> {
        self.run(|sh| async move {
            let path = format!("/api/wave/sessions/{id}");
            Ok(started(sh.json(Method::GET, &path, None).await?))
        })
    }

    fn wave_next(
        &self,
        id: String,
        settings: WaveSettings,
        count: usize,
        exclude: Vec<Uuid>,
    ) -> Fut<AppResult<Vec<(Track, String)>>> {
        self.run(move |sh| async move {
            // Сеть пропала посреди волны — она продолжается из скачанного, не повторяя сыгранное
            if id.starts_with(OFFLINE) || sh.offline.offline_now() {
                return sh.offline.wave_next(&id, settings, count, exclude);
            }
            let path = format!("/api/wave/sessions/{id}/next?count={}", (count + 2).min(30));
            match sh.json::<WaveItems>(Method::GET, &path, None).await {
                // Выданное в сессии сервер не повторяет сам; сыгранное до смены настроек отсеиваем здесь
                Ok(page) => Ok(queue(page.items)
                    .into_iter()
                    .filter(|(t, _)| !exclude.contains(&t.id))
                    .take(count)
                    .collect()),
                Err(e) if e.is_network() => sh.offline.wave_next(&id, settings, count, exclude),
                Err(e) => Err(e),
            }
        })
    }

    fn wave_feedback(&self, id: String, track: Uuid, kind: WaveFeedbackKind, at_ms: u64) {
        let sh = self.0.clone();
        let session = id.clone();
        self.0
            .rt
            .spawn_blocking(move || sh.offline.wave_react(&session, track, kind, at_ms));
        if !id.starts_with(OFFLINE) && !self.0.offline.offline_now() {
            self.tell(
                Method::POST,
                format!("/api/wave/sessions/{id}/feedback"),
                json!({ "trackId": track, "kind": kind, "positionMs": at_ms }),
            );
        }
    }

    fn suggest(
        &self,
        mut tracks: Vec<Uuid>,
        mut exclude: Vec<Uuid>,
        limit: usize,
    ) -> Fut<AppResult<Vec<Track>>> {
        self.run(move |sh| async move {
            tracks.truncate(500);
            exclude.truncate(500);
            let body = json!({ "trackIds": tracks, "exclude": exclude, "limit": limit });
            let list: TrackList = sh
                .json(Method::POST, "/api/tracks/suggest", Some(body))
                .await?;
            Ok(list.items)
        })
    }

    fn lookup(&self, ids: Vec<Uuid>) -> Fut<AppResult<Vec<Track>>> {
        self.run(|sh| async move {
            let mut out = Vec::with_capacity(ids.len());
            for part in ids.chunks(500) {
                let body = json!({ "ids": part });
                let list = sh
                    .api(Method::POST, "/api/tracks/lookup", Some(body))
                    .await?;
                out.extend(serde_json::from_slice::<TrackList>(&list)?.items);
            }
            Ok(out)
        })
    }

    fn versions(&self, track: Uuid) -> Fut<AppResult<TrackVersions>> {
        self.run(move |sh| async move {
            sh.json(Method::GET, &format!("/api/tracks/{track}/versions"), None)
                .await
        })
    }

    fn version_choices(&self) -> Fut<AppResult<Vec<(Uuid, VersionKind)>>> {
        self.run(|sh| async move {
            let c: VersionChoices = sh.json(Method::GET, "/api/versions/choices", None).await?;
            Ok(c.items.into_iter().map(|c| (c.artist_id, c.kind)).collect())
        })
    }

    fn choose_version(&self, track: Uuid, kind: VersionKind) {
        let path = format!("/api/tracks/{track}/versions/choice");
        self.tell(Method::PUT, path, json!({ "kind": kind }));
    }

    fn update_device(
        &self,
        id: String,
        patch: ConnectDevicePatch,
    ) -> Fut<AppResult<ConnectDevices>> {
        self.run(move |sh| async move {
            let body = serde_json::to_value(patch)?;
            sh.json(Method::PATCH, &format!("/api/devices/{id}"), Some(body))
                .await
        })
    }

    fn change(&self, on: bool, path: String) -> Fut<AppResult<()>> {
        self.run(move |sh| async move {
            let method = if on { Method::PUT } else { Method::DELETE };
            let body = (on && path.contains("/artists/")).then(|| json!({}));
            sh.api(method, &path, body).await.map(|_| ())
        })
    }

    fn play_event(&self, event: Value) {
        // В очередь — сразу: иначе закрытие приложения обгоняет запись и прослушивание теряется
        let sh = self.0.clone();
        self.0.outbox.play(event.clone());
        self.0.rt.spawn_blocking(move || sh.offline.played(&event));
    }

    fn feedback_event(&self, event: Value) {
        self.0.outbox.feedback(event);
    }

    fn live(&self, m: ClientMessage) -> bool {
        self.0.live.get().is_some_and(|l| l.send(&m))
    }

    fn headphones(&self) -> bool {
        self.0.host.headphones()
    }

    fn system_idle_ms(&self) -> Option<u64> {
        self.0.host.idle_ms()
    }

    fn emit(&self, name: &str, payload: Value) {
        // Песня, пауза или устройство сменились — позиция нужна заново, даже если совпала
        if name == "player.now" {
            self.0.forget_position();
        }
        // Экран не виден — обычный ход времени рисовать некому, а скачок нужен экрану блокировки
        if name != "player.position" || self.0.position_jumped(&payload) || self.0.visible() {
            self.0.emit(name, &payload);
        }
    }
}
