//! «Сообщить о проблеме»: человек пишет пару слов, версия и экран добавляются сами. Администратор видит
//! сообщение целиком, разработчикам уходит текст без имён, адресов и названий. Ошибки программы уходят
//! разработчикам сами, если это включил администратор.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

/// Кто прочтёт сообщение.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProblemReaders {
    /// Только администратор сервера.
    Server,
    /// Администратор и, без личного, разработчики DalyWave.
    Developers,
}

names!(ProblemReaders { Server => "server", Developers => "developers" });

/// Шаг перед проблемой.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProblemStep {
    /// Сколько секунд назад.
    pub ago: u32,
    pub kind: ProblemStepKind,
    /// Вид экрана (`player`) или отказ сервера (`GET /api/albums/42 502`; `0` — нет связи). Номера и
    /// названия из адреса сервер убирает.
    pub what: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProblemStepKind {
    Screen,
    Api,
}

/// `POST /api/problems`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewProblem {
    /// До 2000 знаков.
    pub text: String,
    /// Вид экрана, а не адрес: `player`, `album`, `settings`.
    #[serde(default)]
    pub screen: Option<String>,
    /// Версия приложения или сайта.
    #[serde(default)]
    pub app: Option<String>,
    /// Система приложения: `iOS 27.2`. У сайта сервер определяет браузер сам.
    #[serde(default)]
    pub system: Option<String>,
    /// Последние шаги, старые первыми; сервер берёт не больше 30.
    #[serde(default)]
    pub trail: Vec<ProblemStep>,
    /// Снимок экрана в base64 (JPEG, PNG или WebP), если человек его приложил.
    #[serde(default)]
    pub shot: Option<String>,
}

/// `POST /api/errors`: ошибка приложения.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct NewFailure {
    /// Вид ошибки: `TypeError`.
    pub kind: String,
    #[serde(default)]
    pub message: String,
    /// Стек: первой — строка, где упало.
    #[serde(default)]
    pub frames: Vec<FailureFrame>,
    /// Приложение закрылось само.
    #[serde(default)]
    pub crash: bool,
    #[serde(default)]
    pub screen: Option<String>,
    #[serde(default)]
    pub app: Option<String>,
    #[serde(default)]
    pub system: Option<String>,
    #[serde(default)]
    pub trail: Vec<ProblemStep>,
}

/// Строка стека.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FailureFrame {
    /// Адрес в памяти: у Apple вместо имён, их Sentry находит по dSYM.
    #[serde(default)]
    pub address: Option<u64>,
    /// Чей это код: у Apple.
    #[serde(default)]
    pub image: Option<FailureImage>,
    /// Файл сборки (`_nuxt/x.js`) или исходника (`Player.kt`).
    #[serde(default)]
    pub file: Option<String>,
    /// Класс: у Kotlin и C#.
    #[serde(default)]
    pub module: Option<String>,
    #[serde(default)]
    pub function: Option<String>,
    #[serde(default)]
    pub line: Option<u32>,
    #[serde(default)]
    pub column: Option<u32>,
}

/// Загруженный в память файл программы.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FailureImage {
    pub name: String,
    pub uuid: Uuid,
    /// Куда загружен.
    pub base: u64,
}

/// Сообщение в админке.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub id: Uuid,
    pub user_id: Uuid,
    pub user_name: String,
    /// Как написал человек.
    pub text: String,
    /// Что уходит разработчикам.
    pub outgoing: String,
    #[schema(required = true)]
    pub screen: Option<String>,
    pub platform: String,
    pub app: String,
    #[schema(required = true)]
    pub system: Option<String>,
    pub server: String,
    pub trail: Vec<ProblemStep>,
    /// Есть снимок: `GET /api/admin/problems/{id}/shot`.
    pub shot: bool,
    pub created_at: DateTime<Utc>,
    /// Когда ушло разработчикам.
    #[schema(required = true)]
    pub sent_at: Option<DateTime<Utc>>,
    /// Ещё уйдёт само.
    pub waiting: bool,
    #[schema(required = true)]
    pub resolved_at: Option<DateTime<Utc>>,
}

/// `GET /api/admin/problems`: сначала открытые, новые первыми, не больше 200.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProblemList {
    pub items: Vec<Problem>,
    /// Где завести issue руками: `владелец/имя`. `null` — GitHub на сервере выключен.
    #[schema(required = true)]
    pub repository: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProblemsQuery {
    /// И решённые тоже.
    #[serde(default)]
    pub all: bool,
}
