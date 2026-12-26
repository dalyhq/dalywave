//! Заставка DalyWave для Mac (`apps/shell/saver`, ScreenSaverView + Metal): живая волна, а если играет
//! DalyWave — цвет из обложки и название с исполнителем мелко в углу.
//!
//! - Установка: подписанная `DalyWave.saver` лежит в приложении, кнопка «Установить» в настройках
//!   копирует её в `~/Library/Screen Savers` и открывает настройки заставки.
//! - Что играет: заставка живёт в песочнице системы (`legacyScreenSaver`) и к файлам приложения доступа
//!   не имеет, а в сеть ходить может — приложение отвечает на `GET http://127.0.0.1:47815/now-playing`
//!   (только этот адрес и только на этом компьютере). Приложение закрыто — заставка показывает спокойную волну.
#![cfg_attr(windows, allow(dead_code))]

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use dalywave_audio::{Event, PlaybackState};
use serde::Serialize;

#[cfg(target_os = "macos")]
use crate::Error;
use crate::{Result, lock};

/// Порт ответа заставке (тот же — в `saver/DalyWaveSaver.swift`).
const PORT: u16 = 47815;
const SAVER: &str = "DalyWave.saver";

/// Что играет — JSON для заставки.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct NowJson {
    playing: bool,
    title: String,
    artist: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    artwork_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaverState {
    /// Заставка есть в приложении
    available: bool,
    /// Уже в `~/Library/Screen Savers`
    installed: bool,
}

pub struct Saver {
    /// `None` — плеер пуст.
    now: Mutex<Option<NowJson>>,
    bundled: Option<PathBuf>,
    installed: PathBuf,
}

fn is_bundle(dir: &Path) -> bool {
    dir.join("Contents/Info.plist").is_file()
}

impl Saver {
    pub fn new(bundled: Option<PathBuf>) -> Self {
        Self {
            now: Mutex::default(),
            bundled,
            installed: crate::home().join("Library/Screen Savers").join(SAVER),
        }
    }

    pub fn on_audio(&self, e: &Event) {
        let mut now = lock(&self.now);
        match e {
            Event::TrackChanged { track, .. } => {
                *now = Some(NowJson {
                    playing: now.as_ref().is_some_and(|n| n.playing),
                    title: track.title.clone(),
                    artist: track.artist.clone(),
                    artwork_url: track.artwork_url.clone(),
                });
            }
            Event::State(PlaybackState::Idle) => *now = None,
            // Загрузка следующего трека — не пауза: заставка не мигает
            Event::State(PlaybackState::Loading) => {}
            Event::State(PlaybackState::Playing) => now.iter_mut().for_each(|n| n.playing = true),
            Event::State(_) | Event::QueueEnded => now.iter_mut().for_each(|n| n.playing = false),
            _ => {}
        }
    }

    /// Ответ на запрос заставки: только `GET /now-playing`.
    fn respond(&self, request_line: &str) -> String {
        let path = request_line.split_whitespace().nth(1).unwrap_or("");
        let (status, body) = if request_line.starts_with("GET ") && path == "/now-playing" {
            let now = lock(&self.now).clone().unwrap_or_default();
            ("200 OK", serde_json::to_string(&now).unwrap_or_default())
        } else {
            ("404 Not Found", "{}".to_string())
        };
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        )
    }

    #[cfg(target_os = "macos")]
    pub async fn serve(self: std::sync::Arc<Self>) {
        match tokio::net::TcpListener::bind(("127.0.0.1", PORT)).await {
            Ok(l) => self.listen(l).await,
            Err(e) => log::warn!(
                "screensaver: port {PORT} is busy, the screensaver will not see what plays: {e}"
            ),
        }
    }

    #[cfg(target_os = "macos")]
    async fn listen(self: std::sync::Arc<Self>, listener: tokio::net::TcpListener) {
        use std::time::Duration;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                // Кончились дескрипторы — не крутиться впустую
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            };
            let me = self.clone();
            tokio::spawn(async move {
                let mut buf = [0u8; 1024];
                let read = tokio::time::timeout(Duration::from_secs(2), stream.read(&mut buf));
                let Ok(Ok(n)) = read.await else { return };
                let head = String::from_utf8_lossy(&buf[..n]);
                let line = head.lines().next().unwrap_or("");
                let _ = stream.write_all(me.respond(line).as_bytes()).await;
                let _ = stream.shutdown().await;
            });
        }
    }

    pub fn state(&self) -> SaverState {
        SaverState {
            available: self.bundled.as_deref().is_some_and(is_bundle),
            installed: cfg!(target_os = "macos") && is_bundle(&self.installed),
        }
    }

    /// Скопировать заставку в `~/Library/Screen Savers` (поверх прежней) и открыть настройки заставки.
    pub fn install(&self) -> Result<SaverState> {
        #[cfg(target_os = "macos")]
        {
            self.copy()?;
            log::info!("screensaver installed to {}", self.installed.display());
            let _ = crate::open(
                "x-apple.systempreferences:com.apple.ScreenSaver-Settings.extension".as_ref(),
            );
        }
        Ok(self.state())
    }

    #[cfg(target_os = "macos")]
    fn copy(&self) -> Result<()> {
        let bundled = self.bundled.as_ref().filter(|b| is_bundle(b));
        let bundled = bundled.ok_or_else(|| Error::invalid("в этой сборке нет заставки"))?;
        if let Some(dir) = self.installed.parent() {
            std::fs::create_dir_all(dir).map_err(Error::internal)?;
        }
        if self.installed.exists() {
            std::fs::remove_dir_all(&self.installed).map_err(Error::internal)?;
        }
        // ditto сохраняет подпись и атрибуты пакета
        let status = std::process::Command::new("/usr/bin/ditto")
            .args([bundled, &self.installed])
            .status()
            .map_err(Error::internal)?;
        let failed = || Error::invalid("не удалось скопировать заставку");
        status.success().then_some(()).ok_or_else(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_json_is_shared_with_swift() {
        let n = NowJson {
            playing: true,
            title: "LOVESONGS".into(),
            artist: "дора".into(),
            artwork_url: Some("https://wave.daly.rest/api/images/albums/1/500.jpg".into()),
        };
        assert_eq!(
            serde_json::to_value(&n).unwrap(),
            serde_json::json!({
                "playing": true,
                "title": "LOVESONGS",
                "artist": "дора",
                "artworkUrl": "https://wave.daly.rest/api/images/albums/1/500.jpg",
            })
        );
        assert_eq!(
            serde_json::to_value(NowJson::default()).unwrap(),
            serde_json::json!({ "playing": false, "title": "", "artist": "" })
        );
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn answers_only_what_plays() {
        use dalywave_audio::TrackSpec;
        let saver = std::sync::Arc::new(Saver::new(None));
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(saver.clone().listen(listener));
        let get = async |path: &str| {
            let r = reqwest::get(format!("{url}{path}")).await.unwrap();
            (
                r.status().as_u16(),
                r.json::<serde_json::Value>().await.unwrap(),
            )
        };
        let silent = serde_json::json!({ "playing": false, "title": "", "artist": "" });
        assert_eq!(get("/now-playing").await, (200, silent.clone()));
        assert_eq!(get("/etc/passwd").await, (404, serde_json::json!({})));

        saver.on_audio(&Event::TrackChanged {
            index: 0,
            reason: dalywave_audio::ChangeReason::User,
            track: TrackSpec {
                title: "LOVESONGS".into(),
                artist: "дора".into(),
                artwork_url: Some("https://example.test/1.jpg".into()),
                ..TrackSpec::url("1", "")
            },
        });
        saver.on_audio(&Event::State(PlaybackState::Playing));
        saver.on_audio(&Event::State(PlaybackState::Loading));
        let now = get("/now-playing").await.1;
        assert_eq!(now["playing"], true, "загрузка — не пауза");
        assert_eq!(now["artworkUrl"], "https://example.test/1.jpg");
        saver.on_audio(&Event::State(PlaybackState::Idle));
        assert_eq!(get("/now-playing").await.1, silent);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn installs_over_the_old_one() {
        let dir = tempfile::tempdir().unwrap();
        let plist = "Contents/Info.plist";
        let mut saver = Saver::new(Some(dir.path().join(SAVER)));
        saver.installed = dir.path().join("Screen Savers").join(SAVER);
        assert_eq!(saver.copy().unwrap_err().code, "invalid");
        for (root, text) in [
            (dir.path().join(SAVER), "новая"),
            (saver.installed.clone(), "старая"),
        ] {
            std::fs::create_dir_all(root.join("Contents")).unwrap();
            std::fs::write(root.join(plist), text).unwrap();
        }
        std::fs::write(saver.installed.join("лишнее"), "").unwrap();
        saver.copy().unwrap();
        assert_eq!(
            std::fs::read_to_string(saver.installed.join(plist)).unwrap(),
            "новая"
        );
        assert!(!saver.installed.join("лишнее").exists());
        let state = serde_json::to_value(saver.state()).unwrap();
        assert_eq!(
            state,
            serde_json::json!({ "available": true, "installed": true })
        );
    }
}
