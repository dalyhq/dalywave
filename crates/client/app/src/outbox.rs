//! Прослушивания и реакции копятся и уходят пачкой. `clientEventId` делает повтор безопасным, поэтому
//! при обрыве пачка просто отправится ещё раз. Очередь переживает перезапуск приложения.

use std::{path::PathBuf, sync::Mutex, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::Notify;
use uuid::Uuid;

use crate::{error::AppResult, lock};

const FLUSH: Duration = Duration::from_secs(10);
const BATCH_MAX: usize = 500;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default)]
struct Stored {
    plays: Vec<Value>,
    feedback: Vec<Value>,
}

pub struct Outbox {
    path: PathBuf,
    stored: Mutex<Stored>,
    wake: Notify,
}

impl Outbox {
    pub fn new(path: PathBuf) -> Self {
        let stored = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            path,
            stored: Mutex::new(stored),
            wake: Notify::new(),
        }
    }

    pub fn len(&self) -> usize {
        let s = lock(&self.stored);
        s.plays.len() + s.feedback.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn push(&self, into: impl FnOnce(&mut Stored) -> &mut Vec<Value>, mut event: Value) {
        event["clientEventId"] = json!(Uuid::now_v7());
        let mut s = lock(&self.stored);
        into(&mut s).push(event);
        crate::settings::write_json(&self.path, &*s);
    }

    /// Прослушивание (`PlayEvent` без `clientEventId`).
    pub fn play(&self, event: Value) {
        self.push(|s| &mut s.plays, event);
    }

    /// Реакция (`FeedbackEvent` без `clientEventId` и времени).
    pub fn feedback(&self, mut event: Value) {
        event["at"] = json!(chrono::Utc::now());
        self.push(|s| &mut s.feedback, event);
        if lock(&self.stored).feedback.len() >= 20 {
            self.wake.notify_one();
        }
    }

    /// Неотправленное из прежнего приложения.
    pub fn adopt(&self, old: Value) {
        let Ok(old) = serde_json::from_value::<Stored>(old) else {
            return;
        };
        let mut s = lock(&self.stored);
        s.plays.extend(old.plays);
        s.feedback.extend(old.feedback);
        crate::settings::write_json(&self.path, &*s);
    }

    /// Отправить сейчас (приложение уходит в фон, трек кончился).
    pub fn flush_soon(&self) {
        self.wake.notify_one();
    }

    /// Одна пачка. `Ok(false)` — отправлять нечего.
    pub async fn flush<F, Fut>(&self, send: F) -> AppResult<bool>
    where
        F: FnOnce(Value) -> Fut,
        Fut: Future<Output = AppResult<()>>,
    {
        let (plays, feedback) = {
            let s = lock(&self.stored);
            let cut = |v: &Vec<Value>| v.iter().take(BATCH_MAX).cloned().collect::<Vec<_>>();
            (cut(&s.plays), cut(&s.feedback))
        };
        if plays.is_empty() && feedback.is_empty() {
            return Ok(false);
        }
        let sent: Vec<Value> = plays
            .iter()
            .chain(&feedback)
            .map(|e| e["clientEventId"].clone())
            .collect();
        let result = send(json!({ "plays": plays, "feedback": feedback })).await;
        // Пачку, которую сервер не понял (400, 422), повторять бессмысленно — она задержит и остальные
        match &result {
            Ok(()) => {}
            Err(e) if matches!(e.status, 400 | 413 | 422) => log::warn!("events rejected: {e}"),
            Err(_) => return result.map(|()| true),
        }
        let mut s = lock(&self.stored);
        s.plays.retain(|e| !sent.contains(&e["clientEventId"]));
        s.feedback.retain(|e| !sent.contains(&e["clientEventId"]));
        crate::settings::write_json(&self.path, &*s);
        Ok(true)
    }

    /// Отправка в фоне: раз в 10 с, пока есть что; после неудач реже — до 5 минут.
    pub async fn run<F, Fut>(&self, send: F)
    where
        F: Fn(Value) -> Fut,
        Fut: Future<Output = AppResult<()>>,
    {
        let mut failures = 0u32;
        loop {
            let delay = (FLUSH * 2u32.pow(failures.min(5))).min(Duration::from_secs(300));
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                _ = self.wake.notified() => {}
            }
            match self.flush(&send).await {
                Ok(_) => failures = 0,
                Err(e) => {
                    failures += 1;
                    log::info!("events are kept for later: {e}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AppError;

    #[tokio::test]
    async fn events_survive_restart_and_failures() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("events.json");
        let o = Outbox::new(path.clone());
        o.play(json!({ "trackId": "a" }));
        o.feedback(json!({ "kind": "like" }));
        o.adopt(json!({ "plays": [{ "trackId": "old", "clientEventId": "1" }] }));
        let o = Outbox::new(path.clone());
        assert_eq!(o.len(), 3, "очередь пережила перезапуск");
        assert!(
            o.flush(|_| async { Err(AppError::offline()) })
                .await
                .is_err()
        );
        assert_eq!(o.len(), 3, "без сети ничего не теряется");
        let sent = std::sync::Arc::new(Mutex::new(Value::Null));
        let into = sent.clone();
        o.flush(|b| async move {
            *lock(&into) = b;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(lock(&sent)["plays"][1]["trackId"], "old");
        assert!(lock(&sent)["feedback"][0]["at"].is_string());
        assert!(Outbox::new(path).is_empty());
        assert!(!o.flush(|_| async { Ok(()) }).await.unwrap());
    }

    #[tokio::test]
    async fn rejected_batch_does_not_block_the_queue() {
        let dir = tempfile::tempdir().unwrap();
        let o = Outbox::new(dir.path().join("events.json"));
        o.play(json!({ "trackId": "a" }));
        o.flush(|_| async { Err(AppError::new(422, "bad", "")) })
            .await
            .unwrap();
        assert!(o.is_empty());
    }
}
