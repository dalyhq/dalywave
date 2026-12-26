//! Загрузчик музыки на этом компьютере — программа `dalywave-fetcher` (договор:
//! services/fetcher/SIDECAR.md).
//!
//! Приложение запущено (оно живёт в строке меню или в трее) — загрузчик берёт задания у сервера
//! и качает со своего адреса; приложение закрыто — не качает ничего. Включён по умолчанию и
//! работает, пока вход выполнен. Токен `dwk_…` приложение заводит себе само
//! (`POST /api/admin/downloaders` с токеном устройства — только администратору) и хранит в
//! связке ключей. Состояние уходит экранам событием `downloader.state`.
//!
//! Всем управляет одна задача-надзиратель: решает, должен ли загрузчик работать, запускает его,
//! читает события (stdout — строки JSON, stderr — тот же текстовый лог, что в файле),
//! перезапускает после сбоя с растущей паузой и останавливает: `{"cmd":"stop"}`, до 15 с на
//! возврат задания серверу, затем убивает всю группу процессов.

use std::{
    collections::VecDeque,
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{Notify, watch};

use crate::{
    Config, Core, Error, Result, blocking, device_token,
    keys::Tokens,
    lock, now_ms,
    process::{self, Output},
};

/// Начало имени загрузчика в админке: «Mac MacBook Pro», «PC DESKTOP-7GH2K1L»
const MACHINE: &str = if cfg!(target_os = "macos") {
    "Mac"
} else {
    "PC"
};
/// Сколько ждать загрузчик после `stop`: возврат задания серверу занимает до 10 с (SIDECAR.md)
const STOP_TIMEOUT: Duration = Duration::from_secs(15);
/// Сколько ждать конца процессов после SIGKILL
const KILL_GRACE: Duration = Duration::from_secs(2);
/// Проработал столько — следующая пауза перед перезапуском снова короткая
const STABLE_RUN: Duration = Duration::from_secs(120);
/// Паузы перед перезапуском после сбоя, секунды
const BACKOFF: [u64; 8] = [2, 5, 10, 20, 40, 80, 160, 300];
/// Имя загрузчика на сервере — до 60 символов
const NAME_MAX: usize = 60;
/// Последние строки stderr — в журнал приложения, если загрузчик упал
const STDERR_TAIL: usize = 20;

/// Поля `settings.json`
const ENABLED: &str = "downloaderEnabled";
const PAUSED: &str = "downloaderPaused";

/// Что сейчас с загрузчиком с точки зрения приложения. Пока процесс работает (`running`),
/// подробности — в последнем `status` самого загрузчика.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Выключен в настройках или в трее
    Disabled,
    /// Вход в приложение не выполнен
    SignedOut,
    /// Токен загрузчика заводит только администратор
    Forbidden,
    /// Заводим токен загрузчика на сервере
    Provisioning,
    /// Процесс запущен, своего состояния ещё не прислал
    Starting,
    /// Работает: подробности — в `status`
    Running,
    /// Останавливается: выключили, вышли, сменили сервер, выход из приложения
    Stopping,
    /// Упал или сервер не выдал токен — новая попытка в `retryAtMs`
    Restarting,
    /// Сервер не принял токен (его отозвали) — нужен новый: `downloader.recreateToken`
    TokenRejected,
    /// Программы загрузчика не нашлись или не запускаются
    Broken,
}

/// Почему загрузчик не работает: `code` — для текста на экране, `message` — по-русски, для журнала.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub code: String,
    pub message: String,
}

impl Problem {
    fn new(code: &str, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }
}

/// Всё о загрузчике для экранов — событие `downloader.state` и ответ вызовов.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Включён ли («Скачивать на этом Mac»)
    pub enabled: bool,
    /// Пауза, которую оставил пользователь
    pub paused: bool,
    pub phase: Phase,
    /// Последнее событие `status` загрузчика как есть (SIDECAR.md, «Протокол»); только пока он работает
    pub status: Option<Value>,
    pub server: String,
    pub worker_name: String,
    pub log_file: String,
    /// Версия загрузчика и yt-dlp из `hello`
    pub version: Option<String>,
    pub yt_dlp: Option<String>,
    pub error: Option<Problem>,
    /// `restarting`: когда следующая попытка (мс от 1970 года)
    pub retry_at_ms: Option<u64>,
    /// `phase` и `status` одним словом — для меню в строке меню и трее
    pub summary: Summary,
    /// Пауза имеет смысл: загрузчик включён и не сломан
    pub can_pause: bool,
}

/// Где программа и её файлы.
pub struct Paths {
    pub program: PathBuf,
    pub pot_dir: PathBuf,
    /// Кэш yt-dlp и Deno, файлы заданий, счётчики
    pub data_dir: PathBuf,
    pub log_file: PathBuf,
}

impl Paths {
    /// Папки — прежнего приложения: счётчики за день, отдых после бот-проверки и журнал продолжаются.
    /// macOS — `~/Library/Application Support/DalyWave/fetcher` и `~/Library/Logs/DalyWave/fetcher.log`;
    /// Windows — `%LOCALAPPDATA%\DalyWave\fetcher` и `%LOCALAPPDATA%\DalyWave\logs\fetcher.log`.
    pub fn new(program: &Path, cfg: &Config) -> Self {
        let beside = program.parent().unwrap_or(program);
        #[cfg(target_os = "macos")]
        let (pot, data, log) = {
            let library = crate::home().join("Library");
            (
                beside.parent().unwrap_or(beside).join("Resources"),
                library.join("Application Support/DalyWave/fetcher"),
                library.join("Logs/DalyWave/fetcher.log"),
            )
        };
        #[cfg(windows)]
        let (pot, data, log) = {
            let base = crate::local_data().join("DalyWave");
            (
                beside.to_path_buf(),
                base.join("fetcher"),
                base.join("logs").join("fetcher.log"),
            )
        };
        Self {
            program: program.into(),
            pot_dir: cfg
                .pot_dir
                .clone()
                .unwrap_or_else(|| pot.join("bgutil-server")),
            data_dir: cfg.fetcher_dir.clone().unwrap_or(data),
            log_file: cfg.fetcher_log.clone().unwrap_or(log),
        }
    }
}

pub struct Downloader {
    core: Arc<dyn Core>,
    tokens: Arc<dyn Tokens>,
    http: reqwest::Client,
    paths: Paths,
    worker_name: String,
    inner: Mutex<Inner>,
    /// Будит надзирателя: включили или выключили, вход, выход, другой сервер, новый токен
    wake: Notify,
    /// Надзиратель закончил работу — выход из приложения
    done: watch::Sender<bool>,
}

struct Inner {
    phase: Phase,
    status: Option<Value>,
    version: Option<String>,
    yt_dlp: Option<String>,
    error: Option<Problem>,
    retry_at_ms: Option<u64>,
    /// С каким сервером работает (или будет работать) загрузчик
    server: String,
    child: Option<process::Child>,
    quitting: bool,
    /// Пользователь попросил новый токен
    recreate: bool,
    /// Что уже записано в журнал: состояние загрузчика и сервиса PO-токенов
    logged_state: Option<String>,
    logged_pot: Option<String>,
}

/// Имя компьютера, как его показывает система; пусто — не узнали.
fn computer_name() -> String {
    #[cfg(target_os = "macos")]
    let name = Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string());
    #[cfg(windows)]
    let name = std::env::var("COMPUTERNAME").ok();
    name.unwrap_or_default()
}

/// «Mac <имя компьютера>», «PC <имя компьютера>» — так загрузчик приложения не путается в
/// админке с загрузчиком из launchd.
fn worker_name(computer: &str) -> String {
    let name = match computer.trim() {
        "" | "Mac" | "Windows" => MACHINE.to_string(),
        computer => format!("{MACHINE} {computer}"),
    };
    name.chars()
        .take(NAME_MAX)
        .collect::<String>()
        .trim_end()
        .to_string()
}

enum Prepared {
    /// Работать не нужно или нельзя — ждать перемен
    Wait(Phase),
    /// Не вышло (сеть, связка ключей) — попробовать позже
    Retry(Problem),
    Run {
        server: String,
        token: String,
    },
}

enum End {
    /// Остановили мы: выключили, вышли, выход из приложения
    Stopped,
    Failed(Problem),
    TokenRejected(Problem),
    Broken(Problem),
}

impl Downloader {
    pub fn new(
        core: Arc<dyn Core>,
        tokens: Arc<dyn Tokens>,
        http: reqwest::Client,
        paths: Paths,
    ) -> Arc<Self> {
        let me = Self {
            inner: Mutex::new(Inner {
                phase: Phase::Starting,
                status: None,
                version: None,
                yt_dlp: None,
                error: None,
                retry_at_ms: None,
                server: core.server(),
                child: None,
                quitting: false,
                recreate: false,
                logged_state: None,
                logged_pot: None,
            }),
            core,
            tokens,
            http,
            paths,
            worker_name: worker_name(&computer_name()),
            wake: Notify::new(),
            done: watch::channel(false).0,
        };
        if !me.enabled() {
            me.lock().phase = Phase::Disabled;
        }
        Arc::new(me)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        lock(&self.inner)
    }

    fn enabled(&self) -> bool {
        self.core.setting(ENABLED).as_bool().unwrap_or(true)
    }

    fn paused(&self) -> bool {
        self.core.setting(PAUSED).as_bool().unwrap_or(false)
    }

    fn quitting(&self) -> bool {
        self.lock().quitting
    }

    pub fn snapshot(&self) -> Snapshot {
        let (enabled, paused) = (self.enabled(), self.paused());
        let inner = self.lock();
        let summary = summarize(inner.phase, inner.status.as_ref());
        Snapshot {
            enabled,
            paused,
            phase: inner.phase,
            status: inner.status.clone(),
            server: inner.server.clone(),
            worker_name: self.worker_name.clone(),
            log_file: self.paths.log_file.display().to_string(),
            version: inner.version.clone(),
            yt_dlp: inner.yt_dlp.clone(),
            error: inner.error.clone(),
            retry_at_ms: inner.retry_at_ms,
            can_pause: enabled && summary.can_pause(),
            summary,
        }
    }

    fn publish(&self) {
        if let Ok(v) = serde_json::to_value(self.snapshot()) {
            self.core.emit("downloader.state", v);
        }
    }

    /// Команда загрузчику — строка JSON в stdin. `false` — процесса нет.
    fn send(&self, cmd: &Value) -> bool {
        let mut inner = self.lock();
        let Some(child) = inner.child.as_mut() else {
            return false;
        };
        child
            .write(format!("{cmd}\n").as_bytes())
            .inspect_err(|e| log::warn!("downloader: could not send {cmd}: {e}"))
            .is_ok()
    }

    fn set_phase(&self, phase: Phase, error: Option<Problem>, retry_at_ms: Option<u64>) {
        {
            let mut inner = self.lock();
            if inner.phase == phase && inner.error == error && inner.retry_at_ms == retry_at_ms {
                return;
            }
            if inner.phase != phase {
                log::info!("downloader: {:?} → {phase:?}", inner.phase);
            }
            inner.phase = phase;
            inner.error = error;
            inner.retry_at_ms = retry_at_ms;
            if !matches!(phase, Phase::Running | Phase::Stopping) {
                inner.status = None;
                inner.logged_state = None;
                inner.logged_pot = None;
            }
        }
        self.publish();
    }

    /// Токены загрузчика: связка ключей может спросить разрешение.
    async fn tokens<T: Send + 'static>(
        &self,
        f: impl FnOnce(&dyn Tokens) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let tokens = self.tokens.clone();
        blocking(move || f(&*tokens)).await
    }

    // ---- надзиратель ----

    pub async fn supervise(self: Arc<Self>) {
        let mut failures = 0usize;
        while !self.quitting() {
            match self.prepare().await {
                Prepared::Wait(phase) => {
                    failures = 0;
                    self.set_phase(phase, None, None);
                    self.wake.notified().await;
                }
                Prepared::Retry(problem) => self.backoff(&mut failures, problem).await,
                Prepared::Run { server, token } => {
                    let started = Instant::now();
                    let end = self.run(&server, &token).await;
                    if started.elapsed() >= STABLE_RUN {
                        failures = 0;
                    }
                    let (phase, problem) = match end {
                        End::Stopped => continue,
                        End::Failed(_) if self.quitting() => break,
                        End::Failed(problem) => {
                            self.backoff(&mut failures, problem).await;
                            continue;
                        }
                        End::TokenRejected(problem) => (Phase::TokenRejected, problem),
                        End::Broken(problem) => (Phase::Broken, problem),
                    };
                    log::warn!("downloader: {}", problem.message);
                    self.set_phase(phase, Some(problem), None);
                    self.wake.notified().await;
                }
            }
        }
        log::info!("downloader: supervisor finished");
        self.done.send_replace(true);
    }

    /// Пауза перед новой попыткой; перемены (выключили, вышли) её прерывают.
    async fn backoff(&self, failures: &mut usize, problem: Problem) {
        let delay = Duration::from_secs(BACKOFF[(*failures).min(BACKOFF.len() - 1)]);
        *failures += 1;
        log::warn!(
            "downloader: {} — next attempt in {} s",
            problem.message,
            delay.as_secs()
        );
        let retry_at = now_ms() + delay.as_secs() * 1000;
        self.set_phase(Phase::Restarting, Some(problem), Some(retry_at));
        tokio::select! {
            () = tokio::time::sleep(delay) => {}
            () = self.wake.notified() => {}
        }
    }

    /// Должен ли загрузчик работать, и с каким токеном.
    async fn prepare(&self) -> Prepared {
        let keychain = |e: Error| Prepared::Retry(Problem::new("keychain", e.message));
        let server = self.core.server();
        self.lock().server.clone_from(&server);
        if !self.enabled() {
            return Prepared::Wait(Phase::Disabled);
        }
        let device = match device_token(&self.core, &server).await {
            Ok(Some(token)) => token,
            Ok(None) => return Prepared::Wait(Phase::SignedOut),
            Err(e) => return keychain(e),
        };
        let recreate = std::mem::take(&mut self.lock().recreate);
        let key = server.clone();
        let stored = if recreate {
            log::info!("downloader: forgetting the rejected token");
            self.tokens(move |t| t.delete(&key).map(|()| None)).await
        } else {
            self.tokens(move |t| t.load(&key)).await
        };
        match stored {
            Ok(Some(token)) => return Prepared::Run { server, token },
            Ok(None) => {}
            Err(e) => return keychain(e),
        }

        self.set_phase(Phase::Provisioning, None, None);
        match create_token(&self.http, &server, &device, &self.worker_name).await {
            Ok(token) => {
                let (key, value) = (server.clone(), token.clone());
                if let Err(e) = self.tokens(move |t| t.store(&key, &value)).await {
                    return keychain(e);
                }
                log::info!(
                    "downloader: token for «{}» created on {server} and stored in the keychain",
                    self.worker_name
                );
                Prepared::Run { server, token }
            }
            Err(Provision::Forbidden) => {
                log::info!("downloader: only admins can create a downloader token");
                Prepared::Wait(Phase::Forbidden)
            }
            Err(Provision::SignedOut) => Prepared::Wait(Phase::SignedOut),
            Err(Provision::Failed(problem)) => Prepared::Retry(problem),
        }
    }

    /// Почему пора остановить работающий загрузчик; `None` — пусть работает.
    async fn stop_reason(&self, server: &str) -> Option<&'static str> {
        {
            let inner = self.lock();
            if inner.quitting {
                return Some("the app is quitting");
            }
            if inner.recreate {
                return Some("a new token was requested");
            }
        }
        if !self.enabled() {
            return Some("turned off");
        }
        if self.core.server() != server {
            return Some("the server changed");
        }
        matches!(device_token(&self.core, server).await, Ok(None)).then_some("signed out")
    }

    fn command(&self, server: &str, token: &str) -> Command {
        let p = &self.paths;
        let args: [OsString; 11] = [
            "sidecar".into(),
            "--server".into(),
            server.into(),
            "--worker-name".into(),
            self.worker_name.clone().into(),
            "--data-dir".into(),
            p.data_dir.clone().into(),
            "--log-file".into(),
            p.log_file.clone().into(),
            "--pot-server-dir".into(),
            p.pot_dir.clone().into(),
        ];
        let mut cmd = Command::new(&p.program);
        cmd.args(args)
            // Только переменной окружения: аргументы видны в `ps`
            .env("DALYWAVE_DOWNLOADER_TOKEN", token);
        if self.paused() {
            cmd.arg("--paused");
        }
        #[cfg(windows)]
        if let Some(path) = canvas_dll_path(&p.pot_dir) {
            cmd.env("PATH", path);
        }
        cmd
    }

    /// Один запуск: от старта процесса до его конца.
    async fn run(&self, server: &str, token: &str) -> End {
        for dir in [
            Some(self.paths.data_dir.as_path()),
            self.paths.log_file.parent(),
        ]
        .into_iter()
        .flatten()
        {
            if let Err(e) = std::fs::create_dir_all(dir) {
                log::warn!("downloader: could not create {}: {e}", dir.display());
            }
        }
        let (mut rx, child) = match process::spawn(self.command(server, token)) {
            Ok(spawned) => spawned,
            Err(e) => {
                return End::Broken(Problem::new(
                    "not_installed",
                    format!("загрузчик не запустился: {e}"),
                ));
            }
        };
        log::info!(
            "downloader: started (pid {}) for {server} as «{}»",
            child.pid(),
            self.worker_name,
        );
        self.lock().child = Some(child);
        self.set_phase(Phase::Starting, None, None);

        let mut stop_deadline: Option<tokio::time::Instant> = None;
        let mut kill_deadline: Option<tokio::time::Instant> = None;
        let mut exit: Option<ExitInfo> = None;
        let mut tail: VecDeque<String> = VecDeque::with_capacity(STDERR_TAIL);
        let (code, signal) = loop {
            let now = tokio::time::Instant::now();
            tokio::select! {
                event = rx.recv() => match event {
                    Some(Output::Stdout(line)) => {
                        if let Some(info) = self.on_event(&line) {
                            exit = Some(info);
                        }
                    }
                    Some(Output::Stderr(line)) => {
                        let text = String::from_utf8_lossy(&line).trim_end().to_string();
                        log::debug!("downloader: {text}");
                        if tail.len() == STDERR_TAIL {
                            tail.pop_front();
                        }
                        tail.push_back(text);
                    }
                    Some(Output::Error(e)) => log::warn!("downloader: {e}"),
                    Some(Output::Exit { code, signal }) => break (code, signal),
                    None => break (None, None),
                },
                () = self.wake.notified(), if stop_deadline.is_none() => {
                    if let Some(reason) = self.stop_reason(server).await {
                        log::info!("downloader: stopping — {reason}");
                        self.send(&json!({ "cmd": "stop" }));
                        stop_deadline = Some(tokio::time::Instant::now() + STOP_TIMEOUT);
                        self.set_phase(Phase::Stopping, None, None);
                    }
                },
                () = tokio::time::sleep_until(stop_deadline.unwrap_or(now)), if stop_deadline.is_some() && kill_deadline.is_none() => {
                    log::warn!("downloader: did not stop in {} s — killing it", STOP_TIMEOUT.as_secs());
                    self.kill();
                    kill_deadline = Some(tokio::time::Instant::now() + KILL_GRACE);
                },
                // Процесс убит, а трубы держит кто-то вне группы: дальше не ждём
                () = tokio::time::sleep_until(kill_deadline.unwrap_or(now)), if kill_deadline.is_some() => {
                    break (None, Some(9));
                },
            }
        };
        self.lock().child = None;
        let reason = exit.as_ref().map_or("—", |e| e.reason.as_str());
        match (code, signal) {
            (Some(code), _) => log::info!("downloader: exited with code {code} ({reason})"),
            (None, Some(signal)) => log::info!("downloader: killed by signal {signal}"),
            (None, None) => log::info!("downloader: output closed"),
        }
        let end = classify(code, signal, stop_deadline.is_some(), exit);
        if matches!(end, End::Failed(_) | End::Broken(_)) && !tail.is_empty() {
            log::warn!(
                "downloader: last lines of its log:\n{}",
                tail.into_iter().collect::<Vec<_>>().join("\n")
            );
        }
        end
    }

    fn kill(&self) -> bool {
        let child = self.lock().child.take();
        let was = child.is_some();
        if let Some(Err(e)) = child.map(process::Child::kill) {
            log::warn!("downloader: kill failed: {e}");
        }
        was
    }

    /// Строка stdout загрузчика: hello, status, job, ack, exit. Неизвестное пропускается.
    fn on_event(&self, line: &[u8]) -> Option<ExitInfo> {
        let Ok(event) = serde_json::from_slice::<Value>(line) else {
            log::debug!(
                "downloader: not an event: {}",
                String::from_utf8_lossy(line).trim_end()
            );
            return None;
        };
        let text = |v: &Value| v.as_str().unwrap_or("—").to_string();
        match event["event"].as_str() {
            Some("hello") => {
                log::info!(
                    "downloader: hello — fetcher {}, yt-dlp {}, protocol {}, pid {}, server {}",
                    text(&event["version"]),
                    text(&event["ytDlp"]),
                    event["protocol"],
                    event["pid"],
                    text(&event["server"]),
                );
                {
                    let mut inner = self.lock();
                    inner.version = event["version"].as_str().map(String::from);
                    inner.yt_dlp = event["ytDlp"].as_str().map(String::from);
                }
                self.publish();
            }
            Some("status") => {
                {
                    let mut inner = self.lock();
                    let state = text(&event["state"]);
                    if inner.logged_state.as_deref() != Some(state.as_str()) {
                        let error = &event["error"];
                        if error.is_object() {
                            log::info!(
                                "downloader: {state} — {} ({}), retry at {}",
                                text(&error["message"]),
                                text(&error["code"]),
                                text(&event["retryAt"]),
                            );
                        } else {
                            log::info!("downloader: {state}");
                        }
                        inner.logged_state = Some(state);
                    }
                    let pot = &event["pot"];
                    let pot_state = text(&pot["state"]);
                    if inner.logged_pot.as_deref() != Some(pot_state.as_str()) {
                        match pot["message"].as_str() {
                            Some(message) => {
                                log::info!("downloader: PO tokens {pot_state} — {message}")
                            }
                            None => log::info!(
                                "downloader: PO tokens {pot_state}{}",
                                pot["version"]
                                    .as_str()
                                    .map(|v| format!(" {v}"))
                                    .unwrap_or_default()
                            ),
                        }
                        inner.logged_pot = Some(pot_state);
                    }
                    if inner.phase != Phase::Stopping {
                        inner.phase = Phase::Running;
                        inner.error = None;
                        inner.retry_at_ms = None;
                    }
                    inner.status = Some(event);
                }
                self.publish();
            }
            Some("job") => {
                let elapsed = event["elapsedMs"].as_f64().unwrap_or(0.0) / 1000.0;
                log::info!(
                    "downloader: job «{}» — {}: {} ({}) in {elapsed:.1} s{}",
                    text(&event["track"]),
                    text(&event["artist"]),
                    text(&event["outcome"]),
                    text(&event["status"]),
                    event["error"]["message"]
                        .as_str()
                        .map(|m| format!(" — {m}"))
                        .unwrap_or_default(),
                );
            }
            Some("ack") => {
                if event["ok"].as_bool() == Some(false) {
                    log::warn!(
                        "downloader: command {} refused: {}",
                        text(&event["cmd"]),
                        text(&event["message"])
                    );
                } else {
                    log::debug!("downloader: {} acknowledged", text(&event["cmd"]));
                }
            }
            Some("exit") => {
                return Some(ExitInfo {
                    reason: text(&event["reason"]),
                    message: event["message"].as_str().map(String::from),
                });
            }
            _ => {}
        }
        None
    }

    /// Выход из приложения: загрузчик возвращает текущее задание серверу и останавливается — до 15 с,
    /// дальше SIGKILL всей группе. Окно к этому времени спрятано.
    pub async fn shutdown(&self) {
        let running = {
            let mut inner = self.lock();
            inner.quitting = true;
            inner.child.is_some()
        };
        self.wake.notify_one();
        if !running {
            return;
        }
        let started = Instant::now();
        let mut done = self.done.subscribe();
        let limit = STOP_TIMEOUT + KILL_GRACE + Duration::from_secs(1);
        let finished = tokio::time::timeout(limit, done.wait_for(|d| *d))
            .await
            .is_ok();
        if self.kill() {
            log::warn!("downloader: still running at exit — killed");
        }
        log::info!(
            "downloader: {} for exit in {:.2} s",
            if finished { "stopped" } else { "abandoned" },
            started.elapsed().as_secs_f64()
        );
    }

    // ---- вызовы экранов ----

    /// Что-то поменялось (вход, выход, адрес сервера) — надзиратель решит заново.
    pub fn changed(&self) {
        self.wake.notify_one();
    }

    /// Включить или выключить загрузчик на этом компьютере (запоминается).
    pub fn set_enabled(&self, enabled: bool) -> Snapshot {
        if self.enabled() != enabled {
            self.core.set_setting(ENABLED, enabled.into());
            log::info!("downloader: turned {}", if enabled { "on" } else { "off" });
            self.changed();
        }
        self.publish();
        self.snapshot()
    }

    /// Пауза: текущий трек загрузчик доделывает, новых заданий не берёт. Запоминается — после
    /// перезапуска приложения загрузчик стартует на паузе.
    pub fn set_paused(&self, paused: bool) -> Snapshot {
        self.core.set_setting(PAUSED, paused.into());
        let cmd = if paused { "pause" } else { "resume" };
        let sent = self.send(&json!({ "cmd": cmd }));
        let when = if sent {
            ""
        } else {
            " (applies at the next start)"
        };
        log::info!("downloader: {cmd}{when}");
        self.publish();
        self.snapshot()
    }

    /// Сервер не принял токен (его отозвали в админке): забыть его и завести новый.
    pub fn recreate_token(&self) -> Result<Snapshot> {
        {
            let mut inner = self.lock();
            if inner.phase != Phase::TokenRejected {
                return Err(Error::invalid(
                    "токен загрузчика действует — новый не нужен",
                ));
            }
            inner.recreate = true;
        }
        log::info!("downloader: a new token was requested");
        self.changed();
        Ok(self.snapshot())
    }

    /// Журнал загрузчика — в «Консоли» (или папка, если журнала ещё нет).
    pub async fn open_log(&self) -> Result<()> {
        let target = log_target(&self.paths.log_file)?;
        blocking(move || crate::open(target.as_os_str())).await
    }
}

fn log_target(log_file: &Path) -> Result<PathBuf> {
    if log_file.exists() {
        return Ok(log_file.into());
    }
    let none = || Error::internal("нет папки журнала");
    let dir = log_file.parent().ok_or_else(none)?;
    std::fs::create_dir_all(dir).map_err(Error::internal)?;
    Ok(dir.into())
}

enum Provision {
    Forbidden,
    SignedOut,
    Failed(Problem),
}

#[derive(Deserialize)]
struct Created {
    token: String,
}

/// Новый загрузчик на сервере: токен показывается один раз, на сервере остаётся хеш.
async fn create_token(
    http: &reqwest::Client,
    server: &str,
    device_token: &str,
    name: &str,
) -> std::result::Result<String, Provision> {
    let res = http
        .post(format!("{server}/api/admin/downloaders"))
        .bearer_auth(device_token)
        .json(&json!({ "name": name }))
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|e| {
            Provision::Failed(Problem::new(
                "server_unreachable",
                format!("сервер недоступен: {e}"),
            ))
        })?;
    let status = res.status().as_u16();
    match status {
        200 | 201 => {
            let body: Created = res.json().await.map_err(|e| {
                Provision::Failed(Problem::new(
                    "server_error",
                    format!("неожиданный ответ сервера: {e}"),
                ))
            })?;
            if body.token.starts_with("dwk_") {
                Ok(body.token)
            } else {
                Err(Provision::Failed(Problem::new(
                    "server_error",
                    "сервер выдал токен неизвестного вида",
                )))
            }
        }
        401 => Err(Provision::SignedOut),
        403 => Err(Provision::Forbidden),
        _ => {
            let message = res
                .json::<Value>()
                .await
                .ok()
                .and_then(|v| v["error"]["message"].as_str().map(String::from))
                .unwrap_or_else(|| format!("сервер ответил {status}"));
            Err(Provision::Failed(Problem::new("server_error", message)))
        }
    }
}

/// Windows: canvas.node сервиса PO-токенов тянет cairo и pango из своей папки, а Deno ищет
/// зависимые DLL не рядом с модулем, а по PATH — ставим её первой. Окружение загрузчика
/// наследуют Python и Deno.
#[cfg(windows)]
fn canvas_dll_path(pot_dir: &Path) -> Option<OsString> {
    let release = pot_dir.join("node_modules/canvas/build/Release");
    let current = std::env::var_os("PATH").unwrap_or_default();
    let paths = std::iter::once(release).chain(std::env::split_paths(&current));
    std::env::join_paths(paths).ok()
}

/// Последняя строка `exit` загрузчика.
struct ExitInfo {
    reason: String,
    message: Option<String>,
}

/// Код выхода → что дальше (SIDECAR.md, «Остановка и коды выхода»).
fn classify(
    code: Option<i32>,
    signal: Option<i32>,
    stop_requested: bool,
    exit: Option<ExitInfo>,
) -> End {
    if stop_requested {
        return End::Stopped;
    }
    let said = exit.is_some();
    let message = exit.and_then(|e| e.message);
    match code {
        // Без строки `exit` код 2 — от разбора аргументов: приложение и загрузчик разных версий
        Some(2) if !said => End::Broken(Problem::new(
            "bad_arguments",
            "загрузчик не принял аргументы запуска — версии приложения и загрузчика не совпадают",
        )),
        Some(2) => End::TokenRejected(Problem::new(
            "no_token",
            message.unwrap_or_else(|| "загрузчик запущен без токена".into()),
        )),
        Some(3) => End::TokenRejected(Problem::new(
            "token_rejected",
            message.unwrap_or_else(|| "сервер не принял токен загрузчика — его отозвали".into()),
        )),
        Some(4) => End::Broken(Problem::new(
            "tools_missing",
            message.unwrap_or_else(|| "программы загрузчика не нашлись или не запускаются".into()),
        )),
        Some(0) => End::Failed(Problem::new("exited", "загрузчик остановился сам")),
        Some(c) => End::Failed(Problem::new(
            "crashed",
            message.unwrap_or_else(|| format!("загрузчик упал (код {c})")),
        )),
        None => End::Failed(Problem::new(
            "crashed",
            format!("загрузчик завершён сигналом {}", signal.unwrap_or(0)),
        )),
    }
}

/// Что показать в меню.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Summary {
    Disabled,
    SignedOut,
    Forbidden,
    Starting,
    Idle,
    Working {
        track: Option<String>,
        artist: Option<String>,
        /// Ход всего задания, 0…100
        percent: u32,
        /// Пауза попрошена: доделывает текущий трек
        finishing: bool,
    },
    Paused,
    Offline,
    /// Отдых после бот-проверки YouTube и подобного — продолжит сам
    Resting,
    Stopping,
    Restarting,
    TokenRejected,
    Broken,
}

impl Summary {
    fn can_pause(&self) -> bool {
        !matches!(
            self,
            Self::Disabled | Self::SignedOut | Self::Forbidden | Self::TokenRejected | Self::Broken
        )
    }
}

fn summarize(phase: Phase, status: Option<&Value>) -> Summary {
    match phase {
        Phase::Disabled => Summary::Disabled,
        Phase::SignedOut => Summary::SignedOut,
        Phase::Forbidden => Summary::Forbidden,
        Phase::Provisioning | Phase::Starting => Summary::Starting,
        Phase::Stopping => Summary::Stopping,
        Phase::Restarting => Summary::Restarting,
        Phase::TokenRejected => Summary::TokenRejected,
        Phase::Broken => Summary::Broken,
        Phase::Running => {
            let Some(status) = status else {
                return Summary::Starting;
            };
            match status["state"].as_str() {
                Some("idle") => Summary::Idle,
                Some("paused") => Summary::Paused,
                Some("offline") => Summary::Offline,
                Some("stopping") => Summary::Stopping,
                Some("error") => match status["error"]["code"].as_str() {
                    Some("token_rejected" | "no_token") => Summary::TokenRejected,
                    Some("tools_missing") => Summary::Broken,
                    _ => Summary::Resting,
                },
                Some("working") => {
                    let job = &status["job"];
                    Summary::Working {
                        track: job["track"].as_str().map(String::from),
                        artist: job["artist"].as_str().map(String::from),
                        percent: overall_percent(
                            job["stage"].as_str().unwrap_or(""),
                            job["progress"].as_f64().unwrap_or(0.0),
                        ),
                        finishing: status["paused"].as_bool() == Some(true),
                    }
                }
                _ => Summary::Starting,
            }
        }
    }
}

/// Ход всего задания по этапу и доле внутри него: поиск — до 10 %, скачивание — до 65 %,
/// проверка — до 80 %, загрузка в хранилище — до 100 %. Такие же доли — у сайта (useDownloader.ts).
fn overall_percent(stage: &str, progress: f64) -> u32 {
    let (from, to) = match stage {
        "matching" => (0.0, 0.10),
        "downloading" => (0.10, 0.65),
        "verifying" => (0.65, 0.80),
        "uploading" => (0.80, 1.0),
        _ => (0.0, 0.0),
    };
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    // Доли ограничены 0…100 — приведение без потерь
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let percent = ((from + (to - from) * p) * 100.0).floor() as u32;
    percent.min(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_names() {
        assert_eq!(
            worker_name("MacBook Pro von Zakhar"),
            format!("{MACHINE} MacBook Pro von Zakhar")
        );
        assert_eq!(worker_name("Mac"), MACHINE);
        assert_eq!(worker_name("Windows"), MACHINE);
        let long = worker_name(&"Очень длинное имя компьютера ".repeat(4));
        assert_eq!(long.chars().count(), NAME_MAX.min(long.chars().count()));
        assert!(long.chars().count() <= NAME_MAX);
        assert!(!long.ends_with(' '));
    }

    #[test]
    fn overall_progress_grows_through_stages() {
        assert_eq!(overall_percent("matching", 0.0), 0);
        assert_eq!(overall_percent("matching", 1.0), 10);
        assert_eq!(overall_percent("downloading", 0.5), 37);
        assert_eq!(overall_percent("verifying", 0.0), 65);
        assert_eq!(overall_percent("uploading", 1.0), 100);
        assert_eq!(overall_percent("uploading", f64::NAN), 80);
        assert_eq!(overall_percent("downloading", 7.0), 65);
    }

    #[test]
    fn status_summaries() {
        let working = json!({
            "state": "working", "paused": false,
            "job": { "track": "Another World", "artist": "CONTROL Resonant", "stage": "downloading", "progress": 0.42 }
        });
        assert_eq!(
            summarize(Phase::Running, Some(&working)),
            Summary::Working {
                track: Some("Another World".into()),
                artist: Some("CONTROL Resonant".into()),
                percent: 33,
                finishing: false,
            }
        );
        let resting = json!({ "state": "error", "error": { "code": "bot_check", "message": "…" } });
        assert_eq!(summarize(Phase::Running, Some(&resting)), Summary::Resting);
        let rejected = json!({ "state": "error", "error": { "code": "token_rejected" } });
        assert_eq!(
            summarize(Phase::Running, Some(&rejected)),
            Summary::TokenRejected
        );
        assert_eq!(summarize(Phase::Running, None), Summary::Starting);
        assert_eq!(summarize(Phase::Provisioning, None), Summary::Starting);
        assert_eq!(
            summarize(Phase::Disabled, Some(&working)),
            Summary::Disabled
        );
    }

    #[test]
    fn exit_codes() {
        let said = |reason: &str| {
            Some(ExitInfo {
                reason: reason.into(),
                message: None,
            })
        };
        assert!(matches!(
            classify(Some(0), None, true, said("stop")),
            End::Stopped
        ));
        assert!(matches!(classify(None, Some(9), true, None), End::Stopped));
        assert!(matches!(
            classify(Some(3), None, false, said("token_rejected")),
            End::TokenRejected(p) if p.code == "token_rejected"
        ));
        assert!(matches!(
            classify(Some(2), None, false, said("no_token")),
            End::TokenRejected(p) if p.code == "no_token"
        ));
        assert!(matches!(
            classify(Some(2), None, false, None),
            End::Broken(p) if p.code == "bad_arguments"
        ));
        assert!(matches!(
            classify(Some(4), None, false, said("tools_missing")),
            End::Broken(_)
        ));
        assert!(matches!(
            classify(Some(1), None, false, said("crashed")),
            End::Failed(_)
        ));
        assert!(matches!(
            classify(None, Some(9), false, None),
            End::Failed(_)
        ));
    }

    #[test]
    fn snapshot_json_is_camel_case() {
        let s = Snapshot {
            enabled: true,
            paused: false,
            phase: Phase::TokenRejected,
            status: None,
            server: "https://wave.daly.rest".into(),
            worker_name: "Mac MacBook".into(),
            log_file: "/tmp/fetcher.log".into(),
            version: Some("0.2.0".into()),
            yt_dlp: None,
            error: Some(Problem::new("token_rejected", "…")),
            retry_at_ms: None,
            summary: Summary::Working {
                track: Some("Float".into()),
                artist: None,
                percent: 12,
                finishing: true,
            },
            can_pause: false,
        };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["phase"], "token-rejected");
        assert_eq!(v["workerName"], "Mac MacBook");
        assert_eq!(v["retryAtMs"], Value::Null);
        assert_eq!(v["error"]["code"], "token_rejected");
        assert_eq!(
            v["summary"],
            json!({ "kind": "working", "track": "Float", "artist": null, "percent": 12, "finishing": true })
        );
        assert_eq!(
            serde_json::to_value(Summary::TokenRejected).unwrap()["kind"],
            "token-rejected"
        );
    }

    #[cfg(unix)]
    mod life {
        use std::os::unix::fs::PermissionsExt;

        use crate::testkit::{Fake, serve};

        use super::*;

        /// Загрузчик-заглушка: токен `dwk_1` не принимает, с другим работает, пока не попросят остановиться.
        const FETCHER: &str = r#"#!/bin/sh
echo "$DALYWAVE_DOWNLOADER_TOKEN" >> "$0.tokens"
echo "$@" >> "$0.args"
echo '{"event":"hello","version":"0.9","ytDlp":"2026.12.01","protocol":1,"pid":1,"server":"s"}'
if [ "$DALYWAVE_DOWNLOADER_TOKEN" = dwk_1 ]; then
  echo '{"event":"exit","reason":"token_rejected","message":"отозван"}'
  exit 3
fi
echo '{"event":"status","state":"idle","paused":false,"pot":{"state":"off"}}'
while read -r line; do
  echo "$line" >> "$0.cmds"
  case "$line" in *stop*) echo '{"event":"exit","reason":"stop"}'; exit 0;; esac
done
"#;

        async fn start(
            answer: fn(u64) -> (u16, Vec<u8>),
        ) -> (tempfile::TempDir, Arc<Fake>, Arc<Downloader>) {
            let dir = tempfile::tempdir().unwrap();
            let program = dir.path().join("bin/dalywave-fetcher");
            std::fs::create_dir_all(program.parent().unwrap()).unwrap();
            std::fs::write(&program, FETCHER).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            let asked = std::sync::atomic::AtomicU64::new(0);
            let url = serve(move |line, head, body| {
                assert_eq!(line, "POST /api/admin/downloaders");
                assert!(head.contains("Bearer ") || head.contains("bearer "));
                let body: Value = serde_json::from_slice(body).unwrap();
                assert!(body["name"].as_str().unwrap().starts_with(MACHINE));
                answer(asked.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1)
            })
            .await;
            let core = Fake::new(&url);
            let cfg = Config {
                fetcher_dir: Some(dir.path().join("data")),
                fetcher_log: Some(dir.path().join("logs/fetcher.log")),
                ..Config::default()
            };
            let paths = Paths::new(&program, &cfg);
            assert_eq!(paths.pot_dir, dir.path().join("Resources/bgutil-server"));
            let d = Downloader::new(core.clone(), core.clone(), reqwest::Client::new(), paths);
            tokio::spawn(d.clone().supervise());
            (dir, core, d)
        }

        fn token(n: u64) -> (u16, Vec<u8>) {
            (
                201,
                json!({ "token": format!("dwk_{n}") })
                    .to_string()
                    .into_bytes(),
            )
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn from_a_rejected_token_to_a_clean_exit() {
            let (dir, core, d) = start(token).await;
            let said = |f: &str| {
                let path = dir.path().join(format!("bin/dalywave-fetcher.{f}"));
                std::fs::read_to_string(path).unwrap_or_default()
            };
            let event = "downloader.state";
            let v = core.wait(event, |v| v["phase"] == "token-rejected").await;
            assert_eq!(
                v["error"],
                json!({ "code": "token_rejected", "message": "отозван" })
            );
            assert_eq!(v["canPause"], false);

            d.recreate_token().unwrap();
            let v = core.wait(event, |v| v["phase"] == "running").await;
            assert_eq!(v["summary"]["kind"], "idle");
            assert_eq!(
                (&v["version"], &v["ytDlp"]),
                (&json!("0.9"), &json!("2026.12.01"))
            );
            assert_eq!(said("tokens"), "dwk_1\ndwk_2\n");
            assert!(!said("args").contains("dwk_"), "токен не в аргументах");
            assert!(
                said("args").starts_with(&format!("sidecar --server {} --worker-name", core.url))
            );
            assert_eq!(lock(&core.tokens)[&core.url], "dwk_2");
            assert_eq!(d.recreate_token().unwrap_err().code, "invalid");

            assert!(d.set_paused(true).paused);
            assert_eq!(core.setting("downloaderPaused"), true);
            d.shutdown().await;
            assert_eq!(said("cmds"), "{\"cmd\":\"pause\"}\n{\"cmd\":\"stop\"}\n");
            assert!(d.lock().child.is_none());
            assert!(*d.done.borrow());
        }

        #[tokio::test(flavor = "multi_thread")]
        async fn turned_off_signed_out_and_not_an_admin() {
            let (_dir, core, d) = start(|n| if n == 1 { (403, vec![]) } else { token(n) }).await;
            let event = "downloader.state";
            core.wait(event, |v| v["phase"] == "forbidden").await;
            *lock(&core.device) = None;
            d.changed();
            core.wait(event, |v| v["phase"] == "signed-out").await;
            *lock(&core.device) = Some("другое".into());
            d.changed();
            core.wait(event, |v| v["phase"] == "running").await;
            assert!(!d.set_enabled(false).enabled);
            core.wait(event, |v| v["phase"] == "disabled").await;
            assert!(d.lock().child.is_none());
            d.shutdown().await;
        }

        #[tokio::test]
        async fn a_missing_program_is_said_plainly() {
            let core = Fake::new("http://127.0.0.1:1");
            core.store(&core.url, "dwk_x").unwrap();
            let dir = tempfile::tempdir().unwrap();
            let cfg = Config {
                fetcher_dir: Some(dir.path().join("data")),
                fetcher_log: Some(dir.path().join("logs/fetcher.log")),
                ..Config::default()
            };
            let paths = Paths::new(&dir.path().join("нет"), &cfg);
            // Журнала ещё нет — открыть его папку
            assert_eq!(
                log_target(&paths.log_file).unwrap(),
                dir.path().join("logs")
            );
            let d = Downloader::new(core.clone(), core.clone(), reqwest::Client::new(), paths);
            tokio::spawn(d.clone().supervise());
            let v = core
                .wait("downloader.state", |v| v["phase"] == "broken")
                .await;
            assert_eq!(v["error"]["code"], "not_installed");
        }
    }
}
