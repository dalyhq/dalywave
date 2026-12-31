//! Подключение к Хабу: из окружения или по коду `PAIR-XXXX-XXXX`, одна строка таблицы `hub`.

use std::{net::IpAddr, sync::Arc, time::Duration};

use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use dalyhub_protocol::pair;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use utoipa::ToSchema;
use uuid::Uuid;

use super::{CHANNEL, PROVIDER_ID, manifest, people, words::Lang};
use crate::{
    audit,
    config::{Config, HubEnv, OidcConfig},
    crypto::{seal, unseal},
    error::{AppError, AppResult},
    oidc::Oidc,
    state::AppState,
};

const TOKEN: &str = "hub token";
const SECRET: &str = "hub client secret";
/// Подключение — действие администратора: он подождёт дольше обычного разговора.
const WAIT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
#[schema(as = HubSource)]
pub enum Source {
    Env,
    Code,
}

#[derive(Clone, PartialEq)]
pub struct Link {
    pub source: Source,
    pub name: String,
    /// Адрес для людей
    pub url: String,
    /// Адрес для сервера
    pub base: String,
    pub issuer: String,
    /// Наш публичный адрес, каким его запомнил Хаб; у подключения из окружения неизвестен
    pub address: Option<String>,
    pub paired_at: Option<DateTime<Utc>>,
    client: Option<(String, String)>,
    token: String,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Link")
            .field("source", &self.source)
            .field("url", &self.url)
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

impl Link {
    pub fn from_env(env: &HubEnv, config: &Config) -> Self {
        let provider = config.oidc.iter().find(|p| p.id == PROVIDER_ID);
        let issuer = provider.map_or(&env.url, |p| &p.issuer).clone();
        Self {
            source: Source::Env,
            name: provider.map_or_else(|| host(&issuer), |p| p.title.clone()),
            url: issuer.clone(),
            base: env.url.clone(),
            issuer,
            address: None,
            paired_at: None,
            client: None,
            token: env.token.clone(),
        }
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    /// Провайдер входа. Прежний с теми же настройками остаётся: у него в памяти уже есть ключи Хаба.
    pub fn provider(&self, old: Option<&Arc<Oidc>>, http: &reqwest::Client) -> Arc<Oidc> {
        let (id, secret) = self.client.clone().unwrap_or_default();
        if let Some(old) = old
            && old.config.client_id == id
            && old.config.client_secret.as_ref() == Some(&secret)
            && old.config.issuer == self.issuer
            && old.config.title == self.name
            && old.base() == self.base
        {
            return old.clone();
        }
        let mut c = OidcConfig::new(PROVIDER_ID, &self.issuer, &id, Some(&secret));
        c.title = self.name.clone();
        // Почту подтверждает сам Хаб, а подключил его администратор этого сервера
        c.trust_email = true;
        Arc::new(Oidc::new(c, http.clone()).via(Some(self.base.clone())))
    }
}

fn host(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| url.to_string())
}

/// Адрес Хаба в виде `https://hub.example.com`. По http — только там, где он не выходит из дома: этот компьютер,
/// частный адрес, имя контейнера. Иначе токен и секрет ушли бы открытым текстом.
pub fn address(typed: &str) -> Option<String> {
    let typed = typed.trim();
    let full = if typed.contains("://") {
        typed.to_string()
    } else {
        format!("https://{typed}")
    };
    let url = url::Url::parse(&full).ok()?;
    let host = url.host_str()?;
    if !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let near = match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => {
            ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local()
        }
        Err(_) => !host.contains('.'),
    };
    match url.scheme() {
        "https" => {}
        "http" if near => {}
        _ => return None,
    }
    Some(url.origin().ascii_serialization())
}

/// Подключение из базы. Не расшифровалось — сменили SECRET_KEY: подключать придётся заново.
pub async fn read(db: &PgPool, secret_key: &[u8; 32]) -> Result<Option<Link>, sqlx::Error> {
    let Some(r) = sqlx::query!(
        "SELECT url, base, name, issuer, client_id, client_secret, token, address, paired_at FROM hub"
    )
    .fetch_optional(db)
    .await?
    else {
        return Ok(None);
    };
    let (Some(token), Some(secret)) = (
        unseal(secret_key, TOKEN, &r.token),
        unseal(secret_key, SECRET, &r.client_secret),
    ) else {
        tracing::warn!(
            "DalyHub keys could not be decrypted (SECRET_KEY has changed): pair this server again"
        );
        return Ok(None);
    };
    Ok(Some(Link {
        source: Source::Code,
        name: r.name,
        url: r.url,
        base: r.base,
        issuer: r.issuer,
        address: Some(r.address),
        paired_at: Some(r.paired_at),
        client: Some((r.client_id, secret)),
        token,
    }))
}

fn refused(status: StatusCode, code: &'static str, message: &str) -> AppError {
    AppError::Refused {
        status,
        code,
        message: message.into(),
    }
}

fn bad_url() -> AppError {
    refused(
        StatusCode::BAD_REQUEST,
        "bad_url",
        "нужен адрес вида https://hub.example.com; http — только внутри домашней сети",
    )
}

pub fn unreachable() -> AppError {
    refused(
        StatusCode::BAD_GATEWAY,
        "hub_unreachable",
        "DalyHub не отвечает по этому адресу",
    )
}

fn bad_code(message: &str) -> AppError {
    refused(StatusCode::BAD_REQUEST, "bad_code", message)
}

fn by_env() -> AppError {
    AppError::Conflict {
        code: "hub_by_env",
        message: "DalyHub подключён переменными окружения DALYWAVE_HUB_*: меняется он там же"
            .into(),
    }
}

/// Ввод администратора: страница админки или команда `dalywave-api pair`.
pub struct Ask {
    pub url: String,
    pub code: String,
    /// Адрес, по которому Хаб видит нас, если он не публичный
    pub internal_url: Option<String>,
}

/// Подключает сервер по коду. Прежнее подключение по коду заменяется.
pub async fn pair(st: &AppState, ask: Ask, actor: Option<Uuid>) -> AppResult<()> {
    if st.home.by_env() {
        return Err(by_env());
    }
    let base = address(&ask.url).ok_or_else(bad_url)?;
    let internal = match ask.internal_url.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(u) => Some(address(u).ok_or_else(bad_url)?),
    };
    let code =
        pair::normalize(&ask.code).ok_or_else(|| bad_code("код выглядит так: PAIR-7KQM-4X9T"))?;
    let address = st.config.public_url.clone();
    let request = pair::Request {
        code,
        manifest: manifest::current(st, Lang::Ru).await,
        redirect_uris: vec![format!("{address}/api/auth/oidc/{PROVIDER_ID}/callback")],
        internal_url: internal.clone(),
    };
    let res = st
        .http
        .post(format!("{base}{}", pair::PATH))
        .timeout(WAIT)
        .json(&request)
        .send()
        .await
        .map_err(|_| unreachable())?;
    match res.status().as_u16() {
        200..=299 => {}
        400 => {
            let body: Value = res.json().await.unwrap_or_default();
            return Err(bad_code(match body["error"]["code"].as_str() {
                Some("other_kind") => "этот код выдан для другого сервиса",
                Some("old_service") => "DalyHub просит обновить DalyWave",
                Some("bad_address" | "bad_redirect") => {
                    "DalyHub не принял адрес этого сервера: проверьте DALYWAVE_PUBLIC_URL"
                }
                _ => "код не подошёл или устарел: возьмите в DalyHub новый",
            }));
        }
        429 => return Err(AppError::TooManyRequests),
        _ => return Err(unreachable()),
    }
    let got: pair::Response = res.json().await.map_err(|_| unreachable())?;
    let issuer = got.oidc_issuer.trim_end_matches('/').to_string();
    // Хаб мог понять internalUrl как свой адрес и вернуть его же: людям по нему не попасть
    let echoed = internal.as_deref() == Some(got.hub_url.trim_end_matches('/'));
    let url = if echoed { &issuer } else { &got.hub_url }
        .trim_end_matches('/')
        .to_string();
    if self::address(&issuer).is_none() || self::address(&url).is_none() {
        return Err(unreachable());
    }
    let friends = format!("{base}{}", path_of(&got.friends_endpoint));
    let name = match got.hub_name.trim() {
        "" => "DalyHub".to_string(),
        name => name.chars().take(60).collect(),
    };
    let key = &st.config.secret_key;
    let token = seal(key, TOKEN, &got.bridge_token)?;
    let secret = seal(key, SECRET, &got.oidc_client_secret)?;
    let mut tx = st.db.begin().await?;
    sqlx::query!(
        "INSERT INTO hub (url, base, name, service_id, issuer, client_id, client_secret, friends_endpoint, token, address)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         ON CONFLICT (one) DO UPDATE SET url = $1, base = $2, name = $3, service_id = $4, issuer = $5, client_id = $6,
             client_secret = $7, friends_endpoint = $8, token = $9, address = $10, paired_at = now()",
        url,
        base,
        name,
        got.service_id,
        issuer,
        got.oidc_client_id,
        secret,
        friends,
        token,
        address,
    )
    .execute(&mut *tx)
    .await?;
    // Новый Хаб о приватных сессиях ещё не слышал: включённая сейчас уйдёт ему сама
    sqlx::query!("DELETE FROM hub_private")
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut *tx,
        actor,
        audit::HUB_PAIRED,
        Some(url.clone()),
        json!({ "name": name }),
    )
    .await?;
    tell(&mut *tx).await?;
    tx.commit().await?;
    st.home.reload(&st.db, key).await?;
    st.home.heard();
    tracing::info!(url, "paired with DalyHub");
    Ok(())
}

fn path_of(url: &str) -> String {
    url::Url::parse(url)
        .map(|u| u.path().to_string())
        .unwrap_or_else(|_| "/oauth/friends".into())
}

/// Забывает подключение по коду; `move_back` возвращает людей на прежний вход. Возвращает, сколько их вернулось.
pub async fn unpair(st: &AppState, move_back: bool, actor: Option<Uuid>) -> AppResult<i64> {
    if st.home.by_env() {
        return Err(by_env());
    }
    let mut tx = st.db.begin().await?;
    let back = if move_back {
        people::back(&mut tx).await?
    } else {
        0
    };
    let gone = sqlx::query_scalar!("DELETE FROM hub RETURNING url")
        .fetch_optional(&mut *tx)
        .await?;
    sqlx::query!("DELETE FROM hub_private")
        .execute(&mut *tx)
        .await?;
    if gone.is_some() || back > 0 {
        audit::record(
            &mut *tx,
            actor,
            audit::HUB_UNPAIRED,
            gone,
            json!({ "movedBack": back }),
        )
        .await?;
    }
    tell(&mut *tx).await?;
    tx.commit().await?;
    st.home.reload(&st.db, &st.config.secret_key).await?;
    Ok(back)
}

/// Подключение сменилось: работающий сервер перечитает его, даже если сменили командой.
pub async fn tell(db: impl sqlx::PgExecutor<'_>) -> Result<(), sqlx::Error> {
    // Функция возвращает void: такой тип макросы sqlx не описывают
    sqlx::query("SELECT pg_notify($1, '')")
        .bind(CHANNEL)
        .execute(db)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_never_leaves_home() {
        for (typed, clean) in [
            ("https://hub.example.com/", "https://hub.example.com"),
            ("hub.example.com", "https://hub.example.com"),
            (
                " https://hub.example.com/admin?x=1 ",
                "https://hub.example.com",
            ),
            ("http://localhost:8300", "http://localhost:8300"),
            ("http://dalyhub:8300", "http://dalyhub:8300"),
            ("http://192.168.1.20:8300", "http://192.168.1.20:8300"),
            ("http://[::1]:8300", "http://[::1]:8300"),
        ] {
            assert_eq!(address(typed).as_deref(), Some(clean), "{typed}");
        }
        for typed in [
            "",
            "http://hub.example.com",
            "http://93.184.216.34",
            "ftp://hub.example.com",
            "https://user:pass@hub.example.com",
            "https://",
        ] {
            assert_eq!(address(typed), None, "{typed}");
        }
    }
}
