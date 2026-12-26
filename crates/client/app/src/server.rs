//! Адрес сервера: проверка «это DalyWave?» и ссылка `dalywave://server?url=…`.
//!
//! Ссылка адрес не меняет сама: приложение открывает экран «Адрес сервера» с подставленным адресом,
//! человек нажимает «Подключиться». Иначе чужая ссылка могла бы увести приложение на другой сервер.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::{
    error::{AppError, AppResult},
    settings::normalize_server_url,
};

/// Что ответил сервер по адресу: название и версия для экрана выбора.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ServerProbe {
    pub url: String,
    pub name: String,
    pub version: String,
}

/// Адрес из ссылки `dalywave://server?url=…`.
pub fn link_target(link: &str) -> Option<String> {
    let link = Url::parse(link)
        .ok()
        .filter(|l| l.host_str() == Some("server"))?;
    let raw = link.query_pairs().find(|(k, _)| k == "url")?.1.into_owned();
    normalize_server_url(&raw).ok()
}

/// Коды ошибок: `invalid` — не адрес; `unreachable` — сервер не ответил; `not_dalywave` — ответил, но это
/// не DalyWave; `down` — DalyWave, но его база недоступна.
pub async fn check(http: &reqwest::Client, url: &str) -> AppResult<ServerProbe> {
    let url = normalize_server_url(url)?;
    let get = async |path: &str| -> AppResult<(u16, Vec<u8>)> {
        let unreachable = |e: reqwest::Error| AppError::new(0, "unreachable", e.to_string());
        let res = http
            .get(format!("{url}{path}"))
            .timeout(Duration::from_secs(10))
            .send()
            .await
            .map_err(unreachable)?;
        let status = res.status().as_u16();
        Ok((status, res.bytes().await.map_err(unreachable)?.to_vec()))
    };
    let (status, body) = get("/api/config").await?;
    let probe = parse_config(&url, status, &body)?;
    // База: /api/healthz отвечает 503, если она недоступна
    if get("/api/healthz").await?.0 == 503 {
        return Err(AppError::new(503, "down", "база сервера недоступна"));
    }
    Ok(probe)
}

#[derive(Deserialize)]
struct ConfigReply {
    app: Option<String>,
    name: Option<String>,
    version: Option<String>,
    deezer: Option<bool>,
}

/// У DalyWave — `app: "dalywave"`; у прежних серверов этого поля нет, их узнаём по `version` и флагам.
fn parse_config(url: &str, status: u16, body: &[u8]) -> AppResult<ServerProbe> {
    let not_dalywave = || AppError::new(404, "not_dalywave", url);
    let reply: ConfigReply = (200..300)
        .contains(&status)
        .then_some(body)
        .and_then(|b| serde_json::from_slice(b).ok())
        .ok_or_else(not_dalywave)?;
    let ours = match reply.app.as_deref() {
        Some(app) => app == "dalywave",
        None => reply.version.is_some() && reply.deezer.is_some(),
    };
    if !ours {
        return Err(not_dalywave());
    }
    let host = || {
        let url = Url::parse(url).ok()?;
        url.host_str().map(String::from)
    };
    Ok(ServerProbe {
        url: url.into(),
        name: reply
            .name
            .map(|n| n.trim().to_string())
            .filter(|n| !n.is_empty())
            .or_else(host)
            .unwrap_or_default(),
        version: reply.version.unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_link_carries_a_normalized_address() {
        let t = |s: &str| link_target(s);
        assert_eq!(
            t("dalywave://server?url=https%3A%2F%2Fdemo.wave.daly.rest%2F").as_deref(),
            Some("https://demo.wave.daly.rest")
        );
        assert_eq!(
            t("dalywave://server?url=music.example.com").as_deref(),
            Some("https://music.example.com")
        );
        assert!(t("dalywave://server").is_none());
        assert!(t("dalywave://auth?url=music.example.com").is_none());
        assert!(
            t("dalywave://server?url=http%3A%2F%2Fevil.example").is_none(),
            "простой http — только для своей машины"
        );
    }

    #[test]
    fn config_reply_identifies_dalywave() {
        let url = "https://music.example.com";
        let ok = parse_config(
            url,
            200,
            br#"{"app":"dalywave","name":"Demo","version":"1"}"#,
        );
        assert_eq!(ok.unwrap().name, "Demo");
        let old = parse_config(url, 200, br#"{"version":"0.1","deezer":true}"#);
        assert_eq!(old.unwrap().name, "music.example.com");
        for (status, body) in [(200, "<html>"), (200, r#"{"app":"other"}"#), (502, "{}")] {
            let e = parse_config(url, status, body.as_bytes()).unwrap_err();
            assert_eq!(e.code, "not_dalywave");
        }
    }
}
