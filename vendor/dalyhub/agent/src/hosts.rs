//! К каким адресам источнику можно: `example.org`, `*.example.org`, `example.org:8080`.

use url::Url;

fn split(rule: &str) -> (&str, Option<u16>) {
    // У адреса IPv6 двоеточия внутри скобок
    match rule.rsplit_once(':').filter(|(_, p)| !p.contains(']')) {
        Some((host, port)) => (host, port.parse().ok()),
        None => (rule, None),
    }
}
fn named(rule: &str, host: &str) -> bool {
    match rule.strip_prefix("*.") {
        Some(base) => host.strip_suffix(base).is_some_and(|sub| sub.len() > 1 && sub.ends_with('.')),
        None => rule == host,
    }
}

/// Пустой список — любой адрес. Без порта в правиле — только обычные 80 и 443: другой порт — другая служба.
pub fn allowed(rules: &[String], url: &Url) -> bool {
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else { return false };
    rules.is_empty()
        || rules.iter().any(|r| {
            let (rule, own) = split(r);
            named(rule, host) && own.map_or(matches!(port, 80 | 443), |p| p == port)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_hosts() {
        let rules: Vec<String> = ["films.example", "*.cdn.example", "home.example:8080", "127.0.0.1:9"].map(String::from).into();
        let ok = |u: &str| allowed(&rules, &u.parse().unwrap());
        for u in
            ["https://films.example/x", "http://FILMS.example/", "https://a.b.cdn.example/", "http://home.example:8080/", "http://127.1:9/"]
        {
            assert!(ok(u), "{u}");
        }
        for u in [
            "https://films.example.evil.example/",
            "https://www.films.example/",
            "https://cdn.example/",
            "https://evilcdn.example/",
            "https://films.example:8443/",
            "https://home.example/",
            "https://films.example@evil.example/",
        ] {
            assert!(!ok(u), "{u}");
        }
        assert!(allowed(&[], &"https://any.example:8443/".parse().unwrap()));
    }
}
