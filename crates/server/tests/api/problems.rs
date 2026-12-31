//! «Сообщить о проблеме»: что видит администратор, что уходит в Sentry, повтор и отказ.

use std::sync::{Arc, Mutex};

use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{Method, StatusCode},
    routing::post,
};
use base64::{Engine, prelude::BASE64_STANDARD};
use dalywave_server::problems::Dsn;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Auth, TestApp};

#[derive(Clone, Default)]
struct Receiver {
    got: Arc<Mutex<Vec<Value>>>,
    /// Посылки целиком: в них бывает снимок.
    raw: Arc<Mutex<Vec<Bytes>>>,
    answers: Arc<Mutex<Vec<StatusCode>>>,
}

fn jpeg() -> Vec<u8> {
    let mut out = std::io::Cursor::new(vec![]);
    image::RgbImage::from_pixel(2000, 1000, image::Rgb([20, 40, 60]))
        .write_to(&mut out, image::ImageFormat::Jpeg)
        .unwrap();
    // Метка EXIF сразу после начала файла: на её месте у снимков с телефона лежат координаты
    let mut data = out.into_inner();
    let exif = b"\xff\xe1\x00\x14Exif\0\0secret place";
    data.splice(2..2, exif.iter().copied());
    data
}

impl Receiver {
    /// `answers` — ответы по очереди, дальше 200.
    async fn start(answers: &[StatusCode]) -> (Self, String) {
        let me = Self::default();
        *me.answers.lock().unwrap() = answers.to_vec();
        let router = Router::new()
            .route(
                "/api/1/envelope/",
                post(|State(r): State<Receiver>, b: Bytes| async move {
                    let event = b.split(|c| *c == b'\n').nth(2).unwrap();
                    let event = serde_json::from_slice(event).unwrap();
                    r.got.lock().unwrap().push(event);
                    r.raw.lock().unwrap().push(b);
                    let mut answers = r.answers.lock().unwrap();
                    if answers.is_empty() {
                        StatusCode::OK
                    } else {
                        answers.remove(0)
                    }
                }),
            )
            .with_state(me.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://test@{}/1", listener.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        (me, url)
    }

    fn got(&self) -> Vec<Value> {
        self.got.lock().unwrap().clone()
    }

    async fn wait(&self, n: usize) -> Vec<Value> {
        for _ in 0..100 {
            if self.got().len() >= n {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        }
        self.got()
    }
}

async fn tell(app: &TestApp, text: &str, auth: &Auth) -> StatusCode {
    let body = json!({ "text": text, "screen": "player" });
    app.post("/api/problems", body, auth).await.status
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn only_the_admin_sees_who_and_what(db: PgPool) {
    let app = TestApp::with(db, |c| c.apps.repo = Some("someone/fork".into())).await;
    let listener = app.listener("vera").await;
    let (_, admin) = app.admin("boss").await;
    let me = app.get("/api/auth/me", &listener).await;
    assert_eq!(me.body["problems"], "server");

    assert_eq!(tell(&app, "  ", &listener).await, StatusCode::BAD_REQUEST);
    assert_eq!(
        tell(&app, &"я".repeat(2001), &listener).await,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        tell(&app, "Тихо", &Auth::None).await,
        StatusCode::UNAUTHORIZED
    );
    let text = "Музыка на music.example.org замолкает";
    assert_eq!(tell(&app, text, &listener).await, StatusCode::NO_CONTENT);

    let res = app.get("/api/admin/problems", &listener).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = app.get("/api/admin/problems", &admin).await;
    assert_eq!(res.body["repository"], "someone/fork");
    let p = &res.body["items"][0];
    assert_eq!(p["text"], text);
    assert_eq!(p["outgoing"], "Музыка на [address] замолкает");
    assert_eq!(
        (p["platform"].as_str(), p["screen"].as_str()),
        (Some("web"), Some("player"))
    );
    // Отправка выключена: ждать нечего
    assert_eq!(p["waiting"], false);

    let uri = format!("/api/admin/problems/{}/resolve", p["id"].as_str().unwrap());
    assert_eq!(
        app.post(&uri, json!({}), &listener).await.status,
        StatusCode::FORBIDDEN
    );
    for _ in 0..2 {
        assert_eq!(
            app.post(&uri, json!({}), &admin).await.status,
            StatusCode::NO_CONTENT
        );
    }
    let kinds = app.audit_kinds().await;
    assert_eq!(kinds.iter().filter(|k| *k == "problem.resolved").count(), 1);
    let open = app.get("/api/admin/problems", &admin).await;
    assert_eq!(open.body["items"], json!([]));
    let all = app.get("/api/admin/problems?all=true", &admin).await;
    assert!(all.body["items"][0]["resolvedAt"].is_string());
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn developers_get_no_person_and_no_server(db: PgPool) {
    let (receiver, url) = Receiver::start(&[StatusCode::SERVICE_UNAVAILABLE]).await;
    let app = TestApp::with(db, |c| c.problems = Some(Dsn::parse(&url).unwrap())).await;
    let listener = app.listener("vera").await;
    let me = app.get("/api/auth/me", &listener).await;
    assert_eq!(me.body["problems"], "developers");
    assert_eq!(
        tell(&app, "Пауза не работает", &listener).await,
        StatusCode::NO_CONTENT
    );

    let got = receiver.wait(1).await;
    let feedback = &got[0]["contexts"]["feedback"];
    assert_eq!(feedback["message"], "Пауза не работает");
    assert_eq!(got[0]["tags"]["screen"], "player");
    // Ни имени, ни адреса сервера, ни полей, по которым их можно найти
    let mut keys: Vec<_> = got[0].as_object().unwrap().keys().cloned().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "breadcrumbs",
            "contexts",
            "event_id",
            "level",
            "platform",
            "release",
            "sdk",
            "tags",
            "timestamp",
            "user"
        ]
    );
    assert!(!got[0].to_string().contains("vera"));
    // Иначе Sentry допишет город сервера
    assert_eq!(got[0]["user"], json!({ "geo": {} }));
    assert_eq!(got[0]["sdk"]["settings"]["infer_ip"], "never");

    // Sentry не ответил: то же сообщение уходит снова с тем же id
    sqlx::query("UPDATE problems SET send_at = now()")
        .execute(&app.state.db)
        .await
        .unwrap();
    dalywave_server::problems::send(&app.state).await.unwrap();
    let got = receiver.wait(2).await;
    assert_eq!(got[0]["event_id"], got[1]["event_id"]);
    let left: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM problems WHERE sent_at IS NULL OR send_at IS NOT NULL",
    )
    .fetch_one(&app.state.db)
    .await
    .unwrap();
    assert_eq!(left, 0);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn a_refusal_is_final_and_a_flood_is_stopped(db: PgPool) {
    let (receiver, url) = Receiver::start(&[StatusCode::BAD_REQUEST]).await;
    let app = TestApp::with(db, |c| c.problems = Some(Dsn::parse(&url).unwrap())).await;
    let listener = app.listener("vera").await;
    assert_eq!(tell(&app, "Раз", &listener).await, StatusCode::NO_CONTENT);
    receiver.wait(1).await;
    for _ in 0..50 {
        let waiting: i64 =
            sqlx::query_scalar("SELECT count(*) FROM problems WHERE send_at IS NOT NULL")
                .fetch_one(&app.state.db)
                .await
                .unwrap();
        if waiting == 0 {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
    }
    dalywave_server::problems::send(&app.state).await.unwrap();
    assert_eq!(receiver.got().len(), 1);
    assert_eq!(tell(&app, "Два", &listener).await, StatusCode::NO_CONTENT);
    assert_eq!(tell(&app, "Три", &listener).await, StatusCode::NO_CONTENT);
    assert_eq!(
        tell(&app, "Четыре", &listener).await,
        StatusCode::TOO_MANY_REQUESTS
    );
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn a_person_or_the_admin_turns_sending_off(db: PgPool) {
    let (receiver, url) = Receiver::start(&[StatusCode::SERVICE_UNAVAILABLE]).await;
    let app = TestApp::with(db, |c| c.problems = Some(Dsn::parse(&url).unwrap())).await;
    let listener = app.listener("vera").await;
    let (_, admin) = app.admin("boss").await;

    // Человек выключил у себя: видит только администратор
    let off = json!({ "shareProblems": false });
    let res = app
        .call(Method::PATCH, "/api/settings", Some(off), &listener)
        .await;
    assert_eq!(res.body["shareProblems"], false);
    tell(&app, "Только администратору", &listener).await;
    let res = app.get("/api/admin/problems", &admin).await;
    assert_eq!(res.body["items"][0]["waiting"], false);

    let on = json!({ "shareProblems": true });
    app.call(Method::PATCH, "/api/settings", Some(on), &listener)
        .await;
    tell(&app, "Ждёт отправки", &listener).await;
    assert_eq!(receiver.wait(1).await.len(), 1);

    // Администратор выключил всем: ждавшее уже не уйдёт, даже если включить снова
    let off = json!({ "problemsToDevelopers": false });
    let res = app
        .call(Method::PATCH, "/api/admin/settings", Some(off), &admin)
        .await;
    assert_eq!(res.body["problemsToDevelopers"], false);
    let me = app.get("/api/auth/me", &listener).await;
    assert_eq!(me.body["problems"], "server");
    sqlx::query("UPDATE problems SET send_at = now() WHERE send_at IS NOT NULL")
        .execute(&app.state.db)
        .await
        .unwrap();
    dalywave_server::problems::send(&app.state).await.unwrap();
    let on = json!({ "problemsToDevelopers": true });
    app.call(Method::PATCH, "/api/admin/settings", Some(on), &admin)
        .await;
    dalywave_server::problems::send(&app.state).await.unwrap();
    let res = app.get("/api/admin/problems", &admin).await;
    let items = res.body["items"].as_array().unwrap();
    assert!(items.iter().all(|p| p["waiting"] == false));
    assert_eq!(receiver.got().len(), 1);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn a_report_carries_versions_steps_and_a_clean_shot(db: PgPool) {
    let (receiver, url) = Receiver::start(&[]).await;
    let app = TestApp::with(db, |c| c.problems = Some(Dsn::parse(&url).unwrap())).await;
    let listener = app.listener("vera").await;
    let (_, admin) = app.admin("boss").await;
    let bad = json!({ "text": "Тихо", "shot": BASE64_STANDARD.encode("не картинка") });
    let res = app.post("/api/problems", bad, &listener).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);

    let body = json!({
        "text": "Тихо", "screen": "player", "app": "0.1.9 (7)",
        "shot": BASE64_STANDARD.encode(jpeg()),
        "trail": [
            { "ago": 9, "kind": "screen", "what": "album" },
            { "ago": 4, "kind": "api", "what": "GET /api/albums/42?q=Маяк 502" },
            { "ago": 1, "kind": "screen", "what": "Ночной Трамвай" },
        ],
    });
    let res = app.post("/api/problems", body, &listener).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);

    let got = receiver.wait(1).await;
    assert_eq!(got[0]["release"], "dalywave@0.1.9");
    assert_eq!(got[0]["tags"]["client.version"], "0.1.9 (7)");
    assert_eq!(
        got[0]["tags"]["server.version"],
        dalywave_server_version(&app, &listener).await
    );
    assert_eq!(
        got[0]["contexts"]["steps"]["before"],
        "-9s album\n-4s GET /api/albums/{id} 502"
    );
    let crumbs = got[0]["breadcrumbs"]["values"].as_array().unwrap();
    assert_eq!(crumbs.len(), 2);
    assert_eq!(crumbs[1]["category"], "api");

    let res = app.get("/api/admin/problems", &admin).await;
    let p = &res.body["items"][0];
    assert_eq!(p["shot"], true);
    assert_eq!(p["trail"][1]["what"], "GET /api/albums/{id} 502");
    let uri = format!("/api/admin/problems/{}/shot", p["id"].as_str().unwrap());
    assert_eq!(app.get(&uri, &listener).await.status, StatusCode::FORBIDDEN);
    let raw = receiver.raw.lock().unwrap()[0].clone();
    let at = raw
        .windows(3)
        .position(|w| w == b"\xff\xd8\xff")
        .expect("снимок в посылке");
    let sent = &raw[at..raw.len() - 1];
    assert!(!sent.windows(6).any(|w| w == b"secret"));
    let img = image::load_from_memory(sent).unwrap();
    assert_eq!((img.width(), img.height()), (1600, 800));
    let head = String::from_utf8_lossy(&raw[..at]).into_owned();
    assert!(
        head.contains("screenshot.jpg") && head.contains(&format!("\"length\":{}", sent.len()))
    );
    let kept: Vec<u8> = sqlx::query_scalar("SELECT shot FROM problems")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(kept, sent);
    let missing = format!("/api/admin/problems/{}/shot", uuid::Uuid::now_v7());
    assert_eq!(
        app.get(&missing, &admin).await.status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn the_server_address_needs_a_yes(db: PgPool) {
    let (receiver, url) = Receiver::start(&[]).await;
    let app = TestApp::with(db, |c| {
        c.problems = Some(Dsn::parse(&url).unwrap());
    })
    .await;
    let listener = app.listener("vera").await;
    let (_, admin) = app.admin("boss").await;
    let set = async |on: bool| {
        let patch = json!({ "errorsToDevelopers": true, "addressToDevelopers": on });
        app.call(Method::PATCH, "/api/admin/settings", Some(patch), &admin)
            .await
    };
    let send = async |n: usize| {
        tell(&app, "Тихо", &listener).await;
        receiver.wait(n - 1).await;
        let body = json!({ "kind": "TypeError", "message": "x" });
        app.post("/api/errors", body, &listener).await;
        receiver.wait(n).await
    };
    let settings = app.get("/api/admin/settings", &admin).await;
    assert_eq!(settings.body["addressToDevelopers"], false);

    set(false).await;
    let off = send(2).await;
    let id: uuid::Uuid = sqlx::query_scalar("SELECT installation FROM server_settings")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(off.len(), 2);
    for (event, raw) in off.iter().zip(receiver.raw.lock().unwrap().iter()) {
        assert_eq!(event["tags"]["server.id"], id.to_string());
        assert!(!String::from_utf8_lossy(raw).contains("localhost:3400"));
    }

    assert_eq!(set(true).await.body["addressToDevelopers"], true);
    let on = send(4).await;
    assert_eq!(on.len(), 4);
    for event in &on[2..] {
        assert_eq!(event["tags"]["server.id"], id.to_string());
        assert_eq!(event["tags"]["server.url"], "http://localhost:3400");
    }
}

async fn dalywave_server_version(app: &TestApp, auth: &Auth) -> Value {
    app.get("/api/healthz", auth).await.body["version"].clone()
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn app_errors_leave_only_when_both_agree(db: PgPool) {
    let (receiver, url) = Receiver::start(&[]).await;
    let app = TestApp::with(db, |c| c.problems = Some(Dsn::parse(&url).unwrap())).await;
    let listener = app.listener("vera").await;
    let (_, admin) = app.admin("boss").await;
    let fail = async |message: &str| {
        let body = json!({
            "kind": "TypeError", "message": message, "screen": "player", "app": "0.1.9",
            "frames": [{ "file": "_nuxt/a.js", "function": "play", "line": 1, "column": 42 }],
        });
        app.post("/api/errors", body, &listener).await.status
    };

    // По умолчанию выключено
    let me = app.get("/api/auth/me", &listener).await;
    assert_eq!(me.body["errors"], false);
    assert_eq!(fail("Первая").await, StatusCode::NO_CONTENT);

    let on = json!({ "errorsToDevelopers": true });
    let res = app
        .call(Method::PATCH, "/api/admin/settings", Some(on), &admin)
        .await;
    assert_eq!(res.body["errorsToDevelopers"], true);
    let me = app.get("/api/auth/me", &listener).await;
    assert_eq!(me.body["errors"], true);

    // Человек выключил у себя
    for (share, message) in [(false, "Вторая"), (true, "Нет vera на music.example.org")]
    {
        let patch = json!({ "shareProblems": share });
        app.call(Method::PATCH, "/api/settings", Some(patch), &listener)
            .await;
        assert_eq!(fail(message).await, StatusCode::NO_CONTENT);
    }
    let got = receiver.wait(1).await;
    assert_eq!(got.len(), 1);
    let error = &got[0]["exception"]["values"][0];
    assert_eq!(error["value"], "Нет [name] на [address]");
    assert_eq!(
        error["stacktrace"]["frames"][0]["filename"],
        "app:///_nuxt/a.js"
    );
    assert_eq!(got[0]["platform"], "javascript");
    assert_eq!(got[0]["user"], json!({ "geo": {} }));

    for _ in 0..9 {
        assert_eq!(fail("Ещё").await, StatusCode::NO_CONTENT);
    }
    assert_eq!(fail("Лишняя").await, StatusCode::TOO_MANY_REQUESTS);
}
