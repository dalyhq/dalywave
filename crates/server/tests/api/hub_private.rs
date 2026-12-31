//! Приватная сессия, общая с DalyHub, и очередь сообщений Хабу: что уходит, что нет и сколько раз.

use std::time::Duration;

use axum::http::{Method, StatusCode};
use chrono::Utc;
use dalywave_server::{
    dalyhub::{self, Talk, private},
    social,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    common::{Auth, PUBLIC_URL, TestApp},
    fake_hub::{FakeHub, bridge, connected},
    hub_shelf::Shelf,
    mock::Person,
};

const ANN: Uuid = Uuid::from_u128(31);
const BEN: Uuid = Uuid::from_u128(32);
/// За это время ушло бы всё, что должно уйти.
const QUIET: Duration = Duration::from_millis(900);

/// Сервер, который живёт как настоящий: слушает события и сам разговаривает с Хабом.
async fn alive(db: PgPool) -> (TestApp, FakeHub) {
    let (app, hub, _) = connected(db).await;
    app.serve().await;
    dalyhub::spawn(app.state.clone());
    // Слушателю событий нужно время подписаться
    tokio::time::sleep(Duration::from_millis(500)).await;
    (app, hub)
}

async fn switch(app: &TestApp, auth: &Auth, to: &str) {
    let res = app
        .call(
            Method::PATCH,
            "/api/friends/privacy",
            Some(json!({ "privateSession": to })),
            auth,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
}

async fn hub_says(app: &TestApp, sub: Uuid, on: bool) {
    let body = json!({ "sub": sub, "access": true, "admin": false, "maxAgeRating": null, "privateSession": on });
    let res = app.post("/api/hub/v1/people", body, &bridge()).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
}

async fn is_private(app: &TestApp, auth: &Auth) -> (bool, Value) {
    let body = app.get("/api/friends/privacy", auth).await.body;
    (
        body["privateSession"].as_bool().unwrap(),
        body["privateUntil"].clone(),
    )
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn private_session_goes_both_ways_without_an_echo(db: PgPool) {
    let (app, hub) = alive(db).await;
    let (_, ann) = hub.listener(&app, ANN).await;

    // Отсюда — в Хаб, один раз
    switch(&app, &ann, "hours6").await;
    assert_eq!(
        hub.wait("private", 1).await,
        [json!({ "sub": ANN, "on": true })]
    );
    // Хаб разослал это всем сервисам и нам тоже: срок, выбранный здесь, цел, обратно ничего не ушло
    hub_says(&app, ANN, true).await;
    assert!(is_private(&app, &ann).await.1.is_string());
    switch(&app, &ann, "off").await;
    assert_eq!(
        hub.wait("private", 2).await[1],
        json!({ "sub": ANN, "on": false })
    );
    tokio::time::sleep(QUIET).await;
    assert_eq!(hub.heard("private").len(), 2);

    // Из Хаба — сюда: без срока и без ответа обратно
    hub_says(&app, ANN, true).await;
    assert_eq!(is_private(&app, &ann).await, (true, Value::Null));
    hub_says(&app, ANN, true).await;
    hub_says(&app, ANN, false).await;
    assert!(!is_private(&app, &ann).await.0);
    tokio::time::sleep(QUIET).await;
    assert_eq!(
        hub.heard("private").len(),
        2,
        "пришедшее от Хаба вернулось ему же"
    );
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn expiry_is_told_as_off(db: PgPool) {
    let (app, hub) = alive(db).await;
    let (id, ann) = hub.listener(&app, ANN).await;
    switch(&app, &ann, "hours6").await;
    hub.wait("private", 1).await;
    // Срок вышел: события об этом нет, замечает сверка, которую сервер делает сам раз в 20 секунд
    sqlx::query(
        "UPDATE private_sessions SET ended_at = now() WHERE user_id = $1 AND ended_at > now()",
    )
    .bind(id)
    .execute(&app.state.db)
    .await
    .unwrap();
    let link = app.state.home.link().unwrap();
    // Хаб мог ещё не ответить на первое сообщение: сверяем, пока разница не найдётся
    for _ in 0..20 {
        if !private::sync(&app.state, &link, None)
            .await
            .unwrap()
            .is_empty()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert_eq!(
        hub.wait("private", 2).await[1],
        json!({ "sub": ANN, "on": false })
    );
    tokio::time::sleep(QUIET).await;
    assert!(
        private::sync(&app.state, &link, None)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(hub.heard("private").len(), 2);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn newer_switch_wins_over_a_late_answer(db: PgPool) {
    let (app, hub) = alive(db).await;
    let (_, ann) = hub.listener(&app, ANN).await;
    // Хаб молчал, пока человек включал сессию здесь
    hub.set(|s| s.broken = Some(StatusCode::BAD_GATEWAY));
    switch(&app, &ann, "until_off").await;
    tokio::time::sleep(QUIET).await;
    assert!(hub.heard("private").is_empty());
    assert_eq!(app.state.home.talk().0, Talk::Silent);
    // Он вернулся и рассказывает то, что помнит: сессия выключена. Но включили-то позже
    hub.set(|s| s.broken = None);
    hub_says(&app, ANN, false).await;
    assert!(is_private(&app, &ann).await.0, "свежая сессия погасла");
    assert_eq!(
        hub.wait("private", 1).await,
        [json!({ "sub": ANN, "on": true })]
    );
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn private_session_comes_with_the_sign_in(db: PgPool) {
    let (app, hub) = alive(db).await;
    let (_, ann) = hub.listener(&app, ANN).await;
    let person = |on| Person {
        private: Some(on),
        ..Person::new(&ANN.to_string())
    };
    hub.sign_in(&app, &person(true)).await;
    assert_eq!(is_private(&app, &ann).await, (true, Value::Null));
    hub.sign_in(&app, &person(false)).await;
    assert!(!is_private(&app, &ann).await.0);
    tokio::time::sleep(QUIET).await;
    assert!(hub.heard("private").is_empty());
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn refused_token_stops_the_queue(db: PgPool) {
    let (app, hub) = alive(db).await;
    let (_, ann) = hub.listener(&app, ANN).await;
    hub.set(|s| s.broken = Some(StatusCode::UNAUTHORIZED));
    switch(&app, &ann, "until_off").await;
    for _ in 0..100 {
        if app.state.home.talk().0 == Talk::Denied {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(app.state.home.talk().0, Talk::Denied);
    // Больше не стучимся, даже когда есть о чём
    hub.set(|s| s.broken = None);
    switch(&app, &ann, "off").await;
    switch(&app, &ann, "until_off").await;
    tokio::time::sleep(QUIET).await;
    assert!(hub.heard("private").is_empty());
    // Хаб пришёл сам — разговор продолжается, и сверка досылает то, что он пропустил
    app.get("/api/hub/v1/manifest", &bridge()).await;
    let link = app.state.home.link().unwrap();
    private::sync(&app.state, &link, None).await.unwrap();
    assert_eq!(
        hub.wait("private", 1).await,
        [json!({ "sub": ANN, "on": true })]
    );
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn hub_knows_who_is_listening(db: PgPool) {
    let (app, hub) = alive(db).await;
    let (id, ann) = hub.listener(&app, ANN).await;
    let (_, ben) = hub.listener(&app, BEN).await;
    let shelf = Shelf::new(&app.state.db).await;
    let track = shelf
        .album(("Колодцы и звёзды", "Идрис Вале"), 2025, &["Медный чайник"])
        .await
        .tracks[0];
    let seen = app.get(&format!("/api/tracks/{track}"), &ann).await.body;
    assert_eq!(seen["title"], "Медный чайник");

    sqlx::query(
        "INSERT INTO connect_devices (user_id, scope, id, name, kind, platform, connection, last_seen_at)
         VALUES ($1, $1, 'mac', 'Mac', 'laptop', 'macos', gen_random_uuid(), now())",
    )
    .bind(id)
    .execute(&app.state.db)
    .await
    .unwrap();
    let state = json!({
        "current": { "uid": "1", "track": seen, "source": "context" },
        "playing": true, "positionMs": 5000, "durationMs": 181000, "at": Utc::now(),
    });
    sqlx::query("INSERT INTO playback_state (user_id, scope, active_connect_id, state) VALUES ($1, $1, 'mac', $2)")
        .bind(id)
        .bind(&state)
        .execute(&app.state.db)
        .await
        .unwrap();
    social::announce_activity(&app.state, id).await;
    let told = hub.wait("presence", 1).await;
    assert_eq!(told[0]["sub"], json!(ANN));
    assert_eq!(
        told[0]["activity"]["label"],
        "Слушает «Медный чайник» — Идрис Вале"
    );
    assert_eq!(told[0]["activity"]["roomUrl"], Value::Null);
    let app_url = told[0]["activity"]["appUrl"].as_str().unwrap();
    assert_eq!(
        app_url,
        format!("dalywave://track/{track}?server=http%3A%2F%2Flocalhost%3A3400")
    );
    // Полка этого человека изменилась — и только его
    let changed = hub.wait("changed", 1).await;
    assert_eq!(changed[0], json!({ "what": ["feed"], "subs": [ANN] }));

    // «Слушать вместе»: в подписи — ссылка в комнату, а комнаты пора перечитать
    let jam = app.post("/api/jam", json!({}), &ann).await;
    assert!(jam.status.is_success(), "{}", jam.text);
    social::announce_activity(&app.state, id).await;
    let told = hub.wait("presence", 2).await;
    let code = jam.body["code"].as_str().unwrap();
    assert_eq!(
        told.last().unwrap()["activity"]["roomUrl"],
        format!("{PUBLIC_URL}/jam/{code}")
    );
    let rooms = |list: &[Value]| list.iter().any(|c| c["what"] == json!(["rooms"]));
    for _ in 0..100 {
        if rooms(&hub.heard("changed")) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert!(rooms(&hub.heard("changed")), "{:?}", hub.heard("changed"));

    // Приватная сессия: для Хаба человек больше ничего не слушает
    switch(&app, &ann, "until_off").await;
    let mut last = Value::Null;
    for _ in 0..100 {
        last = hub.heard("presence").pop().unwrap();
        if last["activity"].is_null() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    assert_eq!(last, json!({ "sub": ANN, "activity": null }));
    // О том, кто ничего не слушал, Хабу не говорят
    switch(&app, &ben, "until_off").await;
    tokio::time::sleep(QUIET).await;
    assert!(hub.heard("presence").iter().all(|p| p["sub"] != json!(BEN)));
}
