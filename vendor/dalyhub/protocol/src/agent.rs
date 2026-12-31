//! Разговор Хаба с домашним агентом: что лежит в сообщениях. Как они ходят, здесь не знают.
//!
//! Договор версии 1. Соединение открывает приложение: WebSocket `GET /api/agent/tunnel` с `Authorization: Bearer dham_…`.
//!
//! 1. Агент представляется — [`Up::Hello`], Хаб отвечает [`Down::Welcome`] с ролью или закрывает соединение с кодом
//!    из [`close`].
//! 2. Работает всегда один компьютер человека — основной. Остальным приходит роль [`Role::Standby`] с именем основного,
//!    и трафика у них нет. Роль меняется на ходу: [`Down::Role`].
//! 3. Хаб просит сделать запрос — [`Down::Ask`]; если у запроса есть тело, следом идут его куски.
//! 4. Агент отвечает [`Up::Head`], кусками тела и [`Up::End`] — или [`Up::Fault`], когда угодно. [`Down::Stop`] отменяет запрос.
//!
//! Сообщения — JSON в текстовых кадрах, куски тел — двоичные кадры: номер запроса (четыре байта, старший первым) и не больше
//! [`CHUNK`] байт. Куски разных запросов идут вперемежку, поэтому большой ответ не задерживает остальные. Незнакомое сообщение
//! пропускается. Живость проверяет Хаб обычными кадрами ping.

use std::time::Duration;

use bytes::{BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const VERSION: u32 = 1;
pub const PATH: &str = "/api/agent/tunnel";
pub const CHUNK: usize = 64 << 10;
/// Самое большое сообщение
pub const MAX_MESSAGE: usize = 1 << 20;
/// Чаще Хаб не пингует; молчит втрое дольше — связи нет
pub const PING: Duration = Duration::from_secs(10);

/// Почему Хаб закрыл соединение.
pub mod close {
    /// Тот же компьютер подключился заново: например, агента подхватило соседнее приложение
    pub const REPLACED: u16 = 4001;
    /// Агент говорит на версии, которую Хаб уже не понимает
    pub const OLD_AGENT: u16 = 4002;
    /// Компьютер отвязали
    pub const REVOKED: u16 = 4003;
}

pub type Headers = Vec<(String, String)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// Этот компьютер работает
    Active,
    /// Работает другой, этот ждёт с нулевым трафиком
    Standby,
}

/// От агента Хабу.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Up {
    Hello {
        protocol: u32,
        version: String,
        /// Приложение, внутри которого агент сейчас живёт: «DalyCinema»
        host_app: String,
        /// Остальные открытые приложения Daly: одно из них подхватит агента, если это закроют
        #[serde(default)]
        followers: Vec<String>,
        name: String,
        os: String,
        /// Что владелец разрешил на этом компьютере
        #[serde(default)]
        home_network: bool,
        #[serde(default)]
        this_computer: bool,
        /// Сколько запросов он делает сразу
        at_once: usize,
    },
    /// Рядом открыли или закрыли приложение, владелец поменял разрешения
    Update {
        #[serde(default)]
        followers: Vec<String>,
        #[serde(default)]
        home_network: bool,
        #[serde(default)]
        this_computer: bool,
    },
    Head {
        id: u32,
        status: u16,
        headers: Headers,
    },
    End {
        id: u32,
    },
    Fault {
        id: u32,
        fault: Fault,
    },
    #[serde(other)]
    Other,
}

/// От Хаба агенту.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Down {
    Welcome {
        protocol: u32,
        machine_id: Uuid,
        role: Role,
        /// Имя работающего компьютера, если это не он сам
        #[serde(default)]
        primary_machine_name: Option<String>,
    },
    Role {
        role: Role,
        #[serde(default)]
        primary_machine_name: Option<String>,
    },
    Ask(Ask),
    Stop {
        id: u32,
    },
    #[serde(other)]
    Other,
}

/// Один HTTP-запрос без переадресаций: по ним сервис идёт сам и каждый раз проверяет адрес заново.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    #[serde(default)]
    pub id: u32,
    /// «DalyCinema: источник «Архив»» — это видит человек за компьютером
    pub source: String,
    pub method: String,
    pub url: String,
    #[serde(default)]
    #[cfg_attr(feature = "openapi", schema(value_type = Vec<Vec<String>>))]
    pub headers: Headers,
    /// Сколько байт тела придёт следом; нет поля — тела нет
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<usize>,
    /// К каким адресам источнику можно. Пусто — к любым снаружи
    #[serde(default)]
    pub hosts: Vec<String>,
    /// Адрес в домашней сети. Пустит, только если это разрешил ещё и владелец компьютера
    #[serde(default)]
    pub home: bool,
    /// Больше стольких байт ответа не нужно
    pub max: usize,
    pub left_ms: u64,
}

/// Почему запрос не удался. Это код, а не текст: слова подберёт сервис на языке человека.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Fault {
    /// До адреса не достучались
    Connect {
        cause: String,
    },
    /// Связь оборвалась на середине
    Broken {
        cause: String,
    },
    TooBig,
    Late,
    /// Адрес ведёт в домашнюю сеть или на сам компьютер, а этому запросу туда нельзя
    Closed,
    /// Источнику домашняя сеть открыта, а владелец компьютера её закрыл
    NotAllowed,
    /// Агент занят
    Busy,
    /// Основной компьютер не на связи
    Offline,
}

/// Тело запроса `POST /api/bridge/agent/fetch`. Ответ при удаче — тело как есть, а код и заголовки источника —
/// в заголовках [`HEAD`]. Неудача — `502` и [`Fault`] в поле `fault`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Fetch {
    /// Чей агент. `null` — общий агент сервера, для фоновых задач
    #[serde(default)]
    pub sub: Option<Uuid>,
    /// Тело запроса в base64
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(flatten, serialize_with = "without_body")]
    pub ask: Ask,
}
/// Тело здесь лежит целиком, и поле `body` занято им: длину для агента Хаб посчитает сам.
fn without_body<S: serde::Serializer>(ask: &Ask, s: S) -> Result<S::Ok, S::Error> {
    Ask { body: None, ..ask.clone() }.serialize(s)
}
/// Заголовок ответа с [`Head`] в base64url
pub const HEAD: &str = "x-daly-agent-head";
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Head {
    pub status: u16,
    pub headers: Headers,
}

/// `POST /api/agent/machines` — из приложения, где вошли в Хаб; `POST /api/bridge/agent/machines` — от имени сервиса.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Register {
    /// Постоянный номер установки на этом компьютере: повторная привязка обновит компьютер, а не добавит второй
    pub fingerprint: String,
    pub name: String,
    pub os: String,
    /// Чей компьютер. Обязательно для сервиса, в остальных случаях это вошедший человек
    #[serde(default)]
    pub sub: Option<Uuid>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Registered {
    pub machine_id: Uuid,
    /// Показывается один раз, хранится в `agent.json`
    pub token: String,
    pub hub_url: String,
    pub tunnel_url: String,
}

/// `GET /api/bridge/agent/status?sub=`: кто сейчас готов сходить по адресу. По нему сервис решает, предлагать ли
/// источник, которому нужен домашний агент, и не ждёт отказа от каждого запроса.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema), schema(as = AgentReady))]
#[serde(rename_all = "camelCase", default)]
pub struct Ready {
    /// Основной компьютер человека. `null` — ни одного не привязал
    pub own: Option<Computer>,
    /// Компьютер для фоновых задач сервера
    pub shared: Option<Computer>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema), schema(as = AgentComputer))]
#[serde(rename_all = "camelCase")]
pub struct Computer {
    pub name: String,
    pub online: bool,
    /// Владелец пустил запросы в домашнюю сеть
    #[serde(default)]
    pub home_network: bool,
}

/// Кусок тела → двоичный кадр.
pub fn pack(id: u32, chunk: &[u8]) -> Bytes {
    let mut out = BytesMut::with_capacity(4 + chunk.len());
    out.put_u32(id);
    out.put_slice(chunk);
    out.freeze()
}
pub fn unpack(mut frame: Bytes) -> Option<(u32, Bytes)> {
    let id = u32::from_be_bytes(*frame.first_chunk::<4>()?);
    Some((id, frame.split_off(4)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_messages_are_skipped() {
        assert!(matches!(serde_json::from_str(r#"{"type":"dance","id":1}"#), Ok(Down::Other)));
        assert!(matches!(serde_json::from_str(r#"{"type":"dance","id":1}"#), Ok(Up::Other)));
        assert_eq!(unpack(pack(7, b"ab")), Some((7, Bytes::from_static(b"ab"))));
        assert_eq!(unpack(Bytes::from_static(b"abc")), None);
    }

    #[test]
    fn role_is_readable_on_the_wire() {
        let frame = Down::Role { role: Role::Standby, primary_machine_name: Some("Mac Studio дома".into()) };
        assert_eq!(
            serde_json::to_value(frame).unwrap(),
            serde_json::json!({"type": "role", "role": "standby", "primaryMachineName": "Mac Studio дома"})
        );
    }

    #[test]
    fn a_body_travels_once() {
        let text =
            r#"{"source":"источник","method":"POST","url":"https://archive.example/","max":10,"leftMs":5,"body":"0L/RgNC40LLQtdGC"}"#;
        let mut fetch: Fetch = serde_json::from_str(text).unwrap();
        assert_eq!((fetch.body.as_deref(), fetch.ask.body), (Some("0L/RgNC40LLQtdGC"), None));
        // Длину могли вписать по ошибке: второго `body` в запросе быть не должно
        fetch.ask.body = Some(12);
        let sent = serde_json::to_string(&fetch).unwrap();
        assert_eq!(sent.matches("\"body\"").count(), 1, "{sent}");
        assert_eq!(serde_json::from_str::<Fetch>(&sent).unwrap().body, fetch.body);
        fetch.body = None;
        assert!(!serde_json::to_string(&fetch).unwrap().contains("\"body\""));
    }
}
