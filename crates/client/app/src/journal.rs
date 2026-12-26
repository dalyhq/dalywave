//! Журнал приложения в файле — `DalyWave.log` на устройстве: что нажали, что ответил сервер, что делал движок.
//! Никуда не отправляется. Адреса пишутся без параметров, ключей и паролей в нём нет.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

const NAME: &str = "DalyWave.log";
/// Больше — прежний файл уходит в `DalyWave.1.log`: вместе это несколько дней.
const LIMIT: u64 = 4 << 20;

struct Open {
    dir: PathBuf,
    file: File,
    size: u64,
}

static OPEN: Mutex<Option<Open>> = Mutex::new(None);

fn open(dir: &Path) -> std::io::Result<Open> {
    fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(NAME))?;
    let size = file.metadata()?.len();
    let dir = dir.to_owned();
    Ok(Open { dir, file, size })
}

pub fn start(dir: &Path) {
    match open(dir) {
        Ok(o) => *OPEN.lock().unwrap_or_else(PoisonError::into_inner) = Some(o),
        Err(e) => log::warn!("journal: {e}"),
    }
}

pub fn write(level: &str, target: &str, text: &str) {
    let mut open_file = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(o) = open_file.as_mut() else { return };
    let at = chrono::Local::now().format("%m-%d %H:%M:%S%.3f");
    let target = target.trim_start_matches("dalywave_");
    let line = format!("{at} {level:<5} {target}: {}\n", clean(text));
    if o.file.write_all(line.as_bytes()).is_err() {
        return;
    }
    o.size += line.len() as u64;
    if o.size > LIMIT {
        let _ = fs::rename(o.dir.join(NAME), o.dir.join("DalyWave.1.log"));
        *open_file = open(&o.dir.clone()).ok();
    }
}

/// Подписанные ссылки несут ключ в параметрах — после `?` ничего не пишем.
fn clean(text: &str) -> String {
    text.split_inclusive(char::is_whitespace)
        .map(|w| match (w.contains("://"), w.split_once('?')) {
            (true, Some((head, _))) => format!("{head}?… "),
            _ => w.replace('\n', " "),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_stay_out_and_lines_land_in_the_file() {
        assert_eq!(
            clean("get https://s/a.mp3?token=secret failed"),
            "get https://s/a.mp3?… failed"
        );
        let dir = tempfile::tempdir().unwrap();
        start(dir.path());
        write("info", "dalywave_app::app", "player: «Проба»");
        let text = fs::read_to_string(dir.path().join(NAME)).unwrap();
        assert!(text.contains("info  app::app: player: «Проба»"));
        *OPEN.lock().unwrap() = None;
    }
}
