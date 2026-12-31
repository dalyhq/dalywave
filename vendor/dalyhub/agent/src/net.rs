//! Куда агент соединяется. Имя сайта разрешает он сам, поэтому и проверять, куда оно ведёт, может только он.

use std::{
    collections::HashMap,
    error::Error,
    fmt,
    net::{IpAddr, SocketAddr, UdpSocket},
    sync::{Arc, LazyLock, Mutex},
    time::Duration,
};

use dalyhub_protocol::agent::Fault;
use reqwest::Client;
use url::{Host, Url};

/// Чей это адрес, если смотреть с этого компьютера.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zone {
    Public,
    /// Соседи по домашней сети
    Home,
    /// Сам этот компьютер
    Here,
    /// Туда не ходят вовсе: групповые, служебные и переходные адреса
    Odd,
}
fn zone(ip: IpAddr) -> Zone {
    match ip.to_canonical() {
        IpAddr::V4(v) => {
            let [a, b, ..] = v.octets();
            match a {
                0 | 127 => Zone::Here,
                224.. => Zone::Odd,
                _ if v.is_private() || v.is_link_local() || a == 100 && (64..128).contains(&b) => Zone::Home,
                _ => Zone::Public,
            }
        }
        IpAddr::V6(v) => match v.segments() {
            _ if v.is_loopback() || v.is_unspecified() => Zone::Here,
            _ if v.is_unique_local() || v.is_unicast_link_local() => Zone::Home,
            // Переходники 6to4 и Teredo: внутри них бывает адрес IPv4
            [0x2002, ..] | [0x2001, 0, ..] => Zone::Odd,
            [0x2000..0x4000, ..] => Zone::Public,
            _ => Zone::Odd,
        },
    }
}
/// Собственный адрес этого компьютера в сети — тоже он сам. Ничего не отправляет: спрашивает систему, с какого адреса
/// она пошла бы к этому.
fn is_own(ip: IpAddr) -> bool {
    let any: IpAddr = if ip.is_ipv4() { [0, 0, 0, 0].into() } else { [0u16; 8].into() };
    let asked = UdpSocket::bind((any, 0)).and_then(|s| s.connect((ip, 9)).and_then(|()| s.local_addr()));
    asked.is_ok_and(|from| from.ip() == ip)
}
fn literal(url: &Url) -> Option<IpAddr> {
    match url.host()? {
        Host::Ipv4(ip) => Some(ip.into()),
        Host::Ipv6(ip) => Some(ip.into()),
        Host::Domain(_) => None,
    }
}

/// Куда можно соединяться, кроме обычных сайтов.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Reach {
    pub home: bool,
    pub here: bool,
}
impl Reach {
    fn zone(self, ip: IpAddr) -> Zone {
        match zone(ip) {
            Zone::Public | Zone::Home if is_own(ip) => Zone::Here,
            z => z,
        }
    }
    fn lets(self, zone: Zone) -> bool {
        match zone {
            Zone::Public => true,
            Zone::Home => self.home,
            Zone::Here => self.here,
            Zone::Odd => false,
        }
    }
}

/// Адрес ведёт туда, куда этому запросу нельзя.
#[derive(Clone, Copy, Debug)]
pub struct Forbidden(pub Zone);
impl fmt::Display for Forbidden {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "forbidden address ({:?})", self.0)
    }
}
impl Error for Forbidden {}

/// Имя проверяем там же, где по нему соединяемся: между проверкой и запросом ответ DNS могли бы подменить.
struct Checked<L>(Reach, L);
type Found = std::io::Result<Vec<SocketAddr>>;
async fn lookup(name: String) -> Found {
    Ok(tokio::net::lookup_host((name, 0)).await?.collect())
}
impl<L, F> reqwest::dns::Resolve for Checked<L>
where
    L: Fn(String) -> F + Send + Sync,
    F: Future<Output = Found> + Send + 'static,
{
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let (reach, found) = (self.0, self.1(name.as_str().into()));
        Box::pin(async move {
            let (good, other): (Vec<SocketAddr>, Vec<SocketAddr>) = found.await?.into_iter().partition(|a| reach.lets(reach.zone(a.ip())));
            if let (true, Some(a)) = (good.is_empty(), other.first()) {
                return Err(Forbidden(reach.zone(a.ip())).into());
            }
            Ok(Box::new(good.into_iter()) as reqwest::dns::Addrs)
        })
    }
}

fn build(resolver: impl reqwest::dns::Resolve + 'static) -> reqwest::Result<Client> {
    Client::builder()
        .user_agent(concat!("DalyAgent/", env!("CARGO_PKG_VERSION")))
        // По переадресациям сервис идёт сам: новый адрес проверяется заново
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        // Без прокси из окружения: он ходил бы по имени сам, мимо проверки
        .no_proxy()
        .dns_resolver(Arc::new(resolver))
        .build()
}
static CLIENTS: LazyLock<Mutex<HashMap<Reach, Client>>> = LazyLock::new(Mutex::default);

/// Клиент, который не пойдёт дальше позволенного.
pub fn within(url: &Url, reach: Reach) -> Result<Client, Refused> {
    // Записанный цифрами адрес имя не спрашивает, и проверка имени его не увидит
    if let Some(zone) = literal(url).map(|ip| reach.zone(ip)).filter(|z| !reach.lets(*z)) {
        return Err(Refused::Zone(zone));
    }
    let mut all = CLIENTS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(c) = all.get(&reach) {
        return Ok(c.clone());
    }
    let new = build(Checked(reach, lookup)).map_err(|e| Refused::Other(failed(e)))?;
    all.insert(reach, new.clone());
    Ok(new)
}

/// Отказ, в котором ещё видно, куда вёл адрес: от этого зависит, что сказать человеку.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    Zone(Zone),
    Other(Fault),
}
impl From<reqwest::Error> for Refused {
    fn from(e: reqwest::Error) -> Self {
        let mut cause: &(dyn Error + 'static) = &e;
        while let Some(next) = cause.source() {
            cause = next;
        }
        match cause.downcast_ref::<Forbidden>() {
            Some(f) => Self::Zone(f.0),
            None => Self::Other(failed(e)),
        }
    }
}
/// Причина без адреса страницы: в адресе бывает ключ.
pub fn failed(e: reqwest::Error) -> Fault {
    let connect = e.is_connect();
    let e = e.without_url();
    let mut cause: &(dyn Error + 'static) = &e;
    while let Some(next) = cause.source() {
        cause = next;
    }
    let cause = cause.to_string();
    if connect { Fault::Connect { cause } } else { Fault::Broken { cause } }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_addresses() {
        let of = |ip: &str| zone(ip.parse().unwrap());
        for ip in ["127.0.0.1", "127.8.8.8", "0.0.0.0", "::1", "::", "::ffff:127.0.0.1"] {
            assert_eq!(of(ip), Zone::Here, "{ip}");
        }
        for ip in ["10.0.0.1", "192.168.1.1", "172.20.0.2", "169.254.169.254", "100.64.0.1", "fd00::1", "fe80::1", "::ffff:10.0.0.1"] {
            assert_eq!(of(ip), Zone::Home, "{ip}");
        }
        for ip in ["64:ff9b::7f00:1", "2002:7f00:1::", "2001:0:1::1", "::7f00:1", "224.0.0.1", "255.255.255.255", "ff02::1"] {
            assert_eq!(of(ip), Zone::Odd, "{ip}");
        }
        assert_eq!((of("1.1.1.1"), of("2606:4700::1111")), (Zone::Public, Zone::Public));
        assert!(is_own("127.0.0.1".parse().unwrap()) && !is_own("1.1.1.1".parse().unwrap()));
    }

    /// Имя, которое при втором вопросе ведёт уже в другое место.
    #[tokio::test]
    async fn an_answer_that_changes_does_not_help() {
        let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = server.local_addr().unwrap().port();
        tokio::spawn(async move {
            // Соединение закрывается, чтобы следующий запрос спросил имя заново
            while let Ok((mut s, _)) = server.accept().await {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let _ = s.read(&mut [0; 1024]).await;
                let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok").await;
            }
        });
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = asked.clone();
        let turning = move |_: String| {
            let n = count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            std::future::ready(Ok(vec![SocketAddr::from(([[127, 0, 0, 1], [10, 0, 0, 1]][n.min(1)], 0))]))
        };
        let client = build(Checked(Reach { home: false, here: true }, turning)).unwrap();
        let go = || client.get(format!("http://turning.example:{port}/")).send();
        // Соединились с тем самым адресом, который проверили: второго вопроса между ними нет
        assert_eq!(go().await.unwrap().text().await.unwrap(), "ok");
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(Refused::from(go().await.unwrap_err()), Refused::Zone(Zone::Home));
    }
}
