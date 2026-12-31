//! Запрос по поручению Хаба. Хабу верят не на слово: адрес, сеть и размер проверяются и здесь.

use std::{
    collections::HashMap,
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};

use bytes::Bytes;
use dalyhub_protocol::agent::{Ask, Fault, Headers};
use reqwest::{
    Method,
    header::{self, HeaderMap, HeaderName, HeaderValue},
};
use url::Url;

use crate::{
    hosts,
    net::{self, Reach, Refused, Zone},
};

/// Больше Хаб попросить не может
pub const MAX_BODY: usize = 16 << 20;
/// Ответ идёт кусками и в памяти не копится: предел только против бесконечного
const MAX_ANSWER: usize = 512 << 20;
pub const MAX_TIME: Duration = Duration::from_secs(300);
/// Чаще к одному сайту агент не обращается, что бы ни просил Хаб
const PAUSE: Duration = Duration::from_millis(100);
const MAX_WAIT: Duration = Duration::from_secs(20);

/// Что разрешил хозяин этого компьютера.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allowed {
    pub home_network: bool,
    pub this_computer: bool,
}

/// Эти заголовки ставит само соединение: чужие значения его сломали бы.
fn is_own(name: &HeaderName) -> bool {
    matches!(*name, header::HOST | header::CONTENT_LENGTH | header::TRANSFER_ENCODING | header::CONNECTION | header::UPGRADE | header::TE)
}
fn sent(headers: &Headers) -> HeaderMap {
    let pair = |(name, value): &(String, String)| {
        Some((HeaderName::from_bytes(name.as_bytes()).ok()?, HeaderValue::from_bytes(value.as_bytes()).ok()?))
    };
    let mut all = HeaderMap::new();
    for (name, value) in headers.iter().filter_map(pair).filter(|(n, _)| !is_own(n)) {
        all.append(name, value);
    }
    all
}
pub fn heard(headers: &HeaderMap) -> Headers {
    headers.iter().map(|(n, v)| (n.to_string(), String::from_utf8_lossy(v.as_bytes()).into_owned())).collect()
}

/// Начало ответа: тело дочитывается кусками.
pub struct Opened {
    pub status: u16,
    pub headers: HeaderMap,
    res: Option<reqwest::Response>,
    left: usize,
}
impl Opened {
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, Fault> {
        let Some(res) = &mut self.res else { return Ok(None) };
        let Some(c) = res.chunk().await.map_err(net::failed)? else { return Ok(None) };
        self.left = self.left.checked_sub(c.len()).ok_or(Fault::TooBig)?;
        Ok(Some(c))
    }
}

fn proper(url: &Url, rules: &[String]) -> bool {
    matches!(url.scheme(), "http" | "https") && url.username().is_empty() && url.password().is_none() && hosts::allowed(rules, url)
}

/// Начинает запрос. Тело ответа дочитывает вызывающий.
pub async fn open(ask: &Ask, body: Option<Bytes>, allowed: Allowed) -> Result<Opened, Fault> {
    let strange = |cause: &str| Fault::Broken { cause: cause.into() };
    let url: Url = ask.url.parse().map_err(|_| strange("bad url"))?;
    let method = Method::from_bytes(ask.method.as_bytes()).map_err(|_| strange("bad method"))?;
    if !proper(&url, &ask.hosts) {
        return Err(Fault::Closed);
    }
    // Источнику домашняя сеть открыта, но последнее слово — за хозяином компьютера
    let reach = Reach { home: ask.home && allowed.home_network, here: ask.home && allowed.this_computer };
    let refused = |r: Refused| match r {
        Refused::Zone(Zone::Home | Zone::Here) if ask.home => Fault::NotAllowed,
        Refused::Zone(_) => Fault::Closed,
        Refused::Other(f) => f,
    };
    let client = net::within(&url, reach).map_err(refused)?;
    queue(&url).await?;
    let mut req = client.request(method, url).headers(sent(&ask.headers));
    if let Some(b) = body {
        req = req.body(b);
    }
    let mut res = req.send().await.map_err(|e| refused(e.into()))?;
    // Тело переадресации никому не нужно: важно только, куда она ведёт
    let moved = res.status().is_redirection() && res.headers().contains_key(header::LOCATION);
    let (status, headers) = (res.status().as_u16(), std::mem::take(res.headers_mut()));
    Ok(Opened { status, headers, res: (!moved).then_some(res), left: ask.max.min(MAX_ANSWER) })
}

/// Когда к сайту можно обратиться снова.
static NEXT: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);
async fn queue(url: &Url) -> Result<(), Fault> {
    let wait = {
        let mut next = NEXT.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        next.retain(|_, at| *at > now);
        let site = format!("{}:{}", url.host_str().unwrap_or_default(), url.port_or_known_default().unwrap_or_default());
        let at = next.get(&site).copied().unwrap_or(now);
        if at - now > MAX_WAIT {
            return Err(Fault::Busy);
        }
        next.insert(site, at + PAUSE);
        at - now
    };
    tokio::time::sleep(wait).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Allowed = Allowed { home_network: true, this_computer: true };
    const NONE: Allowed = Allowed { home_network: false, this_computer: false };

    async fn fault(url: &str, host: &str, home: bool, allowed: Allowed) -> Fault {
        let ask = Ask {
            id: 1,
            source: String::new(),
            method: "GET".into(),
            url: url.into(),
            headers: vec![],
            body: None,
            hosts: if host.is_empty() { vec![] } else { vec![host.into()] },
            home,
            max: usize::MAX,
            left_ms: 1000,
        };
        open(&ask, None, allowed).await.err().unwrap()
    }

    #[tokio::test]
    async fn the_hub_is_not_trusted() {
        for url in ["http://b.example/", "ftp://a.example/", "http://u:p@a.example/", "http://a.example:8080/", "file:///etc/passwd", "нет"]
        {
            assert!(matches!(fault(url, "a.example", true, ALL).await, Fault::Closed | Fault::Broken { .. }), "{url}");
        }
        for url in [
            "http://127.0.0.1:1/",
            "http://2130706433:1/",
            "http://0x7f.1:1/",
            "http://[::1]:1/",
            "http://[::ffff:127.0.0.1]:1/",
            "http://localhost:1/",
        ] {
            assert_eq!(fault(url, "", false, ALL).await, Fault::Closed, "{url}");
            assert_eq!(fault(url, "", true, NONE).await, Fault::NotAllowed, "{url}");
            assert!(matches!(fault(url, "", true, ALL).await, Fault::Connect { .. }), "{url}");
        }
        let only_network = Allowed { this_computer: false, ..ALL };
        assert_eq!(fault("http://localhost:1/", "", true, only_network).await, Fault::NotAllowed);
        assert_eq!(fault("http://192.168.0.1/", "192.168.0.1", true, NONE).await, Fault::NotAllowed);
        assert_eq!(fault("http://192.168.0.1/", "192.168.0.1", false, ALL).await, Fault::Closed);
        assert_eq!(fault("http://224.0.0.1/", "", true, ALL).await, Fault::Closed);
    }

    #[test]
    fn the_connection_owns_its_headers() {
        let all = sent(&vec![
            ("Host".into(), "evil.example".into()),
            ("Content-Length".into(), "1".into()),
            ("User-Agent".into(), "Кино".into()),
            ("cookie".into(), "a=1".into()),
            ("пробел".into(), "x".into()),
        ]);
        assert_eq!(all.keys().map(HeaderName::as_str).collect::<Vec<_>>(), ["user-agent", "cookie"]);
    }
}
