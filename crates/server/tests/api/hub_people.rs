//! Люди и DalyHub: переезд с прежнего центра входа и обратно, доступ и роль, пришедшие по мосту.

use std::time::Duration;

use axum::http::StatusCode;
use futures_util::StreamExt;
use serde_json::json;
use sqlx::PgPool;
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};
use uuid::Uuid;

use crate::{
    common::{Auth, TestApp},
    fake_hub::{bridge, connected},
    mock::Person,
};

const ANN: Uuid = Uuid::from_u128(21);
const BEN: Uuid = Uuid::from_u128(22);
const EVA: Uuid = Uuid::from_u128(23);

/// Где записан вход человека: `users.issuer`, `users.idp_admin_issuer`, `user_identities.issuer`.
type Row = (Uuid, Option<String>, Option<String>, Vec<String>);

async fn rows(app: &TestApp) -> Vec<Row> {
    sqlx::query_as(
        "SELECT u.id, u.issuer, u.idp_admin_issuer,
                array(SELECT i.issuer || ' ' || i.subject FROM user_identities i WHERE i.user_id = u.id ORDER BY 1)
         FROM users u ORDER BY u.id",
    )
    .fetch_all(&app.state.db)
    .await
    .unwrap()
}

async fn button_ids(app: &TestApp) -> Vec<String> {
    app.state
        .providers()
        .iter()
        .map(|p| p.id().to_string())
        .collect()
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn people_move_to_the_hub_and_back(db: PgPool) {
    let (app, hub, admin) = connected(db).await;
    let old = app.provider.issuer.clone();
    // Анна — админ прежнего центра, Бен — обычный, Ева в Хабе уже завела второй аккаунт
    let ann = Auth::Cookie(app.login(&Person::admin(&ANN.to_string())).await);
    let ben = Auth::Cookie(app.login(&Person::new(&BEN.to_string())).await);
    app.login(&Person::new(&EVA.to_string())).await;
    let double = Person {
        email: None,
        ..Person::new(&EVA.to_string())
    };
    hub.sign_in(&app, &double).await;
    let before = rows(&app).await;
    let ann_id: Uuid = app.user_id(&ann).await.parse().unwrap();
    let ben_id: Uuid = app.user_id(&ben).await.parse().unwrap();

    let relocate = async || {
        app.post("/api/admin/hub/move", json!({ "from": old }), &admin)
            .await
    };
    // Хаб постарше переносить не умеет: ничего не тронуто
    hub.set(|s| s.old = true);
    let status = app.get("/api/admin/hub", &admin).await;
    assert_eq!(
        status.body["former"],
        json!([{ "issuer": old, "people": 4, "known": null }])
    );
    let res = relocate().await;
    assert_eq!(
        (res.status, res.code()),
        (StatusCode::CONFLICT, "hub_too_old")
    );
    assert_eq!(rows(&app).await, before);
    hub.set(|s| s.old = false);

    hub.knows(&[ANN, EVA]);
    let status = app.get("/api/admin/hub", &admin).await;
    assert_eq!(status.body["former"][0]["known"], 2);
    let res = relocate().await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    // Осталась и администратор `boss`: её номер не из Хаба
    assert_eq!(res.body, json!({ "moved": 1, "left": 2, "conflicts": 1 }));

    // Анна переехала во всех трёх местах, остальные не тронуты
    let after = rows(&app).await;
    for (was, now) in before.iter().zip(&after) {
        if was.0 == ann_id {
            assert_eq!(now.1.as_deref(), Some(hub.url.as_str()));
            assert_eq!(now.2.as_deref(), Some(hub.url.as_str()));
            assert_eq!(now.3, [format!("{} {ANN}", hub.url)]);
        } else {
            assert_eq!(was, now);
        }
    }
    // Сессия цела; вход через Хаб приводит в тот же аккаунт, и роль снимает уже он. Слушателем открытый там доступ
    // её не делает: она здесь не новая
    assert_eq!(app.get("/api/auth/me", &ann).await.status, StatusCode::OK);
    let moved = Person {
        service: Some("member"),
        ..Person::new(&ANN.to_string())
    };
    let again = hub.sign_in(&app, &moved).await;
    let me = app.get("/api/auth/me", &again).await;
    assert_eq!(me.body["user"]["id"], ann_id.to_string());
    assert_eq!(me.body["roles"], json!([]));
    let status = app.get("/api/admin/hub", &admin).await;
    assert_eq!(status.body["moved"][0]["people"], 1);
    assert_eq!(status.body["moved"][0]["issuer"], old);
    // Прежняя кнопка нужна оставшимся
    assert_eq!(button_ids(&app).await, ["hub", "dalyrest"]);

    // Бен появился в Хабе позже: второй перенос берёт только его
    hub.knows(&[BEN]);
    let res = relocate().await;
    assert_eq!(res.body, json!({ "moved": 1, "left": 1, "conflicts": 1 }));

    // Обратно — ровно те же двое и туда же
    let res = app.delete("/api/admin/hub?moveBack=true", &admin).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let back = rows(&app).await;
    for (was, now) in before.iter().zip(&back) {
        assert_eq!((was.0, &was.1, &was.3), (now.0, &now.1, &now.3));
        // Роль Анны снял Хаб, пока она входила через него: вернуть её может только сам прежний центр
        if was.0 != ann_id {
            assert_eq!(was.2, now.2);
        }
    }
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM hub_moves")
        .fetch_one(&app.state.db)
        .await
        .unwrap();
    assert_eq!(left, 0);
    let me = app.login(&Person::new(&BEN.to_string())).await;
    assert_eq!(app.user_id(&Auth::Cookie(me)).await, ben_id.to_string());
    let kinds = app.audit_kinds().await;
    for kind in ["hub.moved", "hub.unpaired"] {
        assert!(kinds.contains(&kind.to_string()), "{kind}");
    }
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn admin_of_the_former_centre_returns_with_the_role(db: PgPool) {
    let (app, hub, admin) = connected(db).await;
    let old = app.provider.issuer.clone();
    app.login(&Person::admin(&ANN.to_string())).await;
    let before = rows(&app).await;
    hub.knows(&[ANN]);
    let res = app
        .post(
            "/api/admin/hub/move",
            json!({ "from": format!("{old}/") }),
            &admin,
        )
        .await;
    assert_eq!(res.body["moved"], 1, "{}", res.text);
    assert_ne!(rows(&app).await, before);
    app.delete("/api/admin/hub?moveBack=true", &admin).await;
    assert_eq!(rows(&app).await, before, "все три места вернулись вместе");
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn former_button_goes_away_with_the_last_person(db: PgPool) {
    let (app, hub, admin) = connected(db).await;
    let old = app.provider.issuer.clone();
    app.login(&Person::new(&ANN.to_string())).await;
    // Администратор без номера Хаба держал бы прежнюю кнопку: он переходит на свой пароль
    sqlx::query("DELETE FROM user_identities WHERE subject = 'boss'")
        .execute(&app.state.db)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET issuer = NULL, subject = NULL WHERE subject = 'boss'")
        .execute(&app.state.db)
        .await
        .unwrap();
    assert_eq!(button_ids(&app).await, ["hub", "dalyrest"]);
    hub.knows(&[ANN]);
    let res = app
        .post("/api/admin/hub/move", json!({ "from": old }), &admin)
        .await;
    assert_eq!(res.body, json!({ "moved": 1, "left": 0, "conflicts": 0 }));
    assert_eq!(button_ids(&app).await, ["hub"]);
    app.delete("/api/admin/hub?moveBack=true", &admin).await;
    assert_eq!(button_ids(&app).await, ["dalyrest"]);
}

fn person(sub: Uuid, access: bool, admin: bool) -> serde_json::Value {
    json!({ "sub": sub, "access": access, "admin": admin, "maxAgeRating": null, "privateSession": false })
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn taken_access_ends_sessions_at_once(db: PgPool) {
    let (app, hub, _) = connected(db).await;
    let addr = app.serve().await;
    let (_, ann) = hub.listener(&app, ANN).await;
    let (_, ben) = hub.listener(&app, BEN).await;
    let Auth::Cookie(cookie) = &ann else {
        unreachable!()
    };
    let mut req = format!("ws://{addr}/api/ws").into_client_request().unwrap();
    req.headers_mut().insert("cookie", cookie.parse().unwrap());
    req.headers_mut()
        .insert("origin", crate::common::PUBLIC_URL.parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();

    let tell = async |body: serde_json::Value, auth: &Auth| {
        app.post("/api/hub/v1/people", body, auth).await.status
    };
    assert_eq!(
        tell(person(ANN, false, false), &Auth::None).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        tell(person(ANN, false, false), &ann).await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(app.get("/api/auth/me", &ann).await.status, StatusCode::OK);

    assert_eq!(
        tell(person(ANN, false, false), &bridge()).await,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        app.get("/api/auth/me", &ann).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(app.get("/api/auth/me", &ben).await.status, StatusCode::OK);
    let closed = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(Ok(message)) = ws.next().await {
            if let Message::Close(frame) = message {
                return frame.map(|f| u16::from(f.code));
            }
        }
        None
    })
    .await
    .expect("живое соединение не закрылось");
    assert_eq!(closed, Some(4001));

    // Незнакомый человек — не ошибка
    assert_eq!(
        tell(person(Uuid::from_u128(99), true, true), &bridge()).await,
        StatusCode::NO_CONTENT
    );
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn administrator_right_follows_the_hub(db: PgPool) {
    let (app, hub, admin) = connected(db).await;
    let (id, ann) = hub.listener(&app, ANN).await;
    let roles = async || app.get("/api/auth/me", &ann).await.body["roles"].clone();
    app.post("/api/hub/v1/people", person(ANN, true, true), &bridge())
        .await;
    assert_eq!(roles().await, json!(["admin", "listener"]));
    app.post("/api/hub/v1/people", person(ANN, true, false), &bridge())
        .await;
    assert_eq!(roles().await, json!(["listener"]));
    // Право, выданное здесь руками, Хаб не снимает
    let res = app
        .call(
            axum::http::Method::PATCH,
            &format!("/api/admin/users/{id}"),
            Some(json!({ "roles": ["admin"] })),
            &admin,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    app.post("/api/hub/v1/people", person(ANN, true, false), &bridge())
        .await;
    assert_eq!(roles().await, json!(["admin"]));
}
