//! Названия миксов, которые собирает сервер («Микс дня 1», «Открытия недели»…), хранятся по-русски. В
//! приложении на другом языке они показываются на его языке: микс узнаём по `generator`, перевод — из
//! словаря приложения (`mix.*` в `Config::strings`). Чужие и свои плейлисты не трогаем.

use std::collections::HashMap;

use serde_json::Value;

pub struct Mixes<'a>(pub &'a HashMap<String, String>);

/// Сочетания волны, которые сервер засевает новому человеку: узнаём по значку и названию —
/// переименованные человеком не трогаем.
const PRESETS: [(&str, &str, &str); 3] = [
    ("laptop", "Работа", "work"),
    ("car", "Дорога", "road"),
    ("moon-stars", "Ночь", "night"),
];

impl Mixes<'_> {
    fn text(&self, key: &str) -> Option<&str> {
        self.0.get(&format!("mix.{key}")).map(String::as_str)
    }

    fn title(&self, generator: &str, title: &str) -> Option<String> {
        if generator == "daily_mix" {
            let n = title.strip_prefix("Микс дня ")?;
            n.parse::<u32>().ok()?;
            return Some(self.text("dailyMix")?.replace("{n}", n));
        }
        let russian = title.chars().any(|c| ('а'..='я').contains(&c) || c == 'ё');
        russian
            .then(|| self.text(&format!("title.{generator}")))?
            .map(String::from)
    }

    fn description(&self, generator: &str, text: &str) -> Option<String> {
        let fixed = match (generator, text) {
            ("on_repeat", "Что вы слушаете чаще всего прямо сейчас")
            | ("repeat_rewind", "Когда-то крутились без остановки") => {
                Some(generator)
            }
            _ => None,
        };
        if let Some(k) = fixed {
            return self.text(&format!("description.{k}")).map(String::from);
        }
        for (end, tail, alone) in [
            ("и другие новые для тебя", "andMoreNew", "newToYou"),
            ("и другие", "andMore", "variousArtists"),
        ] {
            let Some(names) = text.strip_suffix(end) else {
                continue;
            };
            return match names.trim_end() {
                "" => self.text(&format!("alone.{alone}")).map(String::from),
                names => Some(format!("{names} {}", self.text(&format!("tail.{tail}"))?)),
            };
        }
        None
    }

    /// Обойти ответ сервера и перевести всё, что узнали.
    pub fn translate(&self, v: &mut Value, depth: u8) {
        if depth > 8 {
            return;
        }
        match v {
            Value::Array(items) => {
                for i in items {
                    self.translate(i, depth + 1);
                }
            }
            Value::Object(o) => {
                let get = |k: &str| o.get(k).and_then(Value::as_str).map(String::from);
                let mut new = vec![];
                if get("kind").as_deref() == Some("mix")
                    && let (Some(g), Some(t)) = (get("generator"), get("title"))
                {
                    new.push(("title", self.title(&g, &t)));
                    let d = get("description").and_then(|d| self.description(&g, &d));
                    new.push(("description", d));
                }
                if o.get("settings").is_some_and(Value::is_object)
                    && let (Some(name), Some(icon)) = (get("name"), get("icon"))
                    && let Some(p) = PRESETS.iter().find(|p| p.0 == icon && p.1 == name)
                {
                    let text = self.text(&format!("preset.{}", p.2));
                    new.push(("name", text.map(String::from)));
                }
                for (k, text) in new {
                    if let Some(text) = text {
                        o.insert(k.into(), Value::String(text));
                    }
                }
                for i in o.values_mut() {
                    self.translate(i, depth + 1);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn server_mixes_speak_the_language_of_the_app() {
        let strings = [
            ("mix.dailyMix", "Daily Mix {n}"),
            ("mix.title.on_repeat", "On Repeat"),
            ("mix.description.on_repeat", "What you play most right now"),
            ("mix.tail.andMore", "and more"),
            ("mix.alone.variousArtists", "Various artists"),
            ("mix.preset.road", "Road"),
        ];
        let strings = strings.map(|(k, v)| (k.to_string(), v.to_string())).into();
        let mut v = json!([
            { "kind": "mix", "generator": "daily_mix", "title": "Микс дня 2", "description": "A, B и другие" },
            { "kind": "mix", "generator": "daily_mix", "title": "Микс дня 3", "description": "и другие" },
            { "kind": "mix", "generator": "on_repeat", "title": "На повторе",
              "description": "Что вы слушаете чаще всего прямо сейчас" },
            { "kind": "user", "generator": null, "title": "Микс дня 2" },
            { "name": "Дорога", "icon": "car", "settings": {} },
            { "name": "Дорога домой", "icon": "car", "settings": {} },
        ]);
        Mixes(&strings).translate(&mut v, 0);
        assert_eq!(v[0]["title"], "Daily Mix 2");
        assert_eq!(v[0]["description"], "A, B and more");
        assert_eq!(v[1]["description"], "Various artists");
        assert_eq!(v[2]["title"], "On Repeat");
        assert_eq!(v[2]["description"], "What you play most right now");
        assert_eq!(v[3]["title"], "Микс дня 2");
        assert_eq!(v[4]["name"], "Road");
        assert_eq!(v[5]["name"], "Дорога домой");
    }
}
