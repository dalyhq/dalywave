//! «Сообщить о проблеме»: что видит администратор, что уходит в Sentry, повтор и отказ.

use std::sync::{Arc, Mutex};

use axum::{
    Router,
    extract::State,
    http::{Method, StatusCode},
    routing::post,
};
use dalywave_server::problems::Dsn;
use serde_json::{Value, json};
use sqlx::PgPool;

use crate::common::{Auth, TestApp};

#[derive(Clone, Default)]
struct Receiver {
    got: Arc<Mutex<Vec<Value>>>,
    answers: Arc<Mutex<Vec<StatusCode>>>,
}

impl Receiver {
    /// `answers` — ответы по очереди, дальше 200.
    async fn start(answers: &[StatusCode]) -> (Self, String) {
        let me = Self::default();
        *me.answers.lock().unwrap() = answers.to_vec();
        let router = Router::new()
            .route(
                "/api/1/envelope/",
                post(|State(r): State<Receiver>, b: String| async move {
                    let event = serde_json::from_str(b.lines().nth(2).unwrap()).unwrap();
                    r.got.lock().unwrap().push(event);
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
            "contexts", "event_id", "level", "platform", "release", "sdk", "tags"
        ]
    );
    assert!(!got[0].to_string().contains("vera"));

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
