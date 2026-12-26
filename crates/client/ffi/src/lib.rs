//! Граница ядра с приложениями. Всё — три действия: вызвать (`call`, ответ придёт колбэком), сообщить
//! (`signal`, без ответа) и слушать события. Данные — JSON в UTF-8.
//!
//! Вопросы к системе (`ask`):
//! - `network` → `"wifi" | "cellular" | "none" | "unknown"`; `headphones` → `bool`; `idle` → мс или `null`;
//!   `systemDownloads` → `bool`;
//! - `secret.load {server}`, `secret.store {server, token}`, `secret.delete {server}` →
//!   `{ok: токен | null}` или `{error}`;
//! - `download.start {id, url, dest, cellular}`, `download.cancel {id}`, `backup.exclude {dir}` — без ответа.
//!
//! Службы macOS и Windows (загрузчик, обновления, Discord…) — docs/native/desktop.md.

use std::sync::Arc;

use dalywave_app::{
    client::{Client, Reply},
    config::{Config, Host, NetKind, Secrets},
};
use serde_json::{Value, json};
use uuid::Uuid;

#[cfg(target_os = "android")]
mod android;
mod c;

/// Приложение по ту сторону границы.
trait Platform: Send + Sync + 'static {
    fn event(&self, name: &str, json: &[u8]);
    fn reply(&self, id: u64, ok: bool, json: &[u8]);
    fn ask(&self, what: &str, json: &[u8]) -> Option<Vec<u8>>;
}

struct Bridge(Arc<dyn Platform>);

impl Bridge {
    fn ask(&self, what: &str, arg: &Value) -> Option<Value> {
        let reply = self.0.ask(what, arg.to_string().as_bytes())?;
        serde_json::from_slice(&reply).ok()
    }

    fn secret(&self, what: &str, arg: &Value) -> Result<Option<String>, String> {
        let r = self.ask(what, arg).ok_or("хранилище ключей не ответило")?;
        match r["error"].as_str() {
            Some(e) => Err(e.into()),
            None => Ok(r["ok"].as_str().map(String::from)),
        }
    }
}

impl Host for Bridge {
    fn event(&self, name: &str, json: &str) {
        self.0.event(name, json.as_bytes());
    }
    fn network(&self) -> Option<NetKind> {
        serde_json::from_value(self.ask("network", &Value::Null)?).ok()
    }
    fn headphones(&self) -> bool {
        self.ask("headphones", &Value::Null) == Some(Value::Bool(true))
    }
    fn idle_ms(&self) -> Option<u64> {
        self.ask("idle", &Value::Null)?.as_u64()
    }
    fn system_downloads(&self) -> bool {
        self.ask("systemDownloads", &Value::Null) == Some(Value::Bool(true))
    }
    fn start_download(&self, id: Uuid, url: &str, dest: &std::path::Path, cellular: bool) {
        self.ask(
            "download.start",
            &json!({ "id": id, "url": url, "dest": dest, "cellular": cellular }),
        );
    }
    fn cancel_download(&self, id: Uuid) {
        self.ask("download.cancel", &json!({ "id": id }));
    }
    fn exclude_from_backup(&self, dir: &std::path::Path) {
        self.ask("backup.exclude", &json!({ "dir": dir }));
    }
}

impl Secrets for Bridge {
    fn load(&self, server: &str) -> Result<Option<String>, String> {
        self.secret("secret.load", &json!({ "server": server }))
    }
    fn store(&self, server: &str, token: &str) -> Result<(), String> {
        let arg = json!({ "server": server, "token": token });
        self.secret("secret.store", &arg).map(|_| ())
    }
    fn delete(&self, server: &str) -> Result<(), String> {
        self.secret("secret.delete", &json!({ "server": server }))
            .map(|_| ())
    }
}

/// Журнал ядра — тоже событием: его пишет приложение, каждое в свой системный журнал.
struct Journal(Arc<dyn Platform>);

impl log::Log for Journal {
    fn enabled(&self, m: &log::Metadata<'_>) -> bool {
        // Чужие крейты — только предупреждения
        m.target().starts_with("dalywave") || m.level() <= log::Level::Warn
    }
    fn log(&self, r: &log::Record<'_>) {
        if self.enabled(r.metadata()) {
            dalywave_app::journal::write(
                &r.level().as_str().to_lowercase(),
                r.target(),
                &r.args().to_string(),
            );
            let line = json!({
                "level": r.level().as_str().to_lowercase(),
                "target": r.target(),
                "message": r.args().to_string(),
            });
            self.0.event("log", line.to_string().as_bytes());
        }
    }
    fn flush(&self) {}
}

struct Core {
    client: Client,
    platform: Arc<dyn Platform>,
}

impl Core {
    fn start(config: &[u8], platform: Arc<dyn Platform>) -> Option<Self> {
        if log::set_boxed_logger(Box::new(Journal(platform.clone()))).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
            // Паника в задаче иначе не видна: экран просто ждёт ответа, которого не будет
            let old = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |p| {
                log::error!("паника: {p}");
                old(p);
            }));
        }
        let bridge = Arc::new(Bridge(platform.clone()));
        let started = serde_json::from_slice::<Config>(config)
            .map_err(dalywave_app::error::AppError::invalid)
            .and_then(|cfg| Client::start(cfg, bridge.clone(), bridge));
        match started {
            Ok(client) => Some(Self { client, platform }),
            Err(e) => {
                platform.event("fatal", &serde_json::to_vec(&e).unwrap_or_default());
                None
            }
        }
    }

    fn call(&self, id: u64, name: &str, body: &[u8]) {
        let p = self.platform.clone();
        let reply = move |r: Reply| match r {
            Ok(b) if b.is_empty() => p.reply(id, true, b"null"),
            Ok(b) => p.reply(id, true, &b),
            Err(e) => p.reply(id, false, &serde_json::to_vec(&e).unwrap_or_default()),
        };
        match parse(body) {
            Ok(v) => self.client.call(name, v, reply),
            Err(e) => reply(Err(e.into())),
        }
    }

    fn signal(&self, name: &str, body: &[u8]) {
        let v = parse(body).unwrap_or_default();
        let on = v.as_bool().unwrap_or(false);
        match name {
            "visible" => self.client.set_visible(on),
            "network" => self.client.network_changed(),
            "touched" => self.client.touched(),
            "act" => self.client.act(v.as_u64().unwrap_or(0)),
            "download" => self.client.system_download(v),
            "route" => self.client.route_changed(),
            "reopen" => self.client.reopen_output(),
            "duck" => self.client.duck(on),
            "levels" => self.client.set_levels(on),
            other => log::warn!("нет сообщения «{other}»"),
        }
    }
}

fn parse(body: &[u8]) -> serde_json::Result<Value> {
    if body.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(body)
}
