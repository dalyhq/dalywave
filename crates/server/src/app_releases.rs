//! Список приложений из выпусков GitHub. Откуда — `DALYWAVE_APPS_REPO` (`off` — ниоткуда). Сами файлы сервер
//! забирает к себе и раздаёт своим ([`crate::app_updates`]).
//!
//! Без входа GitHub даёт 60 запросов в час на адрес, поэтому ответ живёт в памяти час, а после
//! ошибки GitHub не трогаем 10 минут и показываем прежний список. Черновики анонимному запросу не
//! видны, предварительные выпуски пропускаются. У платформы берётся самый новый выпуск, где есть её
//! файл: выпуск без Mac не прячет прежний установщик для Mac.

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::ensure;
use chrono::{DateTime, Utc};
use reqwest::header;
use semver::Version;
use serde::Deserialize;
use tokio::sync::Mutex;

use crate::config::AppsConfig;

const FRESH: Duration = Duration::from_secs(60 * 60);
const RETRY: Duration = Duration::from_secs(10 * 60);
/// Человек ждёт список в открытом окне: молчащий GitHub не должен держать его дольше
const TIMEOUT: Duration = Duration::from_secs(5);
const PER_PAGE: u32 = 20;
/// Подпись minisign в base64 — около 400 символов
const MAX_SIGNATURE: usize = 4096;
const MAX_NOTES: usize = 20_000;

/// Файл выпуска.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub version: Version,
    pub name: String,
    pub size: i64,
    pub url: String,
    /// Сумма, которую GitHub посчитал при загрузке; без неё файл к себе не берём
    pub sha256: Option<String>,
    pub published_at: DateTime<Utc>,
    /// «Что нового» выпуска
    pub notes: Option<Arc<str>>,
}

#[derive(Default)]
struct Cache {
    assets: Arc<Vec<Asset>>,
    /// Последний ответ GitHub удался: по списку можно судить, чего в выпусках больше нет
    sure: bool,
    /// Подписи по ссылке на `.sig`
    signatures: HashMap<String, String>,
    /// Когда спросить снова; `None` — ещё не спрашивали
    next: Option<Instant>,
    etag: Option<String>,
}

pub struct AppReleases {
    config: AppsConfig,
    http: reqwest::Client,
    /// Держится и на время запроса: сколько бы людей ни открыло окно, запрос к GitHub один
    cache: Mutex<Cache>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    published_at: Option<DateTime<Utc>>,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    size: i64,
    /// `uploaded`; недокачанный файл (`starter`) скачать нельзя
    state: String,
    /// `sha256:…`
    digest: Option<String>,
    browser_download_url: String,
}

/// Описание выпуска на GitHub — ещё и про установку сервера, а приложению нужен только раздел «What's new».
/// Приложения показывают текст как есть, поэтому разметка выделения убирается.
fn whats_new(body: &str) -> Option<Arc<str>> {
    let section: Vec<&str> = body
        .lines()
        .skip_while(|l| {
            !l.replace('’', "'")
                .to_ascii_lowercase()
                .starts_with("## what's new")
        })
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
        .collect();
    let text = if section.is_empty() {
        body.to_owned()
    } else {
        section.join("\n")
    };
    let text = text.replace("**", "").replace('`', "");
    let text: String = text.trim().chars().take(MAX_NOTES).collect();
    (!text.is_empty()).then(|| text.into())
}

fn sha256(digest: &str) -> Option<String> {
    let sum = digest.strip_prefix("sha256:")?.to_ascii_lowercase();
    (sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit())).then_some(sum)
}

/// Файлы готовых выпусков, от нового к старому.
fn assets(releases: Vec<Release>, from: &[&str]) -> Vec<Asset> {
    let mut out: Vec<Asset> = releases
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let version = Version::parse(r.tag_name.trim_start_matches('v')).ok()?;
            // `-rc.1` в теге — тоже предварительный, даже если галочку на GitHub забыли
            let notes = r.body.as_deref().and_then(whats_new);
            (version.pre.is_empty()).then_some((version, r.published_at?, notes, r.assets))
        })
        .flat_map(|(version, published_at, notes, files)| {
            files.into_iter().filter_map(move |a| {
                let ok = a.state == "uploaded"
                    && from.iter().any(|f| a.browser_download_url.starts_with(f));
                ok.then(|| Asset {
                    version: version.clone(),
                    name: a.name,
                    size: a.size,
                    url: a.browser_download_url,
                    sha256: a.digest.as_deref().and_then(sha256),
                    published_at,
                    notes: notes.clone(),
                })
            })
        })
        .collect();
    out.sort_by(|a, b| b.version.cmp(&a.version));
    out
}

impl AppReleases {
    pub fn new(config: AppsConfig) -> anyhow::Result<Self> {
        Ok(Self {
            config,
            // Переименованный репозиторий GitHub отдаёт редиректом
            http: reqwest::Client::builder()
                .user_agent(concat!("dalywave/", env!("CARGO_PKG_VERSION")))
                .timeout(TIMEOUT)
                .build()?,
            cache: Mutex::default(),
        })
    }

    /// Файлы выпусков от нового к старому. Выключено или GitHub ещё ни разу не ответил — пусто.
    pub async fn assets(&self) -> Arc<Vec<Asset>> {
        let Some(repo) = self.config.repo.as_deref() else {
            return Arc::default();
        };
        let mut cache = self.cache.lock().await;
        if cache.next.is_some_and(|at| Instant::now() < at) {
            return cache.assets.clone();
        }
        let answer = self.fetch(repo, &mut cache).await;
        cache.sure = answer.is_ok();
        let wait = match answer {
            Ok(()) => FRESH,
            Err(e) => {
                tracing::warn!(repo, error = %e, "app releases on GitHub are not available");
                RETRY
            }
        };
        cache.next = Some(Instant::now() + wait);
        cache.assets.clone()
    }

    /// Список, по которому видно и то, чего в выпусках больше нет; `None` — GitHub не ответил или выключен.
    pub async fn complete(&self) -> Option<Arc<Vec<Asset>>> {
        let assets = self.assets().await;
        self.cache.lock().await.sure.then_some(assets)
    }

    /// Подпись файла — содержимое соседнего `<имя>.sig`. `None` — её нет или она не скачалась.
    pub async fn signature(&self, assets: &[Asset], file: &Asset) -> Option<String> {
        let name = format!("{}.sig", file.name);
        let sig = assets
            .iter()
            .find(|a| a.version == file.version && a.name == name)?;
        let mut cache = self.cache.lock().await;
        if let Some(known) = cache.signatures.get(&sig.url) {
            return Some(known.clone());
        }
        match self.read_signature(sig).await {
            Ok(text) => {
                cache.signatures.insert(sig.url.clone(), text.clone());
                Some(text)
            }
            Err(e) => {
                tracing::warn!(file = %sig.name, error = %e, "app signature is not available");
                None
            }
        }
    }

    async fn read_signature(&self, sig: &Asset) -> anyhow::Result<String> {
        ensure!(
            usize::try_from(sig.size).is_ok_and(|n| n <= MAX_SIGNATURE),
            "too long"
        );
        let res = self.http.get(&sig.url).send().await?.error_for_status()?;
        let text = res.text().await?.trim().to_owned();
        let base64 = |c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=');
        ensure!(
            !text.is_empty() && text.len() <= MAX_SIGNATURE && text.chars().all(base64),
            "not a signature"
        );
        Ok(text)
    }

    async fn fetch(&self, repo: &str, cache: &mut Cache) -> anyhow::Result<()> {
        let url = format!(
            "{}/repos/{repo}/releases?per_page={PER_PAGE}",
            self.config.api_url
        );
        let mut req = self
            .http
            .get(url)
            .header(header::ACCEPT, "application/vnd.github+json");
        if let Some(etag) = &cache.etag {
            req = req.header(header::IF_NONE_MATCH, etag);
        }
        let res = req.send().await?;
        if res.status() == reqwest::StatusCode::NOT_MODIFIED {
            return Ok(());
        }
        ensure!(res.status().is_success(), "HTTP {}", res.status());
        let etag = res
            .headers()
            .get(header::ETAG)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        // Файлы — только с самого GitHub; в тестах — ещё и с их заглушки, она без TLS
        let api = self.config.api_url.as_str();
        let stub = api.starts_with("http://").then_some(api);
        let from: Vec<&str> = ["https://github.com/"].into_iter().chain(stub).collect();
        cache.assets = Arc::new(assets(res.json().await?, &from));
        cache.etag = etag;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_are_for_people_with_the_app() {
        let body = "Intro\n\n## What’s new\n\n- **Fast.** Starts `quickly`.\n\n## Install the server\n\ndocker";
        assert_eq!(whats_new(body).as_deref(), Some("- Fast. Starts quickly."));
        assert_eq!(whats_new("Fixes").as_deref(), Some("Fixes"));
        assert_eq!(whats_new(" \n"), None);
    }

    #[test]
    fn only_real_sums() {
        let sum = "AB".repeat(32);
        assert_eq!(sha256(&format!("sha256:{sum}")), Some(sum.to_lowercase()));
        for bad in ["sha256:12", "sha512:ab", ""] {
            assert_eq!(sha256(bad), None, "{bad}");
        }
    }
}
