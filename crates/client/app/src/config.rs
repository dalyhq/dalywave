//! Что приложение сообщает ядру при запуске и что ядро просит у него.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

use dalywave_protocol::{auth::Platform, connect::ConnectKind};
use serde::Deserialize;
use uuid::Uuid;

/// Сеть, как её видит устройство.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NetKind {
    Wifi,
    Cellular,
    None,
    Unknown,
}

impl NetKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Wifi => "wifi",
            Self::Cellular => "cellular",
            Self::None => "none",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    /// Папка данных прежнего приложения (`rest.daly.wave`): база, загрузки и вход лежат там же.
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    /// Где лежит журнал приложения; нет — `logs` рядом с данными.
    #[serde(default)]
    pub log_dir: Option<PathBuf>,
    pub platform: Platform,
    pub kind: ConnectKind,
    pub version: String,
    /// Имя устройства для списка сессий: «iPhone 17 Pro», «MacBook Pro — Захар».
    pub device_name: String,
    /// Сервер, выбранный при сборке; нет — первый запуск начинается с экрана «Адрес сервера».
    #[serde(default)]
    pub default_server: Option<String>,
    /// Другой демо-сервер — для проверки входа на стенде.
    pub demo_server: Option<String>,
    /// Подписи ядра на языке приложения: `wave`, `suggested`, `appName`.
    #[serde(default)]
    pub strings: HashMap<String, String>,
    #[serde(default)]
    pub locale: Option<String>,
    /// Хранилище WebView прежнего приложения (`dw.*`) — нужно один раз, при первом запуске.
    #[serde(default)]
    pub legacy: serde_json::Map<String, serde_json::Value>,
    /// Звук в память вместо устройства — для проверок без колонок.
    #[serde(default)]
    pub silent: bool,
    /// Множитель громкости для проверок: 0 — движок работает, но без звука.
    #[serde(default)]
    pub volume_cap: Option<f32>,
    /// Пути служб компьютера — docs/native/desktop.md.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    #[serde(default)]
    pub desktop: dalywave_desktop::Config,
}

impl Config {
    pub fn mobile(&self) -> bool {
        matches!(
            self.platform,
            Platform::Ios | Platform::Ipados | Platform::Android
        )
    }

    pub fn user_agent(&self) -> String {
        format!("DalyWave/{} ({})", self.version, self.platform.as_str())
    }
}

/// Приложение: события ядра и то, что знает только система.
pub trait Host: Send + Sync + 'static {
    /// Событие для экранов: имя и JSON. Вызывается из потоков ядра.
    fn event(&self, name: &str, json: &str);
    /// Какая сейчас сеть; `None` — ядро узнаёт само.
    fn network(&self) -> Option<NetKind> {
        None
    }
    /// Звук идёт в наушники (для «Где играть»).
    fn headphones(&self) -> bool {
        false
    }
    /// Сколько миллисекунд не трогали весь компьютер; `None` — система этого не говорит.
    fn idle_ms(&self) -> Option<u64> {
        None
    }
    /// Файлы качает сама система, пока приложение усыплено (iPhone, iPad): ядро отдаёт ей ссылки, ответы
    /// приходят через `Offline::system_download`. `false` — ядро качает само.
    fn system_downloads(&self) -> bool {
        false
    }
    fn start_download(&self, _id: Uuid, _url: &str, _dest: &Path, _cellular: bool) {}
    fn cancel_download(&self, _id: Uuid) {}
    /// Папку не класть в резервную копию: это кэш, его можно скачать заново.
    fn exclude_from_backup(&self, _dir: &Path) {}
}

/// Хранилище токенов: связка ключей, диспетчер учётных данных, Android Keystore.
pub trait Secrets: Send + Sync + 'static {
    fn load(&self, server: &str) -> Result<Option<String>, String>;
    fn store(&self, server: &str, token: &str) -> Result<(), String>;
    fn delete(&self, server: &str) -> Result<(), String>;
}

/// Токены в памяти — для проверок.
#[derive(Default)]
pub struct MemorySecrets(std::sync::Mutex<HashMap<String, String>>);

impl MemorySecrets {
    pub fn with(server: &str, token: &str) -> Arc<Self> {
        let s = Self::default();
        let _ = s.store(server, token);
        Arc::new(s)
    }
}

impl Secrets for MemorySecrets {
    fn load(&self, server: &str) -> Result<Option<String>, String> {
        Ok(crate::lock(&self.0).get(server).cloned())
    }
    fn store(&self, server: &str, token: &str) -> Result<(), String> {
        crate::lock(&self.0).insert(server.into(), token.into());
        Ok(())
    }
    fn delete(&self, server: &str) -> Result<(), String> {
        crate::lock(&self.0).remove(server);
        Ok(())
    }
}
