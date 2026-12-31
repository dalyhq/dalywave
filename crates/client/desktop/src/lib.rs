//! Службы, которые есть только у приложений для компьютеров (macOS и Windows): загрузчик музыки,
//! обучение сети вкуса, статус в Discord, обновления и ответ заставке. Договор для экранов —
//! docs/native/desktop.md.
//!
//! Крейт не знает о ядре: `dalywave-app` даёт ему [`Core`] и зовёт [`Services::call`]. Служба, для
//! которой хозяин не передал путь, не запускается и отвечает кодом `unsupported`.
#![cfg(any(target_os = "macos", target_os = "windows"))]

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use dalywave_audio::Event;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use tokio::runtime::Handle;

mod discord;
mod downloader;
mod home;
mod install;
mod keys;
mod process;
mod screensaver;
#[cfg(test)]
mod testkit;
mod trainer;
mod updates;

use discord::Discord;
use downloader::Downloader;
use home::Home;
use screensaver::Saver;
use trainer::Trainer;
use updates::Updates;

const PRODUCTION_SERVER: &str = "https://wave.daly.rest";

/// Ключ `desktop` в конфиге ядра. Всё необязательно.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// Программа `dalywave-fetcher`; рядом с ней — deno, ffmpeg, ffprobe и fpcalc.
    pub fetcher_path: Option<PathBuf>,
    /// Папка `bgutil-server`; нет — там, где её держит пакет приложения.
    pub pot_dir: Option<PathBuf>,
    /// Данные и журнал загрузчика; нет — папки прежнего приложения.
    pub fetcher_dir: Option<PathBuf>,
    pub fetcher_log: Option<PathBuf>,
    /// Что обновлять: `DalyWave.app` (macOS) или `DalyWave.exe` (Windows).
    pub app_path: Option<PathBuf>,
    /// Кэш приложения; нет — папка прежнего приложения.
    pub cache_dir: Option<PathBuf>,
    /// Сервер обновлений — для проверки на стенде.
    pub update_server: Option<String>,
    /// `DalyWave.saver` внутри приложения (macOS).
    pub saver_path: Option<PathBuf>,
    /// Папка домашнего агента, общая с DalyCinema. На Windows известна и так; на macOS это папка группы приложений,
    /// и дать её может только приложение.
    pub shared_dir: Option<PathBuf>,
    /// id приложения Discord. Не секрет: его видно в любом клиенте Discord.
    pub discord_client_id: Option<String>,
}

/// Что службам нужно от ядра.
pub trait Core: Send + Sync + 'static {
    /// Событие экранам.
    fn emit(&self, name: &str, payload: Value);
    fn server(&self) -> String;
    /// Токен устройства; `None` — вход не выполнен. Связка ключей может спросить человека — звать не из
    /// потоков tokio.
    fn token(&self, server: &str) -> std::result::Result<Option<String>, String>;
    /// Поле `settings.json`; `Null` — не задано.
    fn setting(&self, key: &str) -> Value;
    fn set_setting(&self, key: &str, value: Value);
}

/// Ошибка для экрана: по `code` — текст, `message` — для журнала, `status` — ответ сервера (0 — не дошли).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub status: u16,
    pub code: &'static str,
    pub message: String,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    fn new(status: u16, code: &'static str, message: impl std::fmt::Display) -> Self {
        Self {
            status,
            code,
            message: message.to_string(),
        }
    }
    fn invalid(message: impl std::fmt::Display) -> Self {
        Self::new(400, "invalid", message)
    }
    fn internal(message: impl std::fmt::Display) -> Self {
        Self::new(500, "internal", message)
    }
    fn update(message: impl std::fmt::Display) -> Self {
        Self::new(500, "update", format!("обновление: {message}"))
    }
    fn unsupported(message: impl std::fmt::Display) -> Self {
        Self::new(400, "unsupported", message)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Error {}

impl From<reqwest::Error> for Error {
    fn from(e: reqwest::Error) -> Self {
        Self::new(0, "network", format!("сервер недоступен: {e}"))
    }
}

/// Замок, который не ломается после паники в другом потоке.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Диск, связка ключей, чужие программы — не в потоках tokio.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(Error::internal)?
}

async fn device_token(core: &Arc<dyn Core>, server: &str) -> Result<Option<String>> {
    let (core, server) = (core.clone(), server.to_string());
    blocking(move || {
        let token = core.token(&server);
        token.map_err(|e| Error::new(500, "keychain", format!("связка ключей: {e}")))
    })
    .await
}

fn home() -> PathBuf {
    std::env::home_dir().unwrap_or_else(std::env::temp_dir)
}

/// `%LOCALAPPDATA%`
#[cfg(windows)]
fn local_data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map_or_else(|| home().join("AppData\\Local"), PathBuf::from)
}

/// Где лежит `agent.json`, если приложение не сказало само.
fn shared_dir() -> Option<PathBuf> {
    // В проверках служба не должна тронуть настоящую привязку этого компьютера
    (cfg!(windows) && !cfg!(test)).then(daly_agent::folder)?
}

/// Открыть файл, папку или раздел настроек тем, чем их открывает система.
#[cfg(target_os = "macos")]
fn open(target: &std::ffi::OsStr) -> Result<()> {
    let status = std::process::Command::new("/usr/bin/open")
        .arg(target)
        .status()
        .map_err(Error::internal)?;
    let failed = || Error::internal(format!("не открылось: {}", target.display()));
    status.success().then_some(()).ok_or_else(failed)
}

#[cfg(windows)]
fn open(target: &std::ffi::OsStr) -> Result<()> {
    install::shell_execute(target, std::ffi::OsStr::new("")).map_err(Error::internal)
}

/// Имя компьютера, как его показывает система; пусто — не узнали.
fn computer_name() -> String {
    #[cfg(target_os = "macos")]
    let name = std::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string());
    #[cfg(windows)]
    let name = std::env::var("COMPUTERNAME").ok();
    name.unwrap_or_default()
}

/// Что приложение сообщает службам при запуске.
pub struct Start {
    pub cfg: Config,
    /// Папка `settings.json` — там же `discord.json`.
    pub config_dir: PathBuf,
    pub version: String,
    pub user_agent: String,
}

pub struct Services {
    rt: Handle,
    downloader: Option<Arc<Downloader>>,
    trainer: Arc<Trainer>,
    discord: Arc<Discord>,
    updates: Option<Arc<Updates>>,
    saver: Arc<Saver>,
    home: Option<Arc<Home>>,
}

impl Services {
    pub fn start(rt: &Handle, s: Start, core: Arc<dyn Core>) -> Self {
        // Предел времени у каждого запроса свой: ответ токена — секунды, набор для обучения — минуты
        let http = reqwest::Client::builder()
            .user_agent(&s.user_agent)
            .connect_timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();
        let downloader = s.cfg.fetcher_path.as_ref().map(|program| {
            let paths = downloader::Paths::new(program, &s.cfg);
            let d = Downloader::new(core.clone(), Arc::new(keys::Keychain), http.clone(), paths);
            rt.spawn(d.clone().supervise());
            d
        });
        let trainer = Trainer::new(core.clone(), http.clone());
        rt.spawn(trainer.clone().supervise());
        let updates = s.cfg.app_path.as_ref().map(|app| {
            let source = updates::Source::new(app, &s.cfg, &s.version);
            let u = Updates::new(core.clone(), http.clone(), source, downloader.clone());
            rt.spawn(u.clone().schedule());
            u
        });
        let saver = Arc::new(Saver::new(s.cfg.saver_path.clone()));
        #[cfg(target_os = "macos")]
        if s.cfg.saver_path.is_some() {
            rt.spawn(saver.clone().serve());
        }
        let shared = s.cfg.shared_dir.clone().or_else(shared_dir);
        let home = shared.and_then(|dir| {
            let _in = rt.enter();
            Home::start(core.clone(), http.clone(), dir)
        });
        if let Some(h) = &home {
            rt.spawn(h.clone().supervise());
        }
        let discord = Discord::new(rt, core, http, &s.cfg, &s.config_dir);
        Self {
            rt: rt.clone(),
            downloader,
            trainer,
            discord,
            updates,
            saver,
            home,
        }
    }

    /// Вызов этой границы — остальное решает ядро.
    pub fn owns(name: &str) -> bool {
        let owner = name.split('.').next().unwrap_or(name);
        matches!(
            owner,
            "downloader" | "trainer" | "discord" | "updates" | "screensaver" | "home"
        )
    }

    pub async fn call(&self, name: &str, body: &Value) -> Result<Value> {
        let downloader = || {
            let none = || Error::unsupported("в этой сборке нет загрузчика");
            self.downloader.as_ref().ok_or_else(none)
        };
        let updates = || {
            let none = || Error::unsupported("эта сборка не обновляется сама");
            self.updates.as_ref().ok_or_else(none)
        };
        let home = || {
            let none = || Error::unsupported("в этой сборке нет домашнего агента");
            self.home.as_ref().ok_or_else(none)
        };
        match name {
            "home.state" => json(home()?.snapshot()),
            "home.setEnabled" => json(home()?.set_enabled(arg(body, "enabled")?).await?),
            "home.allow" => {
                let (net, this) = (arg(body, "homeNetwork")?, arg(body, "thisComputer")?);
                json(home()?.allow(net, this).await?)
            }
            "downloader.state" => json(downloader()?.snapshot()),
            "downloader.setEnabled" => json(downloader()?.set_enabled(arg(body, "enabled")?)),
            "downloader.setPaused" => json(downloader()?.set_paused(arg(body, "paused")?)),
            "downloader.recreateToken" => json(downloader()?.recreate_token()?),
            "downloader.openLog" => json(downloader()?.open_log().await?),
            "trainer.state" => json(self.trainer.snapshot()),
            "trainer.setEnabled" => json(self.trainer.set_enabled(arg(body, "enabled")?)),
            "discord.state" => json(self.discord.state()),
            "discord.setEnabled" => json(self.discord.set_enabled(arg(body, "enabled")?)?),
            "updates.state" => json(updates()?.snapshot()),
            "updates.check" => json(updates()?.check().await?),
            "updates.install" => json(updates()?.install().await?),
            "screensaver.state" => json(self.saver.state()),
            "screensaver.install" => {
                let saver = self.saver.clone();
                json(blocking(move || saver.install()).await?)
            }
            other => Err(Error::invalid(format!("нет вызова «{other}»"))),
        }
    }

    /// Вход, выход или другой сервер.
    pub fn account_changed(&self) {
        if let Some(d) = &self.downloader {
            d.changed();
        }
        self.trainer.changed();
        if let Some(h) = &self.home {
            h.changed();
        }
    }

    /// Событие движка; зовётся в его потоке, поэтому здесь ничего не ждут.
    pub fn on_audio(&self, e: &Event) {
        self.saver.on_audio(e);
        self.discord.on_audio(e);
    }

    /// Приложение закрывается: загрузчик возвращает задание серверу (до 18 с), готовое обновление
    /// ставится (macOS, до 30 с). Не из потоков tokio.
    pub fn close(&self) {
        self.rt.block_on(async {
            if let Some(d) = &self.downloader {
                d.shutdown().await;
            }
            #[cfg(target_os = "macos")]
            if let Some(u) = &self.updates {
                u.install_on_exit().await;
            }
        });
    }
}

fn arg<T: DeserializeOwned>(v: &Value, key: &str) -> Result<T> {
    serde_json::from_value(v[key].clone()).map_err(|e| Error::invalid(format!("«{key}»: {e}")))
}

fn json(v: impl Serialize) -> Result<Value> {
    serde_json::to_value(v).map_err(Error::internal)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[tokio::test]
    async fn services_without_paths_say_so() {
        let dir = tempfile::tempdir().unwrap();
        let core = testkit::Fake::new("http://127.0.0.1:1");
        let start = Start {
            cfg: Config::default(),
            config_dir: dir.path().into(),
            version: "1.0.0".into(),
            user_agent: "test".into(),
        };
        let s = Services::start(&Handle::current(), start, core);
        for name in ["downloader.state", "updates.check", "home.state"] {
            let e = s.call(name, &Value::Null).await.unwrap_err();
            assert_eq!(e.code, "unsupported", "{name}");
        }
        let discord = s.call("discord.state", &Value::Null).await.unwrap();
        assert_eq!(
            discord,
            json!({ "available": false, "enabled": true, "connected": false })
        );
        let off = json!({ "enabled": false });
        assert_eq!(
            s.call("discord.setEnabled", &off).await.unwrap()["enabled"],
            false
        );
        let stored = std::fs::read_to_string(dir.path().join("discord.json")).unwrap();
        assert!(stored.contains("\"enabled\": false"));
        let saver = s.call("screensaver.state", &Value::Null).await.unwrap();
        assert_eq!(saver["available"], false);
        let v = s.call("trainer.setEnabled", &off).await.unwrap();
        assert_eq!((&v["enabled"], &v["phase"]), (&json!(false), &json!("off")));
        let e = s.call("trainer.setEnabled", &json!({ "enabled": 1 })).await;
        assert_eq!(e.unwrap_err().code, "invalid");
        assert!(Services::owns("updates.state") && !Services::owns("play"));
    }
}
