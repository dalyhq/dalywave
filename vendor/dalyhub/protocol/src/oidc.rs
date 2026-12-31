//! Вход через Хаб — обычный OpenID Connect: code + PKCE S256, `id_token` ES256. Здесь только то, чем он дополнен.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Без этого scope приложение не видит друзей
pub const FRIENDS: &str = "friends";
/// С ним токен обновляется без человека
pub const OFFLINE: &str = "offline_access";
pub const SCOPES: &[&str] = &["openid", "profile", "email", FRIENDS, OFFLINE];

/// Чем друг занят. У того, кто не в сети или в приватной сессии, — `null`: для друзей это одно и то же.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    /// `cinema`, `wave`, `photos`
    pub service: String,
    pub label: String,
    pub room_url: Option<String>,
}

/// Человек в ответе `/oauth/friends/{sub}`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Person {
    pub sub: Uuid,
    pub name: String,
    pub picture: Option<String>,
    pub since: chrono::DateTime<chrono::Utc>,
    /// Только у друзей
    #[serde(default, skip_serializing_if = "Shown::hidden")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<Presence>))]
    pub presence: Shown,
}

/// Отличает «поля нет» (запрос в друзья) от «друг ничем не занят» (`null`).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Shown {
    #[default]
    Hidden,
    Seen(Option<Presence>),
}
impl Shown {
    fn hidden(&self) -> bool {
        matches!(self, Self::Hidden)
    }
}
impl Serialize for Shown {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Hidden => s.serialize_none(),
            Self::Seen(p) => p.serialize(s),
        }
    }
}
impl<'de> Deserialize<'de> for Shown {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Option::<Presence>::deserialize(d).map(Self::Seen)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Friends {
    pub friends: Vec<Person>,
    pub incoming: Vec<Person>,
    pub outgoing: Vec<Person>,
}
