//! Вход телевизора: шесть цифр один раз — и он вошёл во все сервисы дома, к которым у человека есть доступ.
//!
//! Это RFC 8628 с двумя дополнениями. Телевизор придумывает `code_verifier` и отдаёт в `POST /oauth/device` его
//! `code_challenge`. Когда человек подтвердил вход, `POST /oauth/token` вместе с токеном устройства `dhd_…` возвращает
//! `services`: для каждого сервиса — одноразовый код авторизации. Телевизор относит код и `code_verifier` на сервер этого
//! сервиса, а тот меняет его в Хабе своим `client_secret`, как при обычном входе, с `redirect_uri` = [`REDIRECT`].
//! Коды новых и пропущенных сервисов телевизор берёт потом сам: `POST /api/devices/codes`.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::Kind;

pub const GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// Возвращаться телевизору некуда, поэтому вместо адреса возврата — это имя
pub const REDIRECT: &str = "urn:dalyhub:device";
pub const TTL_SECS: i64 = 600;
/// Как часто телевизор спрашивает, подтвердили ли вход
pub const INTERVAL_SECS: i64 = 3;

/// Ответ `POST /oauth/device`; имена полей — из RFC 8628.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Started {
    pub device_code: String,
    /// Шесть цифр
    pub user_code: String,
    pub verification_uri: String,
    pub verification_uri_complete: String,
    pub expires_in: i64,
    pub interval: i64,
}

/// Код авторизации для одного сервиса.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ServiceCode {
    pub service_id: Uuid,
    pub kind: Kind,
    pub name: String,
    pub url: String,
    pub client_id: String,
    pub code: String,
    pub expires_in: i64,
}
