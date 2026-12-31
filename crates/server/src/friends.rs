//! Общие друзья. Список один на все приложения и живёт у провайдера входа, если тот его ведёт
//! (daly.rest); таблицы `friendships` и `friend_requests` — его отражение и то, о чём провайдер не знает:
//! прежняя дружба, дружба людей без общего входа, сделанное, пока он молчал.
//!
//! Главный — провайдер: строки с `shared_at` появляются и исчезают вслед за ним. Остальные уходят ему при
//! сверке, как только на это согласны оба. Убранное здесь ([`Removal`]) действует сразу и ждёт отправки.
//! Что видно друзьям и страница друга — [`crate::social`], HTTP — [`crate::routes::friends`].

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use chrono::{DateTime, Utc};
use dalywave_protocol::{
    auth::OidcProvider,
    connect::ONLINE_WINDOW_SECS,
    notifications::NotificationKind,
    social::{OutsideFriend, PersonRef, Relation, SharedFriends, SharedState},
};
use sqlx::{PgConnection, PgPool};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    notify::{self, Draft},
    oidc::{FriendLink, NoFriends, Oidc, Pal, Pals, Tie},
    social,
    state::AppState,
};

/// Открытый список друзей сверяется не чаще.
const FRESH: Duration = Duration::from_secs(10);
/// Провайдер молчит — столько его не спрашиваем.
const PAUSE: Duration = Duration::from_secs(30);
/// За тех, кто на связи, сервер спрашивает сам.
const ROUND: Duration = Duration::from_secs(300);
const ROUND_TICK: Duration = Duration::from_secs(60);
/// Дольше страница сверку не ждёт: покажет, что есть, а новое придёт событием.
const PATIENCE: Duration = Duration::from_millis(1500);
/// Сколько строк каждого вида отправляется за одну сверку.
const BATCH: i64 = 20;
/// Наши часы и часы провайдера могут немного расходиться.
const SKEW: chrono::Duration = chrono::Duration::seconds(5);

type Turn = Arc<tokio::sync::Mutex<Option<(Instant, SharedState)>>>;

/// Когда чей список сверяли. Замок человека держится, пока идёт сверка или его собственная правка.
#[derive(Default)]
pub struct Circle {
    turns: Mutex<HashMap<Uuid, Turn>>,
}

impl Circle {
    fn turn(&self, id: Uuid) -> Turn {
        self.turns
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entry(id)
            .or_default()
            .clone()
    }
}

// ---------- человек у провайдера ----------

/// Вход человека через провайдера, который ведёт общий список.
struct Account {
    oidc: Arc<Oidc>,
    sub: String,
    granted: bool,
}

impl Account {
    fn issuer(&self) -> &str {
        &self.oidc.config.issuer
    }
}

/// `None` — человек входит без такого провайдера и дружит только здесь.
async fn account(st: &AppState, user: Uuid) -> Result<Option<Account>, AccountError> {
    let providers = st.providers();
    if providers.is_empty() {
        return Ok(None);
    }
    let rows = sqlx::query!(
        r#"SELECT rtrim(issuer, '/') AS "issuer!", subject, friends_granted FROM user_identities
           WHERE user_id = $1 ORDER BY last_login_at DESC NULLS LAST"#,
        user
    )
    .fetch_all(&st.db)
    .await?;
    let mut silent = None;
    for oidc in providers.iter() {
        let Some(row) = rows.iter().find(|r| r.issuer == oidc.config.issuer) else {
            continue;
        };
        match oidc.keeps_friends().await {
            Ok(true) => {
                return Ok(Some(Account {
                    oidc: oidc.clone(),
                    sub: row.subject.clone(),
                    granted: row.friends_granted,
                }));
            }
            Ok(false) => {}
            // Молчит, возможно, вовсе не тот, кто ведёт друзей: спросим остальных
            Err(e) => silent = Some(e),
        }
    }
    match silent {
        Some(e) => Err(AccountError::Down(e)),
        None => Ok(None),
    }
}

enum AccountError {
    Down(anyhow::Error),
    App(AppError),
}

impl From<sqlx::Error> for AccountError {
    fn from(e: sqlx::Error) -> Self {
        Self::App(e.into())
    }
}

/// Тот же [`account`], но молчащий провайдер — это «сейчас без общего списка»: правка останется здесь.
async fn reachable(st: &AppState, user: Uuid) -> AppResult<Option<Account>> {
    match account(st, user).await {
        Ok(a) => Ok(a),
        Err(AccountError::Down(e)) => {
            tracing::warn!(error = format!("{e:#}"), "shared friends are unreachable");
            Ok(None)
        }
        Err(AccountError::App(e)) => Err(e),
    }
}

/// Другой человек у того же провайдера: `sub` и разрешил ли он нам друзей.
async fn at_provider(
    st: &AppState,
    issuer: &str,
    user: Uuid,
) -> Result<Option<(String, bool)>, sqlx::Error> {
    Ok(sqlx::query!(
        "SELECT subject, friends_granted FROM user_identities
         WHERE user_id = $1 AND rtrim(issuer, '/') = $2
         ORDER BY last_login_at DESC NULLS LAST LIMIT 1",
        user,
        issuer
    )
    .fetch_optional(&st.db)
    .await?
    .map(|r| (r.subject, r.friends_granted)))
}

async fn set_granted(
    db: &PgPool,
    issuer: &str,
    sub: &str,
    granted: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE user_identities SET friends_granted = $3
         WHERE rtrim(issuer, '/') = $1 AND subject = $2 AND friends_granted <> $3",
        issuer,
        sub,
        granted
    )
    .execute(db)
    .await?;
    Ok(())
}

// ---------- местные строки ----------

/// Всё, что меняет дружбу, идёт по очереди: два встречных запроса дают дружбу, а не два запроса.
async fn guard(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    // Функция возвращает void: такой тип макросы sqlx не описывают
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('dalywave.friends'))")
        .execute(conn)
        .await?;
    Ok(())
}

async fn clock(db: &PgPool) -> Result<DateTime<Utc>, sqlx::Error> {
    sqlx::query_scalar!(r#"SELECT clock_timestamp() AS "now!""#)
        .fetch_one(db)
        .await
}

/// Дружба в обе стороны; запросы между ними больше не нужны. `shared` — о ней знает и провайдер.
async fn link(
    conn: &mut PgConnection,
    a: Uuid,
    b: Uuid,
    shared: bool,
) -> Result<bool, sqlx::Error> {
    let before = social::are_friends(&mut *conn, a, b).await?;
    sqlx::query!(
        "INSERT INTO friendships (user_id, friend_id, shared_at)
         SELECT x.a, x.b, CASE WHEN $3 THEN clock_timestamp() END FROM (VALUES ($1::uuid, $2::uuid), ($2, $1)) x(a, b)
         ON CONFLICT (user_id, friend_id) DO UPDATE SET shared_at = COALESCE(friendships.shared_at, excluded.shared_at)",
        a,
        b,
        shared
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "DELETE FROM friend_requests WHERE (from_user = $1 AND to_user = $2) OR (from_user = $2 AND to_user = $1)",
        a,
        b
    )
    .execute(&mut *conn)
    .await?;
    Ok(!before)
}

/// Месяц события: повторный запрос в тот же месяц не тревожит человека второй раз.
fn month() -> String {
    Utc::now().format("%Y-%m").to_string()
}

/// «X принял запрос» — тому, кто звал.
async fn tell_accepted(
    conn: &mut PgConnection,
    by: &PersonRef,
    to: Uuid,
    here: bool,
) -> Result<(), sqlx::Error> {
    let (body, link) = if here {
        (
            "Видно, что слушает, и можно слушать вместе",
            format!("/friends/{}", by.id),
        )
    } else {
        ("Дружба общая для всех приложений", "/friends".into())
    };
    notify::emit_in(
        conn,
        to,
        Draft::new(
            NotificationKind::Friends,
            format!("{} теперь в друзьях", by.name),
            body,
        )
        .link(link)
        .image(by.avatar_url.clone())
        .once(format!("friend_ok:{}:{}", by.id, month())),
    )
    .await?;
    Ok(())
}

/// «X хочет в друзья» — тому, кого зовут.
async fn tell_asked(conn: &mut PgConnection, by: &PersonRef, to: Uuid) -> Result<(), sqlx::Error> {
    notify::emit_in(
        conn,
        to,
        Draft::new(
            NotificationKind::Friends,
            format!("{} хочет добавить вас в друзья", by.name),
            "Друзья видят, что слушает каждый, и могут слушать вместе",
        )
        .link("/friends")
        .image(by.avatar_url.clone())
        .once(format!("friend_req:{}:{}", by.id, month())),
    )
    .await?;
    Ok(())
}

// ---------- сверка ----------

/// Сверяет список человека с провайдером, если давно не сверяли. `older` = 0 — непременно сейчас.
pub async fn sync(st: &AppState, me: Uuid, older: Duration) -> AppResult<SharedState> {
    let turn = st.friends.turn(me);
    let mut last = turn.lock().await;
    if let Some((at, state)) = *last {
        let older = match state {
            SharedState::Down if !older.is_zero() => older.max(PAUSE),
            _ => older,
        };
        if at.elapsed() < older {
            return Ok(state);
        }
    }
    let state = pull(st, me).await?;
    *last = Some((Instant::now(), state));
    Ok(state)
}

/// Сверка для открытой страницы: недолго ждёт и показывает, что есть.
pub async fn state(st: &AppState, me: Uuid) -> AppResult<SharedFriends> {
    if st.providers().is_empty() {
        return Ok(SharedFriends::default());
    }
    let task = tokio::spawn({
        let st = st.clone();
        async move { sync(&st, me, FRESH).await }
    });
    let state = match tokio::time::timeout(PATIENCE, task).await {
        Ok(done) => done.map_err(anyhow::Error::from)??,
        // Сверка продолжается; что она изменит, придёт событием friends.changed
        Err(_) => SharedState::Down,
    };
    let provider = match state {
        SharedState::Off => None,
        _ => keeper(st, me).await?.map(|o| OidcProvider {
            id: o.config.id.clone(),
            title: o.config.title.clone(),
            icon: o.config.icon.clone(),
        }),
    };
    Ok(SharedFriends { state, provider })
}

/// Провайдер, о чьём списке речь, даже если он сейчас молчит.
async fn keeper(st: &AppState, me: Uuid) -> AppResult<Option<Arc<Oidc>>> {
    match account(st, me).await {
        Ok(a) => Ok(a.map(|a| a.oidc)),
        Err(AccountError::App(e)) => Err(e),
        Err(AccountError::Down(_)) => {
            let issuers = sqlx::query_scalar!(
                r#"SELECT rtrim(issuer, '/') AS "i!" FROM user_identities WHERE user_id = $1"#,
                me
            )
            .fetch_all(&st.db)
            .await?;
            Ok(st
                .providers()
                .iter()
                .find(|o| issuers.contains(&o.config.issuer))
                .cloned())
        }
    }
}

/// Спрашивает список, отдаёт отложенное, приводит здешние строки к ответу и делится местными.
async fn pull(st: &AppState, me: Uuid) -> AppResult<SharedState> {
    let down = |e: anyhow::Error| {
        tracing::warn!(
            error = format!("{e:#}"),
            "could not read the shared friends"
        );
        Ok(SharedState::Down)
    };
    let acc = match account(st, me).await {
        Ok(Some(acc)) => acc,
        Ok(None) => return Ok(SharedState::Off),
        Err(AccountError::App(e)) => return Err(e),
        Err(AccountError::Down(e)) => return down(e),
    };
    let asked = clock(&st.db).await?;
    match acc.oidc.friends(&acc.sub).await {
        Ok(all) => {
            set_granted(&st.db, acc.issuer(), &acc.sub, true).await?;
            deliver(st, me, &acc, &all).await?;
            apply(st, me, &acc, &all, asked).await?;
            share(st, me, &acc).await?;
            Ok(SharedState::On)
        }
        Err(NoFriends::Consent) => {
            set_granted(&st.db, acc.issuer(), &acc.sub, false).await?;
            Ok(SharedState::Login)
        }
        Err(NoFriends::Off | NoFriends::Gone) => Ok(SharedState::Off),
        Err(NoFriends::Down(e)) => down(e),
    }
}

/// Убранное здесь, пока провайдер не отвечал.
struct Removal {
    user_id: Uuid,
    other_id: Uuid,
    removed_at: DateTime<Utc>,
    delivered_at: Option<DateTime<Utc>>,
}

impl Removal {
    /// Ответ провайдера об этой паре устарел: в нём ещё то, что уже убрано.
    fn hides(&self, since: DateTime<Utc>, asked: DateTime<Utc>) -> bool {
        match self.delivered_at {
            None => since <= self.removed_at + SKEW,
            Some(delivered) => delivered.max(self.removed_at) >= asked,
        }
    }
}

async fn delivered(db: &PgPool, me: Uuid, other: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE friend_removals SET delivered_at = clock_timestamp() WHERE user_id = $1 AND other_id = $2",
        me,
        other
    )
    .execute(db)
    .await?;
    Ok(())
}

/// Отдаёт провайдеру то, что человек убрал без него. Подружились заново уже после — убирать нечего.
async fn deliver(st: &AppState, me: Uuid, acc: &Account, all: &Pals) -> AppResult<()> {
    let pending = sqlx::query!(
        "SELECT r.other_id, r.removed_at, i.subject FROM friend_removals r
         JOIN user_identities i ON i.user_id = r.other_id AND rtrim(i.issuer, '/') = $2
         WHERE r.user_id = $1 AND r.delivered_at IS NULL",
        me,
        acc.issuer()
    )
    .fetch_all(&st.db)
    .await?;
    for r in pending {
        let stale = [&all.friends, &all.incoming, &all.outgoing]
            .into_iter()
            .flatten()
            .any(|p| p.sub == r.subject && p.since <= r.removed_at + SKEW);
        if stale {
            match acc.oidc.unfriend(&acc.sub, &r.subject).await {
                Ok(()) | Err(NoFriends::Gone) => {}
                Err(e) => {
                    tracing::warn!(error = %e, "could not deliver a removed friend");
                    break;
                }
            }
        }
        delivered(&st.db, me, r.other_id).await?;
    }
    // Отправленное помнится недолго: дольше самого медленного ответа провайдера
    sqlx::query!(
        "DELETE FROM friend_removals WHERE user_id = $1 AND delivered_at < now() - interval '1 hour'",
        me
    )
    .execute(&st.db)
    .await?;
    Ok(())
}

/// Кем приходятся человеку остальные — чтобы сообщить только о настоящих переменах.
async fn picture(
    conn: &mut PgConnection,
    me: Uuid,
) -> Result<HashSet<(Uuid, String)>, sqlx::Error> {
    Ok(sqlx::query!(
        r#"SELECT friend_id AS "id!", 'friend' AS "kind!" FROM friendships WHERE user_id = $1
           UNION ALL SELECT to_user, 'outgoing' FROM friend_requests WHERE from_user = $1
           UNION ALL SELECT from_user, 'incoming' FROM friend_requests WHERE to_user = $1 AND declined_at IS NULL"#,
        me
    )
    .fetch_all(conn)
    .await?
    .into_iter()
    .map(|r| (r.id, r.kind))
    .collect())
}

/// Приводит здешние строки к ответу провайдера, спрошенному в `asked`.
async fn apply(
    st: &AppState,
    me: Uuid,
    acc: &Account,
    all: &Pals,
    asked: DateTime<Utc>,
) -> AppResult<()> {
    let mut tx = st.db.begin().await?;
    guard(&mut tx).await?;
    let lists = [
        (&all.friends, Relation::Friend),
        (&all.incoming, Relation::Incoming),
        (&all.outgoing, Relation::Outgoing),
    ];
    let subs: Vec<String> = lists
        .iter()
        .flat_map(|(list, _)| list.iter().map(|p| p.sub.clone()))
        .collect();
    let here: HashMap<String, Uuid> = sqlx::query!(
        "SELECT subject, user_id FROM user_identities WHERE rtrim(issuer, '/') = $1 AND subject = ANY($2)",
        acc.issuer(),
        &subs
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|r| (r.subject, r.user_id))
    .collect();
    let mut removals: HashMap<Uuid, Vec<Removal>> = HashMap::new();
    for r in sqlx::query_as!(
        Removal,
        "SELECT user_id, other_id, removed_at, delivered_at FROM friend_removals WHERE user_id = $1 OR other_id = $1",
        me
    )
    .fetch_all(&mut *tx)
    .await?
    {
        let other = if r.user_id == me { r.other_id } else { r.user_id };
        removals.entry(other).or_default().push(r);
    }

    // Человек с двумя входами может встретиться дважды: дружба важнее запроса
    let mut known: BTreeMap<Uuid, (Relation, DateTime<Utc>)> = BTreeMap::new();
    let mut away: BTreeMap<&str, (&Pal, Relation)> = BTreeMap::new();
    for (list, relation) in lists {
        for p in list {
            match here.get(&p.sub) {
                Some(id) if *id == me => {}
                Some(id) => {
                    let hidden = removals
                        .get(id)
                        .is_some_and(|rs| rs.iter().any(|r| r.hides(p.since, asked)));
                    if !hidden {
                        known.entry(*id).or_insert((relation, p.since));
                    }
                }
                None => {
                    away.entry(&p.sub).or_insert((p, relation));
                }
            }
        }
    }
    let of = |wanted: Relation| -> (Vec<Uuid>, Vec<DateTime<Utc>>) {
        known
            .iter()
            .filter(|(_, (r, _))| *r == wanted)
            .map(|(id, (_, since))| (*id, *since))
            .unzip()
    };
    let (friends, friends_since) = of(Relation::Friend);
    let (incoming, incoming_since) = of(Relation::Incoming);
    let (outgoing, outgoing_since) = of(Relation::Outgoing);
    // Список подключили только что: старое — не новости
    let first = !acc.granted;
    let before = picture(&mut tx, me).await?;

    // Друзья. Был запрос — значит, его приняли: тому, кто звал, это новость
    let accepted = sqlx::query!(
        "DELETE FROM friend_requests
         WHERE (from_user = $1 AND to_user = ANY($2)) OR (to_user = $1 AND from_user = ANY($2))
         RETURNING from_user, to_user",
        me,
        &friends
    )
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query!(
        "INSERT INTO friendships (user_id, friend_id, created_at, shared_at)
         SELECT x.a, x.b, f.since, $4 FROM unnest($2::uuid[], $3::timestamptz[]) f(id, since)
         CROSS JOIN LATERAL (VALUES ($1::uuid, f.id), (f.id, $1)) x(a, b)
         ON CONFLICT (user_id, friend_id) DO UPDATE
         SET shared_at = COALESCE(friendships.shared_at, excluded.shared_at),
             created_at = LEAST(friendships.created_at, excluded.created_at)",
        me,
        &friends,
        &friends_since,
        asked
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "WITH gone AS (
             SELECT friend_id FROM friendships
             WHERE user_id = $1 AND shared_at < $3 AND friend_id <> ALL($2)
         )
         DELETE FROM friendships f USING gone g
         WHERE (f.user_id = $1 AND f.friend_id = g.friend_id) OR (f.user_id = g.friend_id AND f.friend_id = $1)",
        me,
        &friends,
        asked
    )
    .execute(&mut *tx)
    .await?;

    // Запросы ко мне. Отклонённый здесь остаётся отклонённым, если только человек не попросил снова
    sqlx::query!(
        "INSERT INTO friend_requests (from_user, to_user, created_at, shared_at, told)
         SELECT r.id, $1, r.since, $4, false FROM unnest($2::uuid[], $3::timestamptz[]) r(id, since)
         WHERE NOT EXISTS (SELECT 1 FROM friendships f WHERE f.user_id = $1 AND f.friend_id = r.id)
         ON CONFLICT (from_user, to_user) DO UPDATE
         SET shared_at = COALESCE(friend_requests.shared_at, excluded.shared_at),
             told = friend_requests.told AND friend_requests.declined_at IS NULL,
             declined_at = CASE WHEN excluded.created_at > friend_requests.declined_at THEN NULL
                                ELSE friend_requests.declined_at END",
        me,
        &incoming,
        &incoming_since,
        asked
    )
    .execute(&mut *tx)
    .await?;
    // Пропал у провайдера: отклонён там или отозван. Отозванный уберёт сверка того, кто звал
    sqlx::query!(
        "UPDATE friend_requests SET declined_at = now()
         WHERE to_user = $1 AND declined_at IS NULL AND shared_at < $3 AND from_user <> ALL($2)",
        me,
        &incoming,
        asked
    )
    .execute(&mut *tx)
    .await?;

    // Мои запросы. Отказа провайдер не раскрывает, и получателю мы скажем только после его сверки
    sqlx::query!(
        "INSERT INTO friend_requests (from_user, to_user, created_at, shared_at, told)
         SELECT $1, r.id, r.since, $4, false FROM unnest($2::uuid[], $3::timestamptz[]) r(id, since)
         WHERE NOT EXISTS (SELECT 1 FROM friendships f WHERE f.user_id = $1 AND f.friend_id = r.id)
         ON CONFLICT (from_user, to_user) DO UPDATE
         SET shared_at = COALESCE(friend_requests.shared_at, excluded.shared_at)",
        me,
        &outgoing,
        &outgoing_since,
        asked
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query!(
        "DELETE FROM friend_requests WHERE from_user = $1 AND shared_at < $3 AND to_user <> ALL($2)",
        me,
        &outgoing,
        asked
    )
    .execute(&mut *tx)
    .await?;

    let untold = sqlx::query_scalar!(
        "UPDATE friend_requests SET told = true
         WHERE to_user = $1 AND NOT told AND declined_at IS NULL AND from_user = ANY($2) RETURNING from_user",
        me,
        &incoming
    )
    .fetch_all(&mut *tx)
    .await?;
    if !first {
        let ids: Vec<Uuid> = accepted
            .iter()
            .flat_map(|r| [r.from_user, r.to_user])
            .chain(untold.iter().copied())
            .collect();
        let people = social::people(&mut *tx, &ids).await?;
        for r in &accepted {
            if let Some(by) = people.get(&r.to_user) {
                tell_accepted(&mut tx, by, r.from_user, true).await?;
            }
        }
        for from in &untold {
            if let Some(by) = people.get(from) {
                tell_asked(&mut tx, by, me).await?;
            }
        }
    }
    let outside_changed = outside(&mut tx, me, &away, first).await?;

    let after = picture(&mut tx, me).await?;
    let mut touched: HashSet<Uuid> = before
        .symmetric_difference(&after)
        .map(|(id, _)| *id)
        .collect();
    if outside_changed || !touched.is_empty() {
        touched.insert(me);
        let touched: Vec<Uuid> = touched.into_iter().collect();
        social::changed(&mut tx, &touched, "friends").await;
    }
    tx.commit().await?;
    Ok(())
}

/// Люди из общего списка, которых здесь нет.
async fn outside(
    conn: &mut PgConnection,
    me: Uuid,
    away: &BTreeMap<&str, (&Pal, Relation)>,
    first: bool,
) -> Result<bool, sqlx::Error> {
    let subs: Vec<String> = away.keys().map(|s| s.to_string()).collect();
    let mut changed = sqlx::query!(
        "DELETE FROM outside_friends WHERE user_id = $1 AND subject <> ALL($2)",
        me,
        &subs
    )
    .execute(&mut *conn)
    .await?
    .rows_affected()
        > 0;
    let before: HashMap<String, String> = sqlx::query!(
        "SELECT subject, relation FROM outside_friends WHERE user_id = $1",
        me
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|r| (r.subject, r.relation))
    .collect();
    for (sub, (p, relation)) in away {
        let name: String = p.name.chars().take(128).collect();
        let avatar = p
            .picture
            .as_deref()
            .filter(|u| u.starts_with("https://") || u.starts_with("http://"));
        let row = sqlx::query!(
            "INSERT INTO outside_friends (user_id, subject, name, avatar_url, relation, since)
             VALUES ($1, $2, $3, $4, $5, $6)
             ON CONFLICT (user_id, subject) DO UPDATE SET name = $3, avatar_url = $4, relation = $5, since = $6
             WHERE (outside_friends.name, outside_friends.relation, outside_friends.since) <> ($3, $5, $6)
                OR outside_friends.avatar_url IS DISTINCT FROM $4
             RETURNING id",
            me,
            sub,
            name,
            avatar,
            relation.as_str(),
            p.since
        )
        .fetch_optional(&mut *conn)
        .await?;
        let Some(row) = row else { continue };
        changed = true;
        if first {
            continue;
        }
        let person = PersonRef {
            id: row.id,
            name,
            avatar_url: avatar.map(str::to_string),
        };
        match (before.get(*sub).map(String::as_str), relation) {
            (None, Relation::Incoming) => tell_asked(conn, &person, me).await?,
            (Some("outgoing"), Relation::Friend) => tell_accepted(conn, &person, me, false).await?,
            _ => {}
        }
    }
    Ok(changed)
}

/// Оба согласны здесь — пусть будут друзьями и там. Первым просит тот, чьего согласия может не быть: тогда
/// у провайдера не останется висящего запроса от давнего друга.
async fn agree(oidc: &Oidc, mine: &str, theirs: &str) -> Result<Tie, NoFriends> {
    oidc.befriend(theirs, mine).await?;
    oidc.befriend(mine, theirs).await
}

/// Отдаёт провайдеру дружбы, запросы и отказы, о которых знают только здесь.
async fn share(st: &AppState, me: Uuid, acc: &Account) -> AppResult<()> {
    let oidc = &acc.oidc;
    // Порядок случайный: люди, с которыми не выходит, не загораживают остальных
    let rows = sqlx::query!(
        r#"SELECT x.kind AS "kind!", x.other AS "other!", i.subject FROM (
               (SELECT 'friend' AS kind, friend_id AS other FROM friendships
                WHERE user_id = $1 AND shared_at IS NULL)
               UNION ALL
               (SELECT 'request', to_user FROM friend_requests
                WHERE from_user = $1 AND shared_at IS NULL AND declined_at IS NULL)
               UNION ALL
               (SELECT 'declined', from_user FROM friend_requests
                WHERE to_user = $1 AND shared_at IS NULL AND declined_at IS NOT NULL)
           ) x
           JOIN user_identities i ON i.user_id = x.other AND rtrim(i.issuer, '/') = $2
           WHERE (i.friends_granted OR x.kind = 'request')
             AND NOT EXISTS (SELECT 1 FROM friend_removals r WHERE r.delivered_at IS NULL
                             AND ((r.user_id = $1 AND r.other_id = x.other) OR (r.user_id = x.other AND r.other_id = $1)))
           ORDER BY random() LIMIT $3"#,
        me,
        acc.issuer(),
        BATCH
    )
    .fetch_all(&st.db)
    .await?;
    for r in rows {
        let tie = match r.kind.as_str() {
            "friend" => agree(oidc, &acc.sub, &r.subject).await,
            "request" => oidc.befriend(&acc.sub, &r.subject).await,
            _ => decline_there(st, me, r.other, acc, &r.subject).await?,
        };
        match tie {
            Ok(Tie::Friend) => {
                let mut tx = st.db.begin().await?;
                guard(&mut tx).await?;
                if link(&mut tx, me, r.other, true).await? {
                    social::changed(&mut tx, &[me, r.other], "friends").await;
                }
                tx.commit().await?;
            }
            Ok(Tie::Outgoing) => {
                sqlx::query!(
                    "UPDATE friend_requests SET shared_at = clock_timestamp()
                     WHERE shared_at IS NULL AND ((from_user = $1 AND to_user = $2) OR (from_user = $2 AND to_user = $1))",
                    me,
                    r.other
                )
                .execute(&st.db)
                .await?;
            }
            // Свой запрос я шлю сам, остальное начинается от его имени: до следующего его входа не пробуем
            Err(NoFriends::Consent) if r.kind != "request" => {
                set_granted(&st.db, acc.issuer(), &r.subject, false).await?
            }
            Err(NoFriends::Consent | NoFriends::Off | NoFriends::Gone) => {}
            Err(NoFriends::Down(e)) => {
                tracing::warn!(error = format!("{e:#}"), "could not share friends");
                break;
            }
        }
    }
    Ok(())
}

/// Переносит отказ: запрос появляется у провайдера сразу отклонённым, и повтор из другого приложения
/// человека уже не потревожит. Пометка об отказе ставится заранее — прерванный перенос закончит сверка.
async fn decline_there(
    st: &AppState,
    me: Uuid,
    from: Uuid,
    acc: &Account,
    their_sub: &str,
) -> AppResult<Result<Tie, NoFriends>> {
    remember_removal(&mut *st.db.acquire().await?, me, from).await?;
    let tie = match acc.oidc.befriend(their_sub, &acc.sub).await {
        // Я сам звал его в другом приложении: дружба
        Ok(Tie::Friend) => {
            forget_removal(&mut *st.db.acquire().await?, me, from).await?;
            return Ok(Ok(Tie::Friend));
        }
        Ok(tie) => tie,
        Err(e) => return Ok(Err(e)),
    };
    // Запрос только что создан, то есть новее пометки: обновляем её, чтобы он не сошёл за повторный
    remember_removal(&mut *st.db.acquire().await?, me, from).await?;
    if let Err(e) = acc.oidc.unfriend(&acc.sub, their_sub).await {
        return Ok(Err(e));
    }
    delivered(&st.db, me, from).await?;
    Ok(Ok(tie))
}

async fn remember_removal(
    conn: &mut PgConnection,
    me: Uuid,
    other: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO friend_removals (user_id, other_id) VALUES ($1, $2)
         ON CONFLICT (user_id, other_id) DO UPDATE SET removed_at = clock_timestamp(), delivered_at = NULL",
        me,
        other
    )
    .execute(conn)
    .await?;
    Ok(())
}

async fn forget_removal(conn: &mut PgConnection, me: Uuid, other: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM friend_removals WHERE user_id = $1 AND other_id = $2",
        me,
        other
    )
    .execute(conn)
    .await?;
    Ok(())
}

/// Раз в минуту сверяет тех, кто на связи: о запросе узнают, не открывая страницы друзей.
pub fn spawn_rounds(st: AppState) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut stopping = st.hub.stopping();
        loop {
            tokio::select! {
                _ = tokio::time::sleep(ROUND_TICK) => {}
                _ = stopping.changed() => return,
            }
            // Провайдер мог появиться на ходу: сервер подключили к DalyHub
            if st.providers().is_empty() {
                continue;
            }
            if let Err(e) = round(&st, ROUND).await {
                tracing::warn!(error = %e, "could not refresh the shared friends");
            }
        }
    })
}

/// Один обход: все, кто на связи и разрешил нам друзей.
pub async fn round(st: &AppState, older: Duration) -> AppResult<()> {
    let online = sqlx::query_scalar!(
        "SELECT DISTINCT d.user_id FROM connect_devices d
         JOIN user_identities i ON i.user_id = d.user_id AND i.friends_granted
         WHERE d.connection IS NOT NULL AND d.last_seen_at > now() - make_interval(secs => $1)",
        ONLINE_WINDOW_SECS as f64
    )
    .fetch_all(&st.db)
    .await?;
    for user in online {
        // Молчит для одного — молчит для всех
        if sync(st, user, older).await? == SharedState::Down {
            break;
        }
    }
    Ok(())
}

/// Человек вошёл через провайдера: согласие могло появиться, сверяем сразу, не задерживая вход.
pub fn signed_in(st: &AppState, user: Uuid) {
    let st = st.clone();
    tokio::spawn(async move {
        if let Err(e) = sync(&st, user, Duration::ZERO).await {
            tracing::warn!(error = %e, "could not sync friends after sign-in");
        }
    });
}

/// Вход отвязан: дружба остаётся здешней, общий список её больше не отменяет.
pub async fn detach(conn: &mut PgConnection, user: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE friendships SET shared_at = NULL WHERE user_id = $1 OR friend_id = $1",
        user
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "UPDATE friend_requests SET shared_at = NULL WHERE from_user = $1 OR to_user = $1",
        user
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!(
        "DELETE FROM friend_removals WHERE user_id = $1 OR other_id = $1",
        user
    )
    .execute(&mut *conn)
    .await?;
    sqlx::query!("DELETE FROM outside_friends WHERE user_id = $1", user)
        .execute(&mut *conn)
        .await?;
    Ok(())
}

// ---------- правки ----------

fn unreachable(e: &NoFriends) -> AppError {
    match e {
        NoFriends::Consent => AppError::Conflict {
            code: "friends_login",
            message: "войдите заново, чтобы менять общий список друзей".into(),
        },
        NoFriends::Gone => AppError::NotFound,
        _ => {
            tracing::warn!(error = %e, "could not change the shared friends");
            AppError::Unavailable("общий список друзей не отвечает, попробуйте чуть позже".into())
        }
    }
}

/// Друг из общего списка, которого здесь нет.
async fn outsider(db: &PgPool, me: Uuid, id: Uuid) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT subject FROM outside_friends WHERE id = $1 AND user_id = $2",
        id,
        me
    )
    .fetch_optional(db)
    .await
}

pub async fn is_outside(db: &PgPool, me: Uuid, id: Uuid) -> Result<bool, sqlx::Error> {
    Ok(outsider(db, me, id).await?.is_some())
}

async fn my_account(st: &AppState, me: Uuid) -> AppResult<Account> {
    match account(st, me).await {
        Ok(a) => a.ok_or(AppError::NotFound),
        Err(AccountError::App(e)) => Err(e),
        Err(AccountError::Down(e)) => Err(unreachable(&NoFriends::Down(e))),
    }
}

/// Как человек зовёт в друзья.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Запрос (или согласие, если тот уже звал).
    Request,
    /// Только ответ на его запрос.
    Accept,
    /// По его ссылке: он согласен заранее.
    Invited,
}

/// Запрос в друзья или согласие. Провайдер молчит или согласия ему не дали — подружатся здесь, а туда
/// уйдёт при сверке.
pub async fn add(st: &AppState, me: &PersonRef, other: Uuid, ask: Ask) -> AppResult<Relation> {
    if me.id == other {
        return Err(AppError::BadRequest("себе запрос не отправить".into()));
    }
    let turn = st.friends.turn(me.id);
    let mut last = turn.lock().await;
    if let Some(sub) = outsider(&st.db, me.id, other).await? {
        let acc = my_account(st, me.id).await?;
        let tie = acc
            .oidc
            .befriend(&acc.sub, &sub)
            .await
            .map_err(|e| unreachable(&e))?;
        *last = None;
        if tie == Tie::Outgoing {
            return Ok(Relation::Outgoing);
        }
        sqlx::query!(
            "UPDATE outside_friends SET relation = 'friend', since = now() WHERE id = $1",
            other
        )
        .execute(&st.db)
        .await?;
        social::changed(&mut *st.db.acquire().await?, &[me.id], "friends").await;
        return Ok(Relation::Friend);
    }

    let now = sqlx::query!(
        r#"SELECT EXISTS (SELECT 1 FROM friendships WHERE user_id = $1 AND friend_id = $2) AS "friends!",
                  -- Он уже звал (даже если тогда отклонили): запрос в ответ — это согласие
                  EXISTS (SELECT 1 FROM friend_requests WHERE from_user = $2 AND to_user = $1) AS "asked!",
                  EXISTS (SELECT 1 FROM friend_requests WHERE from_user = $2 AND to_user = $1
                          AND shared_at IS NOT NULL AND declined_at IS NULL) AS "asked_there!",
                  EXISTS (SELECT 1 FROM friend_requests WHERE from_user = $1 AND to_user = $2
                          AND declined_at IS NOT NULL) AS "refused!",
                  EXISTS (SELECT 1 FROM friend_removals WHERE user_id = $2 AND other_id = $1
                          AND delivered_at IS NULL) AS "removed_me!""#,
        me.id,
        other
    )
    .fetch_one(&st.db)
    .await?;
    if now.friends {
        return Ok(Relation::Friend);
    }
    let agreed = now.asked || ask == Ask::Invited;
    if !agreed && ask == Ask::Accept {
        return Err(AppError::NotFound);
    }
    let mut there = None;
    // Отклонённый запрос повтором не оживает. А если он меня убрал и провайдер об этом ещё не знает,
    // тот ответил бы «вы и так друзья»
    if !now.removed_me
        && (agreed || !now.refused)
        && let Some(acc) = reachable(st, me.id).await?
        && let Some((sub, granted)) = at_provider(st, acc.issuer(), other).await?
    {
        let tie = if !agreed || now.asked_there {
            Some(acc.oidc.befriend(&acc.sub, &sub).await)
        } else if granted {
            Some(agree(&acc.oidc, &acc.sub, &sub).await)
        } else {
            None
        };
        there = match tie {
            Some(Ok(tie)) => Some(tie),
            Some(Err(e)) => {
                tracing::info!(error = %e, "the friend stays local until the next sync");
                None
            }
            None => None,
        };
    }

    let mut tx = st.db.begin().await?;
    guard(&mut tx).await?;
    // Пока спрашивали провайдера, он мог позвать меня сам
    let asked = agreed
        || sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM friend_requests WHERE from_user = $1 AND to_user = $2) AS "e!""#,
            other,
            me.id
        )
        .fetch_one(&mut *tx)
        .await?;
    forget_removal(&mut tx, me.id, other).await?;
    let relation = if asked || there == Some(Tie::Friend) {
        if link(&mut tx, me.id, other, there == Some(Tie::Friend)).await? {
            tell_accepted(&mut tx, me, other, true).await?;
            social::changed(&mut tx, &[me.id, other], "friends").await;
        }
        Relation::Friend
    } else {
        let fresh = sqlx::query!(
            "INSERT INTO friend_requests (from_user, to_user, shared_at)
             VALUES ($1, $2, CASE WHEN $3 THEN clock_timestamp() END) ON CONFLICT DO NOTHING",
            me.id,
            other,
            there.is_some()
        )
        .execute(&mut *tx)
        .await?
        .rows_affected()
            > 0;
        if fresh {
            tell_asked(&mut tx, me, other).await?;
            social::changed(&mut tx, &[me.id, other], "requests").await;
        }
        Relation::Outgoing
    };
    tx.commit().await?;
    *last = None;
    Ok(relation)
}

/// Что человек убирает.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cut {
    Friend,
    /// Отклонить запрос ко мне: отправитель об этом не узнает.
    Incoming,
    /// Отозвать свой запрос.
    Outgoing,
}

/// Убирает друга или запрос: здесь сразу, у провайдера — как только ответит.
pub async fn remove(st: &AppState, me: Uuid, other: Uuid, what: Cut) -> AppResult<()> {
    let turn = st.friends.turn(me);
    let mut last = turn.lock().await;
    if let Some(sub) = outsider(&st.db, me, other).await? {
        let acc = my_account(st, me).await?;
        match acc.oidc.unfriend(&acc.sub, &sub).await {
            Ok(()) | Err(NoFriends::Gone) => {}
            Err(e) => return Err(unreachable(&e)),
        }
        sqlx::query!("DELETE FROM outside_friends WHERE id = $1", other)
            .execute(&st.db)
            .await?;
        social::changed(&mut *st.db.acquire().await?, &[me], "friends").await;
        *last = None;
        return Ok(());
    }

    let mut tx = st.db.begin().await?;
    guard(&mut tx).await?;
    // `shared` каждой убранной строки
    let gone: Vec<bool> = match what {
        Cut::Friend => {
            sqlx::query_scalar!(
                r#"DELETE FROM friendships WHERE (user_id = $1 AND friend_id = $2) OR (user_id = $2 AND friend_id = $1)
                   RETURNING shared_at IS NOT NULL AS "s!""#,
                me,
                other
            )
            .fetch_all(&mut *tx)
            .await?
        }
        Cut::Incoming => {
            sqlx::query_scalar!(
                r#"UPDATE friend_requests SET declined_at = now()
                   WHERE from_user = $2 AND to_user = $1 AND declined_at IS NULL
                   RETURNING shared_at IS NOT NULL AS "s!""#,
                me,
                other
            )
            .fetch_all(&mut *tx)
            .await?
        }
        Cut::Outgoing => {
            sqlx::query_scalar!(
                r#"DELETE FROM friend_requests WHERE from_user = $1 AND to_user = $2
                   RETURNING shared_at IS NOT NULL AS "s!""#,
                me,
                other
            )
            .fetch_all(&mut *tx)
            .await?
        }
    };
    if gone.is_empty() {
        return Ok(());
    }
    // Список ещё не общий — убирать у провайдера нечего: там могла быть своя, другая дружба
    let shared = gone.contains(&true)
        || sqlx::query_scalar!(
            r#"SELECT EXISTS (SELECT 1 FROM user_identities WHERE user_id = $1 AND friends_granted) AS "e!""#,
            me
        )
        .fetch_one(&mut *tx)
        .await?;
    if shared {
        remember_removal(&mut tx, me, other).await?;
    }
    // Отправителю отклонённый запрос виден прежним
    let (whom, kind): (&[Uuid], _) = match what {
        Cut::Friend => (&[me, other], "friends"),
        Cut::Incoming => (&[me], "requests"),
        Cut::Outgoing => (&[me, other], "requests"),
    };
    social::changed(&mut tx, whom, kind).await;
    tx.commit().await?;
    *last = None;

    if shared
        && let Some(acc) = reachable(st, me).await?
        && let Some((sub, _)) = at_provider(st, acc.issuer(), other).await?
    {
        match acc.oidc.unfriend(&acc.sub, &sub).await {
            Ok(()) | Err(NoFriends::Gone) => delivered(&st.db, me, other).await?,
            Err(e) => {
                tracing::info!(error = %e, "the removed friend will be delivered at the next sync")
            }
        }
    }
    Ok(())
}

/// Ссылка «Добавить в друзья» у провайдера. `None` — общего списка нет, годится здешняя.
pub async fn invite(st: &AppState, me: Uuid, reset: bool) -> AppResult<Option<FriendLink>> {
    let acc = match account(st, me).await {
        Ok(Some(acc)) => acc,
        Ok(None) => return Ok(None),
        Err(AccountError::App(e)) => return Err(e),
        // Прежняя ссылка у провайдера осталась бы рабочей: «заменена» было бы неправдой
        Err(AccountError::Down(e)) if reset => return Err(unreachable(&NoFriends::Down(e))),
        Err(AccountError::Down(_)) => return Ok(None),
    };
    match acc.oidc.friend_link(&acc.sub, reset).await {
        Ok(link) => Ok(Some(link)),
        Err(e @ NoFriends::Down(_)) if reset => Err(unreachable(&e)),
        Err(_) => Ok(None),
    }
}

/// Друзья и запросы из общего списка, которых в этом DalyWave нет.
pub async fn outsiders(db: &PgPool, me: Uuid) -> Result<Vec<OutsideFriend>, sqlx::Error> {
    Ok(sqlx::query!(
        "SELECT id, name, avatar_url, relation, since FROM outside_friends WHERE user_id = $1
         ORDER BY lower(name), id",
        me
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| OutsideFriend {
        person: PersonRef {
            id: r.id,
            name: r.name,
            avatar_url: r.avatar_url,
        },
        relation: r.relation.parse().unwrap_or(Relation::None),
        since: r.since,
    })
    .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_key_is_short() {
        assert_eq!(month().len(), 7);
    }

    #[test]
    fn removal_hides_only_older_ties() {
        let t = Utc::now();
        let min = chrono::Duration::minutes(1);
        let mut r = Removal {
            user_id: Uuid::now_v7(),
            other_id: Uuid::now_v7(),
            removed_at: t,
            delivered_at: None,
        };
        // Ещё не отправлено: прежняя дружба не возвращается, а новая — да
        assert!(r.hides(t - min, t + min));
        assert!(!r.hides(t + min, t + min));
        // Отправлено: устарел только ответ, спрошенный до отправки
        r.delivered_at = Some(t);
        assert!(r.hides(t - min, t - min));
        assert!(!r.hides(t - min, t + min));
    }
}
