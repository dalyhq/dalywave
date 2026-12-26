//! Токен загрузчика `dwk_…` в связке ключей (Windows — «Диспетчер учётных данных»): отдельная запись на
//! каждый сервер, та же, что у прежнего приложения. Читаем сами, а не через хозяина: его `secret.*` —
//! токен устройства, и перепутать их нельзя.

use crate::{Error, Result};

const SERVICE: &str = "rest.daly.wave";

pub trait Tokens: Send + Sync + 'static {
    fn load(&self, server: &str) -> Result<Option<String>>;
    fn store(&self, server: &str, token: &str) -> Result<()>;
    fn delete(&self, server: &str) -> Result<()>;
}

pub struct Keychain;

fn failed(e: keyring_core::Error) -> Error {
    Error::new(500, "keychain", format!("связка ключей: {e}"))
}

fn entry(server: &str) -> Result<keyring_core::Entry> {
    let user = format!("downloader-token {server}");
    Ok(keyring::Entry::new(SERVICE, &user).map_err(failed)?.inner)
}

impl Tokens for Keychain {
    fn load(&self, server: &str) -> Result<Option<String>> {
        match entry(server)?.get_password() {
            Ok(token) if !token.is_empty() => Ok(Some(token)),
            Ok(_) | Err(keyring_core::Error::NoEntry) => Ok(None),
            Err(e) => Err(failed(e)),
        }
    }

    fn store(&self, server: &str, token: &str) -> Result<()> {
        entry(server)?.set_password(token).map_err(failed)
    }

    fn delete(&self, server: &str) -> Result<()> {
        match entry(server)?.delete_credential() {
            Ok(()) | Err(keyring_core::Error::NoEntry) => Ok(()),
            Err(e) => Err(failed(e)),
        }
    }
}
