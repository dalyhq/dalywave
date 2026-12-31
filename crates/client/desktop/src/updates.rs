//! Автообновление: свой сервер берёт выпуски с GitHub и отвечает на `/api/updates/{target}/{arch}/{current_version}`
//! (204 — обновлений нет). Договор, архив и подпись — те же, что у tauri-plugin-updater в прежнем
//! приложении: старые приложения обновляются до новых обычным путём, и наоборот. Свой сервер может быть старым и о
//! выпусках не знать — тогда спрашиваем сервер проекта. Верить им не нужно: файл подписан ключом проекта.
//!
//! Проверка — при запуске (через 20 с) и раз в 6 часов. Найденное обновление сразу скачивается в
//! фоне в папку кэша и проверяется подписью, затем — тихое «Обновление готово — Перезапустить» в
//! настройках и в трее. Сами мы не перезапускаемся никогда: музыка не должна оборваться. Ставится
//! обновление, когда человек нажмёт «Перезапустить», а на macOS — ещё и при обычном выходе (замена
//! `.app` атомарна, при следующем запуске уже новая версия). На Windows при выходе — нет: установщик
//! NSIS показывает окно и запускает приложение заново, а выход при выключении ПК оборвал бы его.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use chrono::{DateTime, SecondsFormat};
use semver::Version;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    Config, Core, Error, PRODUCTION_SERVER, Result, blocking, downloader::Downloader, install,
    lock, now_ms,
};

const FIRST_CHECK: Duration = Duration::from_secs(20);
const CHECK_EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// Ход скачивания экранам — не чаще 4 раз в секунду
const PROGRESS_EVERY: Duration = Duration::from_millis(250);
/// Установка при выходе ждёт не дольше: распаковка `.app` — секунды, дольше — что-то не так
#[cfg(target_os = "macos")]
const EXIT_INSTALL_WAIT: Duration = Duration::from_secs(30);
/// `plugins.updater.pubkey` прежнего приложения (apps/shell/tauri.conf.json)
const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDc4NTVGNkQ2QUQwQ0U3ODcKUldTSDV3eXQxdlpWZUh1OGlQcHlhdkFraWMvb2Q3MHg2d2hJenQ0cnZ5c2M3QVFHT0tFOVdaSi8K";
const TARGET: &str = if cfg!(target_os = "macos") {
    "darwin"
} else {
    "windows"
};

/// - `idle` — обновлений нет (или ещё не проверяли); `checking` — спрашиваем сервер;
/// - `downloading` — скачиваем найденное, ход — `downloadedBytes`/`totalBytes`;
/// - `ready` — скачано и проверено: «Перезапустить»; `installing` — ставим;
/// - `failed` — проверка или скачивание не удались, текст — `error`; следующая попытка — по расписанию.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Status {
    #[default]
    Idle,
    Checking,
    Downloading,
    Ready,
    Installing,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    /// Список изменений из ответа сервера
    pub notes: Option<String>,
    /// RFC 3339
    pub date: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    pub status: Status,
    pub current_version: String,
    /// Найденная версия: при `downloading`, `ready`, `installing` и сбое скачивания
    pub update: Option<UpdateInfo>,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    /// Последняя удачная проверка, мс от эпохи Unix
    pub checked_at_ms: Option<u64>,
    pub error: Option<String>,
    /// Готовое обновление ставится и при обычном выходе (macOS)
    pub install_on_quit: bool,
}

/// Ответ сервера — формат tauri-plugin-updater.
#[derive(Deserialize)]
struct Manifest {
    version: String,
    notes: Option<String>,
    pub_date: Option<String>,
    url: String,
    signature: String,
}

/// Найденное обновление.
#[derive(Clone)]
struct Update {
    info: UpdateInfo,
    url: String,
    signature: String,
}

/// Что и откуда обновлять.
pub struct Source {
    pub app: PathBuf,
    pub version: String,
    /// Сервер стенда: только он, и никого больше
    pub server: Option<String>,
    /// Кого спросить, когда у своего сервера новее ничего нет
    pub project: String,
    /// Открытый ключ minisign, как в tauri.conf.json
    pub key: String,
    pub cache: PathBuf,
}

impl Source {
    pub fn new(app: &Path, cfg: &Config, version: &str) -> Self {
        let cache = cfg.cache_dir.clone().unwrap_or_else(|| {
            #[cfg(target_os = "macos")]
            let base = crate::home().join("Library/Caches");
            #[cfg(windows)]
            let base = crate::local_data();
            base.join("rest.daly.wave")
        });
        Self {
            app: app.into(),
            version: version.into(),
            server: cfg.update_server.clone(),
            project: PRODUCTION_SERVER.into(),
            key: PUBLIC_KEY.into(),
            cache: cache.join("updates"),
        }
    }

    fn file(&self, version: &str) -> PathBuf {
        self.cache
            .join(format!("DalyWave-{version}-{TARGET}.update"))
    }

    /// Убрать скачанные раньше версии, кроме `keep`.
    fn clean(&self, keep: Option<&Path>) {
        let Ok(entries) = std::fs::read_dir(&self.cache) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if Some(path.as_path()) != keep {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

#[derive(Default)]
struct Inner {
    status: Status,
    found: Option<Update>,
    /// Скачанный и проверенный подписью файл обновления
    file: Option<PathBuf>,
    downloaded: Option<u64>,
    total: Option<u64>,
    checked_at_ms: Option<u64>,
    error: Option<String>,
}

pub struct Updates {
    core: Arc<dyn Core>,
    http: reqwest::Client,
    source: Source,
    /// Windows: установщик закроет приложение — задание загрузчика надо вернуть заранее
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    downloader: Option<Arc<Downloader>>,
    inner: Mutex<Inner>,
    /// Одна проверка со скачиванием за раз: расписание и кнопка «Проверить» не качают дважды
    job: tokio::sync::Mutex<()>,
}

impl Updates {
    pub fn new(
        core: Arc<dyn Core>,
        http: reqwest::Client,
        source: Source,
        downloader: Option<Arc<Downloader>>,
    ) -> Arc<Self> {
        Arc::new(Self {
            core,
            http,
            source,
            downloader,
            inner: Mutex::default(),
            job: tokio::sync::Mutex::default(),
        })
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        lock(&self.inner)
    }

    pub fn snapshot(&self) -> UpdateState {
        let inner = self.lock();
        UpdateState {
            status: inner.status,
            current_version: self.source.version.clone(),
            update: inner.found.as_ref().map(|u| u.info.clone()),
            downloaded_bytes: inner.downloaded,
            total_bytes: inner.total,
            checked_at_ms: inner.checked_at_ms,
            error: inner.error.clone(),
            install_on_quit: cfg!(target_os = "macos"),
        }
    }

    /// Поменять состояние и сообщить экранам.
    fn set(&self, change: impl FnOnce(&mut Inner)) {
        change(&mut self.lock());
        if let Ok(v) = serde_json::to_value(self.snapshot()) {
            self.core.emit("updates.state", v);
        }
    }

    /// Спросить свой сервер, а если у него новее ничего нет — сервер проекта. Ошибка — только когда не ответил никто.
    async fn ask(&self) -> Result<Option<Update>> {
        let s = &self.source;
        let mut servers = match &s.server {
            Some(only) => vec![only.clone()],
            None => vec![self.core.server(), s.project.clone()],
        };
        servers
            .iter_mut()
            .for_each(|s| s.truncate(s.trim_end_matches('/').len()));
        servers.dedup();
        let (mut heard, mut failed) = (false, None);
        for server in servers.iter().filter(|s| s.starts_with("http")) {
            match self.ask_at(server).await {
                Ok(Some(update)) => return Ok(Some(update)),
                Ok(None) => heard = true,
                Err(e) => failed = Some(e),
            }
        }
        match failed {
            Some(e) if !heard => Err(e),
            _ => Ok(None),
        }
    }

    async fn ask_at(&self, server: &str) -> Result<Option<Update>> {
        let s = &self.source;
        let current = Version::parse(&s.version).map_err(Error::update)?;
        let url = format!(
            "{server}/api/updates/{TARGET}/{}/{}",
            std::env::consts::ARCH,
            // «+» версии в адресе — пробел
            s.version.replace('+', "%2B")
        );
        let res = self.http.get(url).header("Accept", "application/json");
        let res = res.send().await.map_err(Error::update)?;
        match res.status().as_u16() {
            204 => return Ok(None),
            200..300 => {}
            status => return Err(Error::update(format!("сервер ответил {status}"))),
        }
        let m: Manifest = res.json().await.map_err(Error::update)?;
        let version = Version::parse(m.version.trim_start_matches('v')).map_err(Error::update)?;
        if version <= current {
            return Ok(None);
        }
        let date = m.pub_date.as_deref().map(DateTime::parse_from_rfc3339);
        let date = date.transpose().map_err(Error::update)?;
        Ok(Some(Update {
            info: UpdateInfo {
                version: version.to_string(),
                current_version: s.version.clone(),
                notes: m.notes,
                date: date.map(|d| d.to_rfc3339_opts(SecondsFormat::AutoSi, true)),
            },
            url: m.url,
            signature: m.signature,
        }))
    }

    /// Прочитать скачанный файл и проверить подпись: в кэше его могли подменить.
    async fn verified(&self, update: &Update, file: PathBuf) -> Result<Vec<u8>> {
        let (update, key) = (update.clone(), self.source.key.clone());
        blocking(move || {
            let bytes = std::fs::read(&file).map_err(Error::update)?;
            install::verify(&bytes, &update.signature, &key, &update.info.version)
                .map_err(Error::update)?;
            Ok(bytes)
        })
        .await
    }

    async fn download(&self, update: &Update, path: PathBuf) -> Result<()> {
        let res = self.http.get(&update.url);
        let res = res.header("Accept", "application/octet-stream").send();
        let mut res = res.await.map_err(Error::update)?;
        if !res.status().is_success() {
            let status = res.status().as_u16();
            return Err(Error::update(format!("файл не скачан: ответ {status}")));
        }
        let total = res.content_length();
        let mut bytes = vec![];
        let mut last: Option<Instant> = None;
        while let Some(chunk) = res.chunk().await.map_err(Error::update)? {
            bytes.extend_from_slice(&chunk);
            let done = bytes.len() as u64;
            if last.is_some_and(|l| l.elapsed() < PROGRESS_EVERY) && Some(done) != total {
                continue;
            }
            last = Some(Instant::now());
            self.set(|i| {
                i.downloaded = Some(done);
                i.total = total;
            });
        }
        log::info!("update downloaded");
        let (update, key) = (update.clone(), self.source.key.clone());
        blocking(move || {
            install::verify(&bytes, &update.signature, &key, &update.info.version)
                .map_err(Error::update)?;
            let save = || {
                if let Some(dir) = path.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                // Сначала во временный файл: оборванная запись не выдаст себя за готовое обновление
                let partial = path.with_extension("part");
                std::fs::write(&partial, bytes)?;
                std::fs::rename(&partial, &path)
            };
            save().map_err(|e| Error::update(format!("не записать обновление на диск: {e}")))
        })
        .await
    }

    /// Проверить и, если есть новая версия, скачать её в фоне. `None` — версия последняя.
    pub async fn check(&self) -> Result<Option<UpdateInfo>> {
        // Проверка уже идёт: её итог придёт событием
        let Ok(_job) = self.job.try_lock() else {
            return Ok(self.snapshot().update);
        };
        let was = self.lock().status;
        if was == Status::Installing {
            return Ok(self.snapshot().update);
        }
        // Готовое обновление не прячем на время проверки
        if was != Status::Ready {
            self.set(|i| {
                i.status = Status::Checking;
                i.error = None;
            });
        }
        let found = self.ask().await.inspect_err(|e| {
            self.set(|i| {
                if i.status == Status::Checking {
                    i.status = Status::Failed;
                    i.error = Some(e.message.clone());
                }
            });
        })?;
        // Пока спрашивали, могли нажать «Перезапустить»
        if self.lock().status == Status::Installing {
            return Ok(self.snapshot().update);
        }
        let Some(update) = found else {
            // Выпуск могли отозвать: скачанное больше не ставим
            self.set(|i| {
                *i = Inner {
                    checked_at_ms: Some(now_ms()),
                    ..Inner::default()
                };
            });
            self.source.clean(None);
            return Ok(None);
        };
        let info = update.info.clone();
        let path = self.source.file(&info.version);
        let same_ready = {
            let inner = self.lock();
            inner.status == Status::Ready
                && inner
                    .found
                    .as_ref()
                    .is_some_and(|u| u.info.version == info.version)
                && inner.file.as_deref() == Some(path.as_path())
        };
        if same_ready {
            self.set(|i| i.checked_at_ms = Some(now_ms()));
            return Ok(Some(info));
        }

        log::info!("update {} is available", info.version);
        self.set(|i| {
            *i = Inner {
                status: Status::Downloading,
                found: Some(update.clone()),
                checked_at_ms: Some(now_ms()),
                ..Inner::default()
            };
        });
        if self.verified(&update, path.clone()).await.is_ok() {
            log::info!("update {} is already downloaded", info.version);
        } else if let Err(e) = self.download(&update, path.clone()).await {
            log::warn!("update download failed: {e}");
            self.set(|i| {
                i.status = Status::Failed;
                i.error = Some(e.message.clone());
            });
            return Err(e);
        }
        self.source.clean(Some(&path));
        self.set(|i| {
            i.status = Status::Ready;
            i.file = Some(path);
            i.error = None;
        });
        log::info!("update {} is ready to install", info.version);
        Ok(Some(info))
    }

    /// Фоновая проверка в собранном приложении.
    pub async fn schedule(self: Arc<Self>) {
        tokio::time::sleep(FIRST_CHECK).await;
        loop {
            if let Err(e) = self.check().await {
                log::info!("update check failed: {e}");
            }
            tokio::time::sleep(CHECK_EVERY).await;
        }
    }

    /// Взять готовое обновление в установку: второй раз его не отдадут.
    fn take(&self) -> Option<(Update, PathBuf)> {
        let mut inner = self.lock();
        let ready = (inner.found.clone()?, inner.file.clone()?);
        if inner.status != Status::Ready {
            return None;
        }
        inner.status = Status::Installing;
        Some(ready)
    }

    /// Поставить готовое обновление и попросить хозяина перезапуститься (`updates.restart`). Только по
    /// действию человека.
    pub async fn install(&self) -> Result<()> {
        if self.lock().status != Status::Ready {
            // Ещё не скачано (или скачивание сорвалось) — скачать сейчас
            self.check().await?;
        }
        let Some((update, file)) = self.take() else {
            return Err(Error::update("ещё не готово — сначала проверьте наличие"));
        };
        self.set(|_| {});
        if let Err(e) = self.apply(&update, file, true).await {
            log::warn!("update install failed: {e}");
            self.set(|i| {
                i.status = Status::Failed;
                i.file = None;
                i.error = Some(e.message.clone());
            });
            return Err(e);
        }
        log::info!("update installed, asking the app to restart");
        // Windows: новую версию запустит установщик, приложению — только закрыться
        let relaunch = cfg!(target_os = "macos");
        self.core
            .emit("updates.restart", json!({ "relaunch": relaunch }));
        Ok(())
    }

    /// `ask` — можно спросить пароль администратора.
    async fn apply(&self, update: &Update, file: PathBuf, ask: bool) -> Result<()> {
        log::info!("installing update {}", update.info.version);
        let bytes = self.verified(update, file.clone()).await?;
        #[cfg(windows)]
        if let Some(d) = &self.downloader {
            d.shutdown().await;
        }
        let (app, version) = (self.source.app.clone(), update.info.version.clone());
        blocking(move || {
            install::apply(&app, &version, &bytes, ask).map_err(Error::update)?;
            let _ = std::fs::remove_file(&file);
            Ok(())
        })
        .await
    }

    /// Обычный выход ставит готовое обновление — при следующем запуске уже новая версия. После остановки
    /// загрузчика.
    #[cfg(target_os = "macos")]
    pub async fn install_on_exit(&self) {
        let Some((update, file)) = self.take() else {
            return;
        };
        let version = &update.info.version;
        match tokio::time::timeout(EXIT_INSTALL_WAIT, self.apply(&update, file, false)).await {
            Ok(Ok(())) => log::info!("update {version} installed on exit"),
            Ok(Err(e)) => log::warn!("update {version} not installed on exit: {e}"),
            Err(_) => log::warn!("update {version}: install on exit timed out"),
        }
    }
}

#[cfg(test)]
mod tests {
    use minisign::KeyPair;
    use serde_json::Value;

    use super::*;
    use crate::{
        install::tests::{public, sign},
        testkit::{Fake, serve},
    };

    #[test]
    fn state_is_camel_case() {
        let u = Updates::new(
            Fake::new(""),
            reqwest::Client::new(),
            Source::new(Path::new("DalyWave.app"), &Config::default(), "0.1.19"),
            None,
        );
        let v = serde_json::to_value(u.snapshot()).unwrap();
        assert_eq!(
            v,
            json!({
                "status": "idle", "currentVersion": "0.1.19", "update": null, "downloadedBytes": null,
                "totalBytes": null, "checkedAtMs": null, "error": null,
                "installOnQuit": cfg!(target_os = "macos"),
            })
        );
        assert_eq!(u.source.server, None);
        assert_eq!(u.source.project, PRODUCTION_SERVER);
        // Ключ прежнего приложения разбирается — и чужую подпись не принимает
        let keys = KeyPair::generate_unencrypted_keypair().unwrap();
        let e = install::verify(
            b"",
            &sign(&keys, b"", "version:1.0.0"),
            &u.source.key,
            "1.0.0",
        );
        assert!(e.unwrap_err().starts_with("подпись не сошлась"));
    }

    /// Сервер со своим выпуском; `reply` меняют по ходу проверки.
    struct Stand {
        _dir: tempfile::TempDir,
        url: String,
        core: Arc<Fake>,
        updates: Arc<Updates>,
        reply: Arc<Mutex<(u16, Value)>>,
        file: Arc<Mutex<Vec<u8>>>,
        downloads: Arc<Mutex<u32>>,
    }

    #[cfg(target_os = "macos")]
    fn archive(version: &str) -> Vec<u8> {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
            vec![],
            flate2::Compression::fast(),
        ));
        for (path, text) in [
            ("DalyWave.app/Contents/Info.plist", version),
            ("DalyWave.app/Contents/MacOS/DalyWave", "#!/bin/sh"),
        ] {
            let mut head = tar::Header::new_gnu();
            head.set_size(text.len() as u64);
            head.set_mode(0o755);
            tar.append_data(&mut head, path, text.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    #[cfg(windows)]
    fn archive(version: &str) -> Vec<u8> {
        format!("MZ {version}").into_bytes()
    }

    async fn stand(keys: &KeyPair) -> Stand {
        stand_beside(keys, None).await
    }

    /// `own` — свой сервер слушателя: тогда выпуск лежит на сервере проекта.
    async fn stand_beside(keys: &KeyPair, own: Option<String>) -> Stand {
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("DalyWave.app");
        std::fs::create_dir_all(app.join("Contents")).unwrap();
        std::fs::write(app.join("Contents/Info.plist"), "0.1.19").unwrap();
        let reply = Arc::new(Mutex::new((204, Value::Null)));
        let file = Arc::new(Mutex::new(vec![]));
        let downloads = Arc::new(Mutex::new(0));
        let url = serve({
            let (reply, file, downloads) = (reply.clone(), file.clone(), downloads.clone());
            move |line, _, _| {
                if line == "GET /file" {
                    *lock(&downloads) += 1;
                    return (200, lock(&file).clone());
                }
                let arch = std::env::consts::ARCH;
                assert_eq!(line, format!("GET /api/updates/{TARGET}/{arch}/0.1.19"));
                let (status, body) = lock(&reply).clone();
                (
                    status,
                    if status == 204 {
                        vec![]
                    } else {
                        body.to_string().into_bytes()
                    },
                )
            }
        })
        .await;
        let core = Fake::new(own.as_ref().unwrap_or(&url));
        let cfg = Config {
            cache_dir: Some(dir.path().join("cache")),
            update_server: own.is_none().then(|| url.clone()),
            ..Config::default()
        };
        let mut source = Source::new(&app, &cfg, "0.1.19");
        source.key = public(keys);
        source.project = url.clone();
        let updates = Updates::new(core.clone(), reqwest::Client::new(), source, None);
        Stand {
            _dir: dir,
            url,
            core,
            updates,
            reply,
            file,
            downloads,
        }
    }

    impl Stand {
        fn release(&self, keys: &KeyPair, version: &str) {
            let bytes = archive(version);
            let signature = sign(
                keys,
                &bytes,
                &format!("timestamp:1\tfile:x\tversion:{version}"),
            );
            *lock(&self.file) = bytes;
            *lock(&self.reply) = (
                200,
                json!({
                    "version": format!("v{version}"), "notes": "Новое", "pub_date": "2026-12-20T10:00:00Z",
                    "url": format!("{}/file", self.url), "signature": signature,
                }),
            );
        }

        fn cached(&self) -> Vec<String> {
            let dir = std::fs::read_dir(&self.updates.source.cache);
            let names = dir.into_iter().flatten().flatten();
            names
                .map(|e| e.file_name().to_string_lossy().into())
                .collect()
        }

        fn state(&self) -> Value {
            serde_json::to_value(self.updates.snapshot()).unwrap()
        }

        #[cfg(target_os = "macos")]
        fn installed(&self) -> String {
            std::fs::read_to_string(self.updates.source.app.join("Contents/Info.plist")).unwrap()
        }
    }

    #[tokio::test]
    async fn downloads_once_and_forgets_a_revoked_release() {
        let keys = KeyPair::generate_unencrypted_keypair().unwrap();
        let s = stand(&keys).await;
        assert!(s.updates.check().await.unwrap().is_none());
        assert_eq!(s.state()["status"], "idle");
        s.release(&keys, "0.1.19");
        assert!(
            s.updates.check().await.unwrap().is_none(),
            "та же версия — не обновление"
        );

        s.release(&keys, "0.2.0");
        let info = s.updates.check().await.unwrap().unwrap();
        assert_eq!(info.date.as_deref(), Some("2026-12-20T10:00:00Z"));
        let v = s.state();
        assert_eq!(
            (&v["status"], &v["update"]["version"]),
            (&json!("ready"), &json!("0.2.0"))
        );
        assert_eq!(v["downloadedBytes"], v["totalBytes"]);
        assert_eq!(s.cached(), [format!("DalyWave-0.2.0-{TARGET}.update")]);
        s.updates.check().await.unwrap();
        // Приложение запустили заново: файл в кэше тот же
        *s.updates.lock() = Inner::default();
        s.updates.check().await.unwrap();
        assert_eq!(
            (*lock(&s.downloads), s.state()["status"].clone()),
            (1, json!("ready"))
        );
        // Файл в кэше подменили — скачать заново
        std::fs::write(s.updates.source.file("0.2.0"), "чужое").unwrap();
        *s.updates.lock() = Inner::default();
        s.updates.check().await.unwrap();
        assert_eq!(*lock(&s.downloads), 2);

        *lock(&s.reply) = (204, Value::Null);
        assert!(s.updates.check().await.unwrap().is_none());
        assert_eq!(
            (s.state()["status"].clone(), s.cached().len()),
            (json!("idle"), 0)
        );
    }

    /// Домашний сервер первый; старый об обновлениях не знает (204) или молчит — выручает сервер проекта.
    #[tokio::test]
    async fn own_server_first_then_the_project() {
        let keys = KeyPair::generate_unencrypted_keypair().unwrap();
        for status in [204, 500] {
            let old = serve(move |_, _, _| (status, vec![])).await;
            let s = stand_beside(&keys, Some(old)).await;
            s.release(&keys, "0.3.1");
            let info = s.updates.check().await.unwrap().unwrap();
            assert_eq!(info.version, "0.3.1");
        }
        let project = stand(&keys).await;
        project.release(&keys, "0.4.0");
        let own = stand_beside(&keys, Some(project.url.clone())).await;
        own.release(&keys, "0.3.1");
        let info = own.updates.check().await.unwrap().unwrap();
        assert_eq!(info.version, "0.4.0", "ответил свой сервер");
        assert_eq!((*lock(&project.downloads), *lock(&own.downloads)), (1, 0));
    }

    #[tokio::test]
    async fn a_foreign_file_is_not_installed() {
        let keys = KeyPair::generate_unencrypted_keypair().unwrap();
        let s = stand(&keys).await;
        s.release(&KeyPair::generate_unencrypted_keypair().unwrap(), "9.0.0");
        let e = s.updates.install().await.unwrap_err();
        assert_eq!(e.code, "update");
        let v = s.state();
        assert_eq!(
            (&v["status"], &v["error"]),
            (&json!("failed"), &json!(e.message))
        );
        assert!(s.cached().is_empty());
        *lock(&s.reply) = (500, Value::Null);
        assert!(s.updates.check().await.is_err());
        assert_eq!(s.state()["status"], "failed");
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn replaces_the_app_and_asks_to_restart() {
        use std::os::unix::fs::PermissionsExt;
        let keys = KeyPair::generate_unencrypted_keypair().unwrap();
        let s = stand(&keys).await;
        s.release(&keys, "0.2.0");
        s.updates.install().await.unwrap();
        assert_eq!(s.installed(), "0.2.0");
        let mode = std::fs::metadata(&s.updates.source.app)
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
        assert_eq!(
            s.core.named("updates.restart"),
            [json!({ "relaunch": true })]
        );
        assert_eq!(s.state()["status"], "installing");
        // При выходе второй раз не ставится
        s.updates.install_on_exit().await;
        assert_eq!(s.installed(), "0.2.0");
    }

    #[cfg(target_os = "macos")]
    #[tokio::test]
    async fn installs_on_exit_only_what_is_ready() {
        let keys = KeyPair::generate_unencrypted_keypair().unwrap();
        let s = stand(&keys).await;
        s.updates.install_on_exit().await;
        assert_eq!(s.installed(), "0.1.19");
        s.release(&keys, "0.2.0");
        s.updates.check().await.unwrap();
        s.updates.install_on_exit().await;
        assert_eq!(s.installed(), "0.2.0");
        assert!(s.core.named("updates.restart").is_empty());
    }
}
