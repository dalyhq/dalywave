//! Очередь сообщений Хабу: одна, в памяти, со своим исполнителем. Запрос человека её не ждёт.
//!
//! Одинаковое склеивается по ключу: из десяти переключений паузы уйдёт последнее. Хаб молчит — очередь ждёт с растущей
//! паузой и не растёт сама: устаревшее пропадает, лишнее вытесняется. Хаб отверг токен — очередь пуста, пока он не
//! ответит нам снова или сервер не подключат заново.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use dalyhub_protocol::bridge::{Changed, Notify, Part, Presence, Private};
use reqwest::Method;
use serde_json::{Value, json};
use tokio::sync::Notify as Signal;
use uuid::Uuid;

use super::{PATIENCE, Talk, Trouble, private};
use crate::state::AppState;

/// Сообщений в памяти: больше бывает, только когда Хаб давно молчит.
const LIMIT: usize = 500;
/// Полку одного человека Хаб перечитывает не чаще.
const FEED_EVERY: Duration = Duration::from_secs(10);
/// За это время копятся перемены от одного действия.
const GATHER: Duration = Duration::from_millis(300);
/// Устаревшее «слушает» хуже, чем никакого: живёт столько, сколько его помнил бы Хаб.
const PRESENCE_LIFE: Duration = Duration::from_secs(dalyhub_protocol::bridge::PRESENCE_TTL_SECS);
const NOTIFY_LIFE: Duration = Duration::from_secs(24 * 3600);
const FOREVER: Duration = Duration::from_secs(7 * 24 * 3600);
/// Хаб вернулся и что-то говорит: столько ему на это.
const LISTEN: Duration = Duration::from_millis(300);
/// Паузы при тишине: 1, 2, 4… секунды.
const MAX_PAUSE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq)]
enum After {
    Nothing,
    /// Хаб узнал о приватной сессии человека
    Agreed(Uuid, bool),
}

#[derive(Debug, Clone, PartialEq)]
struct Message {
    path: &'static str,
    body: Value,
    after: After,
    dies: Instant,
}

#[derive(Debug, Clone, PartialEq)]
enum Job {
    Say(String, Message),
    Changed(Vec<(Part, Vec<Uuid>)>),
}

#[derive(Default)]
struct Queue {
    /// Порядок появления: Хабу важно, что было раньше
    order: Vec<String>,
    say: HashMap<String, Message>,
    /// Чьи полки и комнаты перечитать и когда об этом можно сказать
    feeds: HashMap<Uuid, Instant>,
    rooms: HashMap<Uuid, Instant>,
    manifest: Option<Instant>,
    told_feed: HashMap<Uuid, Instant>,
    fails: u32,
    quiet_until: Option<Instant>,
}

impl Queue {
    fn say(&mut self, key: String, m: Message) {
        if self.say.insert(key.clone(), m).is_none() {
            self.order.push(key);
        }
        while self.order.len() > LIMIT {
            let old = self.order.remove(0);
            self.say.remove(&old);
        }
    }

    fn forget(&mut self, key: &str) {
        if self.say.remove(key).is_some() {
            self.order.retain(|k| k != key);
        }
    }

    fn feed(&mut self, sub: Uuid, now: Instant) {
        self.told_feed
            .retain(|_, at| now.duration_since(*at) < FEED_EVERY);
        let due = match self.told_feed.get(&sub) {
            Some(at) => *at + FEED_EVERY,
            None => now + GATHER,
        };
        if self.feeds.len() < LIMIT {
            self.feeds.entry(sub).or_insert(due);
        }
    }

    fn rooms(&mut self, sub: Uuid, now: Instant) {
        if self.rooms.len() < LIMIT {
            self.rooms.entry(sub).or_insert(now + GATHER);
        }
    }

    /// Что отправить сейчас; `Err` — сколько ждать (`None` — пока не позовут).
    fn next(&mut self, now: Instant) -> Result<Job, Option<Duration>> {
        if let Some(until) = self.quiet_until.filter(|u| *u > now) {
            return Err(Some(until - now));
        }
        let dead: Vec<String> = self
            .order
            .iter()
            .filter(|k| self.say.get(*k).is_none_or(|m| m.dies <= now))
            .cloned()
            .collect();
        dead.iter().for_each(|k| self.forget(k));
        if let Some(key) = self.order.first().cloned()
            && let Some(m) = self.say.remove(&key)
        {
            self.order.remove(0);
            return Ok(Job::Say(key, m));
        }
        let due = |map: &mut HashMap<Uuid, Instant>| -> Vec<Uuid> {
            let mut ready: Vec<Uuid> = map
                .iter()
                .filter(|(_, at)| **at <= now)
                .map(|(sub, _)| *sub)
                .collect();
            ready.sort();
            ready.iter().for_each(|sub| {
                map.remove(sub);
            });
            ready
        };
        let mut parts = Vec::new();
        if self.manifest.is_some_and(|at| at <= now) {
            self.manifest = None;
            parts.push((Part::Manifest, Vec::new()));
        }
        let feeds = due(&mut self.feeds);
        if !feeds.is_empty() {
            for sub in &feeds {
                self.told_feed.insert(*sub, now);
            }
            parts.push((Part::Feed, feeds));
        }
        let rooms = due(&mut self.rooms);
        if !rooms.is_empty() {
            parts.push((Part::Rooms, rooms));
        }
        if !parts.is_empty() {
            return Ok(Job::Changed(parts));
        }
        Err(self
            .feeds
            .values()
            .chain(self.rooms.values())
            .chain(self.manifest.iter())
            .min()
            .map(|at| at.duration_since(now)))
    }

    fn done(&mut self) {
        self.fails = 0;
        self.quiet_until = None;
    }

    /// Хаб промолчал: вернуть, если за это время не пришло новее, и подождать.
    fn again(&mut self, job: Job, now: Instant) {
        let pause = Duration::from_secs(1 << self.fails.min(6)).min(MAX_PAUSE);
        self.fails += 1;
        self.quiet_until = Some(now + pause);
        match job {
            Job::Say(key, m) => {
                if !self.say.contains_key(&key) {
                    self.order.insert(0, key.clone());
                    self.say.insert(key, m);
                }
            }
            Job::Changed(parts) => {
                for (part, subs) in parts {
                    match part {
                        Part::Feed => subs.into_iter().for_each(|s| {
                            self.feeds.entry(s).or_insert(now);
                        }),
                        Part::Rooms => subs.into_iter().for_each(|s| {
                            self.rooms.entry(s).or_insert(now);
                        }),
                        _ => self.manifest = Some(now),
                    }
                }
            }
        }
    }
}

#[derive(Default)]
pub struct Outbox {
    queue: Mutex<Queue>,
    wake: Signal,
}

fn private_key(sub: Uuid) -> String {
    format!("private:{sub}")
}

impl Outbox {
    fn with<T>(&self, f: impl FnOnce(&mut Queue) -> T) -> T {
        f(&mut self.queue.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn put(&self, key: String, path: &'static str, body: Value, life: Duration, after: After) {
        let dies = Instant::now() + life;
        self.with(|q| {
            q.say(
                key,
                Message {
                    path,
                    body,
                    after,
                    dies,
                },
            )
        });
        self.wake.notify_one();
    }

    pub fn clear(&self) {
        self.with(|q| *q = Queue::default());
        self.wake.notify_one();
    }

    /// Хаб снова на связи: ждать конца паузы незачем. Но если заговорил он, сначала дослушать: его «выключена»
    /// может быть старее нашего «включена», а после отправки выглядело бы новее.
    pub fn hurry(&self) {
        self.with(|q| {
            q.fails = 0;
            q.quiet_until = Some(Instant::now() + LISTEN);
        });
        self.wake.notify_one();
    }

    pub fn presence(&self, p: &Presence) {
        self.put(
            format!("presence:{}", p.sub),
            "/api/bridge/presence",
            json!(p),
            PRESENCE_LIFE,
            After::Nothing,
        );
    }

    pub fn notify(&self, key: &str, n: &Notify) {
        self.put(
            format!("notify:{key}"),
            "/api/bridge/notify",
            json!(n),
            NOTIFY_LIFE,
            After::Nothing,
        );
    }

    pub fn private(&self, user: Uuid, p: &Private) {
        self.put(
            private_key(p.sub),
            "/api/bridge/private",
            json!(p),
            FOREVER,
            After::Agreed(user, p.on),
        );
    }

    /// Человек вернул как было раньше, чем Хаб услышал о перемене.
    pub fn forget_private(&self, sub: Uuid) {
        self.with(|q| q.forget(&private_key(sub)));
    }

    pub fn address(&self, public_url: &str) {
        self.put(
            "address".into(),
            "/api/bridge/address",
            json!({ "publicUrl": public_url }),
            FOREVER,
            After::Nothing,
        );
    }

    pub fn feed(&self, sub: Uuid) {
        self.with(|q| q.feed(sub, Instant::now()));
        self.wake.notify_one();
    }

    pub fn rooms(&self, subs: impl IntoIterator<Item = Uuid>) {
        let now = Instant::now();
        self.with(|q| subs.into_iter().for_each(|s| q.rooms(s, now)));
        self.wake.notify_one();
    }

    pub fn manifest(&self) {
        self.with(|q| q.manifest = Some(Instant::now()));
        self.wake.notify_one();
    }
}

/// Исполнитель очереди.
pub async fn run(st: AppState) {
    let home = st.home.clone();
    let mut stopping = st.hub.stopping();
    loop {
        let woken = home.outbox.wake.notified();
        let link = home.link().filter(|_| home.talk().0 != Talk::Denied);
        let next = match &link {
            Some(_) => home.outbox.with(|q| q.next(Instant::now())),
            None => {
                home.outbox.with(|q| *q = Queue::default());
                Err(None)
            }
        };
        let (job, link) = match (next, link) {
            (Ok(job), Some(link)) => (job, link),
            (next, _) => {
                let wait = next.err().flatten();
                tokio::select! {
                    _ = woken => {}
                    _ = tokio::time::sleep(wait.unwrap_or(FOREVER)) => {}
                    _ = stopping.changed() => return,
                }
                continue;
            }
        };
        let bodies: Vec<(&str, Value)> = match &job {
            Job::Say(_, m) => vec![(m.path, m.body.clone())],
            Job::Changed(parts) => parts
                .iter()
                .map(|(part, subs)| {
                    let c = Changed {
                        what: vec![*part],
                        subs: subs.clone(),
                    };
                    ("/api/bridge/changed", json!(c))
                })
                .collect(),
        };
        let mut outcome = Ok(Value::Null);
        for (path, body) in bodies {
            outcome = home
                .call(&link, Method::POST, path, &[], Some(body), PATIENCE)
                .await;
            if matches!(outcome, Err(Trouble::Silent | Trouble::Denied)) {
                break;
            }
        }
        match outcome {
            Err(Trouble::Silent) => home.outbox.with(|q| q.again(job, Instant::now())),
            Err(Trouble::Denied) => {
                tracing::warn!(
                    "DalyHub no longer accepts the bridge token: pair this server again"
                );
                home.outbox.with(|q| *q = Queue::default());
            }
            // Отказ — не тишина: повтор того же получит тот же отказ
            said => {
                if let Err(e) = &said {
                    tracing::debug!(error = %e, "DalyHub refused a message");
                }
                home.outbox.with(Queue::done);
                if let Job::Say(_, m) = job
                    && let After::Agreed(user, on) = m.after
                {
                    // 404 — у человека нет доступа: спрашивать об этом снова тоже незачем
                    private::heard(&st, &link, user, on).await;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(body: i32, now: Instant) -> Message {
        Message {
            path: "/x",
            body: json!(body),
            after: After::Nothing,
            dies: now + Duration::from_secs(100),
        }
    }

    #[test]
    fn repeats_collapse_and_the_latest_wins() {
        let (mut q, now) = (Queue::default(), Instant::now());
        q.say("a".into(), message(1, now));
        q.say("b".into(), message(2, now));
        q.say("a".into(), message(3, now));
        assert_eq!(q.next(now), Ok(Job::Say("a".into(), message(3, now))));
        assert_eq!(q.next(now), Ok(Job::Say("b".into(), message(2, now))));
        assert_eq!(q.next(now), Err(None));
    }

    #[test]
    fn silence_grows_the_pause_not_the_queue() {
        let (mut q, now) = (Queue::default(), Instant::now());
        for i in 0..LIMIT + 50 {
            q.say(format!("k{i}"), message(i as i32, now));
        }
        assert_eq!(q.say.len(), LIMIT);
        let job = q.next(now).unwrap();
        assert_eq!(job, Job::Say("k50".into(), message(50, now)));
        q.again(job.clone(), now);
        assert_eq!(q.next(now), Err(Some(Duration::from_secs(1))));
        let later = now + Duration::from_secs(1);
        assert_eq!(q.next(later), Ok(job.clone()));
        q.again(job, later);
        assert_eq!(q.next(later), Err(Some(Duration::from_secs(2))));
        // Дольше своего срока ничего не ждёт
        assert_eq!(q.next(now + Duration::from_secs(200)), Err(None));
        assert!(q.say.is_empty() && q.order.is_empty());
    }

    #[test]
    fn newer_message_is_not_replaced_by_a_failed_one() {
        let (mut q, now) = (Queue::default(), Instant::now());
        q.say("a".into(), message(1, now));
        let old = q.next(now).unwrap();
        q.say("a".into(), message(2, now));
        q.again(old, now);
        q.done();
        assert_eq!(q.next(now), Ok(Job::Say("a".into(), message(2, now))));
    }

    #[test]
    fn shelf_of_one_person_is_announced_once_in_ten_seconds() {
        let (mut q, now) = (Queue::default(), Instant::now());
        let (a, b) = (Uuid::from_u128(1), Uuid::from_u128(2));
        q.feed(a, now);
        q.feed(a, now);
        q.feed(b, now);
        assert_eq!(q.next(now), Err(Some(GATHER)));
        let t = now + GATHER;
        assert_eq!(q.next(t), Ok(Job::Changed(vec![(Part::Feed, vec![a, b])])));
        q.feed(a, t);
        assert_eq!(q.next(t), Err(Some(FEED_EVERY)));
        assert_eq!(
            q.next(t + FEED_EVERY),
            Ok(Job::Changed(vec![(Part::Feed, vec![a])]))
        );
    }
}
