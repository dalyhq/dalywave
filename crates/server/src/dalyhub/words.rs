//! Подписи для Хаба. Он сам говорит, на каком языке показывает страницу (`lang`), настройки человека здесь ни при чём.

use dalywave_protocol::catalog::RecordType;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    Ru,
    Uk,
    En,
}

/// Части сервера, о здоровье которых знает Хаб.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Piece {
    Database,
    Storage,
    Sound,
    Fetcher,
    Queue,
}

impl Piece {
    pub fn id(self) -> &'static str {
        match self {
            Self::Database => "db",
            Self::Storage => "storage",
            Self::Sound => "ml",
            Self::Fetcher => "fetcher",
            Self::Queue => "worker",
        }
    }
}

/// Диски, на которых лежат данные сервера.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shelf {
    Files,
    Music,
    Backups,
}

impl Lang {
    pub fn parse(tag: Option<&str>) -> Self {
        match tag.unwrap_or_default().get(..2) {
            Some("uk") => Self::Uk,
            Some("en") => Self::En,
            _ => Self::Ru,
        }
    }

    fn pick<'a>(self, ru: &'a str, uk: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Ru => ru,
            Self::Uk => uk,
            Self::En => en,
        }
    }

    /// «1 трек», «3 трека», «18 треков».
    pub fn tracks(self, n: i64) -> String {
        let word = if self == Self::En {
            if n == 1 { "track" } else { "tracks" }
        } else {
            match (n % 10, n % 100) {
                (1, h) if h != 11 => "трек",
                (2..=4, h) if !(12..=14).contains(&h) => self.pick("трека", "треки", ""),
                _ => self.pick("треков", "треків", ""),
            }
        };
        format!("{n} {word}")
    }

    /// «Альбом, 18 треков».
    pub fn line(self, what: &str, tracks: i64) -> String {
        if tracks > 0 {
            format!("{what}, {}", self.tracks(tracks))
        } else {
            what.to_string()
        }
    }

    pub fn record(self, kind: RecordType) -> &'static str {
        match kind {
            RecordType::Album => self.pick("Альбом", "Альбом", "Album"),
            RecordType::Ep => "EP",
            RecordType::Single => self.pick("Сингл", "Сингл", "Single"),
            RecordType::Compile => self.pick("Сборник", "Збірка", "Compilation"),
        }
    }

    pub fn soundtrack(self) -> &'static str {
        self.pick("Саундтрек", "Саундтрек", "Soundtrack")
    }

    pub fn playlist(self) -> &'static str {
        self.pick("Плейлист", "Плейлист", "Playlist")
    }

    pub fn wave(self) -> &'static str {
        self.pick("Моя волна", "Моя хвиля", "My Wave")
    }

    pub fn wave_line(self) -> &'static str {
        self.pick(
            "Музыка под вас, без конца",
            "Музика для вас, без кінця",
            "Music for you, endlessly",
        )
    }

    pub fn quoted(self, title: &str) -> String {
        match self {
            Self::En => format!("“{title}”"),
            _ => format!("«{title}»"),
        }
    }

    pub fn together(self, host: &str) -> String {
        format!(
            "{host} — {}",
            self.pick("слушать вместе", "слухати разом", "listen together")
        )
    }

    pub fn plays(self, title: Option<&str>) -> String {
        match title {
            Some(t) => format!(
                "{} {}",
                self.pick("играет", "грає", "playing"),
                self.quoted(t)
            ),
            None => self.pick("на паузе", "на паузі", "paused").to_string(),
        }
    }

    pub fn new_release(self, artist: &str, title: &str) -> String {
        format!(
            "{}: {artist} — {}",
            self.pick("Новый релиз", "Новий реліз", "New release"),
            self.quoted(title)
        )
    }

    pub fn piece(self, p: Piece) -> &'static str {
        match p {
            Piece::Database => self.pick("База", "База", "Database"),
            Piece::Storage => self.pick("Хранилище", "Сховище", "Storage"),
            Piece::Sound => self.pick("Анализ звука", "Аналіз звуку", "Sound analysis"),
            Piece::Fetcher => self.pick("Загрузчик", "Завантажувач", "Downloader"),
            Piece::Queue => self.pick("Очередь задач", "Черга завдань", "Job queue"),
        }
    }

    pub fn silent(self) -> &'static str {
        self.pick("не отвечает", "не відповідає", "not responding")
    }

    pub fn stalled(self) -> &'static str {
        self.pick("задачи стоят", "завдання стоять", "jobs are stuck")
    }

    pub fn shelf(self, s: Shelf) -> &'static str {
        match s {
            Shelf::Files => self.pick("Файлы DalyWave", "Файли DalyWave", "DalyWave files"),
            Shelf::Music => self.pick("Медиатека", "Медіатека", "Music library"),
            Shelf::Backups => self.pick("Резервные копии", "Резервні копії", "Backups"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_tracks_in_every_language() {
        for (n, ru, uk, en) in [
            (1, "1 трек", "1 трек", "1 track"),
            (3, "3 трека", "3 треки", "3 tracks"),
            (11, "11 треков", "11 треків", "11 tracks"),
            (18, "18 треков", "18 треків", "18 tracks"),
            (22, "22 трека", "22 треки", "22 tracks"),
            (112, "112 треков", "112 треків", "112 tracks"),
        ] {
            assert_eq!(Lang::Ru.tracks(n), ru);
            assert_eq!(Lang::Uk.tracks(n), uk);
            assert_eq!(Lang::En.tracks(n), en);
        }
    }

    #[test]
    fn unknown_language_is_russian() {
        assert_eq!(Lang::parse(Some("uk")), Lang::Uk);
        assert_eq!(Lang::parse(Some("en-US")), Lang::En);
        assert_eq!(Lang::parse(Some("щ")), Lang::Ru);
        assert_eq!(Lang::parse(None), Lang::Ru);
    }
}
