//! Вход: браузер открывает само приложение, ядро готовит адрес, сверяет возврат и меняет код на токен
//! устройства (PKCE S256). Verifier ядра не покидает. Профиль лежит в `sessions.json` прежнего
//! приложения — экраны открываются и без сети.

use std::{collections::BTreeMap, path::PathBuf, sync::Mutex};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use dalywave_protocol::auth::AppToken;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::Url;
use uuid::Uuid;

use crate::{
    config::Config,
    error::{AppError, AppResult},
    lock,
    net::Net,
};

/// Кто вошёл на этом сервере.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub server_url: String,
    /// `User` сервера; `null`, если профиль не сохранился.
    pub user: Value,
    /// `Device` сервера.
    pub device: Value,
}

struct Pending {
    server: String,
    state: String,
    verifier: String,
}

pub struct Auth {
    path: PathBuf,
    pending: Mutex<Option<Pending>>,
}

fn random_token() -> AppResult<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(AppError::internal)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// Сравнение за постоянное время: хеши выравнивают длину.
fn same_secret(a: &str, b: &str) -> bool {
    let (x, y) = (Sha256::digest(a.as_bytes()), Sha256::digest(b.as_bytes()));
    x.iter()
        .zip(y.iter())
        .fold(0u8, |acc, (p, q)| acc | (p ^ q))
        == 0
}

impl Auth {
    pub fn new(cfg: &Config) -> Self {
        Self {
            path: cfg.data_dir.join("sessions.json"),
            pending: Mutex::new(None),
        }
    }

    fn all(&self) -> BTreeMap<String, Session> {
        std::fs::read(&self.path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, s: &Session) {
        let mut all = self.all();
        all.insert(s.server_url.clone(), s.clone());
        crate::settings::write_json(&self.path, &all);
    }

    fn remove(&self, server: &str) {
        let mut all = self.all();
        if all.remove(server).is_some() {
            crate::settings::write_json(&self.path, &all);
        }
    }

    /// Сохранённый вход; `None` — токена нет.
    pub fn session(&self, net: &Net, server: &str) -> Option<Session> {
        net.token(server)?;
        Some(self.all().remove(server).unwrap_or(Session {
            server_url: server.into(),
            user: Value::Null,
            device: Value::Null,
        }))
    }

    /// id устройства этого входа: набор волны и закреплённое — его.
    pub fn device_id(&self, server: &str) -> Option<Uuid> {
        self.all()
            .get(server)?
            .device
            .get("id")?
            .as_str()?
            .parse()
            .ok()
    }

    /// Кто вошёл: база устройства хранит медиатеку одного человека.
    pub fn user_id(&self, server: &str) -> Option<String> {
        Some(self.all().get(server)?.user.get("id")?.as_str()?.into())
    }

    /// Адрес входа для браузера. `redirect` — куда вернуться (`dalywave://auth`). Новый вход заменяет
    /// незаконченный.
    pub fn begin(
        &self,
        cfg: &Config,
        server: &str,
        redirect: &str,
        demo: bool,
    ) -> AppResult<String> {
        let (verifier, state) = (random_token()?, random_token()?);
        let mut url =
            Url::parse(&format!("{server}/api/auth/app/start")).map_err(AppError::internal)?;
        url.query_pairs_mut()
            .append_pair("redirect_uri", redirect)
            .append_pair("code_challenge", &challenge(&verifier))
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state)
            .append_pair("device_name", &cfg.device_name)
            .append_pair("platform", cfg.platform.as_str());
        if demo {
            url.query_pairs_mut().append_pair("demo", "1");
        }
        *lock(&self.pending) = Some(Pending {
            server: server.into(),
            state,
            verifier,
        });
        Ok(url.into())
    }

    pub fn cancel(&self) {
        *lock(&self.pending) = None;
    }

    /// Возврат из браузера. `Ok(None)` — чужой или лишний возврат: незаконченный вход ждёт свой.
    pub async fn complete(&self, cfg: &Config, net: &Net, url: &str) -> AppResult<Option<Session>> {
        let url = Url::parse(url).map_err(AppError::invalid)?;
        let q: BTreeMap<String, String> = url.query_pairs().into_owned().collect();
        let Some(p) = lock(&self.pending)
            .take_if(|p| q.get("state").is_some_and(|s| same_secret(s, &p.state)))
        else {
            log::warn!("sign-in callback ignored: no sign-in with this state");
            return Ok(None);
        };
        if let Some(code) = q.get("error") {
            let code = match code.as_str() {
                "cancelled" | "access_denied" => "cancelled",
                other => other,
            };
            let text = q.get("error_description").cloned().unwrap_or_default();
            return Err(AppError::new(403, code, text));
        }
        let Some(code) = q.get("code") else {
            return Err(AppError::invalid("в возврате нет кода"));
        };
        let body = json!({ "code": code, "codeVerifier": p.verifier, "appVersion": cfg.version });
        let (_, reply) = net
            .send(
                &p.server,
                reqwest::Method::POST,
                "/api/auth/app/token",
                Some(&body),
            )
            .await?;
        let token: AppToken = serde_json::from_slice(&reply)?;
        net.save_token(&p.server, &token.token)?;
        let session = Session {
            server_url: p.server,
            user: serde_json::to_value(token.user)?,
            device: serde_json::to_value(token.device)?,
        };
        self.save(&session);
        Ok(Some(session))
    }

    /// Выйти: отозвать сессию (если сервер доступен) и стереть токен.
    pub async fn logout(&self, net: &Net, server: &str) -> AppResult<()> {
        if net.token(server).is_some() {
            let revoke = net.send(server, reqwest::Method::POST, "/api/auth/logout", None);
            match tokio::time::timeout(std::time::Duration::from_secs(5), revoke).await {
                Ok(Ok(_)) => log::info!("device session revoked"),
                Ok(Err(e)) => log::warn!("could not revoke the session: {e}"),
                Err(_) => log::warn!("could not revoke the session: timeout"),
            }
        }
        net.delete_token(server)?;
        self.remove(server);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::MemorySecrets, settings::test_config};

    #[test]
    fn pkce_matches_rfc_7636_example() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[tokio::test]
    async fn foreign_callback_does_not_end_the_sign_in() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = test_config(dir.path());
        let auth = Auth::new(&cfg);
        let net = Net::new("test", std::sync::Arc::new(MemorySecrets::default()));
        let start = auth
            .begin(&cfg, "https://wave.example", "dalywave://auth", false)
            .unwrap();
        let q: BTreeMap<_, _> = Url::parse(&start)
            .unwrap()
            .query_pairs()
            .into_owned()
            .collect();
        assert_eq!(q["platform"], "ios");
        assert_eq!(q["code_challenge_method"], "S256");
        let foreign = auth
            .complete(&cfg, &net, "dalywave://auth?code=x&state=чужой")
            .await;
        assert!(foreign.unwrap().is_none());
        let state = &q["state"];
        let e = auth
            .complete(
                &cfg,
                &net,
                &format!("dalywave://auth?error=access_denied&state={state}"),
            )
            .await
            .unwrap_err();
        assert_eq!(e.code, "cancelled");
        let again = auth
            .complete(&cfg, &net, &format!("dalywave://auth?code=x&state={state}"))
            .await;
        assert!(again.unwrap().is_none(), "вход уже закончен");
    }
}
