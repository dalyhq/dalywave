//! Сообщения о проблемах: что уходит разработчикам и как.
//!
//! Ключей с правами на сервере нет: чужих установок много, и достал бы их любой. Очищенный текст сервер шлёт прямо
//! в Sentry (User Feedback), посредника нет. Адрес проекта открытый и позволяет только присылать, поэтому лежит
//! в коде, а `DALYWAVE_PROBLEMS_DSN` его меняет или выключает отправку. Не отправляем — сообщение остаётся администратору.
//! Ошибки программы идут той же дорогой, но без таблицы и повторов.

use std::{sync::LazyLock, time::Duration};

use chrono::{DateTime, Utc};
use dalywave_protocol::{
    auth::Role,
    problems::{NewFailure, ProblemReaders, ProblemStep, ProblemStepKind},
};
use regex::{Captures, Regex};
use serde_json::{Value, json};
use sqlx::{PgPool, types::Json};
use uuid::Uuid;

use crate::state::AppState;

const EVERY: Duration = Duration::from_secs(5 * 60);
const WAIT: Duration = Duration::from_secs(20);
/// Дальше повторять незачем: повторы идут всё реже, последний — через неделю с лишним
const TRIES: i32 = 12;
/// Короткие названия из нескольких слов бывают просто словами: «Не могу», «На телефоне»
const LONG_TITLE: usize = 12;
/// Приложения и устройства: артисты с такими именами есть, но в сообщении это не они
const KEEP: &[&str] = &[
    "DalyWave",
    "Android",
    "Apple",
    "Bluetooth",
    "Chrome",
    "Deezer",
    "Discord",
    "Firefox",
    "Google",
    "Linux",
    "Mac",
    "Safari",
    "Siri",
    "Telegram",
    "Windows",
    "YouTube",
];

/// Пометки по-английски: их читают в issue, а не на экране.
static RULES: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
    [
        // Секреты: ключи в параметрах, токены самого сервера и заголовки входа
        (r"(?i)\b(?:bearer|basic)\s+[\w.~+/=-]{8,}", "[secret]"),
        (r#"(?i)\b[\w-]*(?:password|token|secret|api_?key|cookie|authorization)[\w-]*["']?\s*[:=]\s*["']?[^\s"',;}&]+"#, "[secret]"),
        (r"\bdw[a-z]_[\w-]+", "[secret]"),
        (r"[\w.+-]+@[\w-]+(?:\.[\w-]+)+", "[email]"),
        (r"(?i)\b[a-z][a-z0-9+.-]*://\S+", "[address]"),
        // Файл раньше пути: название в имени файла бывает с пробелами
        (r"(?i)[^\s/\\]+\.(?:mp3|flac|m4a|aac|ogg|opus|wav|aiff?|wma|m3u8?|mp4|webm|zip|csv)\b", "[file]"),
        (r"(?:[A-Za-z]:)?(?:[/\\][^\s/\\]+){2,}[/\\]?", "[path]"),
        (r"\b\d{1,3}(?:\.\d{1,3}){3}(?::\d+)?\b", "[address]"),
        (r"(?i)\b(?:[0-9a-f]{1,4}:){3,7}[0-9a-f]{1,4}\b|\b(?:[0-9a-f]{1,4}:){1,6}:[0-9a-f:]*", "[address]"),
        (r"(?i)\b(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)+(?:[a-z]{2,24})(?::\d+)?\b", "[address]"),
        (r"(?i)\blocalhost(?::\d+)?\b", "[address]"),
        (r"\+\d[\d\s()-]{8,}\d", "[phone]"),
        (r"(^|\s)@\w{3,}", "$1[name]"),
    ]
    .into_iter()
    .filter_map(|(r, to)| Some((Regex::new(r).ok()?, to)))
    .collect()
});
static LONG_WORD: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"[A-Za-z0-9_-]{24,}").ok());

/// Как искать слово в тексте.
enum Find {
    /// Целиком, без учёта регистра.
    Any,
    /// Только в кавычках: само по себе это обычное слово.
    Quoted,
    /// С большой буквы не в начале предложения: «не играет Кино», но не «Кино не играет».
    Proper,
}

fn drop_word(text: &str, word: &str, find: &Find, to: &str) -> String {
    let w = regex::escape(word.trim());
    let rule = match find {
        Find::Any => format!(r"(?i)(^|[^\p{{L}}\p{{N}}]){w}($|[^\p{{L}}\p{{N}}])"),
        Find::Quoted => format!(r#"(?i)([«"“„]){w}([»"”“])"#),
        Find::Proper => {
            format!(r#"([\p{{L}}\p{{N}}\]),;:»”"] +[(«"“„]?){w}($|[^\p{{L}}\p{{N}}])"#)
        }
    };
    let Ok(r) = Regex::new(&rule) else {
        return text.into();
    };
    let to = format!("${{1}}{to}${{2}}");
    // Соседние совпадения делят один пробел: второй проход берёт оставшееся
    let once = r.replace_all(text, to.as_str()).into_owned();
    r.replace_all(&once, to.as_str()).into_owned()
}

/// Имя в падежах: «у Веры», «с Марком». Только с большой буквы, иначе заденет обычные слова.
fn drop_cases(text: &str, name: &str) -> String {
    let stem = name
        .trim()
        .trim_end_matches(['а', 'я', 'й', 'ь', 'о', 'е', 'и', 'ы']);
    let cyrillic = stem.chars().all(|c| matches!(c, 'А'..='я' | 'Ё' | 'ё'));
    if !cyrillic || stem.chars().count() < 3 || !stem.starts_with(char::is_uppercase) {
        return text.into();
    }
    match Regex::new(&format!(r"(^|[^\p{{L}}\p{{N}}]){stem}\p{{L}}{{0,3}}")) {
        Ok(r) => r.replace_all(text, "${1}[name]").into_owned(),
        Err(_) => text.into(),
    }
}

/// Текст без секретов, адресов, путей, людей и музыки.
fn strip(text: &str, people: &[String], artists: &[String], titles: &[String]) -> String {
    let mut out = text.to_string();
    // Адрес и имя файла содержат и название трека: сперва целое, потом части
    for (rule, to) in RULES.iter() {
        out = rule.replace_all(&out, *to).into_owned();
    }
    if let Some(r) = &*LONG_WORD {
        let secret = |w: &str| {
            w.contains(|c: char| c.is_ascii_digit())
                && w.contains(|c: char| c.is_ascii_alphabetic())
        };
        out = r
            .replace_all(&out, |c: &Captures| {
                if secret(&c[0]) {
                    "[secret]".into()
                } else {
                    c[0].to_string()
                }
            })
            .into_owned();
    }
    let artists = artists.iter().map(|a| (a.trim(), 0, "[artist]"));
    let titles = titles.iter().map(|t| (t.trim(), LONG_TITLE, "[title]"));
    let mut music: Vec<_> = artists
        .chain(titles)
        .filter(|(w, ..)| !w.is_empty() && !KEEP.contains(w))
        .collect();
    music.sort_by_key(|(w, ..)| std::cmp::Reverse(w.len()));
    for (word, long, to) in music {
        if word.contains(' ') && word.chars().count() >= long {
            out = drop_word(&out, word, &Find::Any, to);
            continue;
        }
        out = drop_word(&out, word, &Find::Quoted, to);
        if word.starts_with(char::is_uppercase) && word.chars().count() >= 3 {
            out = drop_word(&out, word, &Find::Proper, to);
        }
    }
    // Полное имя раньше его частей, иначе от него останется фамилия
    let mut people: Vec<&String> = people
        .iter()
        .filter(|p| p.trim().chars().count() >= 3)
        .collect();
    people.sort_by_key(|p| std::cmp::Reverse(p.len()));
    for p in people {
        out = drop_cases(&drop_word(&out, p, &Find::Any, "[name]"), p);
    }
    out
}

/// То же с людьми, медиатекой и плейлистами этого сервера.
pub async fn outgoing(db: &PgPool, text: &str) -> sqlx::Result<String> {
    // Имена — все: в тексте они стоят в падежах, поиском по подстроке их не найти
    let people = sqlx::query_scalar!(
        r#"SELECT DISTINCT n AS "n!" FROM users u,
             LATERAL unnest(string_to_array(u.name, ' ') || ARRAY[u.name, u.username]) n
           WHERE n <> ''"#
    )
    .fetch_all(db)
    .await?;
    let artists = sqlx::query_scalar!(
        "SELECT DISTINCT name FROM artists WHERE name <> '' AND strpos(lower($1), lower(name)) > 0",
        text
    )
    .fetch_all(db)
    .await?;
    let titles = sqlx::query_scalar!(
        r#"SELECT title AS "title!" FROM tracks WHERE title <> '' AND strpos(lower($1), lower(title)) > 0
           UNION SELECT title FROM albums WHERE title <> '' AND strpos(lower($1), lower(title)) > 0
           UNION SELECT title FROM playlists WHERE title <> '' AND strpos(lower($1), lower(title)) > 0"#,
        text
    )
    .fetch_all(db)
    .await?;
    Ok(strip(text, &people, &artists, &titles))
}

/// Кто прочтёт сообщение этого человека. Демо открыто всему интернету — оттуда не принимаем.
pub async fn readers(
    st: &AppState,
    roles: &[Role],
    demo: bool,
) -> Result<Option<ProblemReaders>, sqlx::Error> {
    if demo || roles.is_empty() {
        return Ok(None);
    }
    Ok(Some(if leaves(st).await? {
        ProblemReaders::Developers
    } else {
        ProblemReaders::Server
    }))
}

/// Есть куда отправлять, и администратор это не выключил.
pub async fn leaves(st: &AppState) -> Result<bool, sqlx::Error> {
    Ok(st.config.problems.is_some()
        && sqlx::query_scalar!("SELECT problems_to_developers FROM server_settings WHERE id")
            .fetch_one(&st.db)
            .await?)
}

/// Ошибки программы этого человека уходят разработчикам. Своё `shareProblems` проверяют приложение и приём.
pub async fn errors(st: &AppState, roles: &[Role], demo: bool) -> Result<bool, sqlx::Error> {
    Ok(!demo
        && !roles.is_empty()
        && st.config.problems.is_some()
        && sqlx::query_scalar!("SELECT errors_to_developers FROM server_settings WHERE id")
            .fetch_one(&st.db)
            .await?)
}

const STEPS: usize = 30;

/// Только вид экрана и адрес запроса без номеров и слов из поиска: по шагам не видно, что человек слушал.
pub fn steps(raw: Vec<ProblemStep>) -> Vec<ProblemStep> {
    let shape = |s: &str| {
        !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_lowercase() || c == '-')
    };
    let request = |s: &str| {
        let mut parts = s.split(' ');
        let (method, path, status) = (parts.next()?, parts.next()?, parts.next()?);
        let status: u16 = status.parse().ok()?;
        if !matches!(method, "GET" | "POST" | "PUT" | "PATCH" | "DELETE") || path.len() > 200 {
            return None;
        }
        let path: Vec<_> = path
            .split(['?', '#'])
            .next()?
            .split('/')
            .map(|p| if p.is_empty() || shape(p) { p } else { "{id}" })
            .collect();
        Some(format!("{method} {} {status}", path.join("/")))
    };
    let skip = raw.len().saturating_sub(STEPS);
    raw.into_iter()
        .skip(skip)
        .filter_map(|s| {
            let what = match s.kind {
                ProblemStepKind::Screen => Some(s.what).filter(|w| shape(w)),
                ProblemStepKind::Api => request(&s.what),
            }?;
            Some(ProblemStep {
                what,
                ago: s.ago.min(3600),
                kind: s.kind,
            })
        })
        .collect()
}

/// Где случилось.
pub struct Place {
    pub screen: Option<String>,
    pub platform: String,
    pub app: String,
    pub system: Option<String>,
    pub trail: Vec<ProblemStep>,
}

#[derive(Debug)]
struct Parcel {
    id: Uuid,
    text: String,
    screen: Option<String>,
    platform: String,
    app: String,
    system: Option<String>,
    server: String,
    at: DateTime<Utc>,
    trail: Vec<ProblemStep>,
    shot: Option<Vec<u8>>,
}

/// Проект Sentry, куда уходят сообщения. Ключ в адресе открытый: по нему можно только прислать, а не прочитать.
#[derive(Clone, Debug)]
pub struct Dsn {
    envelope: String,
    key: String,
}

impl Dsn {
    pub fn parse(dsn: &str) -> anyhow::Result<Self> {
        let wrong = || anyhow::anyhow!("a Sentry DSN looks like https://key@o1.ingest.sentry.io/2");
        let u = url::Url::parse(dsn.trim()).map_err(|_| wrong())?;
        let (before, project) = u
            .path()
            .trim_end_matches('/')
            .rsplit_once('/')
            .ok_or_else(wrong)?;
        let digits = !project.is_empty() && project.chars().all(|c| c.is_ascii_digit());
        if !matches!(u.scheme(), "http" | "https") || u.username().is_empty() || !digits {
            return Err(wrong());
        }
        let host = u.host_str().ok_or_else(wrong)?;
        let port = u.port().map(|p| format!(":{p}")).unwrap_or_default();
        Ok(Self {
            envelope: format!(
                "{}://{host}{port}{before}/api/{project}/envelope/",
                u.scheme()
            ),
            key: u.username().to_string(),
        })
    }
}

const SERVER: &str = env!("CARGO_PKG_VERSION");

/// Номер версии без номера сборки: `0.2.0 (7)` → `0.2.0`.
fn version(app: &str) -> &str {
    app.split([' ', '(']).next().unwrap_or(app)
}

/// Релиз — версия приложения у человека, а не сервера: по нему видно, что приложение старое.
fn release(app: &str) -> String {
    format!("dalywave@{}", version(app))
}

/// Чей это сервер: случайный номер — всегда, адрес — только если администратор разрешил.
struct Home {
    id: Uuid,
    url: Option<String>,
}

async fn home(st: &AppState) -> Result<Home, sqlx::Error> {
    let row =
        sqlx::query!("SELECT installation, address_to_developers FROM server_settings WHERE id")
            .fetch_one(&st.db)
            .await?;
    Ok(Home {
        id: row.installation,
        url: row
            .address_to_developers
            .then(|| origin(&st.config.public_url))
            .flatten(),
    })
}

/// Без пути, имени и пароля: в адресе прокси они бывают.
fn origin(url: &str) -> Option<String> {
    let o = url::Url::parse(url).ok()?.origin();
    o.is_tuple().then(|| o.ascii_serialization())
}

fn tags(
    screen: Option<&str>,
    platform: &str,
    app: &str,
    system: Option<&str>,
    server: &str,
    home: &Home,
) -> Value {
    let id = home.id.to_string();
    [
        ("screen", screen),
        ("client", Some(platform)),
        ("client.version", Some(app)),
        ("system", system),
        ("server.version", Some(server)),
        ("server.id", Some(id.as_str())),
        ("server.url", home.url.as_deref()),
    ]
    .into_iter()
    .filter_map(|(k, v)| Some((k.to_string(), v?.into())))
    .collect::<serde_json::Map<_, _>>()
    .into()
}

fn crumbs(trail: &[ProblemStep], at: DateTime<Utc>) -> Value {
    let list: Vec<_> = trail
        .iter()
        .map(|s| {
            let bad = s.kind == ProblemStepKind::Api;
            json!({
                "timestamp": at.timestamp() - i64::from(s.ago),
                "category": if bad { "api" } else { "navigation" },
                "level": if bad { "error" } else { "info" },
                "message": s.what,
            })
        })
        .collect();
    json!({ "values": list })
}

/// Шаги словами: у отзыва Sentry не показывает хлебных крошек.
fn story(trail: &[ProblemStep]) -> String {
    let lines: Vec<_> = trail
        .iter()
        .map(|s| format!("-{}s {}", s.ago, s.what))
        .collect();
    lines.join("\n")
}

/// Без этого Sentry по адресу сервера дописывает город. Одного `infer_ip` мало: он убирает только сам адрес.
fn nobody() -> Value {
    json!({ "geo": {} })
}

fn sdk(server: &str) -> Value {
    json!({ "name": "dalywave", "version": server, "settings": { "infer_ip": "never" } })
}

/// Отзыв в формате Sentry. Человека здесь нет, адрес сервера — только с согласия администратора; по `event_id` видно, что это повтор.
fn envelope(p: &Parcel, home: &Home) -> Vec<u8> {
    let id = p.id.simple().to_string();
    let event = json!({
        "event_id": id,
        "platform": "other",
        "level": "info",
        "release": release(&p.app),
        "timestamp": p.at.timestamp(),
        "contexts": {
            "feedback": { "message": p.text, "source": "dalywave" },
            "steps": { "before": story(&p.trail) },
        },
        "tags": tags(p.screen.as_deref(), &p.platform, &p.app, p.system.as_deref(), &p.server, home),
        "breadcrumbs": crumbs(&p.trail, p.at),
        "user": nobody(),
        "sdk": sdk(&p.server),
    });
    let mut out = format!(
        "{}\n{}\n{event}\n",
        json!({ "event_id": id }),
        json!({ "type": "feedback" })
    )
    .into_bytes();
    if let Some(shot) = &p.shot {
        let about = json!({
            "type": "attachment",
            "length": shot.len(),
            "filename": "screenshot.jpg",
            "content_type": "image/jpeg",
        });
        out.extend_from_slice(format!("{about}\n").as_bytes());
        out.extend_from_slice(shot);
        out.push(b'\n');
    }
    out
}

/// Слово из кода: имя функции, файла, класса. Адреса и названия такими не бывают.
fn code(s: Option<String>) -> Option<String> {
    s.filter(|s| {
        !s.is_empty()
            && s.len() <= 200
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || "._$/<>-`+[] ".contains(c))
    })
}

const FRAMES: usize = 100;

/// Номер таблицы имён R8: у каждой версии Android она своя. Тот же считает `apps/shell/scripts/sentry.sh`.
fn mapping(app: &str) -> Uuid {
    let name = format!("dalywave-android-{}", version(app));
    Uuid::new_v5(&Uuid::NAMESPACE_DNS, name.as_bytes())
}

/// Ошибка в формате Sentry: `message` уже очищен.
fn failure_event(f: NewFailure, message: &str, p: &Place, home: &Home) -> Value {
    let kind = match p.platform.as_str() {
        "web" => "javascript",
        "android" => "java",
        "windows" => "csharp",
        "ios" | "ipados" | "macos" | "tvos" | "watchos" => "cocoa",
        _ => "other",
    };
    let mut images: Vec<Value> = vec![];
    if kind == "java" {
        images.push(json!({ "type": "proguard", "uuid": mapping(&p.app) }));
    }
    for i in f
        .frames
        .iter()
        .take(FRAMES)
        .filter_map(|x| x.image.as_ref())
    {
        let image = json!({
            "type": "macho",
            "debug_id": i.uuid,
            "code_file": code(Some(i.name.clone())),
            "image_addr": format!("{:#x}", i.base),
        });
        if !images.contains(&image) {
            images.push(image);
        }
    }
    let mut frames: Vec<_> = f
        .frames
        .into_iter()
        .take(FRAMES)
        .map(|x| {
            let file = code(x.file).map(|n| match kind {
                "javascript" => format!("app:///{}", n.trim_start_matches('/')),
                _ => n,
            });
            let module = code(x.module);
            let package = x.image.and_then(|i| code(Some(i.name)));
            let ours = |s: &Option<String>| s.as_deref().is_some_and(|s| s.starts_with("DalyWave"));
            let own = match kind {
                // DalyWave, DalyWaveTV, DalyWaveWatch и расширения
                "cocoa" => Some(ours(&package)),
                "csharp" => Some(ours(&module)),
                // Имена сжаты: свой ли код, Sentry решит сам, когда их вернёт
                "java" => None,
                _ => Some(true),
            };
            json!({
                "instruction_addr": x.address.map(|a| format!("{a:#x}")),
                "package": package,
                "filename": file,
                "abs_path": file,
                "module": module,
                "function": code(x.function),
                "lineno": x.line,
                "colno": x.column,
                "in_app": own,
            })
        })
        .collect();
    // Sentry ждёт место падения последним
    frames.reverse();
    let now = Utc::now();
    json!({
        "event_id": Uuid::now_v7().simple().to_string(),
        "timestamp": now.timestamp(),
        "platform": kind,
        "level": if f.crash { "fatal" } else { "error" },
        "debug_meta": { "images": images },
        "release": release(&p.app),
        "exception": { "values": [{
            "type": code(Some(f.kind)).unwrap_or_else(|| "Error".into()),
            "value": message,
            "mechanism": { "type": "app", "handled": !f.crash },
            "stacktrace": (!frames.is_empty()).then(|| json!({ "frames": frames })),
        }] },
        "tags": tags(p.screen.as_deref(), &p.platform, &p.app, p.system.as_deref(), SERVER, home),
        "breadcrumbs": crumbs(&p.trail, now),
        "user": nobody(),
        "sdk": sdk(SERVER),
    })
}

/// Ошибка уходит один раз и без очереди: пропала — придёт следующая такая же.
pub async fn failure(st: &AppState, dsn: &Dsn, f: NewFailure, place: Place) -> anyhow::Result<()> {
    let short: String = f.message.chars().take(500).collect();
    let message = outgoing(&st.db, &short).await?;
    let event = failure_event(f, &message, &place, &home(st).await?);
    let body = format!(
        "{}\n{}\n{event}\n",
        json!({ "event_id": event["event_id"] }),
        json!({ "type": "event" })
    );
    let (status, _) = post(st, dsn, body.into_bytes())
        .await
        .map_err(reqwest::Error::without_url)?;
    anyhow::ensure!((200..300).contains(&status), "sentry said {status}");
    Ok(())
}

/// Ответ 200 ещё не значит «принято»: об исчерпанном лимите Sentry говорит заголовком.
fn limited(limits: Option<&str>) -> bool {
    limits
        .unwrap_or_default()
        .split(',')
        .filter(|l| !l.trim().is_empty())
        .any(|l| {
            let kinds = l.split(':').nth(1).unwrap_or_default();
            kinds.is_empty() || kinds.split(';').any(|k| k == "feedback")
        })
}

/// Что ответил Sentry на одно сообщение: код и упёрлись ли в лимит.
async fn post(st: &AppState, dsn: &Dsn, body: Vec<u8>) -> reqwest::Result<(u16, bool)> {
    let auth = format!(
        "Sentry sentry_version=7, sentry_client=dalywave/{SERVER}, sentry_key={}",
        dsn.key
    );
    let r = st
        .http
        .post(&dsn.envelope)
        .timeout(WAIT)
        .header("Content-Type", "application/x-sentry-envelope")
        .header("X-Sentry-Auth", auth)
        .body(body)
        .send()
        .await?;
    let limits = r
        .headers()
        .get("x-sentry-rate-limits")
        .and_then(|v| v.to_str().ok());
    Ok((r.status().as_u16(), limited(limits)))
}

/// Отправляет всё, чему пора.
pub async fn send(st: &AppState) -> anyhow::Result<()> {
    let Some(dsn) = &st.config.problems else {
        return Ok(());
    };
    loop {
        // Отправку выключили — ждавшее не уйдёт и тогда, когда её включат снова
        sqlx::query!(
            "UPDATE problems SET send_at = NULL
             WHERE send_at IS NOT NULL
               AND (EXISTS (SELECT 1 FROM server_settings WHERE id AND NOT problems_to_developers)
                    OR user_id IN (SELECT user_id FROM user_settings WHERE NOT share_problems))"
        )
        .execute(&st.db)
        .await?;
        // Следующую попытку назначаем до отправки: оборвётся сервер — сообщение не застрянет и не уйдёт дважды разом
        let next = sqlx::query!(
            r#"UPDATE problems SET tries = tries + 1,
                 send_at = CASE WHEN tries + 1 < $1 THEN now() + make_interval(mins => 5 * (1 << tries)) END
             WHERE id = (SELECT id FROM problems WHERE send_at <= now() ORDER BY send_at LIMIT 1 FOR UPDATE SKIP LOCKED)
             RETURNING id, outgoing, screen, platform, app, system, server, created_at,
                 trail AS "trail: Json<Vec<ProblemStep>>", shot"#,
            TRIES
        )
        .fetch_optional(&st.db)
        .await?;
        let Some(p) = next else { return Ok(()) };
        let id = p.id;
        let parcel = Parcel {
            id,
            text: p.outgoing,
            screen: p.screen,
            platform: p.platform,
            app: p.app,
            system: p.system,
            server: p.server,
            at: p.created_at,
            trail: p.trail.0,
            shot: p.shot,
        };
        match post(st, dsn, envelope(&parcel, &home(st).await?)).await {
            Ok((200..=299, false)) => {
                sqlx::query!(
                    "UPDATE problems SET sent_at = now(), send_at = NULL WHERE id = $1",
                    id
                )
                .execute(&st.db)
                .await?;
            }
            // Sentry понял и отказал: повтор ничего не изменит
            Ok((s @ 400..=499, _)) if ![408, 425, 429].contains(&s) => {
                tracing::warn!(status = s, "problem report refused");
                sqlx::query!("UPDATE problems SET send_at = NULL WHERE id = $1", id)
                    .execute(&st.db)
                    .await?;
            }
            Ok((s, _)) => {
                tracing::warn!(status = s, "problem report delayed");
                return Ok(());
            }
            Err(e) => {
                tracing::warn!(error = %e.without_url(), "problem report delayed");
                return Ok(());
            }
        }
    }
}

/// Повторы того, что не ушло сразу.
pub fn spawn(st: AppState) {
    if st.config.problems.is_none() {
        return;
    }
    tokio::spawn(async move {
        loop {
            if let Err(e) = send(&st).await {
                tracing::warn!(error = %e, "send problem reports");
            }
            tokio::time::sleep(EVERY).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(text: &str) -> String {
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        strip(
            text,
            &list(&["Вера", "Марк Осипов", "Марк", "vera_k"]),
            &list(&["Ночной Трамвай", "Маяк", "Windows"]),
            &list(&[
                "Письма из Северного порта",
                "Не могу",
                "Звук",
                "Glass Harbour Lights",
            ]),
        )
    }

    #[test]
    fn personal_things_stay_home() {
        for (text, want) in [
            ("Пишите на vera.k+tv@example.com", "Пишите на [email]"),
            (
                "Не открывается https://music.example.org/track/42?token=abc",
                "Не открывается [address]",
            ),
            (
                "Сервер music.example.org:8400 молчит",
                "Сервер [address] молчит",
            ),
            (
                "Дома 192.168.1.20:8400 и localhost:3400",
                "Дома [address] и [address]",
            ),
            (
                "Ссылка dwo_AbC123 не работает",
                "Ссылка [secret] не работает",
            ),
            ("Ключ 9f8e7d6c5b4a39281706f5e4d3c2b1a0", "Ключ [secret]"),
            ("Файл /music/new/x.flac не играет", "Файл [path] не играет"),
            ("Файл Mayak.flac не играет", "Файл [file] не играет"),
            ("У ночной трамвай нет обложки", "У [artist] нет обложки"),
            (
                "Не играет Маяк, а «звук» пропал",
                "Не играет [artist], а «[title]» пропал",
            ),
            ("В glass harbour lights нет текста", "В [title] нет текста"),
            (
                "Слушали с Марком у Веры, vera_k не слышит",
                "Слушали с [name] у [name], [name] не слышит",
            ),
            ("Марк Осипов и Вера", "[name] и [name]"),
            ("Позвоните +49 170 0000000", "Позвоните [phone]"),
        ] {
            assert_eq!(clean(text), want);
        }
    }

    #[test]
    fn the_problem_itself_survives() {
        for text in [
            "Звук отстаёт на 2.5 секунды, версия 0.2.0",
            "Не могу включить волну на Windows",
            "Я не могу открыть очередь, звук есть",
            "После 00:41 музыка замирает.Потом идёт",
        ] {
            assert_eq!(clean(text), text);
        }
    }

    #[test]
    fn dsn_gives_the_envelope_address() {
        let d = Dsn::parse("https://abc@o1.ingest.de.sentry.io/42").unwrap();
        assert_eq!(
            (d.envelope.as_str(), d.key.as_str()),
            ("https://o1.ingest.de.sentry.io/api/42/envelope/", "abc")
        );
        let own = Dsn::parse("http://abc@127.0.0.1:9000/sentry/7").unwrap();
        assert_eq!(own.envelope, "http://127.0.0.1:9000/sentry/api/7/envelope/");
        for bad in [
            "",
            "https://o1.ingest.sentry.io/42",
            "https://abc@o1.ingest.sentry.io/",
            "ftp://abc@example.com/1",
        ] {
            assert!(Dsn::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_limit_is_not_a_delivery() {
        assert!(!limited(None) && !limited(Some("60:error;transaction:organization")));
        assert!(
            limited(Some("60:error:key, 60:feedback:organization"))
                && limited(Some("60::organization"))
        );
    }

    #[test]
    fn steps_say_nothing_about_music() {
        let step = |kind, what: &str| ProblemStep {
            ago: 5,
            kind,
            what: what.into(),
        };
        let got = steps(vec![
            step(ProblemStepKind::Screen, "player"),
            step(ProblemStepKind::Screen, "Письма из Северного порта"),
            step(ProblemStepKind::Api, "GET /api/albums/42?name=Маяк 502"),
            step(ProblemStepKind::Api, "GET /api/friends/Вера 404"),
            step(ProblemStepKind::Api, "что-то ещё"),
        ]);
        let got: Vec<_> = got.iter().map(|s| s.what.as_str()).collect();
        assert_eq!(
            got,
            [
                "player",
                "GET /api/albums/{id} 502",
                "GET /api/friends/{id} 404"
            ]
        );
    }

    fn place(platform: &str, app: &str) -> Place {
        Place {
            screen: Some("player".into()),
            platform: platform.into(),
            app: app.into(),
            system: None,
            trail: vec![],
        }
    }

    fn event(f: Value, platform: &str) -> Value {
        failure_event(
            serde_json::from_value(f).unwrap(),
            "",
            &place(platform, "0.1.9 (7)"),
            &Home {
                id: Uuid::nil(),
                url: None,
            },
        )
    }

    #[test]
    fn the_address_goes_without_its_secrets() {
        let url = origin("https://user:secret@music.example.org:8443/wave?x=1");
        assert_eq!(url.as_deref(), Some("https://music.example.org:8443"));
        let of = |url| {
            let id = Uuid::nil();
            tags(None, "web", "0.1.9", None, SERVER, &Home { id, url })
        };
        assert_eq!(of(None)["server.id"], Uuid::nil().to_string());
        assert!(of(None).get("server.url").is_none());
        assert_eq!(of(url)["server.url"], "https://music.example.org:8443");
    }

    #[test]
    fn a_failure_keeps_the_app_version_and_the_place() {
        let e = event(
            json!({ "kind": "TypeError", "frames": [
                { "file": "_nuxt/a.js", "function": "play", "line": 1, "column": 42 },
                { "file": "https://music.example.org/x.js?q=1", "function": "Ночной Трамвай" },
            ] }),
            "web",
        );
        assert_eq!(e["release"], "dalywave@0.1.9");
        assert_eq!(e["tags"]["server.version"], SERVER);
        let frames = &e["exception"]["values"][0]["stacktrace"]["frames"];
        assert_eq!(frames[1]["filename"], "app:///_nuxt/a.js");
        assert_eq!(frames[1]["colno"], 42);
        assert_eq!(e["user"], json!({ "geo": {} }));
        let text = e.to_string();
        assert!(!text.contains("example") && !text.contains("Трамвай"));
    }

    #[test]
    fn an_apple_crash_has_addresses_and_their_images() {
        let own = json!({ "name": "DalyWaveTV", "uuid": "0a1b2c3d-0000-4000-8000-000000000001", "base": 4096 });
        let other = json!({ "name": "SwiftUI", "uuid": "0a1b2c3d-0000-4000-8000-000000000002", "base": 8192 });
        let e = event(
            json!({ "kind": "SIGTRAP", "crash": true, "frames": [
                { "address": 4660, "image": own }, { "address": 4700, "image": own }, { "address": 9000, "image": other },
            ] }),
            "tvos",
        );
        let frames = &e["exception"]["values"][0]["stacktrace"]["frames"];
        assert_eq!(frames[2]["instruction_addr"], "0x1234");
        assert_eq!(
            (&frames[2]["in_app"], &frames[0]["in_app"]),
            (&json!(true), &json!(false))
        );
        assert_eq!(e["debug_meta"]["images"].as_array().unwrap().len(), 2);
        assert_eq!(
            (&e["level"], &e["platform"]),
            (&json!("fatal"), &json!("cocoa"))
        );
    }

    #[test]
    fn android_and_windows_tell_their_own_code() {
        let frames = json!({ "kind": "Crash", "frames": [
            { "module": "DalyWave.Ui.Player", "function": "Play" }, { "module": "System.String", "function": "Join" },
        ] });
        let e = event(frames.clone(), "windows");
        let got = &e["exception"]["values"][0]["stacktrace"]["frames"];
        assert_eq!(
            (&got[1]["in_app"], &got[0]["in_app"]),
            (&json!(true), &json!(false))
        );
        let e = event(frames, "android");
        // uuid5(NAMESPACE_DNS, "dalywave-android-0.1.9")
        assert_eq!(
            e["debug_meta"]["images"][0]["uuid"],
            "b6b5db30-e6a5-593b-a93d-77450142bd1f"
        );
        assert!(e["exception"]["values"][0]["stacktrace"]["frames"][0]["in_app"].is_null());
    }
}
