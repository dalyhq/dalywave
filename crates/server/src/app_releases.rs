//! Приложения из выпусков GitHub: любой сервер показывает последние установщики проекта и отдаёт
//! ссылку прямо на файл, у себя ничего не храня. Откуда — `DALYWAVE_APPS_REPO` (`off` — ниоткуда).
//!
//! Без входа GitHub даёт 60 запросов в час на адрес, поэтому ответ живёт в памяти час, а после
//! ошибки GitHub не трогаем 10 минут и показываем прежний список. Черновики анонимному запросу не
//! видны, предварительные выпуски пропускаются. У платформы берётся самый новый выпуск, где есть её
//! файл: выпуск без Mac не прячет прежний установщик для Mac.

use std::{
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

/// Файл выпуска.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    pub version: Version,
    pub name: String,
    pub size: i64,
    pub url: String,
    pub published_at: DateTime<Utc>,
}

#[derive(Default)]
struct Cache {
    assets: Arc<Vec<Asset>>,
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
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Deserialize)]
struct ReleaseAsset {
    name: String,
    size: i64,
    /// `uploaded`; недокачанный файл (`starter`) скачать нельзя
    state: String,
    browser_download_url: String,
}

/// Файлы готовых выпусков, от нового к старому.
fn assets(releases: Vec<Release>) -> Vec<Asset> {
    let mut out: Vec<Asset> = releases
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease)
        .filter_map(|r| {
            let version = Version::parse(r.tag_name.trim_start_matches('v')).ok()?;
            // `-rc.1` в теге — тоже предварительный, даже если галочку на GitHub забыли
            (version.pre.is_empty()).then_some((version, r.published_at?, r.assets))
        })
        .flat_map(|(version, published_at, files)| {
            files.into_iter().filter_map(move |a| {
                let ok = a.state == "uploaded"
                    && a.browser_download_url.starts_with("https://github.com/");
                ok.then(|| Asset {
                    version: version.clone(),
                    name: a.name,
                    size: a.size,
                    url: a.browser_download_url,
                    published_at,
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
        let wait = match self.fetch(repo, &mut cache).await {
            Ok(()) => FRESH,
            Err(e) => {
                tracing::warn!(repo, error = %e, "app releases on GitHub are not available");
                RETRY
            }
        };
        cache.next = Some(Instant::now() + wait);
        cache.assets.clone()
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
        cache.assets = Arc::new(assets(res.json().await?));
        cache.etag = etag;
        Ok(())
    }
}
