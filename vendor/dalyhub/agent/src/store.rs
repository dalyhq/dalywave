//! `agent.json`: к какому Хабу привязан этот компьютер и что на нём разрешено. Файл один на все приложения Daly.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, ensure};
use dalyhub_protocol::{agent::Registered, token};
use serde::{Deserialize, Serialize};
use url::{Host, Url};
use uuid::Uuid;

const FILE: &str = "agent.json";

/// Привязка к Хабу. Без `Debug`: в ней токен.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub hub_url: String,
    pub tunnel_url: String,
    pub machine_id: Uuid,
    pub token: String,
    /// Чей это компьютер в Хабе
    #[serde(default)]
    pub sub: Option<Uuid>,
}
impl Link {
    pub fn new(r: Registered, sub: Option<Uuid>) -> Self {
        Self { hub_url: r.hub_url, tunnel_url: r.tunnel_url, machine_id: r.machine_id, token: r.token, sub }
    }
    /// Токен уходит только по шифрованному соединению. Сам себе компьютер — исключение: это разработка.
    pub(crate) fn address(&self) -> Option<Url> {
        let url: Url = self.tunnel_url.replacen("ws", "http", 1).parse().ok()?;
        let here = match url.host()? {
            Host::Domain(name) => name == "localhost",
            Host::Ipv4(ip) => ip.is_loopback(),
            Host::Ipv6(ip) => ip.is_loopback(),
        };
        let fits = url.scheme() == "https" || url.scheme() == "http" && here;
        (fits && url.username().is_empty() && url.password().is_none() && self.token.starts_with(token::MACHINE)).then_some(url)
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    /// Постоянный номер этой установки: с ним повторная привязка обновит компьютер в Хабе, а не добавит второй
    pub fingerprint: String,
    pub enabled: bool,
    /// Можно ли ходить к соседям по домашней сети
    pub home_network: bool,
    /// Можно ли ходить к службам на самом этом компьютере
    pub this_computer: bool,
    /// Как компьютер назвали при привязке
    pub name: String,
    pub link: Option<Link>,
    /// Приложения, в которых сейчас вошёл хозяин привязки. Вышел из последнего — компьютер больше ничей
    pub apps: Vec<String>,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            fingerprint: Uuid::new_v4().to_string(),
            enabled: true,
            home_network: false,
            this_computer: false,
            name: String::new(),
            link: None,
            apps: vec![],
        }
    }
}

/// Обычное место для агента. Приложение из песочницы macOS сюда не дотянется: ему папку даёт общая группа приложений.
pub fn folder() -> Option<PathBuf> {
    let of = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    // На Windows папка настроек своя у каждого человека, и другим она закрыта
    if cfg!(windows) {
        Some(of("APPDATA")?.join("Daly"))
    } else {
        Some(of("XDG_CONFIG_HOME").or_else(|| Some(of("HOME")?.join(".config")))?.join("daly"))
    }
}

/// Ошибка чтения — не то же, что пустой файл: молча начать заново значило бы потерять привязку.
pub fn load(dir: &Path) -> Result<Option<Config>> {
    let path = dir.join(FILE);
    let shown = path.display();
    let open = match fs::metadata(&path) {
        Ok(m) => guard::is_open(&m),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("cannot read {shown}")),
    };
    ensure!(!open, "{shown} is readable by other people, and it holds a token");
    let text = fs::read_to_string(&path).with_context(|| format!("cannot read {shown}"))?;
    // Текст ошибки разбора показал бы кусок файла, а в нём токен
    serde_json::from_str(&text).ok().map(Some).with_context(|| format!("{shown} is broken"))
}
/// Меняет настройки и возвращает их. Испорченный файл заменяется: иначе человек не смог бы привязать компьютер заново.
pub fn change(dir: &Path, edit: impl FnOnce(&mut Config)) -> Result<Config> {
    let mut config = load(dir).unwrap_or_default().unwrap_or_default();
    edit(&mut config);
    save(dir, &config)?;
    Ok(config)
}
/// Пишет рядом и подменяет: недописанного файла не бывает, а права у нового верны с первого байта.
fn save(dir: &Path, config: &Config) -> Result<()> {
    prepare(dir)?;
    // Имя своё у каждой записи: два приложения могут писать в один миг
    let new = dir.join(format!("{FILE}.{:08x}", getrandom::u32()?));
    let write = || -> Result<()> {
        let mut file = guard::file().write(true).create_new(true).open(&new)?;
        file.write_all(serde_json::to_string_pretty(config)?.as_bytes())?;
        file.sync_all()?;
        fs::rename(&new, dir.join(FILE))?;
        Ok(())
    };
    write().inspect_err(|_| drop(fs::remove_file(&new))).with_context(|| format!("cannot write to {}", dir.display()))
}
pub(crate) fn prepare(dir: &Path) -> Result<()> {
    guard::folder().recursive(true).create(dir).with_context(|| format!("cannot create {}", dir.display()))
}

/// Как закрыть файл от других людей на этом компьютере.
#[cfg(unix)]
pub(crate) mod guard {
    use std::{
        fs::{DirBuilder, Metadata, OpenOptions},
        os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    };

    pub fn is_open(m: &Metadata) -> bool {
        m.permissions().mode() & 0o077 != 0
    }
    pub fn folder() -> DirBuilder {
        let mut b = DirBuilder::new();
        b.mode(0o700);
        b
    }
    pub fn file() -> OpenOptions {
        let mut o = OpenOptions::new();
        o.mode(0o600);
        o
    }
}
/// На Windows права достаются от папки `%APPDATA%`, а она открыта только хозяину.
#[cfg(not(unix))]
pub(crate) mod guard {
    use std::fs::{DirBuilder, Metadata, OpenOptions};

    pub fn is_open(_: &Metadata) -> bool {
        false
    }
    pub fn folder() -> DirBuilder {
        DirBuilder::new()
    }
    pub fn file() -> OpenOptions {
        OpenOptions::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(tunnel: &str) -> Link {
        Link {
            hub_url: "https://hub.example".into(),
            tunnel_url: tunnel.into(),
            machine_id: Uuid::nil(),
            token: "dham_x".into(),
            sub: None,
        }
    }

    #[test]
    fn token_goes_only_where_it_is_safe() {
        for good in ["wss://hub.example/api/agent/tunnel", "ws://localhost:8300/x", "ws://127.0.0.1:1/", "ws://[::1]:1/"] {
            assert!(link(good).address().is_some(), "{good}");
        }
        for bad in ["ws://hub.example/", "ws://192.168.1.5:8300/", "ftp://localhost/", "wss://a:b@hub.example/", ""] {
            assert!(link(bad).address().is_none(), "{bad}");
        }
        assert!(Link { token: "dhb_x".into(), ..link("wss://hub.example/") }.address().is_none());
    }

    #[test]
    fn settings_survive_and_stay_private() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("нет ещё/daly");
        assert!(load(&dir).unwrap().is_none());
        let first = change(&dir, |c| c.link = Some(link("wss://hub.example/"))).unwrap();
        let next = change(&dir, |c| c.home_network = true).unwrap();
        // Номер компьютера и привязка на месте
        assert_eq!((&first.fingerprint, first.link.is_some()), (&next.fingerprint, next.link.is_some()));
        assert!(load(&dir).unwrap().unwrap() == next);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let path = dir.join(FILE);
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
            assert!(load(&dir).is_err());
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        }
        // Испорченный файл — ошибка, но привязать компьютер заново можно
        fs::write(dir.join(FILE), "{\"token\": \"dham_").unwrap();
        assert!(!format!("{:#}", load(&dir).err().unwrap()).contains("dham_"));
        assert!(change(&dir, |c| c.enabled = false).unwrap().link.is_none());
    }
}
