//! Приватная сессия — один флаг на человека во всей экосистеме.
//!
//! `hub_private.agreed` — последнее, о чём стороны договорились. Отличается от него наше значение — новее наше, и Хаб
//! о нём узнаёт. Отличается пришедшее от Хаба — новее его. Поэтому пришедшее от Хаба никогда не уходит обратно, а
//! конец срока (в базе его никто не отмечает) — такая же перемена, как ручное выключение.

use chrono::{Duration, Utc};
use dalyhub_protocol::bridge::Private;
use uuid::Uuid;

use super::Link;
use crate::{
    social::{self, UNTIL_OFF_DAYS},
    state::AppState,
};

/// Хаб сказал, что приватная сессия у человека включена или выключена.
pub async fn from_hub(st: &AppState, user: Uuid, on: bool) -> Result<(), sqlx::Error> {
    let mut tx = st.db.begin().await?;
    sqlx::query!(
        "INSERT INTO hub_private (user_id, agreed) VALUES ($1, false) ON CONFLICT DO NOTHING",
        user
    )
    .execute(&mut *tx)
    .await?;
    let agreed = sqlx::query_scalar!(
        "SELECT agreed FROM hub_private WHERE user_id = $1 FOR UPDATE",
        user
    )
    .fetch_one(&mut *tx)
    .await?;
    let ours = sqlx::query_scalar!(
        r#"SELECT EXISTS (SELECT 1 FROM private_sessions
                          WHERE user_id = $1 AND started_at <= now() AND ended_at > now()) AS "on!""#,
        user
    )
    .fetch_one(&mut *tx)
    .await?;
    // У нас переключили позже, а Хаб об этом ещё не слышал: его ответ — вчерашний
    if on == agreed && ours != agreed {
        tx.commit().await?;
        return Ok(());
    }
    if ours != on {
        // Срок знает только сервис, где сессию включили: здесь она до выключения
        let until = on.then(|| Utc::now() + Duration::days(UNTIL_OFF_DAYS));
        social::set_private(&mut tx, user, until).await?;
        social::changed(&mut tx, &[user], "privacy").await;
    }
    sqlx::query!(
        "UPDATE hub_private SET agreed = $2 WHERE user_id = $1",
        user,
        on
    )
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    if ours != on {
        social::announce_activity(st, user).await;
    }
    Ok(())
}

/// Чего Хаб ещё не слышал: у одного человека или у всех. Возвращает, у кого нашлась разница.
pub async fn sync(
    st: &AppState,
    link: &Link,
    only: Option<Uuid>,
) -> Result<Vec<Uuid>, sqlx::Error> {
    let rows = sqlx::query!(
        r#"SELECT i.user_id, i.subject, s.is_on AS "on!", s.is_on <> COALESCE(p.agreed, false) AS "news!"
           FROM user_identities i
           LEFT JOIN hub_private p ON p.user_id = i.user_id
           CROSS JOIN LATERAL (SELECT EXISTS (SELECT 1 FROM private_sessions x
                                              WHERE x.user_id = i.user_id AND x.started_at <= now()
                                                AND x.ended_at > now()) AS is_on) s
           WHERE rtrim(i.issuer, '/') = $1 AND ($2::uuid IS NULL OR i.user_id = $2)
             AND ($2::uuid IS NOT NULL OR s.is_on <> COALESCE(p.agreed, false))"#,
        link.issuer,
        only
    )
    .fetch_all(&st.db)
    .await?;
    let mut out = Vec::new();
    for r in rows {
        let Ok(sub) = r.subject.parse::<Uuid>() else {
            continue;
        };
        if r.news {
            st.home
                .outbox
                .private(r.user_id, &Private { sub, on: r.on });
            out.push(r.user_id);
        } else {
            st.home.outbox.forget_private(sub);
        }
    }
    Ok(out)
}

/// Хаб принял наше значение. Пока сообщение было в пути, человек мог переключить снова.
pub async fn heard(st: &AppState, link: &Link, user: Uuid, on: bool) {
    let run = async {
        sqlx::query!(
            "INSERT INTO hub_private (user_id, agreed) SELECT id, $2 FROM users WHERE id = $1
             ON CONFLICT (user_id) DO UPDATE SET agreed = $2",
            user,
            on
        )
        .execute(&st.db)
        .await?;
        sync(st, link, Some(user)).await
    };
    if let Err(e) = run.await {
        tracing::warn!(error = %e, "could not remember the private session known to DalyHub");
    }
}
