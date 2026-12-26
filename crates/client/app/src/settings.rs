//! Настройки на устройстве.
//!
//! - `settings.json` — файл прежнего приложения (адрес сервера, недавние, язык, тема, эквалайзер,
//!   устройство вывода, загрузчик): читается и пишется в том же виде, незнакомые поля сохраняются —
//!   можно вернуться на прежнюю версию;
//! - `player.json` — то, что раньше лежало в WebView (громкость, переход, настройки волны, id
//!   устройства…). При первом запуске приложение читает старое хранилище и отдаёт его
//!   [`Settings::import_legacy`].

use std::{path::PathBuf, sync::Mutex};

use dalywave_protocol::{
    connect::{RepeatMode, TransitionMode},
    settings::UserSettings,
    wave::WaveSettings,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use url::Url;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    lock,
};

pub const DEMO_SERVER: &str = "https://demo.wave.daly.rest";
const PRODUCTION_SERVER: &str = "https://wave.daly.rest";
/// Недавних серверов в списке — не больше стольких.
const RECENT_MAX: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentServer {
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Когда выбран последний раз, секунды Unix.
    #[serde(default)]
    pub used_at: u64,
}

/// Эквалайзер: `preset` — id пресета или `custom`, `gains` — полосы «Своего», дБ.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredEq {
    pub preset: String,
    #[serde(default)]
    pub gains: Vec<f32>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Stored {
    pub server_url: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub recent_servers: Vec<RecentServer>,
    pub locale: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio_output: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eq: Option<StoredEq>,
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// Настройки плеера и устройства.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerPrefs {
    /// Постоянный id установки для «Где играть».
    pub device_id: String,
    pub volume: f32,
    pub transition: TransitionMode,
    /// «Диджей»: от незаметного до эффектного, 0…1.
    pub expressiveness: f32,
    pub normalize: bool,
    pub shuffle: bool,
    pub smart_shuffle: bool,
    pub repeat: RepeatMode,
    pub wave: WaveSettings,
    /// Последние известные настройки слушателя с сервера — чтобы без сети фильтр был известен сразу.
    pub account: UserSettings,
    /// Старое хранилище WebView уже прочитано.
    pub legacy_done: bool,
}

impl Default for PlayerPrefs {
    fn default() -> Self {
        Self {
            device_id: format!("app-{}", Uuid::new_v4()),
            volume: 0.72,
            transition: TransitionMode::Smart,
            expressiveness: 0.6,
            normalize: true,
            shuffle: false,
            smart_shuffle: false,
            repeat: RepeatMode::Off,
            wave: WaveSettings::default(),
            account: UserSettings::default(),
            legacy_done: false,
        }
    }
}

pub struct Settings {
    path: PathBuf,
    prefs_path: PathBuf,
    default_server: Option<String>,
    signed_in_before: bool,
    stored: Mutex<Stored>,
    prefs: Mutex<PlayerPrefs>,
}

fn read<T: for<'a> Deserialize<'a>>(path: &PathBuf) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Записать файл целиком: через соседний, чтобы обрыв не оставил половину.
pub(crate) fn write_json(path: &PathBuf, v: &impl Serialize) {
    let save = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(v)?)?;
        std::fs::rename(&tmp, path)
    };
    if let Err(e) = save() {
        log::warn!("could not save {}: {e}", path.display());
    }
}

impl Settings {
    pub fn load(cfg: &crate::config::Config) -> Self {
        let path = cfg.config_dir.join("settings.json");
        let prefs_path = cfg.config_dir.join("player.json");
        let signed_in_before = read::<Map<String, Value>>(&cfg.data_dir.join("sessions.json"))
            .is_some_and(|m| !m.is_empty());
        let stored = read(&path).unwrap_or_default();
        let known: Option<PlayerPrefs> = read(&prefs_path);
        let fresh = known.is_none();
        let prefs = known.unwrap_or_default();
        if fresh {
            // id устройства должен быть одним и тем же с первого запуска
            write_json(&prefs_path, &prefs);
        }
        Self {
            path,
            prefs_path,
            default_server: cfg
                .default_server
                .as_deref()
                .and_then(|u| normalize_server_url(u).ok()),
            signed_in_before,
            stored: Mutex::new(stored),
            prefs: Mutex::new(prefs),
        }
    }

    pub fn stored(&self) -> Stored {
        lock(&self.stored).clone()
    }

    pub fn update(&self, f: impl FnOnce(&mut Stored)) {
        let mut s = lock(&self.stored);
        f(&mut s);
        write_json(&self.path, &*s);
    }

    pub fn prefs(&self) -> PlayerPrefs {
        lock(&self.prefs).clone()
    }

    /// Изменить настройки плеера; файл пишется, только если что-то поменялось.
    pub fn set_prefs(&self, f: impl FnOnce(&mut PlayerPrefs)) {
        let mut p = lock(&self.prefs);
        let before = p.clone();
        f(&mut p);
        if *p != before {
            write_json(&self.prefs_path, &*p);
        }
    }

    pub fn server_url(&self) -> String {
        lock(&self.stored)
            .server_url
            .clone()
            .or_else(|| self.default_server.clone())
            .unwrap_or_else(|| PRODUCTION_SERVER.into())
    }

    /// Сервер выбран: сборка с адресом, адрес сохранён или на устройстве уже входили. Прежнее приложение могло не
    /// сохранить профиль, поэтому знак входа — и ключ устройства (`has_token`).
    pub fn server_chosen(&self, has_token: bool) -> bool {
        has_token
            || self.default_server.is_some()
            || self.signed_in_before
            || lock(&self.stored).server_url.is_some()
    }

    /// `None` — вернуть адрес по умолчанию. `name` — название из `/api/config` для недавних.
    pub fn set_server_url(&self, url: Option<&str>, name: Option<&str>) -> AppResult<String> {
        let url = url.map(normalize_server_url).transpose()?;
        let current = url
            .clone()
            .or_else(|| self.default_server.clone())
            .unwrap_or_else(|| PRODUCTION_SERVER.into());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.update(|s| {
            remember_recent(&mut s.recent_servers, &current, name, now);
            s.server_url = url;
        });
        Ok(current)
    }

    /// Хранилище WebView прежнего приложения: ключи `dw.*` со значениями строкой, как в localStorage.
    /// Возвращает неотправленные прослушивания (`dw.events.v1`), если они там были.
    pub fn import_legacy(&self, items: &Map<String, Value>) -> Option<Value> {
        if self.prefs().legacy_done {
            return None;
        }
        // Строки лежат как есть, остальное — JSON
        let get = |k: &str| -> Option<Value> {
            let raw = items.get(k)?.as_str()?;
            Some(serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.into())))
        };
        fn take<T: for<'a> Deserialize<'a>>(v: Option<Value>, into: &mut T) {
            if let Some(x) = v.and_then(|v| serde_json::from_value(v).ok()) {
                *into = x;
            }
        }
        self.set_prefs(|p| {
            take(get("dw.connect.device"), &mut p.device_id);
            take(get("dw.volume"), &mut p.volume);
            take(get("dw.transition"), &mut p.transition);
            take(get("dw.expressiveness"), &mut p.expressiveness);
            take(get("dw.normalize"), &mut p.normalize);
            take(get("dw.shuffle"), &mut p.shuffle);
            take(get("dw.smartShuffle"), &mut p.smart_shuffle);
            take(get("dw.repeat"), &mut p.repeat);
            take(get("dw.wave"), &mut p.wave);
            take(get("dw.accountSettings"), &mut p.account);
            p.volume = p.volume.clamp(0.0, 1.0);
            p.legacy_done = true;
        });
        if lock(&self.stored).eq.is_none()
            && let Some(eq) = get("dw.eq").and_then(|v| serde_json::from_value::<StoredEq>(v).ok())
            && eq.preset != "off"
        {
            self.update(|s| s.eq = Some(eq));
        }
        get("dw.events.v1")
    }
}

/// Поднять сервер в начало недавних; название — новое, если пришло, иначе прежнее.
fn remember_recent(list: &mut Vec<RecentServer>, url: &str, name: Option<&str>, now: u64) {
    let old = list
        .iter()
        .find(|s| s.url == url)
        .and_then(|s| s.name.clone());
    list.retain(|s| s.url != url);
    let name = name
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map(|n| n.chars().take(80).collect())
        .or(old);
    list.insert(
        0,
        RecentServer {
            url: url.into(),
            name,
            used_at: now,
        },
    );
    list.truncate(RECENT_MAX);
}

/// Адрес сервера без пути и завершающего «/». Простой http — только для своей машины: по нему уходит
/// токен устройства.
pub fn normalize_server_url(raw: &str) -> AppResult<String> {
    let bad = || AppError::invalid(format!("не адрес сервера: «{raw}»"));
    let trimmed = raw.trim();
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let url = Url::parse(&with_scheme).map_err(|_| bad())?;
    let host = url.host_str().ok_or_else(bad)?;
    let local = matches!(host, "localhost" | "127.0.0.1" | "[::1]");
    let scheme_ok = url.scheme() == "https" || (url.scheme() == "http" && local);
    if !scheme_ok
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "" | "/")
    {
        return Err(bad());
    }
    Ok(url.origin().ascii_serialization())
}

#[cfg(test)]
pub(crate) fn test_config(dir: &std::path::Path) -> crate::config::Config {
    serde_json::from_value(serde_json::json!({
        "dataDir": dir, "configDir": dir, "platform": "ios", "kind": "phone",
        "version": "1.0.0", "deviceName": "iPhone", "silent": true,
        "defaultServer": "https://wave.example",
        "strings": { "wave": "Моя волна", "suggested": "Подобрано", "appName": "DalyWave" }
    }))
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn server_urls() {
        assert_eq!(
            normalize_server_url("https://wave.daly.rest/").unwrap(),
            "https://wave.daly.rest"
        );
        assert_eq!(
            normalize_server_url("demo.wave.daly.rest").unwrap(),
            "https://demo.wave.daly.rest"
        );
        assert_eq!(
            normalize_server_url(" http://localhost:3400 ").unwrap(),
            "http://localhost:3400"
        );
        for bad in [
            "http://wave.daly.rest",
            "https://wave.daly.rest/api",
            "https://user@wave.daly.rest",
            "wave daly rest",
        ] {
            assert!(normalize_server_url(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_kept_token_means_the_server_is_chosen() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = test_config(dir.path());
        cfg.default_server = None;
        let s = Settings::load(&cfg);
        assert!(!s.server_chosen(false), "новое устройство — спросить адрес");
        assert!(
            s.server_chosen(true),
            "вход прежнего приложения без профиля"
        );
    }

    #[test]
    fn old_settings_file_is_kept_whole() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path());
        std::fs::write(
            dir.path().join("settings.json"),
            r#"{"serverUrl":"https://a.example","locale":"uk","theme":"light","downloaderPaused":true,
               "eq":{"preset":"vocal","gains":[]}}"#,
        )
        .unwrap();
        let s = Settings::load(&cfg);
        assert_eq!(s.server_url(), "https://a.example");
        assert_eq!(s.stored().eq.unwrap().preset, "vocal");
        s.set_server_url(Some("https://b.example"), Some("Дом"))
            .unwrap();
        let saved: Value =
            serde_json::from_slice(&std::fs::read(dir.path().join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(saved["theme"], "light", "чужие поля не теряются");
        assert_eq!(saved["downloaderPaused"], true);
        assert_eq!(saved["recentServers"][0]["name"], "Дом");
    }

    #[test]
    fn legacy_storage_is_imported_once() {
        let dir = tempfile::tempdir().unwrap();
        let s = Settings::load(&test_config(dir.path()));
        let items = json!({
            "dw.connect.device": "app-old", "dw.volume": "0.4", "dw.transition": "dj",
            "dw.shuffle": "true", "dw.repeat": "all",
            "dw.wave": r#"{"mood":"calm","activity":"any","character":"new","language":"any"}"#,
            "dw.eq": r#"{"preset":"custom","gains":[1,2,3]}"#,
            "dw.events.v1": r#"{"plays":[{"x":1}],"feedback":[]}"#
        });
        let events = s.import_legacy(items.as_object().unwrap()).unwrap();
        assert_eq!(events["plays"][0]["x"], 1);
        let p = s.prefs();
        assert_eq!(p.device_id, "app-old");
        assert_eq!(p.volume, 0.4);
        assert_eq!(p.transition, TransitionMode::Dj);
        assert_eq!(p.repeat, RepeatMode::All);
        assert!(p.shuffle && p.legacy_done);
        assert_eq!(p.wave.mood.as_str(), "calm");
        assert_eq!(s.stored().eq.unwrap().gains, vec![1.0, 2.0, 3.0]);
        let again = json!({ "dw.volume": "1" });
        assert!(s.import_legacy(again.as_object().unwrap()).is_none());
        assert_eq!(Settings::load(&test_config(dir.path())).prefs(), p);
    }
}
