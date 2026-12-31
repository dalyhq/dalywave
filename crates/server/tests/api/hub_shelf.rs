//! Что Хаб показывает о DalyWave: полка «Продолжить», комнаты, поиск и саундтрек к фильму.

use std::collections::HashSet;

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

/// Файл записи и её полный анализ: 120 ударов в минуту, такт — две секунды, середина громче краёв.
async fn sounding(db: &PgPool, track: Uuid, energy: f32) -> Uuid {
    let file: Uuid = sqlx::query_scalar(
        "INSERT INTO audio_files (recording_id, storage_key, codec, container, duration_ms, size_bytes, source, loudness_lufs)
         SELECT recording_id, 'audio/' || recording_id || '.m4a', 'opus', 'mp4', 180000, 1000, 'youtube_music', -9.5
         FROM tracks WHERE id = $1 RETURNING id",
    )
    .bind(track)
    .fetch_one(db)
    .await
    .unwrap();
    let curve: Vec<i16> = (0..180)
        .map(|s| if (80..110).contains(&s) { 900 } else { 300 })
        .collect();
    let downbeats: Vec<i32> = (0..90).map(|n| n * 2000).collect();
    sqlx::query(
        "INSERT INTO track_analysis (recording_id, source, file_id, models, duration_ms, bpm, energy, downbeats_ms, energy_curve)
         SELECT recording_id, 'full', $2, '{}', 180000, 120, $3, $4, $5 FROM tracks WHERE id = $1",
    )
    .bind(track)
    .bind(file)
    .bind(energy)
    .bind(downbeats)
    .bind(curve)
    .execute(db)
    .await
    .unwrap();
    file
}

#[sqlx::test(migrator = "dalywave_server::MIGRATOR")]
async fn music_for_a_slideshow_is_the_persons_own(db: PgPool) {
    use dalyhub_protocol::music::{Shelf as Music, Song, Sound};

    let (app, hub, _) = connected(db.clone()).await;
    let (_, ann) = hub.listener(&app, ANN).await;
    let (_, ben) = hub.listener(&app, BEN).await;
    let shelf = Shelf::new(&db).await;
    let wells = shelf
        .album(
            ("Колодцы и звёзды", "Идрис Вале"),
            2025,
            &["Медный чайник", "Мельница", "Последний берег"],
        )
        .await;
    let ask = async |path: String| {
        let res = app.get(&format!("/api/hub/v1/{path}"), &bridge()).await;
        assert_eq!(res.status, StatusCode::OK, "{path}: {}", res.text);
        res.body
    };
    let offer = async |sub: Uuid, more: &str| -> Music {
        serde_json::from_value(ask(format!("music?sub={sub}{more}")).await).unwrap()
    };
    let list = async |sub: Uuid, id: &str| -> Vec<Song> {
        let body = ask(format!("music/list?sub={sub}&id={id}")).await;
        serde_json::from_value::<Items<Song>>(body).unwrap().items
    };
    let sound = async |sub: Uuid, id: &str, more: &str| -> Sound {
        serde_json::from_value(ask(format!("music/song?sub={sub}&id={id}{more}")).await).unwrap()
    };

    // Умение названо в манифесте: по нему другие сервисы решают, предлагать ли музыку
    assert_eq!(ask("manifest".into()).await["abilities"], json!(["music"]));

    let nobody = Uuid::from_u128(999);
    assert_eq!(offer(nobody, "").await, Music::default());
    assert!(offer(ANN, "").await.known);

    let file = sounding(&db, wells.tracks[0], 0.42).await;
    for t in &wells.tracks[..2] {
        let res = app
            .call(
                axum::http::Method::PUT,
                &format!("/api/library/tracks/{t}"),
                None,
                &ann,
            )
            .await;
        assert_eq!(res.status, StatusCode::NO_CONTENT, "{}", res.text);
    }
    let created = app
        .post("/api/playlists", json!({ "title": "Для дороги" }), &ann)
        .await;
    let road = created.body["playlist"]["id"].as_str().unwrap().to_string();
    app.post(
        &format!("/api/playlists/{road}/items"),
        json!({ "trackIds": [wells.tracks[2], wells.tracks[0]] }),
        &ann,
    )
    .await;

    let got = offer(ANN, "").await;
    let ids: HashSet<String> = got.songs.iter().map(|s| s.id.clone()).collect();
    assert_eq!(ids, wells.tracks[..2].iter().map(Uuid::to_string).collect());
    let kettle = got
        .songs
        .iter()
        .find(|s| s.title == "Медный чайник")
        .unwrap();
    assert_eq!(
        (kettle.artist.as_deref(), kettle.energy, kettle.bpm),
        (Some("Идрис Вале"), Some(0.42), Some(120.0))
    );
    assert!(kettle.ready);
    let lists: Vec<(&str, u32)> = got.lists.iter().map(|l| (l.id.as_str(), l.count)).collect();
    let road = format!("playlist:{road}");
    assert_eq!(lists, [("liked", 2), (road.as_str(), 2)]);

    // Списки открываются только хозяину
    let titles = |songs: Vec<Song>| songs.into_iter().map(|s| s.title).collect::<Vec<_>>();
    assert_eq!(
        titles(list(ANN, &road).await),
        ["Последний берег", "Медный чайник"]
    );
    assert_eq!(list(ANN, "liked").await.len(), 2);
    assert_eq!(list(BEN, &road).await, []);
    assert_eq!(list(BEN, "liked").await, []);
    assert_eq!(list(nobody, &road).await, []);
    for strange in ["", "playlist:x", "liked:1", "что-то"] {
        let id: String = url::form_urlencoded::byte_serialize(strange.as_bytes()).collect();
        assert_eq!(list(ANN, &id).await, [], "{strange}");
    }

    let found = offer(BEN, "&q=%D0%BA%D0%BE%D0%BB%D0%BE%D0%B4%D1%86%D1%8B").await;
    let album = format!("album:{}", wells.id);
    assert_eq!(found.lists[0].id, album);
    assert_eq!(list(BEN, &album).await.len(), 3);

    // Звук: ссылка, доли этого же файла и яркое место на сильной доле
    let kettle = wells.tracks[0].to_string();
    let Sound::Ready(play) = sound(ANN, &kettle, "").await else {
        panic!("файл на сервере")
    };
    assert!(play.url.starts_with("http"), "{}", play.url);
    assert_eq!(play.mime_type, "audio/mp4; codecs=\"Opus\"");
    assert_eq!((play.downbeats_ms.len(), play.downbeats_ms[1]), (90, 2000));
    let at = play.highlight_ms.unwrap();
    assert!((70_000..=90_000).contains(&at) && at % 2000 == 0, "{at}");

    // AAC ещё нет: копию ставят в очередь, а у готовой доли те же
    assert!(matches!(
        sound(ANN, &kettle, "&aac=true").await,
        Sound::Waiting { .. }
    ));
    sqlx::query(
        "INSERT INTO audio_renditions (source_file_id, kind, storage_key, codec, container, bitrate_kbps, duration_ms, size_bytes)
         VALUES ($1, 'aac256', 'audio/copy.m4a', 'aac', 'mp4', 256, 180000, 1000)",
    )
    .bind(file)
    .execute(&db)
    .await
    .unwrap();
    let Sound::Ready(play) = sound(ANN, &kettle, "&aac=true").await else {
        panic!("копия готова")
    };
    assert_eq!(play.mime_type, "audio/mp4; codecs=\"mp4a.40.2\"");
    assert_eq!(play.downbeats_ms.len(), 90);

    for id in [Uuid::now_v7().to_string(), "x".into()] {
        assert_eq!(sound(ANN, &id, "").await, Sound::Unavailable);
    }
    assert_eq!(sound(nobody, &kettle, "").await, Sound::Unavailable);

    // «Без нецензурного» действует и здесь, а прослушивание в историю не попало
    sqlx::query("UPDATE tracks SET explicit = true WHERE id = $1")
        .bind(wells.tracks[0])
        .execute(&db)
        .await
        .unwrap();
    app.call(
        axum::http::Method::PATCH,
        "/api/settings",
        Some(json!({ "hideExplicit": true })),
        &ann,
    )
    .await;
    assert_eq!(titles(offer(ANN, "").await.songs), ["Мельница"]);
    let plays: i64 = sqlx::query_scalar("SELECT count(*) FROM play_events")
        .fetch_one(&db)
        .await
        .unwrap();
    assert_eq!(plays, 0);
    let res = app.get("/api/hub/v1/music?sub=1", &ben).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}
