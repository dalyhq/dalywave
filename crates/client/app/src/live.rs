//! Живые события сервера: WebSocket `/api/ws` в обе стороны. Переподключается сам с нарастающей паузой.

use std::{sync::Arc, time::Duration};

use dalywave_protocol::realtime::{ClientMessage, ServerEvent};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use tokio::sync::{Notify, mpsc, watch};
use tokio_tungstenite::tungstenite::{Message, client::IntoClientRequest};

/// Что пришло по связи.
#[derive(Debug, Clone)]
pub enum Incoming {
    /// Связь есть; `again` — после обрыва: данные на экранах могли устареть.
    Open {
        again: bool,
    },
    Closed,
    /// Событие сервера: разобранное, если ядро знает его тип, и как есть — для экранов.
    Event(Option<Box<ServerEvent>>, Value),
}

pub struct Live {
    out: mpsc::UnboundedSender<String>,
    open: watch::Sender<bool>,
    /// Попробовать сейчас: вернулись в приложение, вошли, сменили сервер.
    kick: Arc<Notify>,
}

/// Адрес и токен для подключения; `None` — подключаться не к чему (нет входа, «Без сети»).
pub type Target = Arc<dyn Fn() -> Option<(String, String)> + Send + Sync>;

impl Live {
    pub fn start(
        rt: &tokio::runtime::Handle,
        target: Target,
        sink: impl Fn(Incoming) + Send + Sync + 'static,
    ) -> Self {
        let (out, rx) = mpsc::unbounded_channel();
        let (open, _) = watch::channel(false);
        let kick = Arc::new(Notify::new());
        rt.spawn(run(target, sink, rx, open.clone(), kick.clone()));
        Self { out, open, kick }
    }

    pub fn is_open(&self) -> bool {
        *self.open.borrow()
    }

    /// `false` — связи нет, сообщение не ушло.
    pub fn send(&self, m: &ClientMessage) -> bool {
        self.is_open() && serde_json::to_string(m).is_ok_and(|s| self.out.send(s).is_ok())
    }

    /// Подключиться заново: сменился вход или сервер, приложение вернулось из фона.
    pub fn reconnect(&self) {
        self.kick.notify_one();
    }
}

async fn run(
    target: Target,
    sink: impl Fn(Incoming) + Send + Sync + 'static,
    mut rx: mpsc::UnboundedReceiver<String>,
    open: watch::Sender<bool>,
    kick: Arc<Notify>,
) {
    let mut attempt = 0u32;
    let mut ever = false;
    loop {
        let mut current = None;
        if let Some((server, token)) = (*target)() {
            match connect(&server, &token).await {
                Ok(ws) => {
                    log::info!("live: на связи");
                    attempt = 0;
                    current = Some(server);
                    // Накопленное без связи не отправляем: снимки и команды устарели
                    while rx.try_recv().is_ok() {}
                    open.send_replace(true);
                    sink(Incoming::Open { again: ever });
                    ever = true;
                    session(ws, &sink, &mut rx, &kick, &target).await;
                    log::info!("live: связь закрыта");
                    open.send_replace(false);
                    sink(Incoming::Closed);
                }
                Err(e) => log::info!("live: {e}"),
            }
        }
        if current.is_some() && (*target)().map(|(s, _)| s) != current {
            continue;
        }
        let base = 1000u64 << attempt.min(5);
        attempt += 1;
        let delay = (base.min(30_000) as f64 * (0.75 + crate::queue::random() * 0.5)) as u64;
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_millis(delay)) => {}
            _ = kick.notified() => attempt = 0,
        }
    }
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn connect(server: &str, token: &str) -> Result<Ws, String> {
    let url = format!("{}/api/ws", server.replacen("http", "ws", 1));
    let mut req = url.into_client_request().map_err(|e| e.to_string())?;
    let auth = format!("Bearer {token}")
        .parse()
        .map_err(|_| "токен не годится для заголовка")?;
    req.headers_mut().insert("Authorization", auth);
    let connecting = tokio_tungstenite::connect_async(req);
    match tokio::time::timeout(Duration::from_secs(15), connecting).await {
        Ok(Ok((ws, _))) => Ok(ws),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("сервер не ответил за 15 с".into()),
    }
}

async fn session(
    ws: Ws,
    sink: &(impl Fn(Incoming) + Send + Sync),
    rx: &mut mpsc::UnboundedReceiver<String>,
    kick: &Notify,
    target: &Target,
) {
    let (mut tx, mut stream) = ws.split();
    let mut every = Duration::from_secs(30);
    let mut ping = tokio::time::Instant::now() + every;
    // Сервер отвечает на ping: тишина дольше двух интервалов — связь умерла (сон, смена сети)
    let mut heard = tokio::time::Instant::now();
    loop {
        tokio::select! {
            m = stream.next() => {
                heard = tokio::time::Instant::now();
                match m {
                    Some(Ok(Message::Text(t))) => {
                        let Ok(v) = serde_json::from_str::<Value>(&t) else { continue };
                        let e = serde_json::from_value::<ServerEvent>(v.clone()).ok();
                        if let Some(ServerEvent::Hello(h)) = &e {
                            every = Duration::from_millis(u64::from(h.heartbeat_ms).max(10_000));
                            ping = tokio::time::Instant::now() + every;
                        }
                        sink(Incoming::Event(e.map(Box::new), v));
                    }
                    Some(Ok(Message::Close(_))) | None => return,
                    Some(Ok(_)) => {}
                    Some(Err(e)) => {
                        log::info!("live: {e}");
                        return;
                    }
                }
            }
            Some(s) = rx.recv() => {
                if tx.send(Message::text(s)).await.is_err() {
                    return;
                }
            }
            _ = tokio::time::sleep_until(ping) => {
                if heard.elapsed() > every * 2 {
                    log::info!("live: no answer from the server");
                    return;
                }
                ping = tokio::time::Instant::now() + every;
                if tx.send(Message::text(r#"{"type":"ping","id":"app"}"#)).await.is_err() {
                    return;
                }
            }
            _ = kick.notified() => {
                // Вход или сервер сменились — прежняя связь не годится; просто вернулись — проверяем её
                if (*target)().is_none() {
                    return;
                }
                if heard.elapsed() > Duration::from_secs(20) {
                    return;
                }
                let _ = tx.send(Message::text(r#"{"type":"ping","id":"app"}"#)).await;
            }
        }
    }
}
