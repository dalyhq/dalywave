//! Обновления приложений с GitHub: проект выпускает версию один раз, сервер забирает её к себе и раздаёт
//! своим людям. Тому, у кого сервер стоит дома, делать ничего не нужно.
//!
//! Раз в час сервер смотрит выпуски ([`crate::app_releases`]) и берёт те платформы, которыми здесь пользуются.
//! Если приложение спросило раньше, оно сразу получает ссылку на сам GitHub, а сервер забирает файл для
//! остальных. Взятое ложится в хранилище (R2 или своя папка) и в `app_releases` с `source = 'github'`, поэтому
//! прежние приложения видят обычный ответ. Хранится одна версия на платформу; отозванная на GitHub убирается.
//!
//! Сервер сверяет размер и сумму. Подпись проверяет само приложение своим ключом: чужому серверу верить не
//! нужно, а у форка ключ свой. APK подписан ключом Android, его проверяет система.

use std::{
    collections::{HashMap, HashSet},
    path::Path,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use anyhow::{Context, ensure};
use semver::Version;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::{
    app_releases::Asset,
    routes::{
        downloads::{self, PLATFORMS, Platform},
        updates::release_key,
    },
    state::AppState,
};

const EVERY: Duration = Duration::from_secs(60 * 60);
/// После неудачи приложения спрашивают по-прежнему, но качать снова начинаем не сразу
const RETRY: Duration = Duration::from_secs(10 * 60);
/// Столько GitHub может молчать посреди файла
const SILENCE: Duration = Duration::from_secs(60);
/// Больше этого приложения не бывают
const LARGEST: i64 = 2 << 30;
/// Столько места на диске остаётся нетронутым
const SPARE: u64 = 512 << 20;

/// Выпуск платформы на GitHub, который можно раздавать.
#[derive(Clone)]
pub struct Fresh {
    platform: &'static Platform,
    pub update: Asset,
    /// Пусто у Android и Stream Deck
    pub signature: String,
    /// Установщик для людей; у Mac это другой файл, у остальных — тот же
    installer: Option<Asset>,
}

pub struct Work {
    http: reqwest::Client,
    /// Что уже качается (`None`) и что не вышло
    jobs: Mutex<HashMap<&'static str, Option<Instant>>>,
    /// Файлы по сотне мегабайт — по одному
    turn: tokio::sync::Mutex<()>,
}

impl Work {
    pub fn new() -> anyhow::Result<Self> {
        Ok(Self {
            // Общего срока нет: на медленной линии файл идёт долго
            http: reqwest::Client::builder()
                .user_agent(concat!("dalywave/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(Duration::from_secs(15))
                .read_timeout(SILENCE)
                .build()?,
            jobs: Mutex::default(),
            turn: tokio::sync::Mutex::default(),
        })
    }

    fn claim(&self, slug: &'static str) -> bool {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        match jobs.get(slug) {
            Some(None) => false,
            Some(Some(failed)) if failed.elapsed() < RETRY => false,
            _ => {
                jobs.insert(slug, None);
                true
            }
        }
    }

    fn release(&self, slug: &'static str, ok: bool) {
        let mut jobs = self.jobs.lock().unwrap_or_else(PoisonError::into_inner);
        if ok {
            jobs.remove(slug);
        } else {
            jobs.insert(slug, Some(Instant::now()));
        }
    }
}

/// Файл обновления: у Mac — архив, у остальных — сам установщик.
fn update_file<'a>(p: &Platform, assets: &'a [Asset]) -> Option<&'a Asset> {
    if p.target == "darwin" {
        return assets
            .iter()
            .find(|a| a.name == downloads::mac_archive_name(p, &a.version));
    }
    downloads::github_file(p, assets)
}

fn unsigned_ok(p: &Platform) -> bool {
    [
        crate::routes::updates::ANDROID,
        crate::routes::updates::STREAMDECK,
    ]
    .contains(&p.target)
}

/// Самый новый выпуск GitHub для платформы, если он новее `than`.
pub async fn newer(st: &AppState, target: &str, arch: &str, than: &Version) -> Option<Fresh> {
    let platform = PLATFORMS
        .iter()
        .find(|p| p.target == target && p.arch == arch)?;
    let assets = st.app_releases.assets().await;
    let update = update_file(platform, &assets).filter(|a| a.version > *than)?;
    // Без суммы файл не проверить, без подписи его не примет приложение
    update.sha256.as_ref()?;
    let signature = if unsigned_ok(platform) {
        String::new()
    } else {
        st.app_releases.signature(&assets, update).await?
    };
    let installer = if platform.target == "darwin" {
        downloads::github_file(platform, &assets)
            .filter(|a| a.version == update.version && a.sha256.is_some())
            .cloned()
    } else {
        Some(update.clone())
    };
    Some(Fresh {
        platform,
        update: update.clone(),
        signature,
        installer,
    })
}

/// Забрать выпуск в фоне; уже забираем или только что не вышло — ничего.
pub fn take_soon(st: &AppState, fresh: Fresh) {
    if st.app_updates.claim(fresh.platform.slug) {
        let st = st.clone();
        tokio::spawn(async move { finish(&st, fresh).await });
    }
}

async fn finish(st: &AppState, fresh: Fresh) {
    let got = take(st, &fresh).await;
    if let Err(e) = &got {
        tracing::warn!(file = %fresh.update.name, error = format!("{e:#}"), "cannot take the app from GitHub");
    }
    st.app_updates.release(fresh.platform.slug, got.is_ok());
}

async fn take(st: &AppState, f: &Fresh) -> anyhow::Result<()> {
    let _turn = st.app_updates.turn.lock().await;
    let (target, arch) = (f.platform.target, f.platform.arch);
    let version = &f.update.version;
    let (key, size) = store(st, f.platform, &f.update).await?;
    let installer = match &f.installer {
        Some(a) if a.name == f.update.name => Some((key.clone(), size)),
        Some(a) => Some(store(st, f.platform, a).await?),
        None => None,
    };
    let (installer_key, installer_size) = installer.unzip();
    // Пока качали, ту же версию могли выложить на сам сервер: своё важнее
    sqlx::query!(
        "INSERT INTO app_releases
             (target, arch, version, storage_key, size_bytes, signature, notes, installer_key, installer_size, published_at, source)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 'github')
         ON CONFLICT (target, arch, version) DO NOTHING",
        target,
        arch,
        version.to_string(),
        key,
        size,
        f.signature,
        f.update.notes.as_deref(),
        installer_key,
        installer_size,
        f.update.published_at,
    )
    .execute(&st.db)
    .await?;
    tracing::info!(target, arch, %version, size, "app release taken from GitHub");
    forget(st, f.platform, |v| v != version).await
}

/// Скачать файл выпуска, сверить и положить в хранилище.
async fn store(st: &AppState, p: &Platform, a: &Asset) -> anyhow::Result<(String, i64)> {
    ensure!(
        (1..=LARGEST).contains(&a.size),
        "{}: size {}",
        a.name,
        a.size
    );
    let size = u64::try_from(a.size)?;
    let key = release_key(p.target, p.arch, &a.version, &a.name);
    let dir = tempfile::tempdir()?;
    // В своей папке на диске файл на миг лежит дважды
    for place in [dir.path(), &st.config.storage.path] {
        if let Ok(v) = rustix::fs::statvfs(place) {
            let free = v.f_bavail * v.f_frsize;
            ensure!(free > size * 2 + SPARE, "no room for {}", a.name);
        }
    }
    let file = dir.path().join("app");
    download(&st.app_updates.http, a, size, &file)
        .await
        .with_context(|| a.name.clone())?;
    st.storage
        .put_file(&key, &file, "application/octet-stream")
        .await?;
    Ok((key, a.size))
}

async fn download(http: &reqwest::Client, a: &Asset, size: u64, to: &Path) -> anyhow::Result<()> {
    let sum = a.sha256.as_deref().context("no checksum")?;
    let mut res = http.get(&a.url).send().await?.error_for_status()?;
    let mut out = tokio::fs::File::create(to).await?;
    let (mut hash, mut have) = (Sha256::new(), 0u64);
    while let Some(part) = res.chunk().await? {
        have += part.len() as u64;
        ensure!(have <= size, "longer than {size} bytes");
        hash.update(&part);
        out.write_all(&part).await?;
    }
    out.flush().await?;
    ensure!(have == size, "{have} bytes instead of {size}");
    ensure!(hex::encode(hash.finalize()) == sum, "checksum mismatch");
    Ok(())
}

/// Убрать взятое с GitHub: и запись, и файлы.
async fn forget(
    st: &AppState,
    p: &Platform,
    stale: impl Fn(&Version) -> bool,
) -> anyhow::Result<()> {
    let rows = sqlx::query!(
        "SELECT id, version, storage_key, installer_key FROM app_releases
         WHERE target = $1 AND arch = $2 AND source = 'github'",
        p.target,
        p.arch,
    )
    .fetch_all(&st.db)
    .await?;
    for r in rows {
        if Version::parse(&r.version).is_ok_and(|v| !stale(&v)) {
            continue;
        }
        sqlx::query!("DELETE FROM app_releases WHERE id = $1", r.id)
            .execute(&st.db)
            .await?;
        for key in [Some(r.storage_key), r.installer_key].into_iter().flatten() {
            st.storage.delete(&key).await?;
        }
        tracing::info!(platform = p.slug, version = %r.version, "app release from GitHub removed");
    }
    Ok(())
}

/// Платформы, которыми здесь пользуются: по устройствам и по тому, что уже раздавали.
async fn wanted(st: &AppState) -> anyhow::Result<HashSet<&'static str>> {
    let devices = sqlx::query_scalar!(
        "SELECT DISTINCT platform FROM devices
         WHERE revoked_at IS NULL AND COALESCE(last_seen_at, created_at) > now() - interval '60 days'"
    )
    .fetch_all(&st.db)
    .await?;
    let given = sqlx::query!("SELECT DISTINCT target, arch FROM app_releases")
        .fetch_all(&st.db)
        .await?;
    Ok(PLATFORMS
        .iter()
        .filter(|p| {
            // Процессор Mac по устройству не виден: сборку для Intel берём, когда её спросят
            (p.slug != "mac-intel" && devices.iter().any(|d| d == p.os))
                || given
                    .iter()
                    .any(|g| g.target == p.target && g.arch == p.arch)
        })
        .map(|p| p.slug)
        .collect())
}

/// Один обход: убрать отозванное, забрать новое.
pub async fn round(st: &AppState) -> anyhow::Result<()> {
    let Some(assets) = st.app_releases.complete().await else {
        return Ok(());
    };
    let wanted = wanted(st).await?;
    for p in PLATFORMS.iter().filter(|p| wanted.contains(p.slug)) {
        // Старые выпуски за первую страницу списка уходят сами, поэтому отозванным считаем только то, что новее всех
        let top = update_file(p, &assets).map(|a| &a.version);
        forget(st, p, |v| top.is_none_or(|t| v > t)).await?;
        let own = sqlx::query_scalar!(
            "SELECT version FROM app_releases WHERE target = $1 AND arch = $2",
            p.target,
            p.arch,
        )
        .fetch_all(&st.db)
        .await?;
        let own = own.iter().filter_map(|v| Version::parse(v).ok()).max();
        let own = own.unwrap_or(Version::new(0, 0, 0));
        if let Some(fresh) = newer(st, p.target, p.arch, &own).await
            && st.app_updates.claim(p.slug)
        {
            finish(st, fresh).await;
        }
    }
    Ok(())
}

pub fn spawn(st: AppState) {
    if st.config.apps.repo.is_none() {
        return;
    }
    tokio::spawn(async move {
        loop {
            if let Err(e) = round(&st).await {
                tracing::warn!(error = format!("{e:#}"), "app updates from GitHub");
            }
            tokio::time::sleep(EVERY).await;
        }
    });
}
