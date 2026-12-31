//! Подключение готового сервиса. Администратор берёт в Хабе код `PAIR-XXXX-XXXX` и вводит его в сервисе, сервис
//! один раз обращается в `POST /api/services/pair` и получает всё, что ему нужно для входа, друзей и моста.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bridge::Manifest;

pub const PATH: &str = "/api/services/pair";
/// Букв и цифр, которые легко перепутать, в кодах нет
pub const ALPHABET: &[u8; 30] = b"23456789ABCDEFGHJKMNPQRSTVWXYZ";
pub const TTL_SECS: i64 = 600;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub code: String,
    pub manifest: Manifest,
    /// Адреса возврата после входа, все на `manifest.publicUrl`. Пусто — Хаб возьмёт обычные для этого сервиса
    #[serde(default)]
    pub redirect_uris: Vec<String>,
    /// Адрес самого сервиса для Хаба, если он не тот, что у людей: соседний контейнер, домашняя сеть. Пусто — остаётся прежний
    #[serde(default)]
    pub internal_url: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub service_id: Uuid,
    /// Как назвал свой дом хозяин
    pub hub_name: String,
    pub hub_url: String,
    pub oidc_issuer: String,
    pub oidc_client_id: String,
    pub oidc_client_secret: String,
    pub friends_endpoint: String,
    pub bridge_token: String,
}

/// Приводит введённое к виду `PAIR-XXXX-XXXX`: люди пишут без черты, строчными и с пробелами.
pub fn normalize(code: &str) -> Option<String> {
    let plain: String = code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
    // «PAIR» само состоит из тех же букв: убираем его, только если длина говорит, что это начало кода
    let body = if plain.len() == 12 { plain.strip_prefix("PAIR")? } else { &plain };
    (body.len() == 8 && body.bytes().all(|b| ALPHABET.contains(&b))).then(|| format!("PAIR-{}-{}", &body[..4], &body[4..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_read_the_way_people_type_it() {
        for typed in ["PAIR-7KQM-4X9T", "pair 7kqm 4x9t", "7kqm4x9t", " 7KQM-4X9T "] {
            assert_eq!(normalize(typed).as_deref(), Some("PAIR-7KQM-4X9T"), "{typed}");
        }
        for wrong in ["", "PAIR-7KQM", "PAIR-7KQM-4X9O", "PAIR-7KQM-4X9T-1"] {
            assert_eq!(normalize(wrong), None, "{wrong}");
        }
    }
}
