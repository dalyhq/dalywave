//! Что происходит здесь и о чём должен знать Хаб: кто что слушает, чьи полка и комнаты изменились, уведомления,
//! приватная сессия. События берутся из общего потока сервера, поэтому остальной код о Хабе не знает.

use std::{collections::HashMap, sync::Arc, time::Duration};

use dalyhub_protocol::bridge::{Activity, Notify, Presence};
use dalywave_protocol::{
    connect::ONLINE_WINDOW_SECS,
    notifications::{Notification, NotificationKind},
    realtime::ServerEvent,
};
use tokio::{sync::broadcast::error::RecvError, time::MissedTickBehavior};
use uuid::Uuid;

use super::{Link, manifest, people::subs_of, private, shelf, sub_of, words::Lang};
use crate::{
    error::AppResult,
    realtime::{Audience, Envelope},
    social,
    state::AppState,
};

/// Пока играет: Хаб забывает через 150 секунд и просит повторять не реже раза в минуту.
const REPEAT: Duration = Duration::from_secs(50);
/// Срок приватной сессии выходит сам по себе: никто об этом не сообщит.
const EXPIRY: Duration = Duration::from_secs(20);
const MANIFEST: Duration = Duration::from_secs(60);
/// Подпись у Хаба не длиннее.
const LABEL: usize = 140;
/// Уведомления и подписи о том, кто что слушает, сервер пишет по-русски: язык чужого экрана ему неизвестен.
const LANG: Lang = Lang::Ru;

/// Кого Хаб сейчас считает слушающим: пропавшему без события нужно «закончил».
type Told = HashMap<Uuid, Uuid>;

fn every(period: Duration) -> tokio::time::Interval {
    let mut tick = tokio::time::interval(period);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    tick
}

pub async fn run(st: AppState) {
    let mut events = st.hub.tap();
    let mut stopping = st.hub.stopping();
    let mut linked = st.home.changed();
    let (mut repeat, mut expiry, mut pulse) = (every(REPEAT), every(EXPIRY), every(MANIFEST));
    let mut told = Told::new();
    greet(&st).await;
    loop {
        let result = tokio::select! {
            _ = stopping.changed() => return,
            _ = st.hub.home_changed() => {
                let key = st.config.secret_key;
                st.home.reload(&st.db, &key).await.map_err(Into::into)
            }
            _ = linked.changed() => {
                told.clear();
                greet(&st).await;
                playing(&st, &mut told).await
            }
            event = events.recv() => match event {
                Ok(envelope) => heed(&st, &envelope, &mut told).await,
                // Что пропало, неизвестно: сверяем всё
                Err(RecvError::Lagged(_)) => catch_up(&st, &mut told).await,
                Err(RecvError::Closed) => return,
            },
            _ = repeat.tick() => playing(&st, &mut told).await,
            _ = expiry.tick() => expired(&st, &mut told).await,
            _ = pulse.tick() => {
                if st.home.link().is_some() && manifest::refresh(&st).await {
                    st.home.outbox.manifest();
                }
                Ok(())
            }
        };
        if let Err(e) = result {
            tracing::warn!(error = %e, "could not tell DalyHub what is going on");
        }
    }
}

/// Подключились или запустились: Хаб узнаёт адрес, если он не тот, что при подключении.
async fn greet(st: &AppState) {
    let Some(link) = st.home.link() else {
        return;
    };
    let ours = &st.config.public_url;
    if link.address.as_ref().is_none_or(|a| a != ours) {
        st.home.outbox.address(ours);
    }
}

async fn catch_up(st: &AppState, told: &mut Told) -> AppResult<()> {
    playing(st, told).await?;
    expired(st, told).await
}

async fn expired(st: &AppState, told: &mut Told) -> AppResult<()> {
    let Some(link) = st.home.link() else {
        return Ok(());
    };
    for user in private::sync(st, &link, None).await? {
        // Друзья снова видят (или больше не видят), что человек слушает
        presence(st, &link, user, told).await?;
    }
    Ok(())
}

async fn heed(st: &AppState, envelope: &Arc<Envelope>, told: &mut Told) -> AppResult<()> {
    let Some(link) = st.home.link() else {
        return Ok(());
    };
    let outbox = &st.home.outbox;
    match (&envelope.to, &envelope.event) {
        (_, ServerEvent::AdminPresence(p)) => {
            presence(st, &link, p.user_id, told).await?;
            if let Some(sub) = sub_of(&st.db, &link, p.user_id).await? {
                outbox.feed(sub);
            }
            if social::jam_code(&st.db, p.user_id).await?.is_some() {
                rooms(st, &link, p.user_id).await?;
            }
        }
        (Audience::User(user), ServerEvent::FriendsChanged(change)) => {
            if change.what == "privacy" {
                private::sync(st, &link, Some(*user)).await?;
                presence(st, &link, *user, told).await?;
                rooms(st, &link, *user).await?;
            } else if let Some(sub) = sub_of(&st.db, &link, *user).await? {
                outbox.rooms([sub]);
            }
        }
        (Audience::Jam { host, .. }, ServerEvent::JamChanged(_)) => {
            rooms(st, &link, *host).await?;
            presence(st, &link, *host, told).await?;
        }
        (Audience::User(user), ServerEvent::NotificationNew(n)) => {
            if let Some(sub) = sub_of(&st.db, &link, *user).await?
                && let Some(notice) = notice(&st.config.public_url, sub, n)
            {
                outbox.notify(&n.id.to_string(), &notice);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Комнаты хозяина видят он сам и его друзья.
async fn rooms(st: &AppState, link: &Link, host: Uuid) -> AppResult<()> {
    let mut circle = social::friend_ids(&st.db, host).await?;
    circle.push(host);
    let subs = subs_of(&st.db, link, &circle).await?;
    st.home.outbox.rooms(subs.into_values());
    Ok(())
}

/// Повтор всем, кто слушает, и «закончил» тем, кто пропал без события.
async fn playing(st: &AppState, told: &mut Told) -> AppResult<()> {
    let Some(link) = st.home.link() else {
        return Ok(());
    };
    let now = sqlx::query_scalar!(
        r#"SELECT DISTINCT p.user_id AS "id!" FROM playback_state p
           JOIN connect_devices d ON d.scope = p.scope AND d.id = p.active_connect_id
           JOIN user_identities i ON i.user_id = p.user_id AND rtrim(i.issuer, '/') = $1
           WHERE (p.state ->> 'playing') = 'true' AND d.connection IS NOT NULL
             AND d.last_seen_at > now() - make_interval(secs => $2)"#,
        link.issuer,
        ONLINE_WINDOW_SECS as f64
    )
    .fetch_all(&st.db)
    .await?;
    let gone: Vec<Uuid> = told.keys().filter(|u| !now.contains(u)).copied().collect();
    for user in now.into_iter().chain(gone) {
        presence(st, &link, user, told).await?;
    }
    Ok(())
}

async fn presence(st: &AppState, link: &Link, user: Uuid, told: &mut Told) -> AppResult<()> {
    let Some(sub) = sub_of(&st.db, link, user).await? else {
        return Ok(());
    };
    let activity = activity(st, user).await?;
    if activity.is_some() {
        told.insert(user, sub);
    } else if told.remove(&user).is_none() {
        // Хаб и так считает, что человек ничего не слушает
        return Ok(());
    }
    st.home.outbox.presence(&Presence { sub, activity });
    Ok(())
}

/// Что человек слушает сейчас — для друзей. Приватная сессия и «не показывать друзьям» — ничего.
async fn activity(st: &AppState, user: Uuid) -> AppResult<Option<Activity>> {
    if !social::sharing(&st.db, user).await? {
        return Ok(None);
    }
    let Some(track) = social::now_playing(&st.db, user)
        .await?
        .and_then(|s| s.current)
        .map(|c| c.track)
    else {
        return Ok(None);
    };
    let public = &st.config.public_url;
    let mut label = format!("Слушает {}", shelf::named(&track, LANG));
    if label.chars().count() > LABEL {
        label = label.chars().take(LABEL - 1).chain(['…']).collect();
    }
    let jam = social::jam_code(&st.db, user).await?;
    let open = match &jam {
        Some(code) => shelf::jam_room(public, code),
        None => shelf::track(public, track.id),
    };
    Ok(Some(Activity {
        label,
        room_url: jam.is_some().then_some(open.web_url),
        app_url: open.app_url,
    }))
}

/// О чём сервер и так уведомляет человека: своё уведомление остаётся, Хаб показывает его и на других экранах.
fn notice(public: &str, sub: Uuid, n: &Notification) -> Option<Notify> {
    let topic = match n.kind {
        NotificationKind::Release => "release",
        NotificationKind::SharedPlaylist => "request",
        // Список друзей ведёт сам Хаб и о запросах сообщает сам: отсюда пришло бы второе такое же. Перенос, итоги
        // года и дела администратора — внутренние
        NotificationKind::Friends
        | NotificationKind::Import
        | NotificationKind::Rewind
        | NotificationKind::Review
        | NotificationKind::Sources
        | NotificationKind::Test => return None,
    };
    let open = n
        .link
        .as_deref()
        .filter(|l| l.starts_with('/'))
        .map(|l| shelf::page(public, l));
    Some(Notify {
        to: vec![sub],
        topic: topic.into(),
        title: n.title.chars().take(200).collect(),
        text: n.body.chars().take(500).collect(),
        image_url: n.image.clone(),
        app_url: open.as_ref().and_then(|o| o.app_url.clone()),
        web_url: open.map(|o| o.web_url),
        urgent: false,
        key: Some(format!("notification:{}", n.id)),
    })
}

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;

    fn notification(kind: NotificationKind, link: &str) -> Notification {
        Notification {
            id: Uuid::from_u128(7),
            kind,
            title: "Новый релиз: Идрис Вале".into(),
            body: "«Колодцы и звёзды»".into(),
            link: Some(link.into()),
            image: Some("/api/images/albums/1/500.jpg".into()),
            count: 1,
            items: Vec::new(),
            created_at: Utc::now(),
            read_at: None,
        }
    }

    #[test]
    fn only_shared_topics_reach_the_hub() {
        let wave = "https://wave.example";
        let n = notice(
            wave,
            Uuid::from_u128(1),
            &notification(NotificationKind::Release, "/album/a1"),
        )
        .unwrap();
        assert_eq!(n.topic, "release");
        assert_eq!(n.web_url.as_deref(), Some("https://wave.example/album/a1"));
        assert_eq!(
            n.app_url.as_deref(),
            Some("dalywave://album/a1?server=https%3A%2F%2Fwave.example")
        );
        assert!(n.key.is_some() && !n.urgent);
        for kind in [
            NotificationKind::Friends,
            NotificationKind::Review,
            NotificationKind::Test,
        ] {
            assert!(notice(wave, Uuid::from_u128(1), &notification(kind, "/x")).is_none());
        }
    }
}
