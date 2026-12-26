//! Ядро целиком: настоящие движок (звук в память), база и загрузки против поддельного сервера.

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};

use dalywave_app::{
    client::{Client, Reply},
    config::{Host, MemorySecrets},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use uuid::Uuid;

#[derive(Default)]
struct Server {
    /// Тон на 3 секунды — им звучит каждый трек.
    wav: Vec<u8>,
    seen: Mutex<Vec<(String, Value)>>,
    down: std::sync::atomic::AtomicBool,
    url: Mutex<String>,
}

fn id(n: u8) -> Uuid {
    Uuid::from_bytes([n; 16])
}

fn track(n: u8) -> Value {
    json!({
        "id": id(n), "deezerId": null, "title": format!("Трек {n}"), "version": "", "durationMs": 3000,
        "explicit": false, "discNumber": 1, "trackPosition": 1, "artists": [], "album": null,
        "recordingId": null, "isrc": null, "audioStatus": "ready", "liked": false,
    })
}

impl Server {
    fn answer(&self, line: &str, body: &[u8]) -> (u16, Vec<u8>) {
        let (path, _) = line.split_once('?').unwrap_or((line, ""));
        let base = self.url.lock().unwrap().clone();
        let n = path.split('/').nth(3).and_then(|s| s.parse::<Uuid>().ok());
        let reply = if path.ends_with("/stream") {
            json!({
                "status": "ready", "url": format!("/audio/{}.wav", n.unwrap()),
                "expiresAt": "2099-01-01T00:00:00Z", "fileId": id(9), "codec": "pcm", "container": "wav",
                "mimeType": "audio/wav", "bitrateKbps": 768, "durationMs": 3000, "loudnessLufs": -14.0,
                "truePeakDb": -3.0, "waveform": vec![500; 512], "quality": "high", "lossless": true,
            })
        } else if path.starts_with("GET /audio/") {
            return (200, self.wav.clone());
        } else {
            match path {
                "POST /api/devices/current/files" => {
                    let ids: Vec<Uuid> = serde_json::from_value(
                        serde_json::from_slice::<Value>(body).unwrap()["trackIds"].clone(),
                    )
                    .unwrap();
                    let items: Vec<Value> = ids
                        .iter()
                        .map(|t| {
                            json!({
                                "trackId": t, "recordingId": id(8), "fileId": id(9),
                                "url": format!("{base}/audio/{t}.wav"), "expiresAt": "2099-01-01T00:00:00Z",
                                "sizeBytes": self.wav.len(), "sha256": hex(&Sha256::digest(&self.wav)),
                                "codec": "pcm", "container": "wav", "mimeType": "audio/wav", "durationMs": 3000,
                                "loudnessLufs": -14.0, "truePeakDb": -3.0, "waveform": vec![500; 512],
                            })
                        })
                        .collect();
                    json!({ "items": items, "pending": [] })
                }
                "GET /api/sync" => json!({
                    "cursor": "5", "hasMore": false, "artists": [], "albums": [],
                    "tracks": [{
                        "id": id(1), "rev": 1, "deezerId": null, "title": "Трек 1", "version": "",
                        "albumId": null, "discNumber": 1, "trackPosition": 1, "durationMs": 3000,
                        "explicit": false, "isrc": null, "recordingId": id(8), "artists": [],
                    }],
                    "recordings": [{
                        "id": id(8), "rev": 1, "isrc": null, "durationMs": 3000,
                        "audioStatus": "ready", "primaryFileId": id(9),
                    }],
                    "likedTracks": [], "savedAlbums": [], "followedArtists": [], "blockedItems": [],
                    "playlists": [], "playlistItems": [], "deviceDownloads": [], "tombstones": [],
                }),
                "POST /api/devices/current/downloads" => json!({
                    "id": id(7), "kind": "track", "refId": id(1), "createdAt": "2026-11-11T10:00:00Z",
                    "tracksReady": 1, "tracksTotal": 1,
                }),
                "GET /api/config" => {
                    json!({ "app": "dalywave", "name": "Проверка", "version": "1" })
                }
                "GET /api/healthz" => json!({}),
                "DELETE /api/auth/me" => json!({}),
                "POST /api/events" => json!({ "accepted": 1, "duplicates": 0, "rejected": [] }),
                _ => return (404, b"{}".to_vec()),
            }
        };
        (200, serde_json::to_vec(&reply).unwrap())
    }

    async fn run(self: Arc<Self>, listener: TcpListener) {
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            if self.down.load(std::sync::atomic::Ordering::Relaxed) {
                continue;
            }
            let me = self.clone();
            tokio::spawn(async move {
                let mut buf = vec![];
                let mut chunk = [0u8; 8192];
                let (head, len) = loop {
                    let n = s.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    buf.extend(&chunk[..n]);
                    if let Some(at) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                        let head = String::from_utf8_lossy(&buf[..at]).to_string();
                        let len = head
                            .lines()
                            .find_map(|l| {
                                l.to_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse::<usize>().unwrap())
                            })
                            .unwrap_or(0);
                        while buf.len() < at + 4 + len {
                            let n = s.read(&mut chunk).await.unwrap_or(0);
                            buf.extend(&chunk[..n]);
                        }
                        break (head, at + 4);
                    }
                };
                let line: Vec<&str> = head.lines().next().unwrap().split(' ').collect();
                let line = format!("{} {}", line[0], line[1]);
                let body = &buf[len..];
                let (status, reply) = me.answer(&line, body);
                me.seen
                    .lock()
                    .unwrap()
                    .push((line, serde_json::from_slice(body).unwrap_or(Value::Null)));
                let from = head.lines().find_map(|l| {
                    l.to_lowercase()
                        .strip_prefix("range: bytes=")
                        .map(|v| v.trim_end_matches('-').parse::<usize>().unwrap_or(0))
                });
                let (status, reply, range) = match from.filter(|f| *f < reply.len()) {
                    Some(f) => (
                        206,
                        reply[f..].to_vec(),
                        format!(
                            "Content-Range: bytes {f}-{}/{}\r\n",
                            reply.len() - 1,
                            reply.len()
                        ),
                    ),
                    None => (status, reply, String::new()),
                };
                let head = format!(
                    "HTTP/1.1 {status} OK\r\nContent-Length: {}\r\n{range}Accept-Ranges: bytes\r\nConnection: close\r\n\r\n",
                    reply.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&reply).await;
            });
        }
    }

    fn requests(&self, what: &str) -> Vec<Value> {
        let seen = self.seen.lock().unwrap();
        seen.iter()
            .filter(|r| r.0.starts_with(what))
            .map(|r| r.1.clone())
            .collect()
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Default)]
struct Screen(Mutex<HashMap<String, Value>>);

impl Host for Screen {
    fn event(&self, name: &str, json: &str) {
        let v = serde_json::from_str(json).unwrap();
        self.0.lock().unwrap().insert(name.into(), v);
    }
}

struct Rig {
    client: Client,
    screen: Arc<Screen>,
    server: Arc<Server>,
    _rt: tokio::runtime::Runtime,
}

impl Rig {
    fn new(dir: &Path) -> Self {
        let wav = dir.join("tone.wav");
        let tone: Vec<f32> = (0..48_000 * 3)
            .flat_map(|i| [(i as f32 * 0.05).sin() * 0.3; 2])
            .collect();
        dalywave_audio::testkit::write_wav(&wav, 48_000, &tone).unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .unwrap();
        let listener = rt.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        let url = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let server = Arc::new(Server {
            wav: std::fs::read(wav).unwrap(),
            url: Mutex::new(url.clone()),
            ..Default::default()
        });
        rt.spawn(server.clone().run(listener));
        let cfg = serde_json::from_value(json!({
            "dataDir": dir, "configDir": dir, "platform": "macos", "kind": "laptop", "version": "1.0.0",
            "deviceName": "Мак", "silent": true, "defaultServer": url,
        }))
        .unwrap();
        let screen = Arc::new(Screen::default());
        let client = Client::start(cfg, screen.clone(), MemorySecrets::with(&url, "ключ")).unwrap();
        Self {
            client,
            screen,
            server,
            _rt: rt,
        }
    }

    fn call(&self, name: &str, body: Value) -> Result<Value, String> {
        let (tx, rx) = mpsc::channel::<Reply>();
        self.client.call(name, body, move |r| tx.send(r).unwrap());
        let r = rx
            .recv_timeout(Duration::from_secs(15))
            .expect("нет ответа");
        r.map(|b| serde_json::from_slice(&b).unwrap()).map_err(|e| {
            eprintln!("{name}: {e}");
            e.code
        })
    }

    fn wait(&self, what: &str, f: impl Fn(&Self) -> bool) {
        let until = Instant::now() + Duration::from_secs(20);
        while !f(self) {
            assert!(
                Instant::now() < until,
                "не дождались: {what}; {:?}",
                self.now()
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn event(&self, name: &str) -> Value {
        self.screen
            .0
            .lock()
            .unwrap()
            .get(name)
            .cloned()
            .unwrap_or_default()
    }

    fn now(&self) -> Value {
        self.event("player.now")
    }
}

#[test]
fn music_plays_downloads_and_plays_again_without_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let r = Rig::new(dir.path());
    let probe = r.call(
        "server.check",
        json!({ "url": r.server.url.lock().unwrap().clone() }),
    );
    assert_eq!(probe.unwrap()["name"], "Проверка");
    assert_eq!(
        r.call("server.check", json!({ "url": "http://evil.example" })),
        Err("invalid".into())
    );

    // С сервера: два трека подряд, прослушивание первого уходит на сервер
    let album = json!({ "type": "album", "id": "1", "title": "Альбом" });
    let play = json!({ "tracks": [track(1), track(2)], "context": album });
    r.call("player.playTracks", play.clone()).unwrap();
    r.wait("первый трек звучит", |r| {
        r.now()["playing"] == true && r.now()["file"]["codec"] == "pcm"
    });
    r.wait("позиция идёт", |r| {
        r.event("player.position")["positionMs"].as_u64() > Some(1000)
    });
    r.wait("второй трек", |r| {
        r.now()["current"]["track"]["title"] == "Трек 2"
    });
    r.wait("очередь кончилась", |r| {
        r.now()["playing"] == false
    });

    // Закрепили трек — файл скачался и проверен
    r.call(
        "offline.pin",
        json!({ "kind": "track", "id": id(1), "on": true }),
    )
    .unwrap();
    r.wait("файл скачан", |r| {
        let d = r.call("offline.downloads", Value::Null).unwrap();
        d[0]["state"] == "ready"
    });

    // Сервер пропал: скачанный трек играет из файла
    r.server
        .down
        .store(true, std::sync::atomic::Ordering::Relaxed);
    r.server.seen.lock().unwrap().clear();
    r.call("player.playTracks", play).unwrap();
    r.wait("трек с устройства", |r| {
        r.now()["playing"] == true && r.now()["file"]["offline"] == true
    });
    let found = r.call("api", json!({ "method": "GET", "path": "/api/home" }));
    assert_eq!(found, Err("network".into()));
    assert!(r.server.requests("GET /audio").is_empty());

    // Аккаунт удалён — скачанного на устройстве не остаётся
    r.server
        .down
        .store(false, std::sync::atomic::Ordering::Relaxed);
    r.call("api", json!({ "method": "DELETE", "path": "/api/auth/me" }))
        .unwrap();
    let left = r.call("offline.downloads", Value::Null).unwrap();
    assert_eq!(left, json!([]));
    r.client.close();
}

#[test]
fn listens_reach_the_server_when_the_app_closes() {
    let dir = tempfile::tempdir().unwrap();
    let r = Rig::new(dir.path());
    let ctx = json!({ "type": "search", "id": null, "title": "" });
    r.call(
        "player.playTracks",
        json!({ "tracks": [track(3)], "context": ctx }),
    )
    .unwrap();
    r.wait("звучит", |r| {
        r.event("player.position")["positionMs"].as_u64() > Some(1200)
    });
    r.client.close();
    let sent = r.server.requests("POST /api/events");
    let e = &sent[0]["plays"][0];
    assert_eq!(e["trackId"], json!(id(3)));
    assert!(e["playedMs"].as_u64() >= Some(1000), "{e}");
}

/// Экран заблокирован: ход времени приложению не шлём, а скачок нужен экрану блокировки —
/// иначе у новой песни остаётся время прошлой.
#[test]
fn hidden_app_hears_only_position_jumps() {
    let dir = tempfile::tempdir().unwrap();
    let r = Rig::new(dir.path());
    let position = |r: &Rig| r.event("player.position");
    let play = |n: u8| {
        let ctx = json!({ "type": "search", "id": null, "title": "" });
        r.call(
            "player.playTracks",
            json!({ "tracks": [track(n)], "context": ctx }),
        )
        .unwrap();
    };
    play(3);
    r.wait("звучит", |r| {
        position(r)["positionMs"].as_u64() > Some(1200)
    });
    r.client.set_visible(false);
    play(4);
    r.wait("новая песня с начала", |r| {
        let p = position(r);
        r.now()["current"]["track"]["title"] == "Трек 4"
            && p["moving"] == true
            && p["positionMs"].as_u64() < Some(700)
    });
    std::thread::sleep(Duration::from_millis(400));
    let started = position(&r);
    std::thread::sleep(Duration::from_millis(900));
    assert_eq!(position(&r), started, "в фоне время не идёт потоком");
    r.client.set_visible(true);
    r.wait("экран снова видит время", |r| {
        position(r)["positionMs"].as_u64() > Some(1200)
    });
    r.client.close();
}

#[test]
fn another_person_does_not_see_the_previous_library() {
    let dir = tempfile::tempdir().unwrap();
    let r = Rig::new(dir.path());
    let enter = |n: u8| {
        r.call("auth.save", json!({ "user": { "id": id(n) } }))
            .unwrap()
    };
    let lists = || r.call("api", json!({ "method": "GET", "path": "/api/playlists" }));
    enter(1);
    let pin = json!({ "kind": "track", "id": id(1), "on": true });
    r.call("offline.pin", pin).unwrap();
    r.wait("медиатека пришла", |_| lists().is_ok());

    r.server
        .down
        .store(true, std::sync::atomic::Ordering::Relaxed);
    enter(1);
    assert!(
        lists().is_ok(),
        "тот же человек остаётся при своей медиатеке"
    );
    enter(2);
    assert!(lists().is_err(), "другому чужая не видна");
    assert_eq!(
        r.call("offline.status", Value::Null).unwrap()["pins"],
        json!([])
    );
    r.client.close();
}
