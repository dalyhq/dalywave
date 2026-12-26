//! FCM HTTP v1 — уведомления приложению на Android.
//!
//! Авторизация OAuth 2.0 по сервисному аккаунту Firebase (`DALYWAVE_FCM_SERVICE_ACCOUNT`):
//! JWT RS256 с приватным ключом PKCS#8 подписывается через `ring`, обменивается на access token
//! (`oauth2.googleapis.com/token`) и кешируется почти до конца срока жизни.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::Utc;
use ring::{
    rand::SystemRandom,
    signature::{RSA_PKCS1_SHA256, RsaKeyPair},
};
use serde::Deserialize;
use serde_json::json;
use tokio::sync::Mutex;

use super::push::{Delivery, Message, Target};
use crate::{config::FcmConfig, crypto::b64};

const FCM_SCOPE: &str = "https://www.googleapis.com/auth/firebase.messaging";
const DEFAULT_TOKEN_TTL: u64 = 3600;
const REFRESH_EARLY: Duration = Duration::from_secs(300);

pub struct Fcm {
    http: reqwest::Client,
    signing: Arc<RsaKeyPair>,
    rng: SystemRandom,
    config: FcmConfig,
    token: Mutex<Option<(String, Instant)>>,
}

#[derive(Deserialize)]
struct OAuthToken {
    access_token: String,
    #[serde(default)]
    expires_in: Option<u64>,
}

#[derive(Deserialize)]
struct ErrorEnvelope {
    #[serde(default)]
    error: Option<FcmErrorBody>,
}

#[derive(Deserialize)]
struct FcmErrorBody {
    #[serde(default)]
    status: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    details: Vec<FcmErrorDetail>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FcmErrorDetail {
    #[serde(default)]
    error_code: String,
}

fn decode_pkcs8_pem(pem: &str) -> anyhow::Result<Vec<u8>> {
    let normalized = pem.replace("\\n", "\n");
    let body = normalized
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("-----BEGIN ") && !l.starts_with("-----END "))
        .collect::<String>();
    anyhow::ensure!(!body.is_empty(), "empty PKCS#8 PEM private key");
    STANDARD
        .decode(body)
        .map_err(|e| anyhow::anyhow!("invalid base64 in PKCS#8 PEM key: {e}"))
}

impl Fcm {
    pub fn new(config: &FcmConfig, http: reqwest::Client) -> anyhow::Result<Self> {
        let der = decode_pkcs8_pem(&config.private_key_pem)?;
        let signing = RsaKeyPair::from_pkcs8(&der)
            .map_err(|e| anyhow::anyhow!("FCM key is not a valid PKCS#8 RSA key: {e}"))?;
        Ok(Self {
            http,
            signing: Arc::new(signing),
            rng: SystemRandom::new(),
            config: config.clone(),
            token: Mutex::new(None),
        })
    }

    /// Подписанный JWT (RS256) для обмена на OAuth 2.0 Bearer токен Google.
    fn assertion(&self, now: i64) -> anyhow::Result<String> {
        let header = b64(json!({ "alg": "RS256", "typ": "JWT" }).to_string());
        let claims = b64(json!({
            "iss": self.config.client_email,
            "scope": FCM_SCOPE,
            "aud": self.config.token_uri,
            "iat": now,
            "exp": now + 3600,
        })
        .to_string());
        let input = format!("{header}.{claims}");
        let mut sig = vec![0u8; self.signing.public().modulus_len()];
        self.signing
            .sign(&RSA_PKCS1_SHA256, &self.rng, input.as_bytes(), &mut sig)
            .map_err(|_| anyhow::anyhow!("failed to sign FCM JWT assertion"))?;
        Ok(format!("{input}.{}", b64(sig)))
    }

    async fn bearer(&self) -> Result<String, Delivery> {
        let mut cached = self.token.lock().await;
        if let Some((token, expires_at)) = cached.as_ref()
            && Instant::now() < *expires_at
        {
            return Ok(token.clone());
        }
        let assertion = self
            .assertion(Utc::now().timestamp())
            .map_err(|e| Delivery::Failed(format!("FCM JWT: {e}")))?;
        let form_body = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer")
            .append_pair("assertion", &assertion)
            .finish();
        let res = self
            .http
            .post(&self.config.token_uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(form_body)
            .send()
            .await
            .map_err(|e| Delivery::Retry(format!("Google OAuth2 недоступен: {e}")))?;
        let status = res.status();
        if !status.is_success() {
            let text: String = res
                .text()
                .await
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect();
            return Err(if status.as_u16() == 429 || status.is_server_error() {
                Delivery::Retry(format!("Google OAuth2 {status}: {text}"))
            } else {
                Delivery::Failed(format!("Google OAuth2 {status}: {text}"))
            });
        }
        let body = res
            .json::<OAuthToken>()
            .await
            .map_err(|e| Delivery::Retry(format!("ответ Google OAuth2: {e}")))?;
        let ttl = Duration::from_secs(body.expires_in.unwrap_or(DEFAULT_TOKEN_TTL));
        let deadline = Instant::now()
            + ttl
                .saturating_sub(REFRESH_EARLY)
                .max(Duration::from_secs(60));
        *cached = Some((body.access_token.clone(), deadline));
        Ok(body.access_token)
    }

    async fn forget_bearer(&self) {
        *self.token.lock().await = None;
    }

    /// Полезная нагрузка FCM v1: уведомление, данные с глубокой ссылкой `dalywave://…` и канал Android.
    pub fn payload(device_token: &str, message: &Message) -> serde_json::Value {
        json!({
            "message": {
                "token": device_token,
                "notification": {
                    "title": message.title,
                    "body": message.body,
                },
                "data": {
                    "id": message.id.to_string(),
                    "kind": message.kind.as_str(),
                    "link": message.app_link(),
                    "unread": message.unread.to_string(),
                },
                "android": {
                    "priority": "high",
                    "collapse_key": message.id.to_string(),
                    "notification": {
                        "channel_id": "dalywave_notifications",
                        "click_action": "DALYWAVE_NOTIFICATION_CLICK",
                    }
                }
            }
        })
    }

    pub async fn send(&self, target: &Target<'_>, message: &Message) -> Delivery {
        if target.token.trim().is_empty() {
            return Delivery::Gone("пустой токен FCM".into());
        }
        let bearer = match self.bearer().await {
            Ok(t) => t,
            Err(d) => return d,
        };
        let url = format!(
            "{}/v1/projects/{}/messages:send",
            self.config.api_base.trim_end_matches('/'),
            self.config.project_id
        );
        let res = self
            .http
            .post(&url)
            .bearer_auth(bearer)
            .json(&Self::payload(target.token, message))
            .send()
            .await;
        let res = match res {
            Ok(r) => r,
            Err(e) => return Delivery::Retry(format!("FCM недоступен: {e}")),
        };
        let status = res.status();
        if status.is_success() {
            return Delivery::Sent;
        }
        let text: String = res
            .text()
            .await
            .unwrap_or_default()
            .chars()
            .take(500)
            .collect();
        classify_error(status, &text, || async { self.forget_bearer().await }).await
    }
}

async fn classify_error<F, Fut>(status: reqwest::StatusCode, text: &str, forget: F) -> Delivery
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let parsed = serde_json::from_str::<ErrorEnvelope>(text)
        .ok()
        .and_then(|e| e.error);
    let error_code = parsed
        .as_ref()
        .and_then(|e| e.details.iter().find(|d| !d.error_code.is_empty()))
        .map(|d| d.error_code.as_str())
        .unwrap_or("");
    let fcm_status = parsed.as_ref().map(|e| e.status.as_str()).unwrap_or("");
    let msg = parsed
        .as_ref()
        .map(|e| e.message.as_str())
        .filter(|m| !m.is_empty())
        .unwrap_or(text);
    let summary = if error_code.is_empty() {
        format!("FCM {status}: {msg}")
    } else {
        format!("FCM {status} ({error_code}): {msg}")
    };

    if status.as_u16() == 401 {
        forget().await;
        return Delivery::Retry(summary);
    }
    if status.as_u16() == 404 || error_code == "UNREGISTERED" || fcm_status == "NOT_FOUND" {
        return Delivery::Gone(summary);
    }
    if status.as_u16() == 429
        || status.is_server_error()
        || matches!(error_code, "UNAVAILABLE" | "INTERNAL" | "QUOTA_EXCEEDED")
    {
        return Delivery::Retry(summary);
    }
    Delivery::Failed(summary)
}

#[cfg(test)]
mod tests {
    use dalywave_protocol::notifications::NotificationKind;
    use uuid::Uuid;

    use super::*;

    /// RSA-2048 PKCS#8 ключ только для unit-тестов.
    const TEST_KEY: &str = "-----BEGIN PRIVATE KEY-----
MIIEvAIBADANBgkqhkiG9w0BAQEFAASCBKYwggSiAgEAAoIBAQDEMJEwmVofE2ux
ZZxIbOGS57/FZYYz3QlgDNU/4Wo+p8I/NuX4c7h/gvpIX3UgdnUTeBn/cixBkwDG
I/nhH3s6iK+ZNwmUuN4V2YrxQi31xKL709qXakueK9Z0XjcG7dAvBOr/Zz2c42cE
TzCcUsKzK2ZG59fPucEuk4X8yqyrcndPvLxOBa7UwJAnArftG0WKvpV6w9gjnqM7
n/ajlEhja+cKJjeDNfjBr4bgRnH0rtqN89gv7spK8cx52rMY9zwow76U7yzajoZv
LbvqayR4Ndb8YvgaP7JwrldP6pPnSWVJi2wSCv+uUpEbt9+DDMlaSvwZkgWcb7hY
XYL17XCBAgMBAAECggEAF+vwGCPquDVPAU9pce9MxfPaD0Ckz3gZJ4wJCIP8x2z/
I2QXQGcjzPB0ghSZnH61Ic2YJeyO9uPsyTwjwM5s4SM/fggW8/pioflnlqlCH2B9
mwUm9yVv2PZxbLj8Lq0aoFESMlgtTA7yRbU+MSFqOhyFmQm15883fe1g/gTcbv8M
SdCByj8Wj+yNtEF2POmmlDt1N0xS5/lB6ELvwBqnNl/j1opEn6Lxfnmgw1EU7hpP
QVw+8naW6C7VzH+JxvNCvlHIixbtctGuFNOKa/9WjWxiv+W1A8kVHaN/P0h2U9yb
GwgLzYVr9f0+EfE94C2/T5vqNxm+A+v3RY554+RU0QKBgQDuTtUhMWEX4gqeVxlG
SrnkkiIQWG3ssN1IPHjLBE2uw1SpxqYUnsJDHd56puJgjrQu7K8uEYY2cE2QcZTk
hHAtR9U4DlR1E8oHDGMOKYwPuZQsHdS7+vsGTvP6UoSrkXj1xpKgfrVCJrt3nhoD
wyKFdZWZRzbCy+EHxALHvF4bXQKBgQDSwUFymB0dh/aCVTVisYl436+pyoohxZhi
msoCW8NOZ2I6l0V5GrwjisrjouP63wDwIjJ9gHxU+YAhZlHX+66yTtSc2+a436//
avDjx+1Rx+yHt30xym8G9n3iArF+OLIRBFQabhoS5Hz9ATXwdqkm/Eei3HsyfLAI
eDwfY8a7dQKBgBzv6aVsL5QM2Kk9fk4wyL3emNBPTJnPKC+bWDeewCgWg/NRsd0T
IhewStGt7hM3gN2p0+POMPPvUxvVDvVot45oCJYT92F4E7IjaOvRU7adHEb3IFvr
MAwmDi45Uu7abUu63xcqC6yKs3zk79fBHDIEgzPnl9izlRGyVXwXfX3pAoGAR+Yy
Q7vtQuPdjz0uh0r2EUyOiyhT042rnQgdnoxbpuXSNxbgVp5uTNnOubYafL2TfljM
TNCGmh68PajAhySPxrjqA9FpduypCEQdhjfwmJPR98L7bP8YvZFeBLrSfrMs3G1T
m+iv8H4Ovemp0y1IK8qpTcBWLzUmgN0z9al+ZPkCgYBxcJQRiCMpCBSB7Oj/acmV
gRyLyCN7/VM9M7CPrI7aD1hmy2LT0mESitZThVZOyMBfaHX7YBUQNWijdt6hq62d
pcBrBrk0K4M1ukCnimDVyKh2/l6LFWQXzjl58drzWvLmoS22klV3LyOrggtXeQh7
N0328FX8elLXj6Fu1PKoyQ==
-----END PRIVATE KEY-----";

    fn fcm() -> Fcm {
        let cfg = FcmConfig {
            project_id: "dalywave-test".into(),
            client_email: "fcm@dalywave-test.iam.gserviceaccount.com".into(),
            private_key_pem: TEST_KEY.into(),
            token_uri: "http://127.0.0.1:9/token".into(),
            api_base: "http://127.0.0.1:9".into(),
        };
        Fcm::new(&cfg, reqwest::Client::new()).unwrap()
    }

    #[test]
    fn jwt_assertion_and_payload_shape() {
        let f = fcm();
        let jwt = f.assertion(1_700_000_000).unwrap();
        let parts: Vec<&str> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);
        let header: serde_json::Value =
            serde_json::from_slice(&crate::crypto::b64_decode(parts[0]).unwrap()).unwrap();
        assert_eq!(header["alg"], "RS256");
        let claims: serde_json::Value =
            serde_json::from_slice(&crate::crypto::b64_decode(parts[1]).unwrap()).unwrap();
        assert_eq!(claims["iss"], "fcm@dalywave-test.iam.gserviceaccount.com");
        assert_eq!(claims["scope"], FCM_SCOPE);

        let msg = Message {
            id: Uuid::nil(),
            kind: NotificationKind::Release,
            title: "Новый релиз".into(),
            body: "Альбом вышел".into(),
            link: "/album/123".into(),
            image: None,
            unread: 2,
        };
        let p = Fcm::payload("TokEn_MixedCase:123", &msg);
        assert_eq!(p["message"]["token"], "TokEn_MixedCase:123");
        assert_eq!(p["message"]["data"]["link"], "dalywave://album/123");
        assert_eq!(p["message"]["android"]["priority"], "high");
    }

    #[tokio::test]
    async fn error_mapping_handles_unregistered_and_retryable() {
        let unregistered = r#"{"error":{"code":404,"status":"NOT_FOUND","details":[{"errorCode":"UNREGISTERED"}]}}"#;
        let d = classify_error(reqwest::StatusCode::NOT_FOUND, unregistered, || async {}).await;
        assert!(matches!(d, Delivery::Gone(_)), "{d:?}");

        let quota = r#"{"error":{"code":429,"status":"RESOURCE_EXHAUSTED","details":[{"errorCode":"QUOTA_EXCEEDED"}]}}"#;
        let d = classify_error(reqwest::StatusCode::TOO_MANY_REQUESTS, quota, || async {}).await;
        assert!(matches!(d, Delivery::Retry(_)), "{d:?}");

        let bad = r#"{"error":{"code":400,"status":"INVALID_ARGUMENT","message":"bad token"}}"#;
        let d = classify_error(reqwest::StatusCode::BAD_REQUEST, bad, || async {}).await;
        assert!(matches!(d, Delivery::Failed(_)), "{d:?}");
    }

    #[test]
    fn rejects_invalid_pem() {
        let mut cfg = fcm().config;
        cfg.private_key_pem = "garbage".into();
        assert!(Fcm::new(&cfg, reqwest::Client::new()).is_err());
    }
}
