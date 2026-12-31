//! Переезд людей на вход через Хаб. `sub` у человека тот же, меняется только issuer, и живёт он в трёх местах:
//! `user_identities.issuer`, `users.issuer` и `users.idp_admin_issuer`. Меняются и возвращаются они вместе.

use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use chrono::{DateTime, Utc};
use dalyhub_protocol::bridge::{Person, SUBS, Subs};
use reqwest::Method;
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{Link, PATIENCE, Talk, Trouble, link, private, user_of};
use crate::{
    audit,
    error::{AppError, AppResult, bad},
    session,
    state::AppState,
    users::{map_roles, parse_roles, role_names},
};

/// Прежний центр входа, у которого здесь остались люди.
pub struct Former {
    pub issuer: String,
    pub people: i64,
    subs: Vec<Uuid>,
}

pub struct Moved {
    pub issuer: String,
    pub people: i64,
    pub at: DateTime<Utc>,
}

pub async fn former(db: &PgPool, link: &Link) -> Result<Vec<Former>, sqlx::Error> {
    Ok(sqlx::query!(
        r#"SELECT rtrim(issuer, '/') AS "issuer!", count(DISTINCT user_id) AS "people!", array_agg(subject) AS "subs!"
           FROM user_identities WHERE rtrim(issuer, '/') <> $1
           GROUP BY 1 ORDER BY 2 DESC, 1"#,
        link.issuer
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .map(|r| Former {
        issuer: r.issuer,
        people: r.people,
        // Номера людей в Хабе — uuid; у чужого центра (Google) они другие, и спрашивать о них незачем
        subs: r.subs.iter().filter_map(|s| s.parse().ok()).collect(),
    })
    .collect())
}

pub async fn moved(db: &PgPool) -> Result<Vec<Moved>, sqlx::Error> {
    sqlx::query_as!(
        Moved,
        r#"SELECT rtrim(from_issuer, '/') AS "issuer!", count(DISTINCT user_id) AS "people!", max(moved_at) AS "at!"
           FROM hub_moves GROUP BY 1 ORDER BY 3 DESC, 1"#
    )
    .fetch_all(db)
    .await
}

/// Прежние центры, откуда переехали все: их кнопка входа больше никому не нужна.
pub async fn emptied(db: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    sqlx::query_scalar!(
        r#"SELECT DISTINCT rtrim(m.from_issuer, '/') AS "issuer!" FROM hub_moves m
           WHERE NOT EXISTS (SELECT 1 FROM user_identities i WHERE rtrim(i.issuer, '/') = rtrim(m.from_issuer, '/'))"#
    )
    .fetch_all(db)
    .await
}

/// Кого из этих людей Хаб знает.
async fn known(
    st: &AppState,
    link: &Link,
    subs: &[Uuid],
    wait: Duration,
) -> Result<HashSet<Uuid>, Trouble> {
    let mut out = HashSet::new();
    for part in subs.chunks(SUBS) {
        let answer: Subs = st
            .home
            .ask(
                link,
                Method::POST,
                "/api/bridge/people/known",
                &[],
                Some(json!({ "subs": part })),
                wait,
            )
            .await?;
        out.extend(answer.subs);
    }
    Ok(out)
}

/// Сколько людей прежнего центра Хаб уже знает; `None` — не ответил или ещё не умеет.
pub async fn known_count(
    st: &AppState,
    link: &Link,
    former: &Former,
    wait: Duration,
) -> Option<i64> {
    if former.subs.is_empty() {
        return Some(0);
    }
    if st.home.talk().0 == Talk::Denied {
        return None;
    }
    let known = known(st, link, &former.subs, wait).await.ok()?;
    i64::try_from(former.subs.iter().filter(|s| known.contains(s)).count()).ok()
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Outcome {
    pub moved: i64,
    pub left: i64,
    pub conflicts: i64,
}

async fn guard(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    // Функция возвращает void: такой тип макросы sqlx не описывают
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('dalywave.hub'))")
        .execute(conn)
        .await?;
    Ok(())
}

/// Переводит людей с центра `from` на Хаб: только тех, кого Хаб знает. Остальные не смогли бы войти ни там, ни здесь.
pub async fn relocate(st: &AppState, from: &str, actor: Option<Uuid>) -> AppResult<Outcome> {
    let link = st.home.link().ok_or_else(no_hub)?;
    let from = from.trim().trim_end_matches('/');
    if from.is_empty() || from == link.issuer {
        return Err(bad("from — прежний центр входа, а не сам DalyHub"));
    }
    let subs = sqlx::query_scalar!(
        r#"SELECT subject AS "s!" FROM user_identities WHERE rtrim(issuer, '/') = $1
           UNION SELECT subject FROM users WHERE rtrim(issuer, '/') = $1"#,
        from
    )
    .fetch_all(&st.db)
    .await?;
    let subs: Vec<Uuid> = subs.iter().filter_map(|s| s.parse().ok()).collect();
    let known = known(st, &link, &subs, PATIENCE)
        .await
        .map_err(|e| match e {
            Trouble::Missing => AppError::Conflict {
                code: "hub_too_old",
                message: "этот DalyHub ещё не умеет переносить людей: обновите его".into(),
            },
            _ => link::unreachable(),
        })?;

    let mut tx = st.db.begin().await?;
    guard(&mut tx).await?;
    // Человек, заведённый прежней версией без списка входов (например, после отката)
    sqlx::query!(
        "INSERT INTO user_identities (user_id, issuer, subject, email, last_login_at)
         SELECT id, issuer, subject, email, last_login_at FROM users WHERE rtrim(issuer, '/') = $1
         ON CONFLICT (issuer, subject) DO NOTHING",
        from
    )
    .execute(&mut *tx)
    .await?;
    let people = sqlx::query!(
        "SELECT user_id, issuer, subject FROM user_identities WHERE rtrim(issuer, '/') = $1
         ORDER BY created_at FOR UPDATE",
        from
    )
    .fetch_all(&mut *tx)
    .await?;
    let mut out = Outcome::default();
    for p in people {
        if !p.subject.parse().is_ok_and(|s: Uuid| known.contains(&s)) {
            out.left += 1;
            continue;
        }
        let there = sqlx::query_scalar!(
            r#"SELECT user_id AS "id!" FROM user_identities WHERE rtrim(issuer, '/') = $1 AND subject = $2
               UNION SELECT id FROM users WHERE rtrim(issuer, '/') = $1 AND subject = $2"#,
            link.issuer,
            p.subject
        )
        .fetch_all(&mut *tx)
        .await?;
        if there.iter().any(|id| *id != p.user_id) {
            out.conflicts += 1;
            continue;
        }
        let joined = !there.is_empty();
        if joined {
            // Он уже входил через Хаб и связался по почте: прежний вход просто больше не нужен
            sqlx::query!(
                "DELETE FROM user_identities WHERE issuer = $1 AND subject = $2",
                p.issuer,
                p.subject
            )
            .execute(&mut *tx)
            .await?;
        } else {
            sqlx::query!(
                "UPDATE user_identities SET issuer = $3 WHERE issuer = $1 AND subject = $2",
                p.issuer,
                p.subject,
                link.issuer
            )
            .execute(&mut *tx)
            .await?;
        }
        let main = sqlx::query!(
            "UPDATE users SET issuer = $4, updated_at = now()
             WHERE id = $1 AND rtrim(issuer, '/') = $2 AND subject = $3",
            p.user_id,
            from,
            p.subject,
            link.issuer
        )
        .execute(&mut *tx)
        .await?
        .rows_affected()
            > 0;
        let admin = sqlx::query!(
            "UPDATE users SET idp_admin_issuer = $3, updated_at = now()
             WHERE id = $1 AND rtrim(idp_admin_issuer, '/') = $2",
            p.user_id,
            from,
            link.issuer
        )
        .execute(&mut *tx)
        .await?
        .rows_affected()
            > 0;
        sqlx::query!(
            "INSERT INTO hub_moves (user_id, from_issuer, subject, to_issuer, main, admin, joined)
             VALUES ($1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (user_id, from_issuer, subject) DO UPDATE
             SET to_issuer = $4, main = $5, admin = $6, joined = $7, moved_at = now()",
            p.user_id,
            p.issuer,
            p.subject,
            link.issuer,
            main,
            admin,
            joined
        )
        .execute(&mut *tx)
        .await?;
        out.moved += 1;
    }
    if out.moved > 0 {
        audit::record(
            &mut *tx,
            actor,
            audit::HUB_MOVED,
            Some(from.to_string()),
            json!({ "moved": out.moved, "left": out.left, "conflicts": out.conflicts }),
        )
        .await?;
    }
    link::tell(&mut *tx).await?;
    tx.commit().await?;
    st.home.reload(&st.db, &st.config.secret_key).await?;
    Ok(out)
}

/// Возвращает переведённых на прежний вход. Кто за это время завёл там новый аккаунт — остаётся: двух одинаковых
/// входов не бывает.
pub async fn back(conn: &mut PgConnection) -> Result<i64, sqlx::Error> {
    guard(&mut *conn).await?;
    let rows = sqlx::query!(
        "SELECT user_id, from_issuer, subject, to_issuer, main, admin, joined FROM hub_moves ORDER BY moved_at"
    )
    .fetch_all(&mut *conn)
    .await?;
    let mut returned = 0;
    for r in rows {
        let taken = sqlx::query_scalar!(
            r#"SELECT (EXISTS (SELECT 1 FROM user_identities WHERE rtrim(issuer, '/') = rtrim($1, '/') AND subject = $2)
                    OR EXISTS (SELECT 1 FROM users WHERE rtrim(issuer, '/') = rtrim($1, '/') AND subject = $2)) AS "taken!""#,
            r.from_issuer,
            r.subject
        )
        .fetch_one(&mut *conn)
        .await?;
        if taken {
            continue;
        }
        let done = if r.joined {
            sqlx::query!(
                "INSERT INTO user_identities (user_id, issuer, subject) VALUES ($1, $2, $3)",
                r.user_id,
                r.from_issuer,
                r.subject
            )
            .execute(&mut *conn)
            .await?
        } else {
            sqlx::query!(
                "UPDATE user_identities SET issuer = $2 WHERE user_id = $1 AND issuer = $3 AND subject = $4",
                r.user_id,
                r.from_issuer,
                r.to_issuer,
                r.subject
            )
            .execute(&mut *conn)
            .await?
        };
        if done.rows_affected() == 0 {
            // Человек успел отвязать этот вход сам
            continue;
        }
        if r.main {
            sqlx::query!(
                "UPDATE users SET issuer = $2, updated_at = now() WHERE id = $1 AND issuer = $3 AND subject = $4",
                r.user_id,
                r.from_issuer,
                r.to_issuer,
                r.subject
            )
            .execute(&mut *conn)
            .await?;
        }
        if r.admin {
            sqlx::query!(
                "UPDATE users SET idp_admin_issuer = $2, updated_at = now() WHERE id = $1 AND idp_admin_issuer = $3",
                r.user_id,
                r.from_issuer,
                r.to_issuer
            )
            .execute(&mut *conn)
            .await?;
        }
        sqlx::query!(
            "DELETE FROM hub_moves WHERE user_id = $1 AND from_issuer = $2 AND subject = $3",
            r.user_id,
            r.from_issuer,
            r.subject
        )
        .execute(&mut *conn)
        .await?;
        returned += 1;
    }
    Ok(returned)
}

/// Хаб сообщил перемену: доступ, право администратора, приватная сессия. Незнакомый человек — не ошибка: всё это
/// придёт с ним при первом входе.
pub async fn apply(st: &AppState, link: &Link, p: &Person) -> AppResult<()> {
    let Some(user) = user_of(&st.db, link, p.sub).await? else {
        return Ok(());
    };
    let mut tx = st.db.begin().await?;
    let row = sqlx::query!(
        "SELECT roles, idp_admin, idp_admin_issuer, issuer, email, email_verified FROM users WHERE id = $1 FOR UPDATE",
        user
    )
    .fetch_one(&mut *tx)
    .await?;
    let before = parse_roles(&row.roles);
    let by = row
        .idp_admin_issuer
        .or_else(|| row.idp_admin.then_some(row.issuer).flatten());
    // Хозяин сервера мог запретить этому провайдеру выдавать админов
    let grants = st
        .provider_by_issuer(&link.issuer)
        .is_none_or(|o| o.config.admin_claim.is_some());
    let env_admin = row.email_verified
        && row
            .email
            .is_some_and(|e| st.config.admin_emails.contains(&e.to_lowercase()));
    let (roles, by) = map_roles(
        &before,
        by.as_deref(),
        &link.issuer,
        grants.then_some(p.admin && p.access),
        env_admin,
    );
    let changed = roles != before;
    if changed {
        sqlx::query!(
            "UPDATE users SET roles = $2, idp_admin = $3, idp_admin_issuer = $4, updated_at = now() WHERE id = $1",
            user,
            &role_names(&roles),
            by.is_some(),
            by
        )
        .execute(&mut *tx)
        .await?;
        audit::record(
            &mut *tx,
            None,
            audit::ROLES_CHANGED,
            Some(user.to_string()),
            json!({ "from": role_names(&before), "to": role_names(&roles), "reason": "provider" }),
        )
        .await?;
    }
    let ended = if p.access {
        0
    } else {
        session::revoke_all(&mut tx, user).await?
    };
    if ended > 0 {
        audit::record(
            &mut *tx,
            None,
            audit::SESSIONS_REVOKED,
            Some(user.to_string()),
            json!({ "revokedSessions": ended, "reason": "hub" }),
        )
        .await?;
    }
    tx.commit().await?;
    if changed || ended > 0 {
        st.hub.end_sessions(user);
    }
    private::from_hub(st, user, p.private_session).await?;
    Ok(())
}

pub fn no_hub() -> AppError {
    AppError::Conflict {
        code: "no_hub",
        message: "этот сервер не подключён к DalyHub".into(),
    }
}

/// `sub` в Хабе у нескольких людей сразу: кого он не знает, того в ответе нет.
pub async fn subs_of(
    db: &PgPool,
    link: &Link,
    users: &[Uuid],
) -> Result<HashMap<Uuid, Uuid>, sqlx::Error> {
    Ok(sqlx::query!(
        "SELECT user_id, subject FROM user_identities WHERE user_id = ANY($1) AND rtrim(issuer, '/') = $2",
        users,
        link.issuer
    )
    .fetch_all(db)
    .await?
    .into_iter()
    .filter_map(|r| Some((r.user_id, r.subject.parse().ok()?)))
    .collect())
}
