//! Заглушки проверок: ядро в памяти, токены в памяти, сервер на 127.0.0.1.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use serde_json::Value;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

use crate::{Core, Result, keys::Tokens, lock};

#[derive(Default)]
pub struct Fake {
    pub url: String,
    pub device: Mutex<Option<String>>,
    pub settings: Mutex<HashMap<String, Value>>,
    pub events: Mutex<Vec<(String, Value)>>,
    /// Токены загрузчика — вместо связки ключей.
    pub tokens: Mutex<HashMap<String, String>>,
}

#[cfg_attr(windows, allow(dead_code))]
impl Fake {
    pub fn new(url: &str) -> Arc<Self> {
        Arc::new(Self {
            url: url.into(),
            device: Mutex::new(Some("устройство".into())),
            ..Self::default()
        })
    }

    pub fn named(&self, name: &str) -> Vec<Value> {
        let events = lock(&self.events);
        let named = events.iter().filter(|e| e.0 == name);
        named.map(|e| e.1.clone()).collect()
    }

    /// Дождаться события, про которое `f` скажет «да».
    pub async fn wait(&self, name: &str, f: impl Fn(&Value) -> bool) -> Value {
        let started = Instant::now();
        loop {
            let events = self.named(name);
            if let Some(v) = events.iter().find(|v| f(v)) {
                return v.clone();
            }
            assert!(
                started.elapsed() < Duration::from_secs(20),
                "не дождались {name}: {events:#?}"
            );
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }
}

impl Core for Fake {
    fn emit(&self, name: &str, payload: Value) {
        lock(&self.events).push((name.into(), payload));
    }
    fn server(&self) -> String {
        self.url.clone()
    }
    fn token(&self, _server: &str) -> std::result::Result<Option<String>, String> {
        Ok(lock(&self.device).clone())
    }
    fn setting(&self, key: &str) -> Value {
        lock(&self.settings).get(key).cloned().unwrap_or_default()
    }
    fn set_setting(&self, key: &str, value: Value) {
        lock(&self.settings).insert(key.into(), value);
    }
}

impl Tokens for Fake {
    fn load(&self, server: &str) -> Result<Option<String>> {
        Ok(lock(&self.tokens).get(server).cloned())
    }
    fn store(&self, server: &str, token: &str) -> Result<()> {
        lock(&self.tokens).insert(server.into(), token.into());
        Ok(())
    }
    fn delete(&self, server: &str) -> Result<()> {
        lock(&self.tokens).remove(server);
        Ok(())
    }
}

type Answer = (u16, Vec<u8>);

/// Сервер: `f("GET /path", заголовки, тело)` → код и ответ. Вернёт адрес.
pub async fn serve(f: impl Fn(&str, &str, &[u8]) -> Answer + Send + Sync + 'static) -> String {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let f = Arc::new(f);
    tokio::spawn(async move {
        loop {
            let (mut s, _) = listener.accept().await.unwrap();
            let f = f.clone();
            tokio::spawn(async move {
                let mut buf = vec![];
                let split = |b: &[u8]| b.windows(4).position(|w| w == b"\r\n\r\n");
                let at = loop {
                    if s.read_buf(&mut buf).await.unwrap_or(0) == 0 {
                        return;
                    }
                    if let Some(at) = split(&buf) {
                        break at;
                    }
                };
                let head = String::from_utf8_lossy(&buf[..at]).to_string();
                let len = head.lines().find_map(|l| {
                    let l = l.to_lowercase();
                    l.strip_prefix("content-length:")
                        .and_then(|v| v.trim().parse::<usize>().ok())
                });
                while buf.len() < at + 4 + len.unwrap_or(0) {
                    if s.read_buf(&mut buf).await.unwrap_or(0) == 0 {
                        return;
                    }
                }
                let line = head.lines().next().unwrap_or("");
                let line = line.rsplit_once(' ').map_or(line, |l| l.0);
                let (status, body) = f(line, &head, &buf[at + 4..]);
                let head = format!(
                    "HTTP/1.1 {status} x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = s.write_all(head.as_bytes()).await;
                let _ = s.write_all(&body).await;
                let _ = s.shutdown().await;
            });
        }
    });
    url
}
