//! Проверка подписи обновления и его установка — по updater.rs из tauri-plugin-updater 2.14
//! (Apache-2.0 OR MIT): старые и новые приложения ставят одни и те же файлы одинаково.

use base64::{Engine, engine::general_purpose::STANDARD};
use minisign_verify::{PublicKey, Signature};

/// Подпись верна и сделана для этой версии. Ответ сервера не подписан: без сверки версии подменённый
/// ответ выдал бы старый выпуск за новый.
pub fn verify(
    data: &[u8],
    signature: &str,
    key: &str,
    version: &str,
) -> std::result::Result<(), String> {
    let text = |b64: &str| {
        let bytes = STANDARD.decode(b64).map_err(|e| e.to_string())?;
        String::from_utf8(bytes).map_err(|e| e.to_string())
    };
    let key = PublicKey::decode(&text(key)?).map_err(|e| e.to_string())?;
    let signature = Signature::decode(&text(signature)?).map_err(|e| e.to_string())?;
    key.verify(data, &signature, true)
        .map_err(|e| format!("подпись не сошлась: {e}"))?;
    // Комментарий подписан вместе с файлом — читать его можно только после проверки
    let signed = signature
        .trusted_comment()
        .split('\t')
        .find_map(|f| f.strip_prefix("version:"))
        .ok_or("в подписи нет версии")?;
    if signed.trim_start_matches('v') != version {
        return Err(format!("подписана версия {signed}, а не {version}"));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub use mac::apply;
#[cfg(windows)]
pub use win::{apply, shell_execute};

#[cfg(target_os = "macos")]
mod mac {
    use std::{
        ffi::CString,
        io::{self, ErrorKind},
        os::unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, PermissionsExt},
        },
        path::{Path, PathBuf},
        process::Command,
    };

    /// Заменить `app` содержимым `.app.tar.gz`. `ask` — если прав не хватает, спросить пароль
    /// администратора; при выходе спрашивать некого.
    pub fn apply(
        app: &Path,
        _version: &str,
        archive: &[u8],
        ask: bool,
    ) -> std::result::Result<(), String> {
        let text = |e: io::Error| e.to_string();
        // Перенос возможен только внутри одного тома: временные папки — на томе приложения. Нет такого
        // места — отказаться сейчас, а не когда старое приложение уже убрано
        let dev = std::fs::symlink_metadata(app).map_err(text)?.dev();
        let root = [
            Some(std::env::temp_dir()),
            app.parent().map(Path::to_path_buf),
        ]
        .into_iter()
        .flatten()
        .find(|d| d.metadata().is_ok_and(|m| m.dev() == dev))
        .ok_or("нет временной папки на томе приложения")?;
        let temp = |name: &str| {
            let dir = tempfile::Builder::new().prefix(name).tempdir_in(&root);
            dir.map_err(text)
        };
        let old = temp("dalywave_current_app")?;
        let new = temp("dalywave_updated_app")?;
        unpack(archive, new.path()).map_err(text)?;

        let backup = old.path().join("current_app");
        let moved = match swap(app, new.path()) {
            // Том не умеет менять местами — двумя переносами
            Err(e) if e.kind() != ErrorKind::PermissionDenied => replace(app, new.path(), &backup),
            r => r,
        };
        let result = match moved {
            Err(e) if e.kind() == ErrorKind::PermissionDenied && ask => {
                as_admin(app, new.path(), &backup)
            }
            r => r.map_err(text),
        };
        if let Err(e) = result {
            return Err(match keep_backup(app, old, &backup) {
                Some(kept) => format!("{e}; прежнее приложение — {}", kept.display()),
                None => e,
            });
        }
        // Finder и Dock узнают о новом приложении по времени папки
        let _ = Command::new("/usr/bin/touch").arg(app).status();
        Ok(())
    }

    /// Содержимое архива без верхней папки `DalyWave.app` — в `to`.
    fn unpack(archive: &[u8], to: &Path) -> io::Result<()> {
        let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(archive));
        for entry in archive.entries()? {
            let mut entry = entry?;
            let inside: PathBuf = entry.path()?.iter().skip(1).collect();
            let path = to.join(inside);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            entry.unpack(&path)?;
        }
        // Временная папка создаётся закрытой (0700), а станет самим приложением: его запускают и другие
        // пользователи Mac
        std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o755))
    }

    /// Поменять местами за один шаг: приложение не пропадает ни на миг. Умеет APFS.
    fn swap(app: &Path, new: &Path) -> io::Result<()> {
        let from = CString::new(new.as_os_str().as_bytes())?;
        let to = CString::new(app.as_os_str().as_bytes())?;
        // SAFETY: обе строки живут дольше вызова, он их только читает
        if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) } == 0 {
            return Ok(());
        }
        Err(io::Error::last_os_error())
    }

    /// Два переноса; второй не удался — первый отменяется.
    fn replace(app: &Path, new: &Path, backup: &Path) -> io::Result<()> {
        std::fs::rename(app, backup)?;
        std::fs::rename(new, app).inspect_err(|_| {
            let _ = std::fs::rename(backup, app);
        })
    }

    /// `renamex_np` из оболочки: команды для обмена нет, а osascript есть на каждом Mac (2 —
    /// `RENAME_SWAP`).
    const SWAP_JXA: &str = r#"function run(argv) {
  ObjC.import("stdio");
  return $.renamex_np(argv[0], argv[1], 2) === 0 ? "swapped" : "failed";
}"#;

    fn sh(s: &str) -> String {
        format!("'{}'", s.replace('\'', r"'\''"))
    }

    /// То же, что [`swap`] и [`replace`], одной командой оболочки. Переносы — только когда точно известно,
    /// что обмена не было: после него они вернули бы старое приложение.
    pub(super) fn admin_command(app: &Path, new: &Path, backup: &Path) -> String {
        let [app, new, backup] = [app, new, backup].map(|p| sh(&p.to_string_lossy()));
        let swap = sh(SWAP_JXA);
        format!(
            "case \"$(/usr/bin/osascript -l JavaScript -e {swap} {new} {app} 2>/dev/null)\" in \
             swapped) rm -rf {new};; \
             failed) mv -f {app} {backup} && {{ mv -f {new} {app} || {{ mv -f {backup} {app}; exit 1; }}; }} && rm -rf {backup};; \
             *) exit 1;; esac"
        )
    }

    /// Пароль спрашивает система. Отдельным процессом: AppleScript внутри приложения требует главного
    /// потока, а он не наш.
    fn as_admin(app: &Path, new: &Path, backup: &Path) -> std::result::Result<(), String> {
        let command = admin_command(app, new, backup);
        let quoted = command.replace('\\', r"\\").replace('"', "\\\"");
        let script = format!("do shell script \"{quoted}\" with administrator privileges");
        let out = Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            return Ok(());
        }
        let said = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(format!("новое приложение не встало на место: {said}"))
    }

    /// Прежнее приложение не вернулось на место — единственная копия в папке, которую macOS чистит сама:
    /// перенести её рядом с приложением или в домашнюю папку.
    fn keep_backup(app: &Path, dir: tempfile::TempDir, backup: &Path) -> Option<PathBuf> {
        if std::fs::symlink_metadata(app).is_ok() || std::fs::symlink_metadata(backup).is_err() {
            return None;
        }
        let stem = app.file_stem().unwrap_or_default().to_string_lossy();
        let name = format!("{stem} (previous version).app");
        let kept = [app.parent().map(Path::to_path_buf), Some(crate::home())]
            .into_iter()
            .flatten()
            .map(|d| d.join(&name))
            // `rename` заменяет пустую папку — на существующее не переносим
            .filter(|p| std::fs::symlink_metadata(p).is_err())
            .find(|p| std::fs::rename(backup, p).is_ok());
        Some(kept.unwrap_or_else(|| {
            let _ = dir.keep();
            backup.into()
        }))
    }
}

#[cfg(windows)]
mod win {
    use std::{
        ffi::{OsStr, OsString},
        io,
        os::windows::ffi::{OsStrExt, OsStringExt},
        path::Path,
    };

    use windows_sys::{
        Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOW},
        w,
    };

    /// Запустить установщик NSIS: он ждёт закрытия приложения, ставит новую версию с одной полосой хода и
    /// запускает её с прежними аргументами.
    pub fn apply(
        _app: &Path,
        version: &str,
        bytes: &[u8],
        _ask: bool,
    ) -> std::result::Result<(), String> {
        if !bytes.starts_with(b"MZ") {
            return Err("в обновлении не установщик".into());
        }
        let text = |e: io::Error| e.to_string();
        // Папка остаётся: установщик работает из неё, когда нас уже нет
        let dir = tempfile::Builder::new()
            .prefix(&format!("DalyWave-{version}-updater-"))
            .tempdir()
            .map_err(text)?
            .keep();
        let file = dir.join(format!("DalyWave-{version}-installer.exe"));
        std::fs::write(&file, bytes).map_err(text)?;
        // `installMode: passive` прежнего приложения и перезапуск после установки
        let mut args = OsString::from("/P /UPDATE /R /ARGS");
        for a in std::env::args_os().skip(1) {
            args.push(" ");
            args.push(escape(&a));
        }
        shell_execute(file.as_os_str(), &args).map_err(text)
    }

    pub fn shell_execute(file: &OsStr, args: &OsStr) -> io::Result<()> {
        let wide = |s: &OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
        let (file, args) = (wide(file), wide(args));
        // SAFETY: строки с нулём в конце живут дольше вызова
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                w!("open"),
                file.as_ptr(),
                args.as_ptr(),
                std::ptr::null(),
                SW_SHOW,
            )
        } as isize;
        // Успех — больше 32; у частых отказов (нет файла, нет доступа) — номера ошибок Win32
        match i32::try_from(code) {
            Ok(c @ (2 | 3 | 5 | 8 | 11)) => Err(io::Error::from_raw_os_error(c)),
            Ok(c) if c <= 32 => Err(io::Error::other(format!("ShellExecuteW: код {c}"))),
            _ => Ok(()),
        }
    }

    /// Как у std, но ещё и «/» — в кавычках: иначе NSIS примет аргумент за свой.
    fn escape(arg: &OsStr) -> OsString {
        let mut out: Vec<u16> = vec![];
        let quote = arg.is_empty()
            || arg
                .encode_wide()
                .any(|c| b" \t/".map(u16::from).contains(&c));
        let (slash, mark) = (u16::from(b'\\'), u16::from(b'"'));
        if quote {
            out.push(mark);
        }
        let mut slashes = 0;
        for c in arg.encode_wide() {
            if c == slash {
                slashes += 1;
            } else {
                if c == mark {
                    out.extend(std::iter::repeat_n(slash, slashes + 1));
                }
                slashes = 0;
            }
            out.push(c);
        }
        if quote {
            out.extend(std::iter::repeat_n(slash, slashes));
            out.push(mark);
        }
        OsString::from_wide(&out)
    }
}

#[cfg(test)]
pub mod tests {
    use minisign::KeyPair;

    use super::*;

    /// Подпись, какую ставит `tauri signer sign`; комментарий — с версией или без.
    pub fn sign(keys: &KeyPair, data: &[u8], comment: &str) -> String {
        let signed = minisign::sign(None, &keys.sk, data, Some(comment), None);
        STANDARD.encode(signed.unwrap().to_string())
    }

    pub fn public(keys: &KeyPair) -> String {
        STANDARD.encode(keys.pk.to_box().unwrap().into_string())
    }

    #[test]
    fn only_our_signature_for_this_version() {
        let keys = KeyPair::generate_unencrypted_keypair().unwrap();
        let other = KeyPair::generate_unencrypted_keypair().unwrap();
        let (key, data) = (public(&keys), b"archive".as_slice());
        let good = sign(
            &keys,
            data,
            "timestamp:1\tfile:DalyWave.app.tar.gz\tversion:1.2.3",
        );
        verify(data, &good, &key, "1.2.3").unwrap();
        // Старый выпуск под видом нового
        assert!(verify(data, &good, &key, "1.2.4").is_err());
        assert!(verify(b"archivE", &good, &key, "1.2.3").is_err());
        assert!(verify(data, &good, &public(&other), "1.2.3").is_err());
        assert!(verify(data, "не base64", &key, "1.2.3").is_err());
        let unversioned = sign(&keys, data, "timestamp:1\tfile:DalyWave.app.tar.gz");
        assert!(verify(data, &unversioned, &key, "1.2.3").is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_admin_command_swaps_without_a_password() {
        // Пути с пробелом и кавычкой; права здесь не нужны, поэтому команду проверяем саму
        let dir = tempfile::tempdir().unwrap();
        let app = dir.path().join("Daly's Wave.app");
        let (new, backup) = (dir.path().join("new"), dir.path().join("old one"));
        for (d, text) in [(&app, "старое"), (&new, "новое")] {
            std::fs::create_dir(d).unwrap();
            std::fs::write(d.join("v"), text).unwrap();
        }
        let command = mac::admin_command(&app, &new, &backup);
        let status = std::process::Command::new("/bin/sh")
            .args(["-c", &command])
            .status();
        assert!(status.unwrap().success());
        assert_eq!(std::fs::read_to_string(app.join("v")).unwrap(), "новое");
        assert!(!new.exists() && !backup.exists());
    }
}
