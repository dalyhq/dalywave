//! Приложения для компьютера с сайта: меню аккаунта → «Приложения для компьютера».
//!
//! Установщики кладёт конвейер выпусков вместе с файлами автообновления ([`super::updates`],
//! `installerFileName`). Скачивать могут только свои — любой человек с ролью (слой
//! `require_access`), как и весь каталог. `GET /api/downloads/{platform}/latest` отвечает
//! редиректом на подписанную ссылку хранилища: файл в сотни мегабайт идёт мимо сервера, а имя
//! файла у человека — `DalyWave-0.2.0.dmg`, а не ключ из хранилища. Плагин Stream Deck — такая же
//! «платформа» (`streamdeck`): один `.streamDeckPlugin` для Mac и Windows.
//!
//! Пока сервер не забрал новый выпуск к себе ([`crate::app_updates`]), ссылка ведёт прямо на файл выпуска
//! GitHub ([`crate::app_releases`]). Файл выпуска узнаётся по имени — тому
//! же, что получает человек с сервера ([`download_name`]).

use std::{collections::HashMap, time::Duration};

use axum::{
    Router,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{DateTime, Utc};
use dalyhub_protocol::bridge::{self, Build};
use dalywave_protocol::ErrorBody;
use semver::Version;
use serde::Serialize;
use utoipa::ToSchema;

use super::updates::storage_unavailable;
use crate::{
    app_releases::Asset,
    error::{AppError, AppResult},
    extract::{Json, Path},
    state::AppState,
};

/// Ссылку открывают сразу после редиректа; хранилище проверяет срок только в начале скачивания,
/// поэтому медленная загрузка не обрывается.
pub const LINK_TTL: Duration = Duration::from_secs(15 * 60);

/// Платформа на сайте: имя в адресе, платформа и архитектура выпуска (как у плагина обновлений),
/// система и её минимальная версия.
pub(crate) struct Platform {
    pub slug: &'static str,
    pub target: &'static str,
    pub arch: &'static str,
    pub os: &'static str,
    /// macOS — `deploymentTarget` в apps/apple/project.yml, у выпусков до 0.2.0 — [`MAC_OLD_MIN_OS`];
    /// Windows — `TargetPlatformMinVersion` в apps/windows/App/App.csproj
    min_os: &'static str,
    /// Добавка к имени файла: Intel-сборку не спутать с Apple silicon
    suffix: &'static str,
    /// Расширение файла как есть (регистр важен для Stream Deck); нет — берётся из ключа
    ext: Option<&'static str>,
}

const MAC_MIN_OS: &str = "15";
/// Приложения на Tauri, выпуски до 0.2.0
const MAC_OLD_MIN_OS: &str = "13";

pub(crate) const PLATFORMS: [Platform; 5] = [
    Platform {
        slug: "mac",
        target: "darwin",
        arch: "aarch64",
        os: "macos",
        min_os: MAC_MIN_OS,
        suffix: "",
        ext: None,
    },
    Platform {
        slug: "mac-intel",
        target: "darwin",
        arch: "x86_64",
        os: "macos",
        min_os: MAC_MIN_OS,
        suffix: "-Intel",
        ext: None,
    },
    Platform {
        slug: "windows",
        target: "windows",
        arch: "x86_64",
        os: "windows",
        min_os: "10",
        suffix: "",
        ext: None,
    },
    Platform {
        slug: "android",
        target: super::updates::ANDROID,
        arch: super::updates::UNIVERSAL,
        os: "android",
        min_os: "8",
        suffix: "",
        ext: Some("apk"),
    },
    // Плагин Stream Deck: SDK 3 (Node.js 24) и экран Neo — Stream Deck 7.6 (Software.MinimumVersion в
    // apps/streamdeck/scripts/assets.ts)
    Platform {
        slug: "streamdeck",
        target: super::updates::STREAMDECK,
        arch: super::updates::UNIVERSAL,
        os: "streamdeck",
        min_os: "7.6",
        suffix: "",
        ext: Some("streamDeckPlugin"),
    },
];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/downloads", get(desktop_apps))
        .route("/downloads/{platform}/latest", get(desktop_app_latest))
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AppDownload {
    /// `mac` (Apple silicon), `mac-intel`, `windows`, `android`, `streamdeck` (плагин Stream Deck)
    pub platform: String,
    /// `macos`, `windows`, `android` или `streamdeck`
    pub os: String,
    /// `aarch64`, `x86_64` или `universal` (Android и плагин)
    pub arch: String,
    pub version: String,
    pub published_at: DateTime<Utc>,
    /// Размер установщика
    pub size_bytes: i64,
    /// Под каким именем файл сохранится, например `DalyWave-0.2.0.dmg`
    pub file_name: String,
    /// Минимальная версия системы: `13` — macOS 13, `10` — Windows 10, `8` — Android 8.0, `7.6` — Stream Deck
    pub min_os_version: String,
    /// Скачать: редирект на файл этого сервера или прямая ссылка на файл выпуска GitHub
    pub url: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Downloads {
    /// Платформы, для которых есть установщик; порядок — Mac, Mac Intel, Windows, Stream Deck
    pub apps: Vec<AppDownload>,
}

struct Installer {
    version: Version,
    file: File,
    size: i64,
    published_at: DateTime<Utc>,
}

enum File {
    /// Ключ в хранилище сервера
    Stored(String),
    /// Имя и ссылка на файл выпуска GitHub
    Github { name: String, url: String },
}

impl Installer {
    fn file_name(&self, p: &Platform) -> String {
        match &self.file {
            File::Stored(key) => download_name(p, &self.version, key),
            File::Github { name, .. } => name.clone(),
        }
    }
}

fn min_os(p: &Platform, version: &Version) -> &'static str {
    if p.os == "macos" && *version < Version::new(0, 2, 0) {
        MAC_OLD_MIN_OS
    } else {
        p.min_os
    }
}

/// Самый новый установщик платформы в выпусках GitHub; `assets` — от нового к старому.
pub(crate) fn github_file<'a>(p: &Platform, assets: &'a [Asset]) -> Option<&'a Asset> {
    assets.iter().find(|a| {
        let known = p.ext.is_some()
            || a.name.rsplit_once('.').is_some_and(|(_, ext)| match p.os {
                "windows" => ext == "exe" || ext == "msi",
                _ => ext == "dmg",
            });
        known && a.name == download_name(p, &a.version, &a.name)
    })
}

/// Архив обновления Mac: `DalyWave-0.3.1.app.tar.gz`, `DalyWave-0.3.1-Intel.app.tar.gz`.
pub(crate) fn mac_archive_name(p: &Platform, version: &Version) -> String {
    format!("DalyWave-{version}{}.app.tar.gz", p.suffix)
}

fn github_installer(p: &Platform, assets: &[Asset]) -> Option<Installer> {
    let a = github_file(p, assets)?;
    Some(Installer {
        version: a.version.clone(),
        file: File::Github {
            name: a.name.clone(),
            url: a.url.clone(),
        },
        size: a.size,
        published_at: a.published_at,
    })
}

/// Что показать на сайте: выпуск этого сервера, а на GitHub — только если он новее.
async fn latest(st: &AppState) -> AppResult<Vec<(&'static Platform, Installer)>> {
    let mut stored = installers(st).await?;
    let assets = st.app_releases.assets().await;
    Ok(PLATFORMS
        .iter()
        .filter_map(|p| {
            let own = stored.remove(&(p.target.to_string(), p.arch.to_string()));
            let github = github_installer(p, &assets);
            let best = match (own, github) {
                (Some(own), Some(github)) if github.version > own.version => github,
                (Some(own), _) => own,
                (None, github) => github?,
            };
            Some((p, best))
        })
        .collect())
}

/// Приложения для страницы «Приложения» в DalyHub. Файл с этого сервера отдаётся только вошедшим, поэтому при равных
/// версиях ссылка ведёт на открытый выпуск GitHub. Плагин Stream Deck Хаб не показывает.
pub async fn builds(st: &AppState) -> Vec<Build> {
    let mut stored = installers(st).await.unwrap_or_default();
    let assets = st.app_releases.assets().await;
    PLATFORMS
        .iter()
        .filter_map(|p| {
            let (platform, system) = match p.slug {
                "mac" => (bridge::Platform::Mac, "macOS"),
                "mac-intel" => (bridge::Platform::Mac, "Intel, macOS"),
                "windows" => (bridge::Platform::Windows, "Windows"),
                "android" => (bridge::Platform::Android, "Android"),
                _ => return None,
            };
            let own = stored.remove(&(p.target.to_string(), p.arch.to_string()));
            let best = match (own, github_installer(p, &assets)) {
                (Some(own), Some(github)) if github.version >= own.version => github,
                (Some(own), _) => own,
                (None, github) => github?,
            };
            Some(Build {
                platform,
                url: match &best.file {
                    File::Stored(_) => {
                        format!("{}/api/downloads/{}/latest", st.config.public_url, p.slug)
                    }
                    File::Github { url, .. } => url.clone(),
                },
                version: Some(best.version.to_string()),
                size_bytes: u64::try_from(best.size).ok(),
                store: None,
                needs: Some(format!("{system} {}", min_os(p, &best.version))),
            })
        })
        .collect()
}

/// Самый новый выпуск с установщиком у каждой пары (платформа, архитектура).
async fn installers(st: &AppState) -> AppResult<HashMap<(String, String), Installer>> {
    let rows = sqlx::query!(
        r#"SELECT target, arch, version, installer_key AS "key!", installer_size AS "size!", published_at
           FROM app_releases WHERE installer_key IS NOT NULL"#,
    )
    .fetch_all(&st.db)
    .await?;
    let mut out: HashMap<(String, String), Installer> = HashMap::new();
    for r in rows {
        // Порядок SemVer строками в SQL не выразить; кривую версию сервер принять не мог
        let Ok(version) = Version::parse(&r.version) else {
            continue;
        };
        let slot = (r.target, r.arch);
        if out.get(&slot).is_some_and(|cur| cur.version >= version) {
            continue;
        }
        out.insert(
            slot,
            Installer {
                version,
                file: File::Stored(r.key),
                size: r.size,
                published_at: r.published_at,
            },
        );
    }
    Ok(out)
}

/// Имя файла у человека: `DalyWave-0.2.0.dmg`, `DalyWave-0.2.0-Intel.dmg`, `DalyWave-0.2.0-Setup.exe`,
/// `DalyWave-0.2.0.streamDeckPlugin`.
fn download_name(p: &Platform, version: &Version, key: &str) -> String {
    let ext = match p.ext {
        Some(ext) => ext.to_string(),
        None => key
            .rsplit_once('.')
            .map(|(_, e)| e.to_ascii_lowercase())
            .unwrap_or_default(),
    };
    let setup = if ext == "exe" { "-Setup" } else { "" };
    format!("DalyWave-{version}{}{setup}.{ext}", p.suffix)
}

#[utoipa::path(
    get,
    path = "/api/downloads",
    tag = "system",
    responses(
        (status = 200, description = "Последние установщики приложений для компьютера", body = Downloads),
        (status = 401, description = "Нужен вход", body = ErrorBody),
        (status = 403, description = "`no_access` — ролей ещё нет", body = ErrorBody),
    ),
)]
pub async fn desktop_apps(State(st): State<AppState>) -> AppResult<Json<Downloads>> {
    let apps = latest(&st)
        .await?
        .into_iter()
        .map(|(p, i)| AppDownload {
            platform: p.slug.into(),
            os: p.os.into(),
            arch: p.arch.into(),
            file_name: i.file_name(p),
            version: i.version.to_string(),
            published_at: i.published_at,
            size_bytes: i.size,
            min_os_version: min_os(p, &i.version).into(),
            url: match i.file {
                File::Stored(_) => format!("/api/downloads/{}/latest", p.slug),
                File::Github { url, .. } => url,
            },
        })
        .collect();
    Ok(Json(Downloads { apps }))
}

#[utoipa::path(
    get,
    path = "/api/downloads/{platform}/latest",
    tag = "system",
    params(("platform" = String, Path, description = "`mac`, `mac-intel`, `windows`, `android` или `streamdeck`")),
    responses(
        (status = 302, description = "Редирект на установщик в хранилище (ссылка живёт 15 минут, файл сохранится как `DalyWave-<версия>.dmg`) или на файл выпуска GitHub"),
        (status = 401, description = "Нужен вход", body = ErrorBody),
        (status = 403, description = "`no_access` — ролей ещё нет", body = ErrorBody),
        (status = 404, description = "Неизвестная платформа или установщика ещё нет", body = ErrorBody),
    ),
)]
pub async fn desktop_app_latest(
    State(st): State<AppState>,
    Path(platform): Path<String>,
) -> AppResult<Response> {
    let (p, i) = latest(&st)
        .await?
        .into_iter()
        .find(|(p, _)| p.slug == platform)
        .ok_or(AppError::NotFound)?;
    let url = match &i.file {
        File::Stored(key) => st
            .storage
            .presign_download(key, LINK_TTL, &i.file_name(p))
            .await
            .map_err(storage_unavailable)?
            .to_string(),
        File::Github { url, .. } => url.clone(),
    };
    // Подписанная ссылка со сроком: кешировать редирект нельзя
    Ok((
        StatusCode::FOUND,
        [
            (header::LOCATION, url),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
    )
        .into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        let v = Version::parse("0.2.0").unwrap();
        let [mac, intel, win, android, deck] = &PLATFORMS;
        let key = "releases/darwin/aarch64/0.2.0/DalyWave_0.2.0_aarch64.dmg";
        assert_eq!(download_name(mac, &v, key), "DalyWave-0.2.0.dmg");
        assert_eq!(download_name(intel, &v, key), "DalyWave-0.2.0-Intel.dmg");
        let key = "releases/windows/x86_64/0.2.0/DalyWave_0.2.0_x64-setup.exe";
        assert_eq!(download_name(win, &v, key), "DalyWave-0.2.0-Setup.exe");
        assert_eq!(download_name(win, &v, "a/b.MSI"), "DalyWave-0.2.0.msi");
        let key = "releases/android/universal/0.2.0/DalyWave_0.2.0_universal.apk";
        assert_eq!(download_name(android, &v, key), "DalyWave-0.2.0.apk");
        let key = "releases/streamdeck/universal/0.2.0/DalyWave_0.2.0.streamdeckplugin";
        assert_eq!(
            download_name(deck, &v, key),
            "DalyWave-0.2.0.streamDeckPlugin"
        );
    }

    /// Минимальная macOS на сайте — та же, что в сборке
    #[test]
    fn mac_minimum_matches_the_build() {
        let project = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/apple/project.yml");
        let project = std::fs::read_to_string(project).unwrap();
        assert!(
            project.contains(&format!("macOS: \"{MAC_MIN_OS}.0\"")),
            "{MAC_MIN_OS}"
        );
        let mac = &PLATFORMS[0];
        assert_eq!(min_os(mac, &Version::new(0, 1, 19)), "13");
        assert_eq!(min_os(mac, &Version::new(0, 2, 0)), "15");
    }
}
