//! Общий список друзей у провайдера входа: правки в обе стороны, перенос прежних друзей, запросов и
//! отказов, работа без согласия и без связи. Провайдер — `mock_friends.rs`.

use std::time::Duration;

use axum::http::StatusCode;
use dalywave_protocol::social::SharedState;
use dalywave_server::friends;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    common::{Auth, PUBLIC_URL, TestApp},
    mock::{MockOptions, MockProvider, Person},
};

async fn shared(db: PgPool) -> TestApp {
    let provider = MockProvider::start_with(MockOptions {
        friends: true,
        ..MockOptions::default()
    })
    .await;
    TestApp::with_provider(db, provider, |_| {}).await
}

struct Man {
    sub: &'static str,
    id: Uuid,
    auth: Auth,
}

async fn man(app: &TestApp, sub: &'static str) -> Man {
    let auth = app.listener(sub).await;
    let id = app.user_id(&auth).await.parse().unwrap();
    let man = Man { sub, id, auth };
    sync(app, &man).await;
    man
}

/// Сверка сейчас же: страница друзей делает её сама, но не чаще раза в 10 секунд.
async fn sync(app: &TestApp, m: &Man) -> SharedState {
    friends::sync(&app.state, m.id, Duration::ZERO)
        .await
        .unwrap()
}

async fn list(app: &TestApp, m: &Man) -> Value {
    let res = app.get("/api/friends", &m.auth).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body
}

/// Кем `b` приходится `a` в DalyWave.
async fn tie(app: &TestApp, a: &Man, b: &Man) -> String {
    let res = app.get(&format!("/api/friends/{}", b.id), &a.auth).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body["relation"].as_str().unwrap().to_string()
}

async fn request(app: &TestApp, from: &Man, to: &Man) -> String {
    let res = app
        .post(
            "/api/friends/requests",
            json!({ "userId": to.id }),
            &from.auth,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    res.body["relation"].as_str().unwrap().to_string()
}

async fn respond(app: &TestApp, me: &Man, from: &Man, what: &str) -> StatusCode {
    app.post(
        &format!("/api/friends/requests/{}/{what}", from.id),
        json!({}),
        &me.auth,
    )
    .await
    .status
}

async fn titles(app: &TestApp, m: &Man) -> Vec<String> {
    app.get("/api/notifications", &m.auth).await.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["title"].as_str().unwrap().to_string())
        .collect()
}

/// Строки, какими их оставила прежняя версия.
async fn old_friends(app: &TestApp, a: &Man, b: &Man) {
    sqlx::query(
        "INSERT INTO friendships (user_id, friend_id, created_at)
         VALUES ($1, $2, '2026-11-20T10:00:00Z'), ($2, $1, '2026-11-20T10:00:00Z')",
    )
    .bind(a.id)
    .bind(b.id)
    .execute(&app.state.db)
    .await
    .unwrap();
}

async fn old_request(app: &TestApp, from: &Man, to: &Man, declined: bool) {
    sqlx::query(
        "INSERT INTO friend_requests (from_user, to_user, created_at, declined_at)
         VALUES ($1, $2, '2026-11-20T10:00:00Z', CASE WHEN $3 THEN '2026-11-21T10:00:00Z'::timestamptz END)",
    )
    .bind(from.id)
    .bind(to.id)
    .bind(declined)
    .execute(&app.state.db)
    .await
    .unwrap();
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn scope_is_asked_only_when_offered(db: PgPool) {
    let app = shared(db.clone()).await;
    let (url, _) = app.start("/api/auth/oidc/start").await;
    assert!(url.contains("scope=openid+email+profile+friends"), "{url}");
    let plain = TestApp::new(db).await;
    let (url, _) = plain.start("/api/auth/oidc/start").await;
    assert!(!url.contains("friends"), "{url}");
    let ann = plain.listener("ann").await;
    let body = plain.get("/api/friends", &ann).await.body;
    assert_eq!(body["shared"], json!({ "state": "off", "provider": null }));
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn changes_here_reach_the_provider(db: PgPool) {
    let app = shared(db).await;
    let (ann, bob) = (man(&app, "ann").await, man(&app, "bob").await);

    assert_eq!(request(&app, &ann, &bob).await, "outgoing");
    assert_eq!(app.provider.tie("bob", "ann"), "incoming");
    assert_eq!(respond(&app, &bob, &ann, "accept").await, StatusCode::OK);
    assert_eq!(app.provider.tie("ann", "bob"), "friend");
    // Следующая сверка ничего не меняет
    sync(&app, &ann).await;
    sync(&app, &bob).await;
    assert_eq!(tie(&app, &ann, &bob).await, "friend");
    let body = list(&app, &ann).await;
    assert_eq!(body["shared"]["state"], "on");
    assert_eq!(body["shared"]["provider"]["title"], "daly.rest");

    let res = app
        .delete(&format!("/api/friends/{}", bob.id), &ann.auth)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(app.provider.tie("ann", "bob"), "none");
    sync(&app, &bob).await;
    assert_eq!(tie(&app, &bob, &ann).await, "none");

    // Отозвать и отклонить
    request(&app, &ann, &bob).await;
    app.delete(&format!("/api/friends/requests/{}", bob.id), &ann.auth)
        .await;
    assert_eq!(app.provider.tie("bob", "ann"), "none");
    request(&app, &ann, &bob).await;
    assert_eq!(
        respond(&app, &bob, &ann, "decline").await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(app.provider.tie("bob", "ann"), "declined");
    sync(&app, &ann).await;
    sync(&app, &bob).await;
    // Отправитель об отказе не знает
    assert_eq!(tie(&app, &ann, &bob).await, "outgoing");
    assert_eq!(tie(&app, &bob, &ann).await, "none");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn changes_at_the_provider_come_here(db: PgPool) {
    let app = shared(db).await;
    let (ann, bob) = (man(&app, "ann").await, man(&app, "bob").await);

    // Запрос из другого приложения: Бобу — уведомление, один раз
    app.provider.ask("ann", "bob");
    sync(&app, &bob).await;
    sync(&app, &bob).await;
    assert_eq!(tie(&app, &bob, &ann).await, "incoming");
    assert_eq!(
        titles(&app, &bob).await,
        ["Person ann хочет добавить вас в друзья"]
    );
    // Принял в профиле: Анне — «теперь в друзьях», даже если первым сверился Боб
    app.provider.ask("bob", "ann");
    sync(&app, &bob).await;
    sync(&app, &ann).await;
    assert_eq!(tie(&app, &ann, &bob).await, "friend");
    assert_eq!(tie(&app, &bob, &ann).await, "friend");
    assert_eq!(titles(&app, &ann).await, ["Person bob теперь в друзьях"]);

    // Убрал в профиле — нет ни у кого, хотя сверился только один
    app.provider.unfriend("bob", "ann");
    sync(&app, &ann).await;
    assert_eq!(tie(&app, &ann, &bob).await, "none");
    assert_eq!(tie(&app, &bob, &ann).await, "none");

    // Подружились по ссылке провайдера
    app.provider.befriend("ann", "bob");
    sync(&app, &ann).await;
    assert_eq!(tie(&app, &bob, &ann).await, "friend");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn old_ties_move_once_both_agree(db: PgPool) {
    let app = shared(db).await;
    let mut people = Vec::new();
    for sub in ["ann", "bob", "cat", "dan"] {
        people.push(man(&app, sub).await);
        app.provider.revoke(sub);
        sync(&app, people.last().unwrap()).await;
    }
    let [ann, bob, cat, dan] = &people[..] else {
        unreachable!()
    };
    old_friends(&app, ann, bob).await;
    old_request(&app, ann, cat, false).await;
    old_request(&app, dan, ann, true).await;
    let before = list(&app, ann).await;
    assert_eq!(before["shared"]["state"], "login");
    assert_eq!(before["friends"][0]["person"]["id"], json!(bob.id));

    // Согласилась только Анна: запрос уходит, а давний друг не получает «запрос в друзья»
    app.provider.consent("ann");
    assert_eq!(sync(&app, ann).await, SharedState::On);
    assert_eq!(app.provider.tie("cat", "ann"), "incoming");
    assert_eq!(app.provider.tie("bob", "ann"), "none");
    assert_eq!(app.provider.tie("ann", "dan"), "none");
    assert_eq!(tie(&app, ann, bob).await, "friend");

    // Согласился Боб: дружба общая. Дан — его отклонённый запрос переехал отклонённым
    app.provider.consent("bob");
    sync(&app, bob).await;
    assert_eq!(app.provider.tie("ann", "bob"), "friend");
    app.provider.consent("dan");
    sync(&app, dan).await;
    sync(&app, ann).await;
    assert_eq!(app.provider.tie("ann", "dan"), "declined");
    assert_eq!(tie(&app, ann, dan).await, "none");
    assert_eq!(tie(&app, dan, ann).await, "outgoing");
    assert!(
        titles(&app, ann).await.is_empty(),
        "перенос никого не тревожит"
    );

    // Повтор ничего не отправляет и не меняет; дата дружбы — прежняя
    app.provider.friend_calls();
    for m in &people[..2] {
        sync(&app, m).await;
    }
    assert_eq!(app.provider.friend_calls(), ["GET ann", "GET bob"]);
    let after = list(&app, ann).await;
    assert_eq!(after["friends"][0]["since"], before["friends"][0]["since"]);
    assert_eq!(after["friends"].as_array().unwrap().len(), 1);
    assert_eq!(after["incoming"], json!([]));

    // Теперь главный — провайдер
    app.provider.unfriend("bob", "ann");
    sync(&app, ann).await;
    assert_eq!(tie(&app, ann, bob).await, "none");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn silence_loses_nothing(db: PgPool) {
    let app = shared(db).await;
    let (ann, bob, cat) = (
        man(&app, "ann").await,
        man(&app, "bob").await,
        man(&app, "cat").await,
    );
    app.provider.befriend("ann", "bob");
    sync(&app, &ann).await;
    app.provider.friends_down(true);
    assert_eq!(sync(&app, &ann).await, SharedState::Down);
    assert_eq!(tie(&app, &ann, &bob).await, "friend");
    let body = list(&app, &ann).await;
    assert_eq!(body["shared"]["state"], "down");

    // Убрать друга и подружиться можно и без провайдера
    let res = app
        .delete(&format!("/api/friends/{}", bob.id), &ann.auth)
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    request(&app, &ann, &cat).await;
    assert_eq!(respond(&app, &cat, &ann, "accept").await, StatusCode::OK);
    assert_eq!(tie(&app, &ann, &cat).await, "friend");
    // Своей ссылки у провайдера не узнать — годится здешняя, но заменить общую нельзя
    let link = app.get("/api/friends/invite", &ann.auth).await.body;
    assert!(link["url"].as_str().unwrap().starts_with(PUBLIC_URL));
    let res = app.post("/api/friends/invite", json!({}), &ann.auth).await;
    assert_eq!(res.status, StatusCode::SERVICE_UNAVAILABLE);

    // Ответил. Первым сверился Боб — у провайдера он ещё друг, но дружба не возвращается
    app.provider.friends_down(false);
    sync(&app, &bob).await;
    assert_eq!(tie(&app, &ann, &bob).await, "none");
    sync(&app, &ann).await;
    assert_eq!(app.provider.tie("ann", "bob"), "none");
    assert_eq!(app.provider.tie("ann", "cat"), "friend");
    sync(&app, &bob).await;
    assert_eq!(tie(&app, &bob, &ann).await, "none");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn removed_friend_can_ask_again(db: PgPool) {
    let app = shared(db).await;
    let (ann, bob) = (man(&app, "ann").await, man(&app, "bob").await);
    app.provider.befriend("ann", "bob");
    sync(&app, &ann).await;
    app.provider.friends_down(true);
    app.delete(&format!("/api/friends/{}", bob.id), &ann.auth)
        .await;
    app.provider.friends_down(false);
    // Провайдер об этом ещё не знает и ответил бы Бобу «вы друзья»
    assert_eq!(request(&app, &bob, &ann).await, "outgoing");
    assert_eq!(tie(&app, &ann, &bob).await, "incoming");
    sync(&app, &ann).await;
    assert_eq!(app.provider.tie("ann", "bob"), "none");
    sync(&app, &bob).await;
    assert_eq!(app.provider.tie("ann", "bob"), "incoming");
    assert_eq!(tie(&app, &ann, &bob).await, "incoming");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn without_consent_friends_stay_here(db: PgPool) {
    let app = shared(db).await;
    let (ann, bob) = (man(&app, "ann").await, man(&app, "bob").await);
    app.provider.revoke("bob");
    assert_eq!(sync(&app, &bob).await, SharedState::Login);
    request(&app, &ann, &bob).await;
    assert_eq!(respond(&app, &bob, &ann, "accept").await, StatusCode::OK);
    for m in [&ann, &bob] {
        sync(&app, m).await;
    }
    assert_eq!(tie(&app, &ann, &bob).await, "friend");
    // Вошёл заново и разрешил: сверка начинается сама
    app.login(&Person::new("bob")).await;
    for _ in 0..50 {
        if app.provider.tie("ann", "bob") == "friend" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(app.provider.tie("ann", "bob"), "friend");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn invite_link_belongs_to_the_provider(db: PgPool) {
    let app = shared(db).await;
    let (ann, bob) = (man(&app, "ann").await, man(&app, "bob").await);
    // Ссылка, разосланная прежней версией
    let old = dalywave_server::social::invite_code(&app.state.db, ann.id, false)
        .await
        .unwrap();
    let link = app.get("/api/friends/invite", &ann.auth).await.body;
    assert_eq!(link["url"], format!("{}/invite/ann-0", app.provider.issuer));
    // Она по-прежнему дружит, и дружба сразу общая
    let res = app
        .post(&format!("/api/friends/invite/{old}"), json!({}), &bob.auth)
        .await;
    assert_eq!(res.body["relation"], "friend", "{}", res.text);
    assert_eq!(app.provider.tie("ann", "bob"), "friend");
    // Новая ссылка гасит обе
    let link = app
        .post("/api/friends/invite", json!({}), &ann.auth)
        .await
        .body;
    assert_eq!(link["code"], "ann-1");
    let res = app
        .get(&format!("/api/friends/invite/{old}"), &bob.auth)
        .await;
    assert_eq!(res.code(), "invite_expired");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn friends_without_dalywave(db: PgPool) {
    let app = shared(db).await;
    let ann = man(&app, "ann").await;
    app.provider.stranger("eve");
    app.provider.ask("eve", "ann");
    sync(&app, &ann).await;
    let body = list(&app, &ann).await;
    assert_eq!(body["incoming"], json!([]));
    let eve = &body["outside"][0];
    assert_eq!(eve["person"]["name"], "Person eve");
    assert_eq!(eve["relation"], "incoming");
    assert_eq!(
        titles(&app, &ann).await,
        ["Person eve хочет добавить вас в друзья"]
    );
    let id = eve["person"]["id"].as_str().unwrap().to_string();

    let res = app
        .post(
            &format!("/api/friends/requests/{id}/accept"),
            json!({}),
            &ann.auth,
        )
        .await;
    assert_eq!(res.body["relation"], "friend", "{}", res.text);
    assert_eq!(app.provider.tie("ann", "eve"), "friend");
    assert_eq!(list(&app, &ann).await["outside"][0]["relation"], "friend");

    // Без провайдера убрать её негде: честный отказ, а не «готово»
    app.provider.friends_down(true);
    let res = app.delete(&format!("/api/friends/{id}"), &ann.auth).await;
    assert_eq!(res.status, StatusCode::SERVICE_UNAVAILABLE);
    app.provider.friends_down(false);

    // Пришла в DalyWave: обычный друг, вместо строки «без DalyWave»
    let eve = man(&app, "eve").await;
    let body = list(&app, &ann).await;
    assert_eq!(body["friends"][0]["person"]["id"], json!(eve.id));
    sync(&app, &ann).await;
    assert_eq!(list(&app, &ann).await["outside"], json!([]));

    // Чужая запись никому другому не доступна
    app.provider.stranger("fox");
    app.provider.befriend("ann", "fox");
    sync(&app, &ann).await;
    let fox = list(&app, &ann).await["outside"][0]["person"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    app.delete(&format!("/api/friends/{fox}"), &eve.auth).await;
    assert_eq!(app.provider.tie("ann", "fox"), "friend");
    app.delete(&format!("/api/friends/{fox}"), &ann.auth).await;
    assert_eq!(app.provider.tie("ann", "fox"), "none");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn unlinked_account_keeps_its_friends(db: PgPool) {
    let app = shared(db).await;
    let (ann, bob) = (man(&app, "ann").await, man(&app, "bob").await);
    app.provider.befriend("ann", "bob");
    sync(&app, &ann).await;
    let mut tx = app.state.db.begin().await.unwrap();
    sqlx::query("DELETE FROM user_identities WHERE user_id = $1")
        .bind(ann.id)
        .execute(&mut *tx)
        .await
        .unwrap();
    friends::detach(&mut tx, ann.id).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(sync(&app, &ann).await, SharedState::Off);
    sync(&app, &bob).await;
    assert_eq!(tie(&app, &ann, &bob).await, "friend");
    assert_eq!(bob.sub, "bob");
}

/// Настоящий список спрашивается, только когда пора: открытая страница не шлёт запрос на каждый показ.
#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn page_does_not_ask_every_time(db: PgPool) {
    let app = shared(db).await;
    let ann = man(&app, "ann").await;
    app.provider.friend_calls();
    for _ in 0..3 {
        list(&app, &ann).await;
    }
    assert!(app.provider.friend_calls().is_empty());
}

/// Фоновая сверка: правка из другого приложения доходит до того, кто на связи, даже если он не открывает
/// страницу друзей; за остальных никто не спрашивает.
#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn round_refreshes_those_online(db: PgPool) {
    let app = shared(db).await;
    let (ann, bob) = (man(&app, "ann").await, man(&app, "bob").await);
    app.provider.ask("bob", "ann");

    friends::round(&app.state, Duration::ZERO).await.unwrap();
    assert_eq!(tie(&app, &ann, &bob).await, "none", "никого на связи");

    sqlx::query(
        "INSERT INTO connect_devices (user_id, scope, id, name, kind, platform, connection)
         VALUES ($1, $1, 'tab', 'Safari', 'web', 'web', gen_random_uuid())",
    )
    .bind(ann.id)
    .execute(&app.state.db)
    .await
    .unwrap();
    friends::round(&app.state, Duration::ZERO).await.unwrap();
    assert_eq!(tie(&app, &ann, &bob).await, "incoming");
    assert_eq!(
        titles(&app, &ann).await,
        ["Person bob хочет добавить вас в друзья"]
    );
}
