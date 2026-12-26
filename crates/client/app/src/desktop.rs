//! Ядро глазами служб компьютера (crates/client/desktop): события, токен устройства, настройки.

use std::sync::{Arc, Mutex, Weak};

use dalywave_desktop::{Core, Error, Services, Start};
use serde_json::Value;

use crate::{client::Shared, error::AppError, lock};

/// Службы; пусто — ядро ещё не запущено или уже остановлено.
#[derive(Default)]
pub struct Desktop(Mutex<Option<Arc<Services>>>);

impl Desktop {
    pub fn start(&self, sh: &Arc<Shared>) {
        let start = Start {
            cfg: sh.cfg.desktop.clone(),
            config_dir: sh.cfg.config_dir.clone(),
            version: sh.cfg.version.clone(),
            user_agent: sh.cfg.user_agent(),
        };
        let core = Arc::new(Link(Arc::downgrade(sh)));
        *lock(&self.0) = Some(Arc::new(Services::start(&sh.rt, start, core)));
    }

    pub fn get(&self) -> Option<Arc<Services>> {
        lock(&self.0).clone()
    }

    /// Вместе со службами закрывается stdin загрузчика — по нему он и выходит, если ядро не закрыли.
    pub fn stop(&self) {
        lock(&self.0).take();
    }
}

/// Слабая ссылка: службы живут в самом `Shared`.
struct Link(Weak<Shared>);

impl Core for Link {
    fn emit(&self, name: &str, payload: Value) {
        if let Some(sh) = self.0.upgrade() {
            sh.emit(name, &payload);
        }
    }

    fn server(&self) -> String {
        self.0.upgrade().map(|sh| sh.server()).unwrap_or_default()
    }

    fn token(&self, server: &str) -> Result<Option<String>, String> {
        let sh = self.0.upgrade().ok_or("приложение закрывается")?;
        sh.net.try_token(server)
    }

    fn setting(&self, key: &str) -> Value {
        let stored = self.0.upgrade().map(|sh| sh.settings.stored());
        stored
            .and_then(|mut s| s.other.remove(key))
            .unwrap_or_default()
    }

    fn set_setting(&self, key: &str, value: Value) {
        if let Some(sh) = self.0.upgrade() {
            sh.settings.update(|s| {
                if value.is_null() {
                    s.other.remove(key);
                } else {
                    s.other.insert(key.into(), value);
                }
            });
        }
    }
}

impl From<Error> for AppError {
    fn from(e: Error) -> Self {
        Self::new(e.status, e.code, e.message)
    }
}
