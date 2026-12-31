//! Что Хаб знает о сервере: версия, приложения, здоровье, диски, нагрузка. Всё это собирает фоновая задача, а Хабу
//! отдаётся из памяти: он спрашивает раз в минуту и ждёт недолго.

use std::{
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};

use dalyhub_protocol::{
    Kind,
    bridge::{self, Build, Disk, Health, Load, Manifest},
};
use tokio::time::timeout;

use super::words::{Lang, Piece, Shelf};
use crate::{
    config::StorageKind,
    routes::{admin_system, downloads},
    state::AppState,
};

/// Больше этого одна проверка не длится: молчащая часть — тоже ответ.
const PATIENCE: Duration = Duration::from_secs(3);
/// Занятое сервером место меняется медленно, а сумма по всем файлам стоит дорого.
const OWN_EVERY: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Note {
    Silent,
    Stalled,
}

#[derive(Debug, Clone, PartialEq)]
struct Drive {
    shelf: Shelf,
    path: PathBuf,
    volume: String,
    total: u64,
    free: u64,
    own: Option<u64>,
}

#[derive(Debug, Clone, Default)]
struct Snapshot {
    builds: Vec<Build>,
    health: Vec<(Piece, bridge::State, Option<Note>)>,
    drives: Vec<Drive>,
    load: Load,
}

#[derive(Default)]
struct Kept {
    snapshot: Option<Arc<Snapshot>>,
    own: Option<(Instant, u64)>,
    cpu: Option<(Instant, f64)>,
}

#[derive(Default)]
pub struct Memory(RwLock<Kept>);

impl Memory {
    fn snapshot(&self) -> Option<Arc<Snapshot>> {
        self.0
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .snapshot
            .clone()
    }

    fn with<T>(&self, f: impl FnOnce(&mut Kept) -> T) -> T {
        f(&mut self.0.write().unwrap_or_else(|e| e.into_inner()))
    }
}

/// Манифест из памяти; сервер только запустился — собирается сейчас.
pub async fn current(st: &AppState, lang: Lang) -> Manifest {
    let snapshot = match st.home.manifest.snapshot() {
        Some(s) => s,
        None => {
            refresh(st).await;
            st.home.manifest.snapshot().unwrap_or_default()
        }
    };
    let mut load = snapshot.load;
    load.uptime_ms = u64::try_from(st.started.elapsed().as_millis()).ok();
    Manifest {
        protocol: bridge::VERSION,
        kind: Kind::Wave,
        name: Some(st.config.identity.name.clone()),
        version: env!("CARGO_PKG_VERSION").into(),
        public_url: st.config.public_url.clone(),
        builds: snapshot.builds.clone(),
        health: snapshot
            .health
            .iter()
            .map(|&(piece, state, note)| Health {
                id: piece.id().into(),
                name: lang.piece(piece).into(),
                state,
                note: note.map(|n| {
                    match n {
                        Note::Silent => lang.silent(),
                        Note::Stalled => lang.stalled(),
                    }
                    .into()
                }),
            })
            .collect(),
        disks: snapshot
            .drives
            .iter()
            .map(|d| Disk {
                name: lang.shelf(d.shelf).into(),
                path: Some(d.path.display().to_string()),
                volume: Some(d.volume.clone()),
                total_bytes: d.total,
                free_bytes: d.free,
                own_bytes: d.own,
            })
            .collect(),
        load: Some(load),
        abilities: vec![bridge::ability::MUSIC.into()],
    }
}

/// Собирает заново. `true` — изменилось то, о чём Хабу стоит сказать, не дожидаясь его вопроса.
pub async fn refresh(st: &AppState) -> bool {
    let (builds, health, drives) = tokio::join!(
        timeout(PATIENCE, downloads::builds(st)),
        health(st),
        drives(st)
    );
    let before = st.home.manifest.snapshot();
    // GitHub не успел ответить — остаются прежние приложения
    let builds = builds
        .ok()
        .or_else(|| before.as_ref().map(|b| b.builds.clone()))
        .unwrap_or_default();
    let load = st.home.manifest.with(|kept| Load {
        cpu: cpu(kept),
        memory_bytes: memory(),
        uptime_ms: None,
    });
    let news = before
        .as_ref()
        .is_some_and(|b| b.builds != builds || b.health != health);
    st.home.manifest.with(|kept| {
        kept.snapshot = Some(Arc::new(Snapshot {
            builds,
            health,
            drives,
            load,
        }))
    });
    news
}

async fn health(st: &AppState) -> Vec<(Piece, bridge::State, Option<Note>)> {
    let judge = |piece, alive: bool| match alive {
        true => (piece, bridge::State::Ok, None),
        false => (piece, bridge::State::Down, Some(Note::Silent)),
    };
    let queue = async {
        let r = timeout(
            PATIENCE,
            sqlx::query!(
                r#"SELECT EXISTS (SELECT 1 FROM jobs WHERE status = 'queued' AND run_after <= now()) AS "queued!",
                          EXISTS (SELECT 1 FROM jobs WHERE status = 'running'
                                  OR finished_at > now() - interval '30 minutes') AS "moving!""#
            )
            .fetch_one(&st.db),
        )
        .await;
        let r = r.ok().and_then(Result::ok);
        let queue = r.as_ref().map(|r| match r.queued && !r.moving {
            true => (Piece::Queue, bridge::State::Warn, Some(Note::Stalled)),
            false => (Piece::Queue, bridge::State::Ok, None),
        });
        (judge(Piece::Database, r.is_some()), queue)
    };
    let storage = timeout(PATIENCE, st.storage.head("healthcheck/probe"));
    let sound = timeout(PATIENCE, st.ml.health());
    let fetcher = async {
        let f = &st.config.fetcher;
        if !f.server {
            return (Piece::Fetcher, bridge::State::Off, None);
        }
        let ask = crate::acquire::server::health(&st.http, &f.url);
        judge(
            Piece::Fetcher,
            matches!(timeout(PATIENCE, ask).await, Ok(Ok(_))),
        )
    };
    let ((database, queue), storage, sound, fetcher) = tokio::join!(queue, storage, sound, fetcher);
    let mut out = vec![
        database,
        judge(Piece::Storage, matches!(storage, Ok(Ok(_)))),
        judge(Piece::Sound, matches!(sound, Ok(Ok(_)))),
        fetcher,
    ];
    out.extend(queue);
    out
}

async fn drives(st: &AppState) -> Vec<Drive> {
    let mut places: Vec<(Shelf, PathBuf)> = Vec::new();
    if st.config.storage.kind == StorageKind::Fs {
        places.push((Shelf::Files, st.config.storage.path.clone()));
    }
    places.extend(
        st.config
            .library
            .dirs
            .iter()
            .map(|d| (Shelf::Music, d.clone())),
    );
    places.extend(admin_system::backup_dir().map(|d| (Shelf::Backups, d)));
    if places.is_empty() {
        return Vec::new();
    }
    let own = own_bytes(st).await;
    let look = tokio::task::spawn_blocking(move || {
        let mut out: Vec<Drive> = Vec::new();
        for (shelf, path) in places {
            let Some(mut d) = drive(shelf, &path) else {
                continue;
            };
            // Папки музыки на одном диске — одна строка, а не по строке на папку
            if out
                .iter()
                .any(|o| o.volume == d.volume && o.shelf == d.shelf)
            {
                continue;
            }
            d.own = match shelf {
                Shelf::Files => own,
                Shelf::Backups => admin_system::list_backups(&path)
                    .ok()
                    .map(|files| files.iter().map(|f| f.size_bytes.max(0) as u64).sum()),
                Shelf::Music => None,
            };
            out.push(d);
        }
        out
    });
    // Отвалившийся сетевой диск может не отвечать минутами
    match timeout(PATIENCE, look).await {
        Ok(Ok(drives)) => drives,
        _ => Vec::new(),
    }
}

fn drive(shelf: Shelf, path: &Path) -> Option<Drive> {
    let v = rustix::fs::statvfs(path).ok()?;
    let total = v.f_blocks * v.f_frsize;
    (total > 0).then(|| Drive {
        shelf,
        path: path.to_path_buf(),
        // Номер файловой системы у соседних контейнеров один и тот же: по нему Хаб узнаёт общий диск
        volume: format!("{:x}", v.f_fsid),
        total,
        free: v.f_bavail * v.f_frsize,
        own: None,
    })
}

async fn own_bytes(st: &AppState) -> Option<u64> {
    let known = st
        .home
        .manifest
        .with(|k| k.own.filter(|(at, _)| at.elapsed() < OWN_EVERY));
    if let Some((_, bytes)) = known {
        return Some(bytes);
    }
    let sum = sqlx::query_scalar!(
        r#"SELECT ((SELECT COALESCE(sum(size_bytes), 0) FROM audio_files WHERE source <> 'local')
                 + (SELECT COALESCE(sum(cover_bytes), 0) FROM albums)
                 + (SELECT COALESCE(sum(picture_bytes), 0) FROM artists))::bigint AS "sum!""#
    )
    .fetch_one(&st.db);
    let bytes = timeout(PATIENCE, sum).await.ok()?.ok()?.max(0) as u64;
    st.home
        .manifest
        .with(|k| k.own = Some((Instant::now(), bytes)));
    Some(bytes)
}

/// Доля ядер, занятая этим процессом с прошлого раза. Только Linux: сервер живёт там.
fn cpu(kept: &mut Kept) -> Option<f32> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // Имя процесса в скобках может содержать пробелы: поля считаются после него
    let fields: Vec<&str> = stat.rsplit_once(')')?.1.split_whitespace().collect();
    let ticks: f64 = fields.get(11)?.parse::<f64>().ok()? + fields.get(12)?.parse::<f64>().ok()?;
    let spent = ticks / rustix::param::clock_ticks_per_second() as f64;
    let before = kept.cpu.replace((Instant::now(), spent));
    let (at, was) = before?;
    let cores = std::thread::available_parallelism().map_or(1, usize::from) as f64;
    let wall = at.elapsed().as_secs_f64();
    (wall > 0.5).then(|| (((spent - was) / wall / cores) as f32).clamp(0.0, 1.0))
}

fn memory() -> Option<u64> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    Some(pages * rustix::param::page_size() as u64)
}
