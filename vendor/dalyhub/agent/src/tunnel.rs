//! Туннель к Хабу: одно соединение, много запросов сразу. Оборвался — агент подключается снова, с растущей случайной паузой.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use bytes::{Bytes, BytesMut};
use dalyhub_protocol::agent::{self as wire, Ask, CHUNK, Down, Fault, MAX_MESSAGE, PING, Up, close, pack, unpack};
use futures_util::{SinkExt, StreamExt};
use reqwest::{StatusCode, header};
use serde::{Deserialize, Serialize};
use tokio::{
    sync::{broadcast, mpsc, watch},
    task::{AbortHandle, JoinSet},
    time::timeout,
};
use tokio_tungstenite::{
    WebSocketStream,
    tungstenite::{
        Message,
        handshake::{client::generate_key, derive_accept_key},
        protocol::{Role, WebSocketConfig},
    },
};
use url::Url;

use crate::{
    Reason, Request,
    step::{self, Allowed, MAX_BODY, MAX_TIME},
    store::Link,
};

/// Столько запросов сразу обещано Хабу, а чуть больше — уже отказ
const AT_ONCE: usize = 32;
const TOO_MANY: usize = 40;
/// Тел запросов, которые ещё не пришли целиком, вместе
const MAX_WAITING: usize = 64 << 20;
const ANSWER: Duration = Duration::from_secs(15);
const FIRST_PAUSE: Duration = Duration::from_millis(500);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);
/// Тот же компьютер подключили откуда-то ещё. Отбирать место сразу нельзя: два агента гоняли бы друг друга по кругу
const REPLACED_PAUSE: Duration = Duration::from_secs(300);
/// Продержалось столько — связь была настоящей, и паузы начинаются сначала
const GOOD: Duration = Duration::from_secs(30);

/// Что агент рассказывает о себе Хабу.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct About {
    pub app: String,
    pub others: Vec<String>,
    pub name: String,
    pub allowed: Allowed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Connecting,
    Active,
    Standby(Option<String>),
    Offline(Reason),
    Refused(Reason),
}

pub fn client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("DalyAgent/", env!("CARGO_PKG_VERSION")))
        // Токен не уходит дальше того Хаба, к которому привязали компьютер
        .redirect(reqwest::redirect::Policy::none())
        // WebSocket в HTTP/2 открывается иначе
        .http1_only()
        .connect_timeout(Duration::from_secs(10))
        .build()
}

/// Работает, пока его не остановят. Возвращается, только если дальше пробовать нечего: Хаб отвязал компьютер.
pub async fn run(link: Link, about: watch::Receiver<About>, phase: watch::Sender<Phase>, requests: broadcast::Sender<Request>) {
    let refuse = |why| drop(phase.send_replace(Phase::Refused(why)));
    let Some(address) = link.address() else { return refuse(Reason::Insecure) };
    let Ok(client) = client() else { return refuse(Reason::Unreachable) };
    let mut pause = FIRST_PAUSE;
    loop {
        // После отказа человеку важнее видеть отказ, чем очередную попытку
        phase.send_if_modified(|p| !matches!(p, Phase::Refused(_)) && std::mem::replace(p, Phase::Connecting) != Phase::Connecting);
        let started = Instant::now();
        let reason = talk(&client, &link, &address, about.clone(), &phase, &requests).await;
        if reason == Reason::Unlinked {
            return refuse(reason);
        }
        phase.send_replace(if reason == Reason::Unreachable { Phase::Offline(reason) } else { Phase::Refused(reason) });
        if started.elapsed() > GOOD {
            pause = FIRST_PAUSE;
        }
        let wait = match reason {
            Reason::Unreachable => pause,
            Reason::Replaced => REPLACED_PAUSE,
            _ => LONGEST_PAUSE,
        };
        pause = (pause * 2).min(LONGEST_PAUSE);
        // Хаб перезапустился — агенты не должны прийти к нему разом
        tokio::time::sleep(wait.mul_f64(0.5 + f64::from(getrandom::u32().unwrap_or(0)) / f64::from(u32::MAX) / 2.0)).await;
    }
}

type Socket = WebSocketStream<reqwest::Upgraded>;

async fn connect(client: &reqwest::Client, link: &Link, address: &Url) -> Result<Socket, Reason> {
    let key = generate_key();
    let ask = client
        .get(address.clone())
        .bearer_auth(&link.token)
        .header(header::CONNECTION, "Upgrade")
        .header(header::UPGRADE, "websocket")
        .header(header::SEC_WEBSOCKET_VERSION, "13")
        .header(header::SEC_WEBSOCKET_KEY, &key)
        .send();
    let res = ask.await.map_err(|_| Reason::Unreachable)?;
    match res.status() {
        StatusCode::SWITCHING_PROTOCOLS => {}
        StatusCode::UNAUTHORIZED => return Err(Reason::Unlinked),
        _ => return Err(Reason::Unreachable),
    }
    if res.headers().get(header::SEC_WEBSOCKET_ACCEPT).is_none_or(|a| a != derive_accept_key(key.as_bytes()).as_str()) {
        return Err(Reason::Unreachable);
    }
    let stream = res.upgrade().await.map_err(|_| Reason::Unreachable)?;
    let limits = WebSocketConfig::default().max_message_size(Some(MAX_MESSAGE)).max_frame_size(Some(MAX_MESSAGE));
    Ok(WebSocketStream::from_raw_socket(stream, Role::Client, Some(limits)).await)
}

/// Очереди к Хабу. Куски тел ждут места и потому идут вперемежку, а короткие сообщения их обгоняют.
#[derive(Clone)]
struct Out {
    first: mpsc::UnboundedSender<Message>,
    data: mpsc::Sender<Message>,
}
fn text(up: &Up) -> Message {
    Message::text(serde_json::to_string(up).unwrap_or_default())
}

/// Одно соединение от начала до конца. Возвращает, почему оно кончилось.
async fn talk(
    client: &reqwest::Client,
    link: &Link,
    address: &Url,
    mut about: watch::Receiver<About>,
    phase: &watch::Sender<Phase>,
    requests: &broadcast::Sender<Request>,
) -> Reason {
    let socket = match timeout(ANSWER, connect(client, link, address)).await {
        Ok(Ok(s)) => s,
        Ok(Err(reason)) => return reason,
        Err(_) => return Reason::Unreachable,
    };
    let (mut sink, mut stream) = socket.split();
    let now = about.borrow_and_update().clone();
    let hello = Up::Hello {
        protocol: wire::VERSION,
        version: env!("CARGO_PKG_VERSION").into(),
        host_app: now.app,
        followers: now.others,
        name: now.name,
        os: String::new(),
        home_network: now.allowed.home_network,
        this_computer: now.allowed.this_computer,
        at_once: AT_ONCE,
    };
    if !matches!(timeout(ANSWER, sink.send(text(&hello))).await, Ok(Ok(()))) {
        return Reason::Unreachable;
    }

    let (first, mut firsts) = mpsc::unbounded_channel();
    let (data, mut datas) = mpsc::channel(4);
    let out = Out { first, data };
    // Всё, что начато ради этого соединения, кончается вместе с ним
    let mut works = JoinSet::new();
    works.spawn(async move {
        loop {
            let message = tokio::select! {
                biased;
                Some(m) = firsts.recv() => m,
                Some(m) = datas.recv() => m,
                else => return,
            };
            if sink.send(message).await.is_err() {
                return;
            }
        }
    });

    let mut running: HashMap<u32, AbortHandle> = HashMap::new();
    let mut waiting: HashMap<u32, (Ask, BytesMut)> = HashMap::new();
    loop {
        let message = tokio::select! {
            // Хаб пингует сам: долгая тишина — связи нет, хотя соединение об этом ещё не знает
            m = timeout(PING * 4, stream.next()) => match m {
                Ok(Some(Ok(m))) => m,
                _ => return Reason::Unreachable,
            },
            Ok(()) = about.changed() => {
                let now = about.borrow_and_update().clone();
                let Allowed { home_network, this_computer } = now.allowed;
                let _ = out.first.send(text(&Up::Update { followers: now.others, home_network, this_computer }));
                continue;
            }
        };
        while works.try_join_next().is_some() {}
        let (ask, body) = match message {
            Message::Text(t) => match serde_json::from_str(&t) {
                Ok(Down::Welcome { role, primary_machine_name, .. } | Down::Role { role, primary_machine_name }) => {
                    phase.send_replace(match role {
                        wire::Role::Active => Phase::Active,
                        wire::Role::Standby => Phase::Standby(primary_machine_name),
                    });
                    continue;
                }
                Ok(Down::Stop { id }) => {
                    waiting.remove(&id);
                    if let Some(work) = running.remove(&id) {
                        work.abort();
                    }
                    continue;
                }
                Ok(Down::Ask(ask)) => {
                    running.retain(|_, w| !w.is_finished());
                    let promised: usize = waiting.values().map(|w| w.0.body.unwrap_or(0)).sum();
                    let body = ask.body.unwrap_or(0);
                    let known = running.contains_key(&ask.id) || waiting.contains_key(&ask.id);
                    if known || running.len() + waiting.len() >= TOO_MANY || body > MAX_BODY || promised + body > MAX_WAITING {
                        let _ = out.first.send(text(&Up::Fault { id: ask.id, fault: Fault::Busy }));
                        continue;
                    }
                    if body > 0 {
                        waiting.insert(ask.id, (ask, BytesMut::new()));
                        continue;
                    }
                    let empty = ask.body.map(|_| Bytes::new());
                    (ask, empty)
                }
                // Новее нас: этого сообщения мы не знаем
                Ok(Down::Other) | Err(_) => continue,
            },
            Message::Binary(frame) => {
                let Some((id, chunk)) = unpack(frame) else { continue };
                let Some((ask, body)) = waiting.get_mut(&id) else { continue };
                body.extend_from_slice(&chunk);
                match body.len().cmp(&ask.body.unwrap_or(0)) {
                    std::cmp::Ordering::Less => continue,
                    std::cmp::Ordering::Equal => {}
                    std::cmp::Ordering::Greater => {
                        waiting.remove(&id);
                        let fault = Fault::Broken { cause: "the body is longer than promised".into() };
                        let _ = out.first.send(text(&Up::Fault { id, fault }));
                        continue;
                    }
                }
                let Some((ask, body)) = waiting.remove(&id) else { continue };
                (ask, Some(body.freeze()))
            }
            Message::Close(why) => {
                return match why.map(|w| u16::from(w.code)) {
                    Some(close::REPLACED) => Reason::Replaced,
                    Some(close::REVOKED) => Reason::Unlinked,
                    Some(close::OLD_AGENT) => Reason::OldAgent,
                    _ => Reason::Unreachable,
                };
            }
            _ => continue,
        };
        let allowed = about.borrow().allowed;
        running.insert(ask.id, works.spawn(serve(ask, body, allowed, out.clone(), requests.clone())));
    }
}

/// Делает запрос и отсылает ответ. Прерванный запрос обрывает и соединение с сайтом.
async fn serve(ask: Ask, body: Option<Bytes>, allowed: Allowed, out: Out, requests: broadcast::Sender<Request>) {
    let id = ask.id;
    let host = ask.url.parse::<Url>().ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    let left = Duration::from_millis(ask.left_ms).min(MAX_TIME);
    let work = async {
        let mut opened = step::open(&ask, body, allowed).await?;
        let head = Up::Head { id, status: opened.status, headers: step::heard(&opened.headers) };
        let _ = out.first.send(text(&head));
        while let Some(chunk) = opened.chunk().await? {
            for part in chunk.chunks(CHUNK) {
                let _ = out.data.send(Message::Binary(pack(id, part))).await;
            }
        }
        Ok(())
    };
    let done = timeout(left, work).await.unwrap_or(Err(Fault::Late));
    let _ = requests.send(Request { source: ask.source, host, ok: done.is_ok() });
    let _ = match done {
        // Вслед за кусками, а не вперёд них
        Ok(()) => out.data.send(text(&Up::End { id })).await.is_ok(),
        Err(fault) => out.first.send(text(&Up::Fault { id, fault })).is_ok(),
    };
}
