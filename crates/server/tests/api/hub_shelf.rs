//! Что Хаб показывает о DalyWave: полка «Продолжить», комнаты, поиск и саундтрек к фильму.

use axum::http::StatusCode;
use chrono::{Duration, Utc};
use dalyhub_protocol::bridge::{CardKind, Feed, Hit, Items, Room, Soundtrack};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    common::{Auth, PUBLIC_URL, TestApp},
    fake_hub::{bridge, connected},
};

const ANN: Uuid = Uuid::from_u128(41);
const BEN: Uuid = Uuid::from_u128(42);
const SERVER: &str = "server=http%3A%2F%2Flocalhost%3A3400";

/// Вымышленная библиотека прямо в базе.
pub struct Shelf<'a> {
    db: &'a PgPool,
}

pub struct Album {
    pub id: Uuid,
    pub tracks: Vec<Uuid>,
}

impl<'a> Shelf<'a> {
    pub async fn new(db: &'a PgPool) -> Self {
        Self { db }
    }

    pub async fn album(&self, (title, artist): (&str, &str), year: i32, songs: &[&str]) -> Album {
        let artist: Uuid = match sqlx::query_scalar("SELECT id FROM artists WHERE name = $1")
            .bind(artist)
            .fetch_optional(self.db)
            .await
            .unwrap()
        {
            Some(id) => id,
            None => sqlx::query_scalar("INSERT INTO artists (name) VALUES ($1) RETURNING id")
                .bind(artist)
                .fetch_one(self.db)
                .await
                .unwrap(),
        };
        let id: Uuid = sqlx::query_scalar(
            "INSERT INTO albums (title, artist_id, release_date, tracks_count, source)
             VALUES ($1, $2, make_date($3, 5, 1), $4, 'local') RETURNING id",
        )
        .bind(title)
        .bind(artist)
        .bind(year)
        .bind(songs.len() as i32)
        .fetch_one(self.db)
        .await
        .unwrap();
        let mut tracks = Vec::new();
        for (n, song) in songs.iter().enumerate() {
            let track: Uuid = sqlx::query_scalar(
                "WITH r AS (INSERT INTO recordings (duration_ms, audio_status) VALUES (180000, 'ready') RETURNING id)
                 INSERT INTO tracks (title, album_id, duration_ms, track_position, recording_id)
                 SELECT $1, $2, 180000, $3, id FROM r RETURNING id",
            )
            .bind(song)
            .bind(id)
            .bind(n as i32 + 1)
            .fetch_one(self.db)
            .await
            .unwrap();
            sqlx::query("INSERT INTO track_artists (track_id, artist_id) VALUES ($1, $2)")
                .bind(track)
                .bind(artist)
                .execute(self.db)
                .await
                .unwrap();
            tracks.push(track);
        }
        Album { id, tracks }
    }
}

async fn play(app: &TestApp, auth: &Auth, track: Uuid, ago: i64, ctx: (&str, String), done: bool) {
    let res = app
        .post(
            "/api/events",
            json!({ "plays": [{
                "clientEventId": Uuid::now_v7(), "trackId": track, "startedAt": Utc::now() - Duration::minutes(ago),
                "playedMs": if done { 180_000 } else { 60_000 }, "durationMs": 180_000,
                "endReason": if done { "completed" } else { "skipped" },
                "contextType": ctx.0, "contextId": ctx.1,
            }], "feedback": [] }),
            auth,
        )
        .await;
    assert_eq!(res.body["accepted"], 1, "{}", res.text);
}

async fn feed(app: &TestApp, sub: Uuid, lang: &str) -> Feed {
    let res = app
        .get(
            &format!("/api/hub/v1/feed?sub={sub}&lang={lang}"),
            &bridge(),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    serde_json::from_value(res.body).unwrap()
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn shelf_continues_where_the_person_stopped(db: PgPool) {
    let (app, hub, _) = connected(db.clone()).await;
    let (_, ann) = hub.listener(&app, ANN).await;
    hub.listener(&app, BEN).await;
    let shelf = Shelf::new(&db).await;
    let wells = shelf
        .album(
            ("Колодцы и звёзды", "Идрис Вале"),
            2025,
            &["Медный чайник", "Мельница", "Последний берег"],
        )
        .await;
    let station = shelf
        .album(
            ("Станция Сайто (OST)", "Юки Танабэ"),
            2024,
            &["Перрон", "Снег"],
        )
        .await;
    let heard = shelf.album(("Туман", "Лада Верес"), 2020, &["Туман"]).await;
    let of = |a: &Album| ("album", a.id.to_string());
    play(&app, &ann, wells.tracks[0], 40, of(&wells), true).await;
    play(&app, &ann, station.tracks[0], 30, of(&station), false).await;
    // Дослушан до конца: продолжать нечего
    play(&app, &ann, heard.tracks[0], 20, of(&heard), true).await;

    let got = feed(&app, ANN, "ru").await;
    let kinds: Vec<CardKind> = got.items.iter().map(|c| c.kind).collect();
    assert_eq!(
        kinds,
        [CardKind::Wave, CardKind::Album, CardKind::Album],
        "{got:?}"
    );
    let card = &got.items[1];
    assert_eq!(card.title, "Станция Сайто (OST)");
    assert_eq!(card.line.as_deref(), Some("Саундтрек, 2 трека"));
    assert_eq!(card.subtitle.as_deref(), Some("Юки Танабэ"));
    assert_eq!(
        card.title_id,
        Some(station.id.to_string()),
        "по нему Хаб находит фильм"
    );
    assert_eq!(card.progress, Some(0.0), "первый трек не дослушан");
    let card = &got.items[2];
    assert_eq!(card.remaining.as_deref(), Some("2 трека"));
    assert_eq!(card.remaining_ms, Some(360_000));
    assert!((card.progress.unwrap() - 1.0 / 3.0).abs() < 0.01);
    assert_eq!(
        card.open.app_url,
        Some(format!(
            "dalywave://play?type=album&id={}&{SERVER}",
            wells.id
        ))
    );
    assert_eq!(
        card.open.web_url,
        format!("{PUBLIC_URL}/album/{}", wells.id)
    );
    let wave = &got.items[0];
    assert_eq!(wave.open.app_url, Some(format!("dalywave://wave?{SERVER}")));
    assert_eq!(wave.progress, None);

    // Язык — из запроса; чужая полка пуста; незнакомый человек — пустой ответ
    let en = feed(&app, ANN, "en").await;
    assert_eq!(en.items[1].line.as_deref(), Some("Soundtrack, 2 tracks"));
    assert_eq!(en.items[0].title, "My Wave");
    assert_eq!(feed(&app, BEN, "ru").await, Feed::default());
    assert_eq!(
        feed(&app, Uuid::from_u128(999), "ru").await,
        Feed::default()
    );

    // Плейлист — со своим местом; карточек не больше четырёх вместе с волной
    let list = app
        .post("/api/playlists", json!({ "title": "Для дороги" }), &ann)
        .await
        .body["playlist"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    let res = app
        .post(
            &format!("/api/playlists/{list}/items"),
            json!({ "trackIds": [wells.tracks[1], station.tracks[1]] }),
            &ann,
        )
        .await;
    assert!(res.status.is_success(), "{}", res.text);
    play(
        &app,
        &ann,
        wells.tracks[1],
        5,
        ("playlist", list.clone()),
        true,
    )
    .await;
    for (n, title) in ["Песок", "Соль", "Дым"].into_iter().enumerate() {
        let a = shelf
            .album((title, "Лада Верес"), 2021, &["Раз", "Два"])
            .await;
        play(&app, &ann, a.tracks[0], 100 + n as i64, of(&a), true).await;
    }
    let got = feed(&app, ANN, "ru").await;
    assert_eq!(got.items.len(), 4);
    assert_eq!(
        got.items
            .iter()
            .filter(|c| c.kind == CardKind::Wave)
            .count(),
        1
    );
    let card = got.items.iter().find(|c| c.id == list).unwrap();
    assert_eq!(
        (card.kind, card.title.as_str()),
        (CardKind::Playlist, "Для дороги")
    );
    assert_eq!(card.remaining.as_deref(), Some("1 трек"));
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn rooms_of_a_person_and_friends(db: PgPool) {
    let (app, hub, _) = connected(db.clone()).await;
    let (ann_id, ann) = hub.listener(&app, ANN).await;
    let (ben_id, _) = hub.listener(&app, BEN).await;
    let rooms = async |sub: Uuid| -> Vec<Room> {
        let res = app
            .get(&format!("/api/hub/v1/rooms?sub={sub}&lang=ru"), &bridge())
            .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
        serde_json::from_value::<Items<Room>>(res.body)
            .unwrap()
            .items
    };
    assert!(rooms(ANN).await.is_empty());
    let jam = app.post("/api/jam", json!({}), &ann).await;
    assert!(jam.status.is_success(), "{}", jam.text);
    let code = jam.body["code"].as_str().unwrap();
    let mine = rooms(ANN).await;
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].people, [ANN]);
    assert_eq!(
        mine[0].open.app_url,
        Some(format!("dalywave://jam/{code}?{SERVER}"))
    );

    // Чужому не видно, другу — видно, а приватную сессию не видит и друг
    assert!(rooms(BEN).await.is_empty());
    sqlx::query("INSERT INTO friendships (user_id, friend_id) VALUES ($1, $2), ($2, $1)")
        .bind(ann_id)
        .bind(ben_id)
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(rooms(BEN).await.len(), 1);
    let res = app
        .call(
            axum::http::Method::PATCH,
            "/api/friends/privacy",
            Some(json!({ "privateSession": "until_off" })),
            &ann,
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(rooms(BEN).await.is_empty());
    assert_eq!(rooms(ANN).await.len(), 1);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn search_for_the_hub(db: PgPool) {
    let (app, hub, _) = connected(db.clone()).await;
    hub.listener(&app, ANN).await;
    let shelf = Shelf::new(&db).await;
    let fog = shelf
        .album(
            ("Туман над рекой", "Лада Верес"),
            2020,
            &["Туман", "Туманный берег"],
        )
        .await;
    let search = async |q: &str| -> Vec<Hit> {
        let q: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
        let res = app
            .get(
                &format!("/api/hub/v1/search?sub={ANN}&lang=ru&q={q}"),
                &bridge(),
            )
            .await;
        assert_eq!(res.status, StatusCode::OK, "{}", res.text);
        serde_json::from_value::<Items<Hit>>(res.body)
            .unwrap()
            .items
    };
    let hits = search("туман").await;
    let album = hits.iter().find(|h| h.kind == CardKind::Album).unwrap();
    assert_eq!(album.id, fog.id.to_string());
    assert_eq!(album.about.title_id, Some(fog.id.to_string()));
    assert_eq!(album.about.year, Some(2020));
    assert!(hits.iter().any(|h| h.kind == CardKind::Track));
    assert!(
        search("лада верес")
            .await
            .iter()
            .any(|h| h.kind == CardKind::Artist)
    );
    assert!(search("").await.is_empty());
    let res = app
        .get(
            &format!("/api/hub/v1/search?sub={ANN}&q=x&limit=999"),
            &bridge(),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
}

async fn ost(app: &TestApp, params: &[(&str, &str)]) -> Option<Soundtrack> {
    let q: String = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(params)
        .finish();
    let res = app
        .get(&format!("/api/hub/v1/ost-lookup?{q}"), &bridge())
        .await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    serde_json::from_value(res.body).unwrap()
}

/// Ниже этого Хаб связку не показывает.
const SHOWN: f32 = 0.6;

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn soundtrack_of_a_film(db: PgPool) {
    let (app, _, _) = connected(db.clone()).await;
    let shelf = Shelf::new(&db).await;
    let station = shelf
        .album(
            ("Saito Station (Original Soundtrack)", "Юки Танабэ"),
            2024,
            &["Перрон", "Снег"],
        )
        .await;
    let film = [
        ("title", "Станция Сайто"),
        ("originalTitle", "Saito Station"),
        ("year", "2024"),
        ("composer", "Юки Танабэ"),
        ("imdbId", "tt0000001"),
    ];
    let got = ost(&app, &film).await.unwrap();
    assert_eq!(got.id, station.id.to_string());
    assert!(got.confidence > 0.9, "{}", got.confidence);
    assert_eq!(
        (got.playlist, got.track_count, got.year),
        (false, Some(2), Some(2024))
    );
    assert_eq!(got.tracks[0].title, "Перрон");
    assert_eq!(
        got.open.app_url,
        Some(format!(
            "dalywave://play?type=album&id={}&{SERVER}",
            station.id
        ))
    );
    // Только русское название: альбом назван по-английски, но звучит так же
    let got = ost(
        &app,
        &[("title", "Сайто Стейшн"), ("composer", "Юки Танабэ")],
    )
    .await;
    assert!(got.is_none_or(|g| g.id == station.id.to_string()));

    // Русское название, «Музыка из фильма», композитор не назван, год кривой
    let mill = shelf
        .album(
            ("Музыка из фильма «Старая мельница»", "Разные исполнители"),
            2019,
            &["Начало"],
        )
        .await;
    let got = ost(
        &app,
        &[("title", "Старая мельница"), ("year", "две тысячи")],
    )
    .await
    .unwrap();
    assert_eq!(got.id, mill.id.to_string());
    assert!(got.confidence >= SHOWN, "{}", got.confidence);

    // Оригинальная музыка по композитору, без слов о саундтреке
    let coast = shelf
        .album(("Последний берег", "Мира Лунд"), 2022, &["Прилив"])
        .await;
    let got = ost(
        &app,
        &[
            ("title", "Последний берег"),
            ("composer", "Мира Лунд"),
            ("year", "2022"),
        ],
    )
    .await
    .unwrap();
    assert_eq!(got.id, coast.id.to_string());
    assert!(got.confidence >= SHOWN);

    // Тёзка без слов о саундтреке: честно ниже порога
    let got = ost(
        &app,
        &[
            ("title", "Последний берег"),
            ("composer", "Пётр Ильм"),
            ("year", "2022"),
        ],
    )
    .await;
    assert!(got.is_none_or(|g| g.confidence < SHOWN));

    // Связку выбрал администратор: именно этот альбом, каким бы ни было название
    let got = ost(
        &app,
        &[
            ("title", "Станция Сайто"),
            ("albumId", &coast.id.to_string()),
        ],
    )
    .await
    .unwrap();
    assert_eq!((got.id, got.confidence), (coast.id.to_string(), 1.0));

    // Ничего похожего, пустой запрос, битый номер
    for params in [
        &[("title", "Зимний маяк")][..],
        &[],
        &[("albumId", "не номер")],
    ] {
        assert_eq!(ost(&app, params).await, None);
    }
    let res = app.get("/api/hub/v1/ost-lookup?title=x", &bridge()).await;
    assert_eq!(res.body, Value::Null);
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn soundtrack_playlist_only_when_everyone_may_open_it(db: PgPool) {
    let (app, hub, _) = connected(db.clone()).await;
    let (ann_id, ann) = hub.listener(&app, ANN).await;
    let shelf = Shelf::new(&db).await;
    let songs = shelf
        .album(("Сборник", "Лада Верес"), 2018, &["Маяк", "Волны"])
        .await;
    let list = app
        .post(
            "/api/playlists",
            json!({ "title": "Зимний маяк (OST)" }),
            &ann,
        )
        .await
        .body["playlist"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    app.post(
        &format!("/api/playlists/{list}/items"),
        json!({ "trackIds": songs.tracks }),
        &ann,
    )
    .await;
    let film = [("title", "Зимний маяк")];
    // Закрытый плейлист Хабу не показываем
    sqlx::query("UPDATE playlists SET friends_can_see = false WHERE id = $1::uuid")
        .bind(&list)
        .execute(&db)
        .await
        .unwrap();
    assert_eq!(ost(&app, &film).await, None);
    sqlx::query("UPDATE playlists SET friends_can_see = true WHERE id = $1::uuid")
        .bind(&list)
        .execute(&db)
        .await
        .unwrap();
    let got = ost(&app, &film).await.unwrap();
    assert!(got.playlist && got.confidence >= SHOWN, "{got:?}");
    assert_eq!((got.id, got.track_count), (list, Some(2)));
    // В доме появился человек, которому плейлист не открыт: ответ один на всех, поэтому его больше нет
    let (ben_id, _) = hub.listener(&app, BEN).await;
    assert_eq!(ost(&app, &film).await, None);
    sqlx::query("INSERT INTO friendships (user_id, friend_id) VALUES ($1, $2), ($2, $1)")
        .bind(ann_id)
        .bind(ben_id)
        .execute(&db)
        .await
        .unwrap();
    assert!(ost(&app, &film).await.is_some());
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn bridge_needs_its_own_token(db: PgPool) {
    let (app, hub, admin) = connected(db).await;
    hub.listener(&app, ANN).await;
    for path in [
        "manifest".to_string(),
        format!("feed?sub={ANN}"),
        format!("rooms?sub={ANN}"),
        format!("search?sub={ANN}&q=x"),
        "ost-lookup?title=x".into(),
    ] {
        let uri = format!("/api/hub/v1/{path}");
        assert_eq!(
            app.get(&uri, &bridge()).await.status,
            StatusCode::OK,
            "{path}"
        );
        for auth in [&Auth::None, &admin, &Auth::Bearer("dhb_wrong".into())] {
            assert_eq!(
                app.get(&uri, auth).await.status,
                StatusCode::UNAUTHORIZED,
                "{path}"
            );
        }
    }
}
