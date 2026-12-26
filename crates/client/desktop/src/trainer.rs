//! Обучение сети вкуса на этом компьютере: приложение берёт у сервера задание
//! (`POST /api/taste/training/claim`), учит сеть тем же `dalywave-taste`, что и сервер, и отправляет
//! веса. Сервер сам проверяет их на своих отложенных данных и включает, только если сеть точнее
//! (crates/server/src/reco/training.rs).
//!
//! «Помогать учить рекомендации на этом компьютере»: не задано — участвуют только компьютеры
//! администраторов (сервер решает по роли, задание — общая сеть); включено — ещё и своя сеть
//! слушателя; выключено — ничего. Учит, только когда компьютер на питании от сети и не занят,
//! в потоке с низким приоритетом. Состояние — экранам событием `trainer.state`.

use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

use dalywave_taste::{TrainReport, wire};
use serde::Serialize;
use serde_json::{Value, json};
use tokio::sync::Notify;

use crate::{Core, Error, Result, blocking, device_token, lock, now_ms};

/// Первая попытка — не сразу после запуска: приложению есть чем заняться.
const FIRST_DELAY: Duration = Duration::from_secs(5 * 60);
/// Учить нечего — следующий вопрос серверу через столько.
const IDLE_DELAY: Duration = Duration::from_secs(60 * 60);
/// Компьютер на батарее или занят — проверить снова через столько.
const BUSY_DELAY: Duration = Duration::from_secs(10 * 60);
/// Загрузка процессора выше этой доли ядер — компьютер занят.
const BUSY_LOAD: f64 = 0.35;

/// Набор — до нескольких десятков мегабайт, проверка весов на сервере — до минуты.
const TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// Поле `settings.json`
const ENABLED: &str = "tasteTraining";

/// Чем занят обучатель.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    /// Выключено в настройках (или не задано, а компьютер не администратора)
    Off,
    /// Ждёт своего часа: следующая проверка по расписанию
    Idle,
    /// Компьютер на батарее
    OnBattery,
    /// Компьютер занят
    Busy,
    /// Вход не выполнен
    SignedOut,
    /// Получает набор
    Fetching,
    /// Учит
    Training,
    /// Отправляет веса и ждёт решения сервера
    Sending,
}

/// Последний раз: чем кончилось.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LastRun {
    pub at_ms: u64,
    /// `active` — сеть с этого компьютера теперь подбирает музыку, `kept` — проверку не прошла,
    /// `failed` — обучение не удалось.
    pub outcome: String,
    pub rows: i64,
    pub took_ms: u64,
    /// Решение сервера или ошибка — для журнала, экран показывает короткое.
    pub note: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Выбор человека: `null` — по умолчанию (участвуют только администраторы).
    pub enabled: Option<bool>,
    pub phase: Phase,
    pub last: Option<LastRun>,
}

pub struct Trainer {
    core: Arc<dyn Core>,
    http: reqwest::Client,
    inner: Mutex<(Phase, Option<LastRun>)>,
    wake: Notify,
}

impl Trainer {
    pub fn new(core: Arc<dyn Core>, http: reqwest::Client) -> Arc<Self> {
        Arc::new(Self {
            core,
            http,
            inner: Mutex::new((Phase::Idle, None)),
            wake: Notify::new(),
        })
    }

    fn choice(&self) -> Option<bool> {
        self.core.setting(ENABLED).as_bool()
    }

    pub fn snapshot(&self) -> Snapshot {
        let (phase, last) = lock(&self.inner).clone();
        Snapshot {
            enabled: self.choice(),
            phase,
            last,
        }
    }

    fn set(&self, phase: Phase, last: Option<LastRun>) {
        {
            let mut inner = lock(&self.inner);
            if inner.0 != phase {
                log::info!("trainer: {:?} → {phase:?}", inner.0);
            }
            inner.0 = phase;
            if last.is_some() {
                inner.1 = last;
            }
        }
        if let Ok(v) = serde_json::to_value(self.snapshot()) {
            self.core.emit("trainer.state", v);
        }
    }

    /// Вход, выход, другой сервер, перемена в настройках — проверить сейчас.
    pub fn changed(&self) {
        self.wake.notify_one();
    }

    /// `None` — по умолчанию (только компьютеры администраторов).
    pub fn set_enabled(&self, enabled: Option<bool>) -> Snapshot {
        self.core
            .set_setting(ENABLED, enabled.map_or(Value::Null, Value::Bool));
        log::info!("trainer: helping is now {enabled:?}");
        if enabled == Some(false) {
            self.set(Phase::Off, None);
        }
        self.changed();
        self.snapshot()
    }

    pub async fn supervise(self: Arc<Self>) {
        let mut delay = FIRST_DELAY;
        loop {
            tokio::select! {
                () = tokio::time::sleep(delay) => {}
                () = self.wake.notified() => {}
            }
            delay = self.round().await.unwrap_or_else(|e| {
                log::warn!("trainer: {e}");
                IDLE_DELAY
            });
        }
    }

    /// Один заход: можно ли учить, есть ли задание, обучение и отправка. Возвращает паузу до следующего.
    async fn round(&self) -> Result<Duration> {
        if self.choice() == Some(false) {
            self.set(Phase::Off, None);
            return Ok(IDLE_DELAY);
        }
        if let Some(busy) = machine_busy().await {
            self.set(busy, None);
            return Ok(BUSY_DELAY);
        }
        self.learn().await?;
        Ok(IDLE_DELAY)
    }

    async fn learn(&self) -> Result<()> {
        let choice = self.choice();
        let server = self.core.server();
        let Some(token) = device_token(&self.core, &server).await? else {
            self.set(Phase::SignedOut, None);
            return Ok(());
        };
        let post = async |path: &str, body: Value| {
            let url = format!("{server}/api/taste/training/{path}");
            post(&self.http, &url, &token, &body).await
        };
        // Общую сеть просит не администратор, или устройство не компьютер — учить нечего
        let claim = async |scope: &str| match post("claim", json!({ "scope": scope })).await {
            Err(e) if e.status == 403 => Ok(Value::Null),
            r => r,
        };
        self.set(Phase::Fetching, None);
        // По умолчанию — только то, что сервер даст сам (администратору — общую сеть); включено — и свою
        let mut task = claim("auto").await?;
        if task.is_null() && choice == Some(true) {
            task = claim("personal").await?;
        }
        if task.is_null() {
            let phase = if choice.is_none() {
                Phase::Off
            } else {
                Phase::Idle
            };
            self.set(phase, None);
            return Ok(());
        }
        let id = task["taskId"].as_str().unwrap_or_default().to_string();
        let rows = task["rows"].as_i64().unwrap_or(0);
        log::info!(
            "trainer: task {id} ({}, {rows} rows)",
            task["scope"].as_str().unwrap_or("?")
        );
        self.set(Phase::Training, None);
        let package = task["package"].take();
        let trained = blocking(move || Ok(train(package))).await?;
        let (params, report) = match trained {
            Ok(x) => x,
            Err(e) => {
                log::warn!("trainer: training failed: {e}");
                let _ = post(&format!("{id}/fail"), json!({ "message": e })).await;
                self.set(Phase::Idle, Some(last("failed", rows, 0, &e)));
                return Ok(());
            }
        };
        log::info!(
            "trainer: trained in {} ms, best epoch {} of {}",
            report.took_ms,
            report.best_epoch,
            report.epochs
        );
        self.set(Phase::Sending, None);
        let body = json!({ "params": wire::WireParams::new(&params), "report": report });
        let res = post(&format!("{id}/result"), body).await?;
        let active = res["active"].as_bool().unwrap_or(false);
        let note = res["note"].as_str().unwrap_or_default();
        log::info!(
            "trainer: server checked the weights — {} ({note})",
            if active { "switched on" } else { "kept off" }
        );
        let outcome = if active { "active" } else { "kept" };
        self.set(Phase::Idle, Some(last(outcome, rows, report.took_ms, note)));
        Ok(())
    }
}

fn last(outcome: &str, rows: i64, took_ms: u64, note: &str) -> LastRun {
    LastRun {
        at_ms: now_ms(),
        outcome: outcome.into(),
        rows,
        took_ms,
        note: note.into(),
    }
}

/// Набор из ответа сервера → обучение в потоке с низким приоритетом.
fn train(package: Value) -> std::result::Result<(dalywave_taste::Params, TrainReport), String> {
    let pkg: wire::Package = serde_json::from_value(package).map_err(|e| e.to_string())?;
    let (spec, set) = pkg.decode()?;
    std::thread::Builder::new()
        .name("taste-trainer".into())
        .spawn(move || {
            lower_priority();
            dalywave_taste::train(&set, &spec)
        })
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "обучение упало".to_string())?
}

/// Поток обучения уступает всему остальному: фоновый класс QoS на macOS, «простаивающий» на Windows.
fn lower_priority() {
    #[cfg(target_os = "macos")]
    {
        // QOS_CLASS_BACKGROUND из <sys/qos.h>
        const QOS_CLASS_BACKGROUND: u32 = 0x09;
        unsafe extern "C" {
            fn pthread_set_qos_class_self_np(qos: u32, relative: i32) -> i32;
        }
        // SAFETY: функция только меняет класс текущего потока
        unsafe {
            pthread_set_qos_class_self_np(QOS_CLASS_BACKGROUND, 0);
        }
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_IDLE,
        };
        // SAFETY: псевдодескриптор текущего потока
        unsafe {
            SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_IDLE);
        }
    }
}

/// Ответ сервера; `Null` — 204, ответа нет.
async fn post(http: &reqwest::Client, url: &str, token: &str, body: &Value) -> Result<Value> {
    let res = http
        .post(url)
        .bearer_auth(token)
        .json(body)
        .timeout(TIMEOUT)
        .send()
        .await?;
    let status = res.status().as_u16();
    match status {
        200 => Ok(res.json().await?),
        204 => Ok(Value::Null),
        _ => {
            let text = res.json::<Value>().await.unwrap_or_default();
            let text = text["error"]["message"].as_str().unwrap_or_default();
            let text = format!("сервер ответил {status}: {text}");
            Err(Error::new(status, "server", text))
        }
    }
}

/// Можно ли учить сейчас: на питании от сети и не занят. `Some(причина)` — нельзя.
async fn machine_busy() -> Option<Phase> {
    tokio::task::spawn_blocking(|| {
        if !on_ac_power() {
            return Some(Phase::OnBattery);
        }
        if cpu_load() > BUSY_LOAD {
            return Some(Phase::Busy);
        }
        None
    })
    .await
    .unwrap_or(Some(Phase::Busy))
}

/// macOS: `pmset -g batt` пишет «Now drawing from 'AC Power'»; у Mac без батареи — тоже.
#[cfg(target_os = "macos")]
fn on_ac_power() -> bool {
    std::process::Command::new("/usr/bin/pmset")
        .args(["-g", "batt"])
        .output()
        .map(|o| !String::from_utf8_lossy(&o.stdout).contains("'Battery Power'"))
        .unwrap_or(true)
}

/// Windows: питание от сети или неизвестно (настольный компьютер).
#[cfg(windows)]
fn on_ac_power() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    // SAFETY: структура заполняется вызовом
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed();
        GetSystemPowerStatus(&mut s) == 0 || s.ACLineStatus != 0
    }
}

/// Загрузка процессора как доля ядер: средняя за минуту (macOS) или за секунду (Windows).
#[cfg(target_os = "macos")]
fn cpu_load() -> f64 {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()) as f64;
    std::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", "vm.loadavg"])
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .split_whitespace()
                .nth(1)
                .and_then(|x| x.parse::<f64>().ok())
        })
        .map_or(0.0, |l| l / cores)
}

#[cfg(windows)]
fn cpu_load() -> f64 {
    use windows_sys::Win32::{Foundation::FILETIME, System::Threading::GetSystemTimes};
    fn ticks(f: &FILETIME) -> u64 {
        (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime)
    }
    let sample = || {
        let (mut idle, mut kernel, mut user) =
            unsafe { std::mem::zeroed::<(FILETIME, FILETIME, FILETIME)>() };
        // SAFETY: три структуры заполняются вызовом
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0;
        ok.then(|| (ticks(&idle), ticks(&kernel) + ticks(&user)))
    };
    let Some((i0, t0)) = sample() else {
        return 0.0;
    };
    std::thread::sleep(Duration::from_secs(1));
    let Some((i1, t1)) = sample() else {
        return 0.0;
    };
    let total = t1.saturating_sub(t0).max(1) as f64;
    1.0 - i1.saturating_sub(i0) as f64 / total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_is_camel_case() {
        let s = Snapshot {
            enabled: None,
            phase: Phase::OnBattery,
            last: Some(last("kept", 1200, 4300, "…")),
        };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["phase"], "on-battery");
        assert_eq!(v["enabled"], Value::Null);
        assert_eq!(v["last"]["outcome"], "kept");
        assert_eq!(v["last"]["tookMs"], 4300);
    }

    #[test]
    fn trains_from_a_package_like_the_server_sends() {
        // Маленький набор в формате сервера → те же веса, что дал бы сервер с этим зерном
        let mut set = dalywave_taste::TrainSet {
            sound_dim: 8,
            semantic_dim: 4,
            scalar_dim: 3,
            ..Default::default()
        };
        for t in 0..10 {
            set.vectors
                .extend((0..12).map(|d| ((t * 7 + d) % 5) as f32 / 5.0));
        }
        for i in 0..200u32 {
            let t = i % 10;
            set.row_vector.push(t);
            set.scalars.extend([t as f32 / 10.0, (i % 3) as f32, 1.0]);
            let skip = t % 3 == 0;
            set.labels
                .extend([skip as u8 as f32, (!skip) as u8 as f32, 0.0]);
            set.weights.push(1.0);
            set.groups.push(i / 8);
        }
        let spec = dalywave_taste::Spec {
            max_epochs: 5,
            seed: 3,
            ..Default::default()
        };
        let pkg = wire::Package::new(spec.clone(), &set, &["a", "b", "c"]);
        let (params, report) = train(serde_json::to_value(&pkg).unwrap()).unwrap();
        assert!(report.epochs >= 1);
        let (spec2, set2) = pkg.decode().unwrap();
        let (same, _) = dalywave_taste::train(&set2, &spec2).unwrap();
        assert_eq!(params, same);
        assert_eq!(spec, spec2);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn takes_a_task_and_sends_the_weights() {
        let set = dalywave_taste::TrainSet::default();
        // Пустой набор обучить нельзя: сервер должен узнать об этом
        let pkg = wire::Package::new(dalywave_taste::Spec::default(), &set, &[]);
        let seen = Arc::new(Mutex::new(vec![]));
        let url = crate::testkit::serve({
            let seen = seen.clone();
            move |line, _, body| {
                let body: Value = serde_json::from_slice(body).unwrap();
                let reply = match body["scope"].as_str() {
                    Some("auto") => (403, vec![]),
                    Some(_) => {
                        let task = json!({ "taskId": "t1", "rows": 7, "scope": "personal", "package": pkg });
                        (200, task.to_string().into_bytes())
                    }
                    None => (204, vec![]),
                };
                lock(&seen).push((line.to_string(), body));
                reply
            }
        })
        .await;
        let core = crate::testkit::Fake::new(&url);
        let t = Trainer::new(core.clone(), reqwest::Client::new());
        t.learn().await.unwrap();
        assert_eq!(
            t.snapshot().phase,
            Phase::Off,
            "по умолчанию — только у администратора"
        );
        t.set_enabled(Some(true));
        t.learn().await.unwrap();
        let v = serde_json::to_value(t.snapshot()).unwrap();
        assert_eq!((&v["phase"], &v["enabled"]), (&json!("idle"), &json!(true)));
        assert_eq!(
            (&v["last"]["outcome"], &v["last"]["rows"]),
            (&json!("failed"), &json!(7))
        );
        let lines: Vec<String> = lock(&seen).iter().map(|s| s.0.clone()).collect();
        let claim = "POST /api/taste/training/claim";
        assert_eq!(
            lines,
            [claim, claim, claim, "POST /api/taste/training/t1/fail"]
        );
        assert_eq!(t.set_enabled(None).enabled, None);
        *lock(&core.device) = None;
        t.learn().await.unwrap();
        assert_eq!(t.snapshot().phase, Phase::SignedOut);
    }
}
