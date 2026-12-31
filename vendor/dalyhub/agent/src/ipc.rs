//! Как приложения Daly на одном компьютере слышат друг друга: файл сокета, на Windows — именованный канал.
//!
//! Токенов здесь не бывает: только названия приложений и состояние.

use std::{io, path::Path};

use tokio::io::{AsyncRead, AsyncWrite};

pub trait Stream: AsyncRead + AsyncWrite + Send + Unpin + 'static {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin + 'static> Stream for T {}

#[cfg(unix)]
pub use unix::*;
#[cfg(windows)]
pub use windows::*;

#[cfg(unix)]
mod unix {
    use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

    use tokio::net::{UnixListener, UnixStream};

    use super::*;

    const FILE: &str = "agent.sock";

    pub struct Listener(UnixListener, PathBuf);
    impl Listener {
        /// Зовёт только держатель замка, поэтому найденный файл — след упавшего приложения.
        pub fn bind(dir: &Path) -> io::Result<Self> {
            let path = dir.join(FILE);
            let _ = fs::remove_file(&path);
            let socket = UnixListener::bind(&path)?;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
            Ok(Self(socket, path))
        }
        pub async fn accept(&mut self) -> io::Result<impl Stream + use<>> {
            Ok(self.0.accept().await?.0)
        }
    }
    impl Drop for Listener {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.1);
        }
    }
    pub async fn connect(dir: &Path) -> io::Result<impl Stream + use<>> {
        UnixStream::connect(dir.join(FILE)).await
    }
}

#[cfg(windows)]
mod windows {
    use std::{
        ffi::OsString,
        hash::{DefaultHasher, Hash, Hasher},
    };

    use tokio::net::windows::named_pipe::{ClientOptions, NamedPipeServer, ServerOptions};

    use super::*;

    /// Каналы на Windows общие на весь компьютер: у каждой папки, а значит и у каждого человека, имя своё.
    fn name(dir: &Path) -> OsString {
        let mut h = DefaultHasher::new();
        dir.hash(&mut h);
        format!(r"\\.\pipe\daly-agent-{:016x}", h.finish()).into()
    }

    pub struct Listener(OsString, NamedPipeServer);
    impl Listener {
        pub fn bind(dir: &Path) -> io::Result<Self> {
            let name = name(dir);
            // `first_pipe_instance`: занятое кем-то имя — отказ, а не разговор с самозванцем
            let first = ServerOptions::new().first_pipe_instance(true).reject_remote_clients(true).create(&name)?;
            Ok(Self(name, first))
        }
        pub async fn accept(&mut self) -> io::Result<impl Stream + use<>> {
            self.1.connect().await?;
            let next = ServerOptions::new().reject_remote_clients(true).create(&self.0)?;
            Ok(std::mem::replace(&mut self.1, next))
        }
    }
    pub async fn connect(dir: &Path) -> io::Result<impl Stream + use<>> {
        ClientOptions::new().open(name(dir))
    }
}
