use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use axum::{Json, Router, http::StatusCode, response::IntoResponse, routing::get};
use dalywave_server::config::AppsConfig;
use serde_json::json;
use sqlx::PgPool;

use crate::{
    common::{Auth, TestApp},
    mock::Person,
};

const TOKEN: &str = "release-token-0123456789abcdef0123456789abcdef";
const SIG: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZQo=";

async fn app(db: PgPool) -> TestApp {
    TestApp::with(db, |c| c.release_token = Some(TOKEN.into())).await
}

fn release(version: &str, file: &str) -> serde_json::Value {
    json!({
        "target": "darwin",
        "arch": "aarch64",
        "version": version,
        "fileName": file,
        "signature": SIG,
        "notes": format!("Что нового в {version}"),
    })
}

/// Выпуск как в конвейере: ссылка на загрузку, файл в хранилище, регистрация.
async fn publish(app: &TestApp, version: &str, file: &str) {
    let auth = Auth::Bearer(TOKEN.into());
    let res = app
        .post(
            "/api/releases/uploads",
            json!({ "target": "darwin", "arch": "aarch64", "version": version, "fileName": file }),
            &auth,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let key = res.body["key"].as_str().unwrap().to_string();
    // Конвейер кладёт файл по подписанной ссылке; в тесте — прямо в хранилище в памяти
    app.state
        .storage
        .put(&key, vec![1u8; 64], "application/gzip", None)
        .await
        .unwrap();
    let res = app
        .post("/api/releases", release(version, file), &auth)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn releases_need_the_release_token(db: PgPool) {
    // Токена в настройках нет — выпускать нельзя никому
    let off = TestApp::new(db.clone()).await;
    let body = release("0.2.0", "DalyWave.app.tar.gz");
    for auth in [Auth::None, Auth::Bearer(TOKEN.into())] {
        let res = off.post("/api/releases", body.clone(), &auth).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{}", res.text);
    }

    let app = app(db).await;
    let res = app
        .post("/api/releases", body.clone(), &Auth::Bearer("wrong".into()))
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.code(), "unauthorized");
    // Сессия админа сюда тоже не подходит
    let (_, admin) = app.admin("boss").await;
    let res = app.post("/api/releases/uploads", body, &admin).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn upload_link_and_validation(db: PgPool) {
    let app = app(db).await;
    let auth = Auth::Bearer(TOKEN.into());
    let res = app
        .post(
            "/api/releases/uploads",
            json!({ "target": "windows", "arch": "x86_64", "version": "v0.2.0", "fileName": "DalyWave_0.2.0_x64-setup.exe" }),
            &auth,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(
        res.body["key"],
        "releases/windows/x86_64/0.2.0/DalyWave_0.2.0_x64-setup.exe"
    );
    let url = res.body["url"].as_str().unwrap();
    assert!(
        url.contains("/dalywave/releases/windows/x86_64/0.2.0/DalyWave_0.2.0_x64-setup.exe?"),
        "{url}"
    );
    assert!(url.contains("X-Amz-Expires=3600"), "{url}");
    assert!(res.body["expiresAt"].is_string());

    for (patch, what) in [
        (json!({ "target": "ios" }), "target"),
        (json!({ "arch": "arm64" }), "arch"),
        (json!({ "version": "0.2" }), "version"),
        (json!({ "fileName": "../escape.exe" }), "file"),
        (json!({ "fileName": "a/b.exe" }), "file"),
    ] {
        let mut body = json!({ "target": "darwin", "arch": "aarch64", "version": "0.2.0", "fileName": "DalyWave.app.tar.gz" });
        for (k, v) in patch.as_object().unwrap() {
            body[k] = v.clone();
        }
        let res = app.post("/api/releases/uploads", body, &auth).await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{what}: {}", res.text);
        assert_eq!(res.code(), "bad_request");
    }

    // Регистрация без загруженного файла и с неверной подписью
    let res = app
        .post(
            "/api/releases",
            release("0.2.0", "DalyWave.app.tar.gz"),
            &auth,
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.code(), "not_uploaded");
    let mut body = release("0.2.0", "DalyWave.app.tar.gz");
    body["signature"] = json!("not a signature!");
    let res = app.post("/api/releases", body, &auth).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn check_returns_the_newest_release(db: PgPool) {
    let app = app(db).await;
    let check = |v: &str| format!("/api/updates/darwin/aarch64/{v}");
    // Выпусков нет — 204, как ждёт плагин Tauri
    assert_eq!(
        app.get(&check("0.1.0"), &Auth::None).await.status,
        StatusCode::NO_CONTENT
    );

    publish(&app, "0.2.0", "DalyWave.app.tar.gz").await;
    // 0.10.0 новее 0.9.0: порядок SemVer, а не строк
    publish(&app, "0.9.0", "DalyWave.app.tar.gz").await;
    publish(&app, "0.10.0", "DalyWave.app.tar.gz").await;

    let res = app.get(&check("0.1.0"), &Auth::None).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.headers["cache-control"], "no-store");
    assert_eq!(res.body["version"], "0.10.0");
    assert_eq!(res.body["notes"], "Что нового в 0.10.0");
    assert_eq!(res.body["signature"], SIG);
    assert!(res.body["pub_date"].is_string(), "{}", res.text);
    let url = res.body["url"].as_str().unwrap();
    assert!(
        url.contains("/releases/darwin/aarch64/0.10.0/DalyWave.app.tar.gz?"),
        "{url}"
    );
    assert!(url.contains("X-Amz-Expires=21600"), "{url}");

    for current in ["0.10.0", "0.11.0", "1.0.0"] {
        assert_eq!(
            app.get(&check(current), &Auth::None).await.status,
            StatusCode::NO_CONTENT,
            "{current}"
        );
    }
    // Другая платформа выпусков не видит
    assert_eq!(
        app.get("/api/updates/windows/x86_64/0.1.0", &Auth::None)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let res = app.get(&check("latest"), &Auth::None).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);

    // Повторная сборка той же версии заменяет выпуск
    let auth = Auth::Bearer(TOKEN.into());
    let mut body = release("0.10.0", "DalyWave.app.tar.gz");
    body["notes"] = json!("Исправлено");
    let res = app.post("/api/releases", body, &auth).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["sizeBytes"], 64);
    let res = app.get(&check("0.9.0"), &Auth::None).await;
    assert_eq!(res.body["notes"], "Исправлено");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM app_releases")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(count, 3);
}

/// Файл в хранилище по ссылке от сервера — как его кладёт конвейер.
async fn upload_file(app: &TestApp, target: &str, arch: &str, version: &str, file: &str) {
    let res = app
        .post(
            "/api/releases/uploads",
            json!({ "target": target, "arch": arch, "version": version, "fileName": file }),
            &Auth::Bearer(TOKEN.into()),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let key = res.body["key"].as_str().unwrap().to_string();
    app.state
        .storage
        .put(&key, vec![7u8; 128], "application/octet-stream", None)
        .await
        .unwrap();
}

/// Выпуск macOS с образом диска: архив обновления и `.dmg` рядом.
async fn publish_mac(app: &TestApp, version: &str) {
    let dmg = format!("DalyWave_{version}_aarch64.dmg");
    upload_file(app, "darwin", "aarch64", version, "DalyWave.app.tar.gz").await;
    upload_file(app, "darwin", "aarch64", version, &dmg).await;
    let mut body = release(version, "DalyWave.app.tar.gz");
    body["installerFileName"] = json!(dmg);
    let res = app
        .post("/api/releases", body, &Auth::Bearer(TOKEN.into()))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["installerSizeBytes"], 128);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn installers_are_registered_with_the_release(db: PgPool) {
    let app = app(db).await;
    let auth = Auth::Bearer(TOKEN.into());
    // Установщик не загружен — выпуск не регистрируется
    upload_file(&app, "darwin", "aarch64", "0.2.0", "DalyWave.app.tar.gz").await;
    let mut body = release("0.2.0", "DalyWave.app.tar.gz");
    body["installerFileName"] = json!("DalyWave_0.2.0_aarch64.dmg");
    let res = app.post("/api/releases", body.clone(), &auth).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{}", res.text);
    assert_eq!(res.code(), "not_uploaded");
    // Архив обновления — не установщик
    body["installerFileName"] = json!("DalyWave.app.tar.gz");
    let res = app.post("/api/releases", body, &auth).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);

    // Windows: установщик NSIS и есть файл обновления
    let exe = "DalyWave_0.2.0_x64-setup.exe";
    upload_file(&app, "windows", "x86_64", "0.2.0", exe).await;
    let res = app
        .post(
            "/api/releases",
            json!({
                "target": "windows", "arch": "x86_64", "version": "0.2.0",
                "fileName": exe, "installerFileName": exe, "signature": SIG,
            }),
            &auth,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["sizeBytes"], 128);
    assert_eq!(res.body["installerSizeBytes"], 128);

    // Автообновление установщика не замечает: тот же ответ, что и раньше
    publish_mac(&app, "0.2.0").await;
    let res = app
        .get("/api/updates/darwin/aarch64/0.1.0", &Auth::None)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let url = res.body["url"].as_str().unwrap();
    assert!(url.contains("/0.2.0/DalyWave.app.tar.gz?"), "{url}");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn downloads_for_people_with_a_role(db: PgPool) {
    let app = app(db).await;
    // Без входа и без ролей — нельзя, как и весь каталог
    let res = app.get("/api/downloads", &Auth::None).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let res = app.get("/api/downloads/mac/latest", &Auth::None).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    let stranger = Auth::Cookie(app.login(&Person::new("stranger")).await);
    let res = app.get("/api/downloads", &stranger).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.code(), "no_access");

    let me = app.listener("fan").await;
    // Выпусков ещё нет — пусто, скачать нечего
    let res = app.get("/api/downloads", &me).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["apps"], json!([]));
    let res = app.get("/api/downloads/mac/latest", &me).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Выпуск без установщика (прежний конвейер) скачать нельзя, а с установщиком — можно,
    // и самый новый по SemVer
    publish(&app, "0.30.0", "DalyWave.app.tar.gz").await;
    publish_mac(&app, "0.2.0").await;
    publish_mac(&app, "0.10.0").await;
    publish_mac(&app, "0.9.0").await;
    let res = app.get("/api/downloads", &me).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let apps = res.body["apps"].as_array().unwrap();
    assert_eq!(apps.len(), 1, "{}", res.text);
    let mac = &apps[0];
    assert_eq!(mac["platform"], "mac");
    assert_eq!(mac["os"], "macos");
    assert_eq!(mac["arch"], "aarch64");
    assert_eq!(mac["version"], "0.10.0");
    assert_eq!(mac["sizeBytes"], 128);
    assert_eq!(mac["fileName"], "DalyWave-0.10.0.dmg");
    assert_eq!(mac["minOsVersion"], "15");
    assert_eq!(mac["url"], "/api/downloads/mac/latest");
    assert!(mac["publishedAt"].is_string());

    let res = app.get("/api/downloads/mac/latest", &me).await;
    assert_eq!(res.status, StatusCode::FOUND, "{}", res.text);
    assert_eq!(res.headers["cache-control"], "no-store");
    let url = res.location();
    assert!(
        url.contains("/releases/darwin/aarch64/0.10.0/DalyWave_0.10.0_aarch64.dmg?"),
        "{url}"
    );
    assert!(url.contains("X-Amz-Expires=900"), "{url}");
    assert!(
        url.contains("filename%3D%22DalyWave-0.10.0.dmg%22"),
        "{url}"
    );
    // Windows ещё не выпущен; платформы linux на сайте нет
    for path in [
        "/api/downloads/windows/latest",
        "/api/downloads/linux/latest",
    ] {
        let res = app.get(path, &me).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{path}");
    }
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn stream_deck_plugin_is_a_release_without_signature(db: PgPool) {
    let app = app(db).await;
    let auth = Auth::Bearer(TOKEN.into());
    let me = app.listener("fan").await;
    let file = "DalyWave_0.2.0.streamDeckPlugin";

    // Пары не смешиваются: плагин — только streamdeck/universal
    for (target, arch) in [
        ("streamdeck", "x86_64"),
        ("darwin", "universal"),
        ("streamdeck", "aarch64"),
    ] {
        let res = app
            .post(
                "/api/releases/uploads",
                json!({ "target": target, "arch": arch, "version": "0.2.0", "fileName": file }),
                &auth,
            )
            .await;
        assert_eq!(res.status, StatusCode::BAD_REQUEST, "{target}/{arch}");
    }

    upload_file(&app, "streamdeck", "universal", "0.2.0", file).await;
    // Установщик плагина — тот же файл, и только .streamDeckPlugin
    let plugin = |installer: Option<&str>| {
        json!({
            "target": "streamdeck", "arch": "universal", "version": "0.2.0",
            "fileName": file, "installerFileName": installer,
        })
    };
    let res = app.post("/api/releases", plugin(None), &auth).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
    upload_file(&app, "streamdeck", "universal", "0.2.0", "DalyWave.dmg").await;
    let res = app
        .post("/api/releases", plugin(Some("DalyWave.dmg")), &auth)
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);
    // Приложениям подпись по-прежнему нужна
    upload_file(&app, "darwin", "aarch64", "0.2.0", "DalyWave.app.tar.gz").await;
    let mut unsigned = release("0.2.0", "DalyWave.app.tar.gz");
    unsigned["signature"] = json!("");
    let res = app.post("/api/releases", unsigned, &auth).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "{}", res.text);

    // Без подписи — можно
    let res = app.post("/api/releases", plugin(Some(file)), &auth).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["target"], "streamdeck");
    assert_eq!(res.body["installerSizeBytes"], 128);

    // Плагин может спросить о новой версии
    let res = app
        .get("/api/updates/streamdeck/universal/0.1.0", &Auth::None)
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.body["version"], "0.2.0");
    let res = app
        .get("/api/updates/streamdeck/universal/0.2.0", &Auth::None)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    // На сайте — после Mac
    publish_mac(&app, "0.2.0").await;
    let res = app.get("/api/downloads", &me).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let apps = res.body["apps"].as_array().unwrap();
    let slugs: Vec<_> = apps
        .iter()
        .map(|a| a["platform"].as_str().unwrap())
        .collect();
    assert_eq!(slugs, ["mac", "streamdeck"]);
    let deck = &apps[1];
    assert_eq!(deck["os"], "streamdeck");
    assert_eq!(deck["arch"], "universal");
    assert_eq!(deck["fileName"], "DalyWave-0.2.0.streamDeckPlugin");
    assert_eq!(deck["minOsVersion"], "7.6");
    assert_eq!(deck["url"], "/api/downloads/streamdeck/latest");
    let res = app.get("/api/downloads/streamdeck/latest", &me).await;
    assert_eq!(res.status, StatusCode::FOUND, "{}", res.text);
    let url = res.location();
    assert!(
        url.contains("/releases/streamdeck/universal/0.2.0/DalyWave_0.2.0.streamDeckPlugin?"),
        "{url}"
    );
    assert!(
        url.contains("filename%3D%22DalyWave-0.2.0.streamDeckPlugin%22"),
        "{url}"
    );
}

/// Заглушка GitHub: выпуски проекта и счётчик запросов; `down` — отвечает 403, как при исчерпанном лимите.
async fn github(down: bool) -> (AppsConfig, Arc<AtomicUsize>) {
    let file = |tag: &str, name: &str, state: &str| {
        json!({
            "name": name, "size": 1000, "state": state,
            "browser_download_url": format!("https://github.com/dalyhq/dalywave/releases/download/{tag}/{name}"),
        })
    };
    let release = |tag: &str, prerelease: bool, assets: Vec<serde_json::Value>| {
        json!({ "tag_name": tag, "draft": false, "prerelease": prerelease,
                "published_at": "2026-12-26T10:00:00Z", "assets": assets })
    };
    let body = json!([
        release(
            "v0.9.0",
            true,
            vec![file("v0.9.0", "DalyWave-0.9.0.dmg", "uploaded")]
        ),
        release(
            "v0.8.0-rc.1",
            false,
            vec![file("v0.8.0-rc.1", "DalyWave-0.8.0-rc.1.dmg", "uploaded")]
        ),
        release(
            "sidecar-7",
            false,
            vec![file("sidecar-7", "DalyWave-0.7.0.dmg", "uploaded")]
        ),
        // Без Mac: установщик для него остаётся от прежнего выпуска
        release(
            "v0.4.0",
            false,
            vec![
                file("v0.4.0", "DalyWave-0.4.0-Setup.exe", "uploaded"),
                file("v0.4.0", "DalyWave-0.4.0.dmg", "starter"),
                file("v0.4.0", "SHA256SUMS", "uploaded"),
            ]
        ),
        release(
            "v0.3.0",
            false,
            vec![
                file("v0.3.0", "DalyWave-0.3.0.dmg", "uploaded"),
                file("v0.3.0", "DalyWave-0.3.0.apk", "uploaded"),
            ]
        ),
    ]);
    let hits = Arc::new(AtomicUsize::new(0));
    let seen = hits.clone();
    let app = Router::new().route(
        "/repos/dalyhq/dalywave/releases",
        get(move || {
            seen.fetch_add(1, Ordering::SeqCst);
            let body = body.clone();
            async move {
                if down {
                    StatusCode::FORBIDDEN.into_response()
                } else {
                    Json(body).into_response()
                }
            }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let api_url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let config = AppsConfig {
        api_url,
        ..AppsConfig::default()
    };
    (config, hits)
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn installers_come_from_github(db: PgPool) {
    let (apps, hits) = github(false).await;
    let app = TestApp::with(db, |c| {
        c.release_token = Some(TOKEN.into());
        c.apps = apps;
    })
    .await;
    let me = app.listener("fan").await;
    let list = async || {
        let res = app.get("/api/downloads", &me).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
        res.body["apps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| {
                let s = |k: &str| a[k].as_str().unwrap().to_string();
                (s("platform"), s("version"), s("url"))
            })
            .collect::<Vec<_>>()
    };
    let link = |v: &str, name: &str| {
        format!("https://github.com/dalyhq/dalywave/releases/download/v{v}/{name}")
    };
    let row = |p: &str, v: &str, url: String| (p.to_string(), v.to_string(), url);
    let windows = row(
        "windows",
        "0.4.0",
        link("0.4.0", "DalyWave-0.4.0-Setup.exe"),
    );
    let android = row("android", "0.3.0", link("0.3.0", "DalyWave-0.3.0.apk"));
    let mac = row("mac", "0.3.0", link("0.3.0", "DalyWave-0.3.0.dmg"));
    assert_eq!(
        list().await,
        [mac.clone(), windows.clone(), android.clone()]
    );
    let res = app.get("/api/downloads/mac/latest", &me).await;
    assert_eq!(res.status, StatusCode::FOUND, "{}", res.text);
    assert_eq!(res.location(), mac.2);

    // Выпущенное на сам сервер старее GitHub не показывается, той же версии или новее — показывается
    publish_mac(&app, "0.2.0").await;
    assert_eq!(list().await, [mac, windows.clone(), android.clone()]);
    publish_mac(&app, "0.3.0").await;
    let own = row("mac", "0.3.0", "/api/downloads/mac/latest".into());
    assert_eq!(list().await, [own, windows, android]);
    let res = app.get("/api/downloads/mac/latest", &me).await;
    assert!(
        res.location().contains("/releases/darwin/"),
        "{}",
        res.location()
    );

    // Все ответы — с одного запроса к GitHub
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn github_is_optional(db: PgPool) {
    // GitHub отказал: список открывается с тем, что выпущено на сервер, и повторов подряд нет
    let (apps, hits) = github(true).await;
    let app = TestApp::with(db, |c| {
        c.release_token = Some(TOKEN.into());
        c.apps = apps;
    })
    .await;
    let me = app.listener("fan").await;
    for _ in 0..3 {
        let res = app.get("/api/downloads", &me).await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
        assert_eq!(res.body["apps"], json!([]));
    }
    publish_mac(&app, "0.2.0").await;
    let res = app.get("/api/downloads", &me).await;
    assert_eq!(res.body["apps"][0]["url"], "/api/downloads/mac/latest");
    assert_eq!(hits.load(Ordering::SeqCst), 1);
}

/// GitHub с настоящими файлами: `(тег, файлы)`; сумма — от `honest`, отдаётся — `body`.
struct File {
    name: String,
    body: Vec<u8>,
    honest: Vec<u8>,
}

fn file(name: &str, body: &str) -> File {
    File {
        name: name.into(),
        body: body.into(),
        honest: body.into(),
    }
}

/// Полный выпуск: Mac, Windows и Android, с подписями.
fn full(v: &str) -> (String, Vec<File>) {
    let files = vec![
        file(&format!("DalyWave-{v}.app.tar.gz"), &format!("архив {v}")),
        file(&format!("DalyWave-{v}.app.tar.gz.sig"), &format!("{SIG}\n")),
        file(&format!("DalyWave-{v}.dmg"), &format!("образ {v}")),
        file(&format!("DalyWave-{v}-Setup.exe"), &format!("MZ {v}")),
        file(&format!("DalyWave-{v}-Setup.exe.sig"), SIG),
        file(&format!("DalyWave-{v}.apk"), &format!("apk {v}")),
    ];
    (v.into(), files)
}

async fn github_with(releases: Vec<(String, Vec<File>)>) -> AppsConfig {
    use sha2::{Digest, Sha256};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let api_url = format!("http://{}", listener.local_addr().unwrap());
    let mut app = Router::new();
    let mut list = vec![];
    for (v, files) in releases {
        let mut assets = vec![];
        for f in files {
            let path = format!("/files/v{v}/{}", f.name);
            assets.push(json!({
                "name": f.name, "size": f.honest.len(), "state": "uploaded",
                "digest": format!("sha256:{}", hex::encode(Sha256::digest(&f.honest))),
                "browser_download_url": format!("{api_url}{path}"),
            }));
            app = app.route(&path, get(move || async move { f.body }));
        }
        list.push(json!({
            "tag_name": format!("v{v}"), "published_at": "2026-12-31T10:00:00Z", "assets": assets,
            "body": format!("## What's new\n\n- **Новое** в {v}\n\n## Install the server\n\ndocker"),
        }));
    }
    let app = app.route(
        "/repos/dalyhq/dalywave/releases",
        get(move || async move { Json(list) }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    AppsConfig {
        api_url,
        ..AppsConfig::default()
    }
}

/// Домашний сервер без R2: файлы — в своей папке. Новый вызов с той же базой — перезапуск сервера.
async fn home(db: &PgPool, dir: &std::path::Path, apps: AppsConfig) -> TestApp {
    let path = dir.to_owned();
    TestApp::with(db.clone(), |c| {
        c.release_token = Some(TOKEN.into());
        c.storage.kind = dalywave_server::config::StorageKind::Fs;
        c.storage.path = path;
        c.apps = apps;
    })
    .await
}

/// Скачать по ссылке из ответа — так же, как приложение.
async fn fetch(app: &TestApp, url: &str) -> String {
    let path = &url[url.find("/api/files/").expect(url)..];
    let res = app.get(path, &Auth::None).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.text
}

async fn stored(app: &TestApp) -> Vec<String> {
    sqlx::query_scalar("SELECT target || ' ' || version FROM app_releases ORDER BY 1")
        .fetch_all(&app.state.db)
        .await
        .unwrap()
}

/// Дождаться, пока сервер заберёт файл в фоне.
async fn taken(app: &TestApp, what: &str) {
    for _ in 0..500 {
        if stored(app).await.iter().any(|s| s == what) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("{what} не забран: {:?}", stored(app).await);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn github_release_reaches_installed_apps(db: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let apps = github_with(vec![full("0.3.1"), full("0.3.0")]).await;
    let app = home(&db, dir.path(), apps).await;

    // Первому — ссылка на GitHub, тем временем сервер забирает файл
    let mac = "/api/updates/darwin/aarch64/0.2.0";
    let res = app.get(mac, &Auth::None).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.headers["cache-control"], "no-store");
    assert_eq!(res.body["version"], "0.3.1");
    assert_eq!(res.body["notes"], "- Новое в 0.3.1");
    assert_eq!(res.body["signature"], SIG);
    let url = res.body["url"].as_str().unwrap();
    assert!(
        url.ends_with("/files/v0.3.1/DalyWave-0.3.1.app.tar.gz"),
        "{url}"
    );

    // Дальше — со своего сервера, в том же виде
    taken(&app, "darwin 0.3.1").await;
    let res = app.get(mac, &Auth::None).await;
    assert_eq!(res.body["version"], "0.3.1");
    assert_eq!(res.body["notes"], "- Новое в 0.3.1");
    assert_eq!(res.body["signature"], SIG);
    assert_eq!(
        fetch(&app, res.body["url"].as_str().unwrap()).await,
        "архив 0.3.1"
    );
    let res = app
        .get("/api/updates/darwin/aarch64/0.3.1", &Auth::None)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    // Установщик для людей пришёл вместе с обновлением
    let me = app.listener("fan").await;
    let res = app.get("/api/downloads/mac/latest", &me).await;
    assert_eq!(fetch(&app, &res.location()).await, "образ 0.3.1");

    // Обход берёт только то, чем здесь пользуются
    dalywave_server::app_updates::round(&app.state)
        .await
        .unwrap();
    assert_eq!(stored(&app).await, ["darwin 0.3.1"]);
    app.get("/api/updates/windows/x86_64/0.2.0", &Auth::None)
        .await;
    taken(&app, "windows 0.3.1").await;
    app.get("/api/updates/android/universal/0.3.0", &Auth::None)
        .await;
    taken(&app, "android 0.3.1").await;

    // Вышла 0.4.0: приходит сама, прежняя уходит вместе с файлами
    let app = home(
        &db,
        dir.path(),
        github_with(vec![full("0.4.0"), full("0.3.1")]).await,
    )
    .await;
    dalywave_server::app_updates::round(&app.state)
        .await
        .unwrap();
    assert_eq!(
        stored(&app).await,
        ["android 0.4.0", "darwin 0.4.0", "windows 0.4.0"]
    );
    let left = |v: &str| {
        dir.path()
            .join(format!("releases/darwin/aarch64/{v}"))
            .exists()
    };
    assert!(left("0.4.0") && !left("0.3.1"));
    let res = app
        .get("/api/updates/windows/x86_64/0.2.0", &Auth::None)
        .await;
    assert_eq!(
        fetch(&app, res.body["url"].as_str().unwrap()).await,
        "MZ 0.4.0"
    );

    // 0.4.0 отозвали: сервер её больше не раздаёт
    let app = home(&db, dir.path(), github_with(vec![full("0.3.1")]).await).await;
    dalywave_server::app_updates::round(&app.state)
        .await
        .unwrap();
    assert_eq!(
        stored(&app).await,
        ["android 0.3.1", "darwin 0.3.1", "windows 0.3.1"]
    );
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn broken_github_files_are_not_kept(db: PgPool) {
    let dir = tempfile::tempdir().unwrap();
    let mut bad = full("0.3.1");
    // Архив Mac испорчен по дороге, у Windows нет подписи
    bad.1[0].body = "архив 0.3.X".into();
    bad.1.retain(|f| f.name != "DalyWave-0.3.1-Setup.exe.sig");
    let app = home(&db, dir.path(), github_with(vec![bad]).await).await;
    let res = app
        .get("/api/updates/windows/x86_64/0.2.0", &Auth::None)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    for _ in 0..3 {
        let res = app
            .get("/api/updates/darwin/aarch64/0.2.0", &Auth::None)
            .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert!(stored(&app).await.is_empty());
    assert!(!dir.path().join("releases").exists());

    // GitHub молчит — взятое раньше остаётся
    let app = home(&db, dir.path(), github_with(vec![full("0.3.1")]).await).await;
    app.get("/api/updates/darwin/aarch64/0.2.0", &Auth::None)
        .await;
    taken(&app, "darwin 0.3.1").await;
    let app = home(&db, dir.path(), github(true).await.0).await;
    dalywave_server::app_updates::round(&app.state)
        .await
        .unwrap();
    assert_eq!(stored(&app).await, ["darwin 0.3.1"]);

    // Своя сборка той же или новой версии важнее
    publish(&app, "0.3.2", "DalyWave.app.tar.gz").await;
    let app = home(&db, dir.path(), github_with(vec![full("0.3.1")]).await).await;
    dalywave_server::app_updates::round(&app.state)
        .await
        .unwrap();
    let res = app
        .get("/api/updates/darwin/aarch64/0.2.0", &Auth::None)
        .await;
    assert_eq!(res.body["version"], "0.3.2");
}
