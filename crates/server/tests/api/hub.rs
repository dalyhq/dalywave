//! Подключение к DalyHub: код, страница админки, вход, телевизор, домашний компьютер, работа без Хаба.

use axum::http::{StatusCode, header};
use dalyhub_protocol::bridge::Manifest;
use dalywave_server::{
    AppState,
    config::HubEnv,
    dalyhub::{
        Talk,
        cli::{self, Command},
    },
    realtime,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    common::{Auth, PUBLIC_URL, TestApp},
    deezer::MODERN_SADNESS,
    fake_hub::{CODE, FakeHub, HOME, TOKEN, bridge, connected},
    mock::{CLIENT_SECRET, Person},
};

const MOON: Uuid = Uuid::from_u128(11);
const VERIFIER: &str = "tv-verifier-0123456789-abcdefghijklmnopqrstuvwxyz";

async fn providers(app: &TestApp) -> Vec<(String, String)> {
    app.get("/api/auth/providers", &Auth::None).await.body["providers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p["id"].as_str().unwrap().into(),
                p["title"].as_str().unwrap().into(),
            )
        })
        .collect()
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn without_a_hub_everything_is_as_before(db: PgPool) {
    let app = TestApp::new(db).await;
    let (_, admin) = app.admin("boss").await;
    let me = app.listener("ann").await;

    assert_eq!(
        providers(&app).await,
        [("dalyrest".into(), "daly.rest".into())]
    );
    let status = app.get("/api/admin/hub", &admin).await;
    assert_eq!(
        status.body,
        json!({ "connected": false, "source": null, "hub": null, "former": [], "moved": [], "agent": null })
    );
    assert_eq!(
        app.get("/api/me/hub", &me).await.body,
        json!({ "connected": false, "name": null, "url": null, "account": false, "sub": null, "agent": null })
    );
    // Моста нет ни для кого, даже с верно выглядящим токеном
    for path in [
        "manifest",
        "feed",
        "rooms",
        "search?q=x",
        "ost-lookup?title=x",
        "music",
        "music/list?id=liked",
        "music/song?id=x",
    ] {
        for auth in [Auth::None, bridge()] {
            let res = app.get(&format!("/api/hub/v1/{path}"), &auth).await;
            assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{path}");
        }
    }
    let res = app
        .post(
            "/api/me/hub/computer",
            json!({ "fingerprint": "f-1234567890", "name": "Мак", "os": "macOS 15" }),
            &me,
        )
        .await;
    assert_eq!((res.status, res.code()), (StatusCode::CONFLICT, "no_hub"));
    let res = app
        .post(
            "/api/admin/hub/move",
            json!({ "from": "https://sso.example.com" }),
            &admin,
        )
        .await;
    assert_eq!((res.status, res.code()), (StatusCode::CONFLICT, "no_hub"));
    let res = tv(&app, "code").await;
    assert_eq!((res.status, res.code()), (StatusCode::CONFLICT, "no_hub"));
    // Отключать нечего — не ошибка
    let res = app.delete("/api/admin/hub", &admin).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn pairing_by_code(db: PgPool) {
    let hub = FakeHub::start().await;
    let app = TestApp::new(db).await;
    let (_, admin) = app.admin("boss").await;
    let ann = app.listener("ann").await;
    let pair = async |url: &str, code: &str| {
        app.post(
            "/api/admin/hub/pair",
            json!({ "url": url, "code": code }),
            &admin,
        )
        .await
    };

    // Не админ, не тот адрес, не тот код, никого по адресу
    let res = app
        .post(
            "/api/admin/hub/pair",
            json!({ "url": hub.url, "code": CODE }),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    for (url, code, status, error) in [
        (
            "http://hub.example.com",
            CODE,
            StatusCode::BAD_REQUEST,
            "bad_url",
        ),
        ("", CODE, StatusCode::BAD_REQUEST, "bad_url"),
        (&hub.url, "PAIR-12", StatusCode::BAD_REQUEST, "bad_code"),
        (
            &hub.url,
            "PAIR-7KQM-4X9V",
            StatusCode::BAD_REQUEST,
            "bad_code",
        ),
        (
            "http://127.0.0.1:9",
            CODE,
            StatusCode::BAD_GATEWAY,
            "hub_unreachable",
        ),
    ] {
        let res = pair(url, code).await;
        assert_eq!((res.status, res.code()), (status, error), "{url} {code}");
    }
    assert!(app.state.home.link().is_none());

    // Люди пишут код без черт и строчными
    let res = pair(&hub.url, " 7kqm4x9t ").await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let info = &res.body["hub"];
    assert_eq!(res.body["source"], "code");
    assert_eq!(
        (&info["name"], &info["state"]),
        (&json!(HOME), &json!("ok"))
    );
    assert_eq!(info["url"], hub.url);
    assert!(info["pairedAt"].is_string() && info["lastSeenAt"].is_string());
    assert_eq!(res.body["agent"]["shared"]["name"], "Мини-сервер");
    // Ни токена, ни секрета — ни в ответе, ни в журнале, ни в базе открытым текстом
    let audit: Vec<Value> = sqlx::query_scalar("SELECT payload FROM audit_events")
        .fetch_all(&app.state.db)
        .await
        .unwrap();
    let stored: String = sqlx::query_scalar("SELECT row_to_json(h)::text FROM hub h")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    let hex = |s: &str| s.bytes().map(|b| format!("{b:02x}")).collect::<String>();
    for text in [
        &res.text,
        &json!(audit).to_string(),
        &stored,
        &format!("{:?}", app.state.home.link()),
    ] {
        for secret in [TOKEN, CLIENT_SECRET] {
            assert!(
                !text.contains(secret) && !text.contains(&hex(secret)),
                "{text}"
            );
        }
    }
    assert!(app.audit_kinds().await.contains(&"hub.paired".into()));

    // Что получил Хаб
    let sent = hub.heard("/api/services/pair").pop().unwrap();
    assert_eq!(sent["code"], CODE);
    assert_eq!(
        sent["redirectUris"],
        json!([format!("{PUBLIC_URL}/api/auth/oidc/hub/callback")])
    );
    let manifest: Manifest = serde_json::from_value(sent["manifest"].clone()).unwrap();
    assert_eq!(manifest.public_url, PUBLIC_URL);
    assert_eq!(manifest.version, env!("CARGO_PKG_VERSION"));

    // Кнопка Хаба — первая, прежняя осталась: за ней ещё живут люди
    assert_eq!(
        providers(&app).await,
        [
            ("hub".into(), HOME.into()),
            ("dalyrest".into(), "daly.rest".into())
        ]
    );

    // Отключили: всё как было
    let res = app.delete("/api/admin/hub?moveBack=false", &admin).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(providers(&app).await.len(), 1);
    let res = app.get("/api/hub/v1/feed", &bridge()).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn sign_in_through_the_hub(db: PgPool) {
    let (app, hub, _) = connected(db).await;
    let ann = Person::new(&MOON.to_string());
    let auth = hub.sign_in(&app, &ann).await;
    let me = app.get("/api/auth/me", &auth).await;
    assert_eq!(
        me.body["roles"],
        json!([]),
        "Хаб не сказал, что доступ открыт"
    );
    assert_eq!(me.body["via"], "oidc");

    // Роль администратора приходит и уходит вместе с ролью в Хабе
    let boss = Person::admin(&MOON.to_string());
    let auth = hub.sign_in(&app, &boss).await;
    let roles = app.get("/api/auth/me", &auth).await.body["roles"].clone();
    assert_eq!(roles, json!(["admin"]));
    let auth = hub.sign_in(&app, &ann).await;
    let roles = app.get("/api/auth/me", &auth).await.body["roles"].clone();
    assert_eq!(roles, json!([]));
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn access_opened_in_the_hub_is_enough_for_a_new_person(db: PgPool) {
    let (app, hub, _) = connected(db).await;
    let roles = async |auth: &Auth| app.get("/api/auth/me", auth).await.body["roles"].clone();
    let person = |n: u128, service| Person {
        service: Some(service),
        ..Person::new(&Uuid::from_u128(n).to_string())
    };
    let auth = hub.sign_in(&app, &person(501, "member")).await;
    assert_eq!(roles(&auth).await, json!(["listener"]));
    // Здешний администратор роль убрал: вход её не возвращает
    let id: Uuid = app.user_id(&auth).await.parse().unwrap();
    sqlx::query("UPDATE users SET roles = '{}' WHERE id = $1")
        .bind(id)
        .execute(&app.state.db)
        .await
        .unwrap();
    let auth = hub.sign_in(&app, &person(501, "member")).await;
    assert_eq!(roles(&auth).await, json!([]));

    // Право администратора Хаб потом заберёт, а слушать человек останется
    let boss = Person {
        roles: vec!["admin".into()],
        ..person(502, "admin")
    };
    let auth = hub.sign_in(&app, &boss).await;
    let both = roles(&auth).await;
    assert_eq!(both.as_array().unwrap().len(), 2, "{both}");
    let auth = hub.sign_in(&app, &person(502, "member")).await;
    assert_eq!(roles(&auth).await, json!(["listener"]));

    // Первый вход — с телевизора
    let code = hub.provider.approve_tv(&person(503, "member"), VERIFIER);
    let res = tv(&app, &code).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let auth = Auth::Bearer(res.body["token"].as_str().unwrap().into());
    assert_eq!(roles(&auth).await, json!(["listener"]));

    // Незнакомое значение доступа не даёт
    let auth = hub.sign_in(&app, &person(504, "guest")).await;
    assert_eq!(roles(&auth).await, json!([]));
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn hub_access_changes_nothing_for_those_who_were_here(db: PgPool) {
    let (app, hub, _) = connected(db).await;
    let roles = async |auth: &Auth| app.get("/api/auth/me", auth).await.body["roles"].clone();
    // Тот же claim от другого провайдера ничего не значит
    let ann = Person {
        service: Some("member"),
        ..Person::new("ann")
    };
    let before = Auth::Cookie(app.login(&ann).await);
    assert_eq!(roles(&before).await, json!([]));

    // Анну нашли по почте: она здесь была, и ролей ей не дали нарочно
    let same = Person {
        sub: MOON.to_string(),
        ..ann
    };
    sqlx::query("UPDATE users SET email_verified = true WHERE email = $1")
        .bind(&same.email)
        .execute(&app.state.db)
        .await
        .unwrap();
    let after = hub.sign_in(&app, &same).await;
    assert_eq!(app.user_id(&after).await, app.user_id(&before).await);
    assert_eq!(roles(&after).await, json!([]));
}

async fn tv(app: &TestApp, code: &str) -> crate::common::Resp {
    app.post(
        "/api/auth/hub/code",
        json!({ "code": code, "codeVerifier": VERIFIER, "name": " Телевизор в гостиной ", "platform": "tvos" }),
        &Auth::None,
    )
    .await
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn television_signs_in_with_a_hub_code(db: PgPool) {
    let (app, hub, _) = connected(db).await;
    let (id, _) = hub.listener(&app, MOON).await;
    let person = Person::new(&MOON.to_string());

    let code = hub.provider.approve_tv(&person, VERIFIER);
    let res = tv(&app, &code).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    let auth = Auth::Bearer(res.body["token"].as_str().unwrap().into());
    let me = app.get("/api/auth/me", &auth).await;
    assert_eq!(me.body["user"]["id"], id.to_string());
    assert_eq!(me.body["via"], "device");
    let device: (String, String) =
        sqlx::query_as("SELECT name, platform FROM devices WHERE user_id = $1")
            .bind(id)
            .fetch_one(&app.state.db)
            .await
            .unwrap();
    assert_eq!(device, ("Телевизор в гостиной".into(), "tvos".into()));

    // Второй раз тот же код, чужой verifier, выдуманный код — отказ без подробностей
    let other = hub
        .provider
        .approve_tv(&person, "another-verifier-0123456789-abcdefghijklmnop");
    for code in [code.as_str(), &other, "made-up"] {
        let res = tv(&app, code).await;
        assert_eq!(
            (res.status, res.code()),
            (StatusCode::UNAUTHORIZED, "denied")
        );
    }
    // Заблокирован здесь — телевизор тоже не войдёт
    sqlx::query("UPDATE users SET disabled = true WHERE id = $1")
        .bind(id)
        .execute(&app.state.db)
        .await
        .unwrap();
    let res = tv(&app, &hub.provider.approve_tv(&person, VERIFIER)).await;
    assert_eq!(res.code(), "denied");
    // Перебор упирается в ограничение частоты
    let mut last = StatusCode::OK;
    for _ in 0..20 {
        last = tv(&app, "guess").await.status;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn home_computer_of_a_person(db: PgPool) {
    let (app, hub, admin) = connected(db).await;
    let (_, ann) = hub.listener(&app, MOON).await;

    let res = app.get("/api/me/hub", &ann).await;
    assert_eq!(
        res.body,
        json!({
            "connected": true, "name": HOME, "url": hub.url, "account": true, "sub": MOON,
            "agent": {
                "own": { "name": "Ноутбук Анны", "online": true, "homeNetwork": false },
                "shared": { "name": "Мини-сервер", "online": true, "homeNetwork": true },
            },
        })
    );
    // Ответ Хаба помнится: второй вопрос до него не доходит
    let asked = hub.heard("agent/status").len();
    app.get("/api/me/hub", &ann).await;
    assert_eq!(hub.heard("agent/status").len(), asked);
    // Администратор вошёл через прежний центр: аккаунта в Хабе у него здесь нет
    let res = app.get("/api/me/hub", &admin).await;
    assert_eq!(
        (&res.body["account"], &res.body["sub"]),
        (&json!(false), &Value::Null)
    );
    assert_eq!(res.body["agent"]["own"], Value::Null);

    let bind = async |auth: &Auth, fingerprint: &str| {
        app.post(
            "/api/me/hub/computer",
            json!({ "fingerprint": fingerprint, "name": "Мак", "os": "macOS 15" }),
            auth,
        )
        .await
    };
    let res = bind(&ann, "f-1234567890").await;
    assert_eq!(res.status, StatusCode::CREATED, "{}", res.text);
    assert_eq!(
        res.body,
        json!({
            "machineId": Uuid::from_u128(700), "token": "dham_test", "hubUrl": hub.url,
            "tunnelUrl": format!("{}/api/agent/tunnel", hub.url), "sub": MOON,
        })
    );
    let sent = hub.heard("agent/machines").pop().unwrap();
    assert_eq!(sent["sub"], json!(MOON), "от имени самого человека");
    // После привязки прежний ответ о компьютерах забыт
    app.get("/api/me/hub", &ann).await;
    assert_eq!(hub.heard("agent/status").len(), asked + 1);

    let res = bind(&ann, "f").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    let res = bind(&admin, "f-1234567890").await;
    assert_eq!(
        (res.status, res.code()),
        (StatusCode::CONFLICT, "no_hub_account")
    );
    hub.set(|s| s.no_access = true);
    let res = bind(&ann, "f-1234567890").await;
    assert_eq!(res.code(), "no_hub_account");
    hub.set(|s| s.broken = Some(StatusCode::BAD_GATEWAY));
    let res = bind(&ann, "f-1234567890").await;
    assert_eq!(
        (res.status, res.code()),
        (StatusCode::BAD_GATEWAY, "hub_unreachable")
    );
    // Хаб молчит — страница приложения всё равно открывается
    app.state.home.forget_agent();
    let res = app.get("/api/me/hub", &ann).await;
    assert_eq!(
        (&res.body["connected"], &res.body["agent"]),
        (&json!(true), &Value::Null)
    );
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn state_follows_the_last_talk(db: PgPool) {
    let (app, hub, admin) = connected(db).await;
    let state = async || {
        app.state.home.forget_agent();
        let res = app.get("/api/admin/hub", &admin).await;
        assert_eq!(res.status, StatusCode::OK);
        res.body["hub"]["state"].as_str().unwrap().to_string()
    };
    assert_eq!(state().await, "ok");
    hub.set(|s| s.broken = Some(StatusCode::SERVICE_UNAVAILABLE));
    assert_eq!(state().await, "silent");
    hub.set(|s| s.broken = Some(StatusCode::UNAUTHORIZED));
    assert_eq!(state().await, "denied");
    // Хаб пришёл сам с верным токеном: снова на связи
    hub.set(|s| s.broken = None);
    let res = app.get("/api/hub/v1/manifest", &bridge()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(app.state.home.talk().0, Talk::Ok);
    let m: Manifest = serde_json::from_value(res.body).unwrap();
    assert_eq!(m.public_url, PUBLIC_URL);
    assert!(m.health.iter().any(|h| h.id == "db"), "{:?}", m.health);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn connection_from_the_environment(db: PgPool) {
    let hub = FakeHub::start().await;
    let (url, oidc) = (hub.url.clone(), hub.provider.provider_config("hub", HOME));
    let app = TestApp::with(db, |c| {
        c.oidc.push(oidc);
        c.hub = Some(HubEnv {
            url,
            token: TOKEN.into(),
        });
    })
    .await;
    let (_, admin) = app.admin("boss").await;
    let res = app.get("/api/admin/hub", &admin).await;
    assert_eq!(
        (&res.body["source"], &res.body["hub"]["name"]),
        (&json!("env"), &json!(HOME))
    );
    assert_eq!(providers(&app).await[0].0, "hub");
    for res in [
        app.post(
            "/api/admin/hub/pair",
            json!({ "url": hub.url, "code": CODE }),
            &admin,
        )
        .await,
        app.delete("/api/admin/hub", &admin).await,
    ] {
        assert_eq!(
            (res.status, res.code()),
            (StatusCode::CONFLICT, "hub_by_env")
        );
    }
    let res = app.get("/api/hub/v1/feed", &bridge()).await;
    assert_eq!(res.status, StatusCode::OK);
    hub.listener(&app, MOON).await;
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn running_server_notices_the_command(db: PgPool) {
    let hub = FakeHub::start().await;
    let app = TestApp::new(db.clone()).await;
    realtime::spawn_listener(app.state.db.clone(), app.state.hub.clone());
    dalywave_server::dalyhub::spawn(app.state.clone());
    let noticed = async |on: bool| {
        for _ in 0..200 {
            if app.state.home.link().is_some() == on {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        panic!("the running server has not noticed");
    };
    // Слушателю нужно время подписаться, а команде — свой процесс: здесь его изображает второе состояние
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let other = AppState::new(db, crate::common::config()).unwrap();
    let pair = Command::Pair {
        url: hub.url.clone(),
        code: CODE.into(),
        internal_url: None,
        move_from: None,
    };
    cli::run(&other, pair).await.unwrap();
    noticed(true).await;
    cli::run(&other, Command::Unpair { move_back: true })
        .await
        .unwrap();
    noticed(false).await;
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn hub_gets_a_picture_instead_of_a_redirect(db: PgPool) {
    let (app, _hub, admin) = connected(db).await;
    let album = app.resolve("album", MODERN_SADNESS, &admin).await;
    let url = album["image"]["medium"].as_str().unwrap();
    let res = app.get(url, &Auth::None).await;
    assert_eq!(res.status, StatusCode::FOUND, "людям — как раньше");
    let res = app.get(url, &bridge()).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert!(
        res.headers[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("image/")
    );
    assert!(res.bytes.len() > 1000);
    // Больше токен моста ничего не открывает
    for path in ["/api/auth/me", "/api/admin/hub", "/api/home", "/api/me/hub"] {
        let res = app.get(path, &bridge()).await;
        assert_eq!(res.status, StatusCode::UNAUTHORIZED, "{path}");
    }
}
