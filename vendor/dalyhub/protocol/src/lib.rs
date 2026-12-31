//! Договоры DalyHub. Всё, о чём Хаб говорит с сервисами и приложениями, описано здесь и нигде больше.
//!
//! - [`bridge`] — Hub Bridge v1: что сервис отдаёт Хабу и о чём сообщает сам;
//! - [`music`] — музыка DalyWave в других сервисах;
//! - [`pair`] — подключение сервиса по коду `PAIR-XXXX-XXXX`;
//! - [`oidc`] — чем вход через Хаб отличается от обычного OpenID Connect;
//! - [`tv`] — вход телевизора по шести цифрам;
//! - [`agent`] — туннель единственного домашнего агента.

pub mod agent;
pub mod bridge;
pub mod music;
pub mod oidc;
pub mod pair;
pub mod tv;

use serde::{Deserialize, Serialize};

/// Что за сервис подключён. Незнакомых сервисов мост не принимает: сторонние приложения подключаются только для входа.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[serde(rename = "dalycinema")]
    Cinema,
    #[serde(rename = "dalywave")]
    Wave,
    #[serde(rename = "dalyphotos")]
    Photos,
    /// Чужое приложение: Хаб только пускает в него
    OidcOnly,
}

impl Kind {
    /// Сервисы экосистемы в том порядке, в каком их показывает Хаб.
    pub const DALY: [Self; 3] = [Self::Cinema, Self::Wave, Self::Photos];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cinema => "dalycinema",
            Self::Wave => "dalywave",
            Self::Photos => "dalyphotos",
            Self::OidcOnly => "oidc_only",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        [Self::Cinema, Self::Wave, Self::Photos, Self::OidcOnly].into_iter().find(|k| k.as_str() == s)
    }
    /// Короткое имя: им же называется первый сервис этого вида в адресах Хаба.
    pub fn slug(self) -> &'static str {
        match self {
            Self::Cinema => "cinema",
            Self::Wave => "wave",
            Self::Photos => "photos",
            Self::OidcOnly => "app",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Cinema => "DalyCinema",
            Self::Wave => "DalyWave",
            Self::Photos => "DalyPhotos",
            Self::OidcOnly => "",
        }
    }
    pub fn accent(self) -> &'static str {
        match self {
            Self::Cinema => "#F7A43A",
            Self::Wave => "#C46BFF",
            Self::Photos => "#2DD4BF",
            Self::OidcOnly => "#C8F031",
        }
    }
    /// Схема ссылок, которыми Хаб открывает приложение.
    pub fn app_scheme(self) -> Option<&'static str> {
        match self {
            Self::Cinema => Some("dalycinema"),
            Self::Wave => Some("dalywave"),
            Self::Photos => Some("dalyphotos"),
            Self::OidcOnly => None,
        }
    }
    pub fn is_daly(self) -> bool {
        self != Self::OidcOnly
    }
}

/// Токены, по началу которых видно, чьи они: так проще заметить утечку и труднее перепутать.
pub mod token {
    /// Вошедшее устройство: приложение или телевизор
    pub const DEVICE: &str = "dhd_";
    /// Мост между Хабом и сервисом, один в обе стороны
    pub const BRIDGE: &str = "dhb_";
    /// Компьютер с домашним агентом
    pub const MACHINE: &str = "dham_";
    /// Секрет клиента OpenID Connect
    pub const CLIENT: &str = "dhs_";
    /// Токен обновления
    pub const REFRESH: &str = "dhr_";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kind_reads_the_way_it_is_written() {
        for k in Kind::DALY.into_iter().chain([Kind::OidcOnly]) {
            assert_eq!(serde_json::to_value(k).unwrap(), k.as_str());
            assert_eq!(Kind::parse(k.as_str()), Some(k));
        }
        assert_eq!(Kind::parse("plex"), None);
    }
}
