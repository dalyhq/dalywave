//! Два приложения Daly на одном компьютере и поддельный Хаб: туннель всегда один, а после закрытия держателя его
//! подхватывает соседнее приложение.

use std::{
    net::SocketAddr,
    path::Path,
    time::{Duration, Instant},
};

use axum::{
    Router,
    extract::{
        State as Shared, WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket},
    },
    http::HeaderMap,
    response::IntoResponse,
    routing::{any, get},
};
use bytes::Bytes;
use daly_agent::{Agent, Link, Reason, State, Status};
use dalyhub_protocol::agent::{close, pack, unpack};
use serde_json::{Value, json};
use tokio::{sync::mpsc, time::timeout};
use uuid::Uuid;

const SOON: Duration = Duration::from_secs(5);

/// Хаб, который отдаёт каждое принятое соединение тесту.
struct Hub {
    at: SocketAddr,
    came: mpsc::UnboundedReceiver<WebSocket>,
}
async fn hub() -> Hub {
    let (tx, came) = mpsc::unbounded_channel();
    let tunnel = async |Shared(tx): Shared<mpsc::UnboundedSender<WebSocket>>, headers: HeaderMap, ws: WebSocketUpgrade| {
        if headers["authorization"] != "Bearer dham_good" {
            return axum::http::StatusCode::UNAUTHORIZED.into_response();
        }
        ws.on_upgrade(async move |s| drop(tx.send(s))).into_response()
    };
    // Рядом с Хабом — «сайт источника» на этом же компьютере
    let site = async |method: axum::http::Method, body: Bytes| ([("x-method", method.to_string())], [b"got ", &body[..]].concat());
    let router = Router::new().route("/api/agent/tunnel", get(tunnel)).route("/site", any(site)).with_state(tx);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    Hub { at, came }
}
impl Hub {
    fn link(&self, token: &str) -> Link {
        Link {
            hub_url: format!("http://{}", self.at),
            tunnel_url: format!("ws://{}/api/agent/tunnel", self.at),
            machine_id: Uuid::nil(),
            token: token.into(),
            sub: None,
        }
    }
    /// Следующее соединение и то, как агент представился.
    async fn next(&mut self) -> (WebSocket, Value) {
        let mut s = timeout(SOON, self.came.recv()).await.expect("nobody came").unwrap();
        let hello = heard(&mut s).await;
        say(&mut s, json!({"type": "welcome", "protocol": 1, "machineId": Uuid::nil(), "role": "active"})).await;
        (s, hello)
    }
    async fn nobody(&mut self, wait: Duration) {
        assert!(timeout(wait, self.came.recv()).await.is_err(), "a second tunnel");
    }
}
async fn say(s: &mut WebSocket, v: Value) {
    s.send(Message::Text(v.to_string().into())).await.unwrap();
}
async fn heard(s: &mut WebSocket) -> Value {
    match timeout(SOON, s.recv()).await.expect("silence").unwrap().unwrap() {
        Message::Text(t) => serde_json::from_str(&t).unwrap(),
        m => panic!("{m:?}"),
    }
}
async fn until(agent: &Agent, ok: impl Fn(&Status) -> bool) -> Status {
    let mut status = agent.status();
    let last = status.borrow().clone();
    timeout(SOON, status.wait_for(|s| ok(s))).await.unwrap_or_else(|_| panic!("{last:?} → {:?}", agent.status().borrow())).unwrap().clone()
}
fn start(dir: &Path, app: &str) -> Agent {
    Agent::start(dir.join("daly"), app).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_neighbour_takes_over() {
    let dir = tempfile::tempdir().unwrap();
    let mut hub = hub().await;
    let cinema = start(dir.path(), "DalyCinema");
    until(&cinema, |s| s.state == State::Unlinked && s.here).await;
    let wave = start(dir.path(), "DalyWave");
    until(&wave, |s| s.host_app == "DalyCinema" && !s.here && s.others == ["DalyWave"]).await;

    // Привязали в одном приложении, а работает агент в другом
    let me = wave.register("Стол", "macOS 27").unwrap();
    wave.link(hub.link("dham_good")).unwrap();
    let (mut tunnel, hello) = hub.next().await;
    assert_eq!((&hello["hostApp"], &hello["followers"], &hello["name"]), (&json!("DalyCinema"), &json!(["DalyWave"]), &json!("Стол")));
    until(&cinema, |s| s.state == State::Active && s.here).await;
    until(&wave, |s| s.state == State::Active && !s.here).await;
    hub.nobody(Duration::from_millis(300)).await;

    // Разрешение, данное в соседнем приложении, сразу известно Хабу
    wave.change(|c| c.home_network = true).unwrap();
    assert_eq!(heard(&mut tunnel).await, json!({"type": "update", "followers": ["DalyWave"], "homeNetwork": true, "thisComputer": false}));

    // Приложение с агентом закрыли: соседнее занимает место меньше чем за секунду
    let closed = Instant::now();
    drop(cinema);
    let (tunnel, hello) = hub.next().await;
    let took = closed.elapsed();
    assert!(took < Duration::from_secs(1), "{took:?}");
    assert_eq!((&hello["hostApp"], &hello["followers"], &hello["homeNetwork"]), (&json!("DalyWave"), &json!([]), &json!(true)));
    until(&wave, |s| s.state == State::Active && s.here && s.host_app == "DalyWave").await;

    // Прежнее открыли снова: оно ждёт и ничего не отбирает
    let cinema = start(dir.path(), "DalyCinema");
    until(&cinema, |s| s.host_app == "DalyWave" && s.state == State::Active && !s.here).await;
    hub.nobody(Duration::from_millis(300)).await;

    // Выключили — туннеля нет ни у кого, номер компьютера прежний
    cinema.change(|c| c.enabled = false).unwrap();
    until(&wave, |s| s.state == State::Off).await;
    until(&cinema, |s| s.state == State::Off).await;
    drop(tunnel);
    assert_eq!(cinema.register("Стол", "macOS 27").unwrap().fingerprint, me.fingerprint);
    wave.stop().await;
    until(&cinema, |s| s.here && s.state == State::Off).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn requests_go_through() {
    let dir = tempfile::tempdir().unwrap();
    let mut hub = hub().await;
    let agent = start(dir.path(), "DalyCinema");
    agent.link(hub.link("dham_good")).unwrap();
    let (mut tunnel, _) = hub.next().await;
    let mut requests = agent.requests();
    let url = format!("http://{}/site", hub.at);
    let ask = |id: u32, body: Option<usize>| {
        json!({"type": "ask", "id": id, "source": "Архив", "method": "POST", "url": url, "headers": [["x-a", "б"]], "body": body,
            "hosts": [], "home": true, "max": 100, "leftMs": 3000})
    };

    // Службы самого компьютера закрыты, пока хозяин их не открыл
    say(&mut tunnel, ask(1, None)).await;
    assert_eq!(heard(&mut tunnel).await, json!({"type": "fault", "id": 1, "fault": {"kind": "not_allowed"}}));
    assert!(!requests.recv().await.unwrap().ok);
    agent.change(|c| c.this_computer = true).unwrap();
    assert_eq!(heard(&mut tunnel).await["thisComputer"], true);

    say(&mut tunnel, ask(2, Some(6))).await;
    tunnel.send(Message::Binary(pack(2, b"abc"))).await.unwrap();
    tunnel.send(Message::Binary(pack(2, b"def"))).await.unwrap();
    let head = heard(&mut tunnel).await;
    assert_eq!((&head["type"], &head["id"], &head["status"]), (&json!("head"), &json!(2), &json!(200)));
    assert!(head["headers"].as_array().unwrap().contains(&json!(["x-method", "POST"])));
    let Message::Binary(b) = tunnel.recv().await.unwrap().unwrap() else { panic!() };
    assert_eq!(unpack(b), Some((2, Bytes::from_static(b"got abcdef"))));
    assert_eq!(heard(&mut tunnel).await, json!({"type": "end", "id": 2}));
    let seen = requests.recv().await.unwrap();
    assert_eq!((seen.source.as_str(), seen.host.as_str(), seen.ok), ("Архив", "127.0.0.1", true));

    // Больше обещанного Хаб не получит
    let mut small = ask(3, None);
    small["max"] = json!(2);
    say(&mut tunnel, small).await;
    assert_eq!(heard(&mut tunnel).await["type"], "head");
    assert_eq!(heard(&mut tunnel).await, json!({"type": "fault", "id": 3, "fault": {"kind": "too_big"}}));
}

#[tokio::test(flavor = "multi_thread")]
async fn refusals_are_explained() {
    let dir = tempfile::tempdir().unwrap();
    let mut hub = hub().await;
    let agent = start(dir.path(), "DalyWave");
    let refused = |why| move |s: &Status| s.state == State::Refused && s.reason == Some(why);

    // Токен не подошёл: агент не стучится зря, пока компьютер не привяжут заново
    agent.link(hub.link("dham_old")).unwrap();
    until(&agent, refused(Reason::Unlinked)).await;
    agent.link(hub.link("dham_good")).unwrap();
    let (mut tunnel, _) = hub.next().await;
    until(&agent, |s| s.state == State::Active).await;

    // Работает другой компьютер
    say(&mut tunnel, json!({"type": "role", "role": "standby", "primaryMachineName": "Mac Studio дома"})).await;
    assert_eq!(until(&agent, |s| s.state == State::Standby).await.primary.as_deref(), Some("Mac Studio дома"));

    // Тот же компьютер подключился ещё откуда-то: место сразу не отбираем
    tunnel.send(Message::Close(Some(CloseFrame { code: close::REPLACED, reason: "".into() }))).await.unwrap();
    until(&agent, refused(Reason::Replaced)).await;
    hub.nobody(Duration::from_secs(1)).await;

    agent.change(|c| c.home_network = true).unwrap();
    agent.unlink().unwrap();
    until(&agent, |s| s.state == State::Unlinked && !s.home_network && s.reason.is_none()).await;
    agent.link(Link { tunnel_url: "ws://hub.example/api/agent/tunnel".into(), ..hub.link("dham_good") }).unwrap();
    until(&agent, refused(Reason::Insecure)).await;
    agent.link(hub.link("dham_good")).unwrap();
    let (mut tunnel, _) = hub.next().await;
    tunnel.send(Message::Close(Some(CloseFrame { code: close::REVOKED, reason: "".into() }))).await.unwrap();
    until(&agent, refused(Reason::Unlinked)).await;
}

/// Компьютер остаётся за человеком, пока он вошёл хотя бы в одно приложение, и ничей, когда вышел из всех.
#[tokio::test(flavor = "multi_thread")]
async fn the_last_to_leave_unties_the_computer() {
    let dir = tempfile::tempdir().unwrap();
    let mut hub = hub().await;
    let (cinema, wave) = (start(dir.path(), "DalyCinema"), start(dir.path(), "DalyWave"));
    cinema.join().unwrap();
    assert!(daly_agent::load(&dir.path().join("daly")).unwrap().is_none(), "nothing to join yet");
    let link = Link { sub: Some(Uuid::from_u128(1)), ..hub.link("dham_good") };
    cinema.link(link.clone()).unwrap();
    wave.join().unwrap();
    wave.change(|c| c.home_network = true).unwrap();
    let _tunnel = hub.next().await;
    cinema.leave().unwrap();
    until(&wave, |s| s.state == State::Active && s.home_network).await;
    // Другой человек привязал тот же компьютер: чужие разрешения ему не достаются
    wave.link(Link { sub: Some(Uuid::from_u128(2)), ..link }).unwrap();
    until(&wave, |s| s.sub == Some(Uuid::from_u128(2)) && !s.home_network).await;
    wave.leave().unwrap();
    until(&cinema, |s| s.state == State::Unlinked).await;
}
