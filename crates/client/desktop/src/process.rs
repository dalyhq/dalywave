//! Дочерняя программа с трубами и своей группой процессов — как у tauri-plugin-shell, через который
//! загрузчик запускало прежнее приложение. Без tokio::process: ему нужен обработчик SIGCHLD на весь
//! процесс, а он принадлежит хозяину (Swift, .NET).

use std::{
    io::{self, BufRead, BufReader, Read, Write},
    process::{ChildStdin, Command, Stdio},
    thread::JoinHandle,
};

use tokio::sync::mpsc::{Receiver, Sender, channel};

#[derive(Debug)]
pub enum Output {
    Stdout(Vec<u8>),
    Stderr(Vec<u8>),
    Error(String),
    /// Последнее событие: трубы дочитаны, процесс завершён.
    Exit {
        code: Option<i32>,
        signal: Option<i32>,
    },
}

/// Живёт, пока программа нужна: вместе с ним закрывается её stdin, и загрузчик выходит сам.
pub struct Child {
    stdin: ChildStdin,
    pid: u32,
    #[cfg(windows)]
    job: job::JobObject,
}

impl Child {
    pub fn pid(&self) -> u32 {
        self.pid
    }

    pub fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.stdin.write_all(bytes)
    }

    /// Убить всю группу: загрузчик PyInstaller, Python в нём и Deno.
    pub fn kill(self) -> io::Result<()> {
        #[cfg(unix)]
        {
            // Номер группы не выдадут заново, пока в ней кто-то есть, — даже если сам процесс уже вышел
            // SAFETY: обычный системный вызов с числами
            if unsafe { libc::killpg(self.pid as libc::pid_t, libc::SIGKILL) } != 0 {
                let e = io::Error::last_os_error();
                if e.raw_os_error() != Some(libc::ESRCH) {
                    return Err(e);
                }
            }
            Ok(())
        }
        #[cfg(windows)]
        self.job.terminate()
    }
}

/// Запустить. События читать до [`Output::Exit`]: пока их не берут, программа ждёт на записи.
pub fn spawn(mut cmd: Command) -> io::Result<(Receiver<Output>, Child)> {
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    // Окон консоли нет, а до выдачи Job Object программа стоит: никто не успеет родиться вне группы
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(
        &mut cmd,
        windows_sys::Win32::System::Threading::CREATE_NO_WINDOW
            | windows_sys::Win32::System::Threading::CREATE_SUSPENDED,
    );
    let mut child = cmd.spawn()?;
    #[cfg(windows)]
    let job = job::JobObject::assign(&child).inspect_err(|_| {
        let _ = child.kill();
        let _ = child.wait();
    })?;
    let missing = || io::Error::other("нет трубы");
    let stdin = child.stdin.take().ok_or_else(missing)?;
    let stdout = child.stdout.take().ok_or_else(missing)?;
    let stderr = child.stderr.take().ok_or_else(missing)?;
    // Запись в трубу умершей программы — ошибка, а не SIGPIPE: в приложении на Swift он не отключён и
    // закрыл бы всё приложение
    #[cfg(target_os = "macos")]
    // SAFETY: дескриптор открыт, пока жив `stdin`
    unsafe {
        use std::os::fd::AsRawFd;
        libc::fcntl(stdin.as_raw_fd(), libc::F_SETNOSIGPIPE, 1);
    }
    let pid = child.id();
    let (tx, rx) = channel(1);
    let readers = [
        read(stdout, tx.clone(), Output::Stdout),
        read(stderr, tx.clone(), Output::Stderr),
    ];
    std::thread::spawn(move || {
        let status = child.wait();
        for r in readers {
            let _ = r.join();
        }
        let _ = tx.blocking_send(match status {
            Ok(s) => Output::Exit {
                code: s.code(),
                #[cfg(unix)]
                signal: std::os::unix::process::ExitStatusExt::signal(&s),
                #[cfg(windows)]
                signal: None,
            },
            Err(e) => Output::Error(e.to_string()),
        });
    });
    let child = Child {
        stdin,
        pid,
        #[cfg(windows)]
        job,
    };
    Ok((rx, child))
}

fn read(
    pipe: impl Read + Send + 'static,
    tx: Sender<Output>,
    wrap: fn(Vec<u8>) -> Output,
) -> JoinHandle<()> {
    std::thread::spawn(move || {
        let mut pipe = BufReader::new(pipe);
        loop {
            let mut line = vec![];
            let out = match pipe.read_until(b'\n', &mut line) {
                Ok(0) => return,
                Ok(_) => wrap(line),
                Err(e) => {
                    let _ = tx.blocking_send(Output::Error(e.to_string()));
                    return;
                }
            };
            // Слушать перестали — дочитываем молча, чтобы программа не зависла на записи
            let _ = tx.blocking_send(out);
        }
    })
}

/// Группа процессов Windows. По job_object.rs из tauri-plugin-shell (Apache-2.0 OR MIT), а тот — по
/// process-wrap.
#[cfg(windows)]
mod job {
    use std::{io, mem, os::windows::io::AsRawHandle, process::Child, ptr};

    use windows_sys::Win32::{
        Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, TH32CS_SNAPTHREAD, THREADENTRY32, Thread32First,
                Thread32Next,
            },
            JobObjects::{AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject},
            Threading::{OpenThread, ResumeThread, THREAD_SUSPEND_RESUME},
        },
    };

    /// Закрытие описателя процессы не трогает.
    pub struct JobObject(HANDLE);

    // SAFETY: описатель уходит только в потокобезопасные вызовы Win32
    unsafe impl Send for JobObject {}
    // SAFETY: то же
    unsafe impl Sync for JobObject {}

    impl JobObject {
        /// Взять остановленный (`CREATE_SUSPENDED`) процесс в группу и отпустить его.
        pub fn assign(child: &Child) -> io::Result<Self> {
            // SAFETY: имя и права — по умолчанию
            let job = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
            if job.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self(job);
            // SAFETY: оба описателя открыты
            if unsafe { AssignProcessToJobObject(job.0, child.as_raw_handle()) } == 0 {
                return Err(io::Error::last_os_error());
            }
            resume(child.id())?;
            Ok(job)
        }

        pub fn terminate(&self) -> io::Result<()> {
            // SAFETY: описатель открыт
            if unsafe { TerminateJobObject(self.0, 1) } == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }
    }

    impl Drop for JobObject {
        fn drop(&mut self) {
            // SAFETY: описатель наш и больше не нужен
            unsafe { CloseHandle(self.0) };
        }
    }

    /// `std` закрывает описатель главного потока сразу, поэтому потоки ищем заново.
    fn resume(pid: u32) -> io::Result<()> {
        // SAFETY: снимок закрывается ниже
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        let result = resume_threads(snapshot, pid);
        // SAFETY: снимок открыт выше
        unsafe { CloseHandle(snapshot) };
        result
    }

    fn resume_threads(snapshot: HANDLE, pid: u32) -> io::Result<()> {
        // SAFETY: структура из чисел, размер указан
        let mut entry: THREADENTRY32 = unsafe { mem::zeroed() };
        entry.dwSize = mem::size_of::<THREADENTRY32>() as u32;
        // SAFETY: снимок открыт, запись своего размера
        let mut found = unsafe { Thread32First(snapshot, &mut entry) } != 0;
        while found {
            if entry.th32OwnerProcessID == pid {
                // SAFETY: описатель потока закрывается здесь же
                unsafe {
                    let thread = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                    if thread.is_null() {
                        return Err(io::Error::last_os_error());
                    }
                    let resumed = ResumeThread(thread);
                    let e = io::Error::last_os_error();
                    CloseHandle(thread);
                    if resumed == u32::MAX {
                        return Err(e);
                    }
                }
            }
            // SAFETY: как выше
            found = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[tokio::test(flavor = "multi_thread")]
    async fn kills_the_whole_group() {
        let mut cmd = Command::new("/bin/sh");
        // Внук держит трубы открытыми: без убийства группы конец не наступил бы минуту
        cmd.args(["-c", "sleep 60 & echo ready; echo oops >&2; wait"]);
        let (mut rx, child) = spawn(cmd).unwrap();
        let mut lines = vec![];
        for _ in 0..2 {
            match rx.recv().await.unwrap() {
                Output::Stdout(l) | Output::Stderr(l) => lines.push(l),
                other => panic!("{other:?}"),
            }
        }
        lines.sort();
        assert_eq!(lines, [b"oops\n".to_vec(), b"ready\n".to_vec()]);
        child.kill().unwrap();
        let end = tokio::time::timeout(std::time::Duration::from_secs(5), rx.recv()).await;
        let end = end.unwrap().unwrap();
        assert!(
            matches!(
                end,
                Output::Exit {
                    signal: Some(9),
                    ..
                }
            ),
            "{end:?}"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_dead_program_is_an_error_not_a_signal() {
        let (mut rx, mut child) = spawn(Command::new("/usr/bin/true")).unwrap();
        assert!(matches!(
            rx.recv().await,
            Some(Output::Exit { code: Some(0), .. })
        ));
        assert!(child.write(b"{}\n").is_err());
        child.kill().unwrap();
    }
}
