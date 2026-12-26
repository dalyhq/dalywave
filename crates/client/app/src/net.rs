//! Запросы к серверу с токеном устройства.

use std::{
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use futures_util::StreamExt;
use reqwest::Method;
use serde_json::Value;
use tokio::io::AsyncWriteExt;

use crate::{
    config::Secrets,
    error::{AppError, AppResult},
    lock,
};

/// Эти адреса отвечают 401 штатно — это не «сессия кончилась».
const AUTH_PATHS: [&str; 5] = [
    "/api/auth/me",
    "/api/auth/password",
    "/api/auth/providers",
    "/api/auth/local/login",
    "/api/auth/account/password",
];

pub struct Net {
    pub http: reqwest::Client,
    secrets: Arc<dyn Secrets>,
    /// Токен из связки ключей: (адрес, токен). «Нет входа» не запоминается.
    token: Mutex<Option<(String, String)>>,
    /// Растёт, когда сервер ответил «сессия кончилась».
    expired: AtomicU64,
}

impl Net {
    pub fn new(user_agent: &str, secrets: Arc<dyn Secrets>) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(user_agent)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(60));
        // Проверяющий сертификаты из ОС без подъёма через Java роняет первый же https, поэтому корни — свои, как у
        // сокета и загрузок. Шифры называем явно: rustls в сборке собран с двумя наборами и сам не выбирает
        #[cfg(target_os = "android")]
        let http = {
            let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
            http.tls_certs_only(
                webpki_root_certs::TLS_SERVER_ROOT_CERTS
                    .iter()
                    .filter_map(|c| reqwest::Certificate::from_der(c).ok()),
            )
        };
        let http = http.build().unwrap_or_default();
        Self {
            http,
            secrets,
            token: Mutex::new(None),
            expired: AtomicU64::new(0),
        }
    }

    /// Токен устройства для сервера. Связка ключей может показать системный запрос — не с главного потока.
    pub fn token(&self, server: &str) -> Option<String> {
        self.try_token(server).unwrap_or_else(|e| {
            log::warn!("no device token: {e}");
            None
        })
    }

    /// То же, но «связка ключей не ответила» отличается от «вход не выполнен».
    pub fn try_token(&self, server: &str) -> Result<Option<String>, String> {
        if let Some((s, t)) = lock(&self.token).as_ref()
            && s == server
        {
            return Ok(Some(t.clone()));
        }
        let found = self.secrets.load(server)?;
        if let Some(t) = &found {
            *lock(&self.token) = Some((server.into(), t.clone()));
        }
        Ok(found)
    }

    pub fn save_token(&self, server: &str, token: &str) -> AppResult<()> {
        self.secrets
            .store(server, token)
            .map_err(|e| AppError::new(500, "keychain", e))?;
        *lock(&self.token) = Some((server.into(), token.into()));
        Ok(())
    }

    pub fn delete_token(&self, server: &str) -> AppResult<()> {
        *lock(&self.token) = None;
        self.secrets
            .delete(server)
            .map_err(|e| AppError::new(500, "keychain", e))
    }

    pub fn forget_token(&self) {
        *lock(&self.token) = None;
    }

    /// Сколько раз сервер отвечал, что вход больше не действует.
    pub fn expired(&self) -> u64 {
        self.expired.load(Ordering::Relaxed)
    }

    fn request(&self, server: &str, method: Method, path: &str) -> reqwest::RequestBuilder {
        let mut req = self
            .http
            .request(method, format!("{server}{path}"))
            .header("Accept", "application/json");
        if let Some(t) = self.token(server) {
            req = req.bearer_auth(t);
        }
        req
    }

    /// Запрос и тело ответа целиком. Ошибка сервера — [`AppError`] с его кодом и текстом.
    pub async fn send(
        &self,
        server: &str,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> AppResult<(u16, Vec<u8>)> {
        let mut req = self.request(server, method, path);
        if let Some(b) = body {
            req = req.json(b);
        }
        self.finish(path, req).await
    }

    async fn finish(&self, path: &str, req: reqwest::RequestBuilder) -> AppResult<(u16, Vec<u8>)> {
        let res = req.send().await?;
        let status = res.status().as_u16();
        let bytes = res.bytes().await?;
        if (200..300).contains(&status) {
            return Ok((status, bytes.to_vec()));
        }
        let bare = path.split('?').next().unwrap_or(path);
        if status == 401 && !AUTH_PATHS.contains(&bare) {
            self.expired.fetch_add(1, Ordering::Relaxed);
        }
        Err(AppError::from_response(status, &bytes))
    }

    /// Отправить файл телом запроса; `progress` — 0…1.
    pub async fn upload(
        &self,
        server: &str,
        method: Method,
        path: &str,
        file: &Path,
        mime: &str,
        progress: impl Fn(f64) + Send + 'static,
    ) -> AppResult<Vec<u8>> {
        let total = tokio::fs::metadata(file)
            .await
            .map_err(AppError::internal)?
            .len();
        let opened = tokio::fs::File::open(file)
            .await
            .map_err(AppError::internal)?;
        let mut sent = 0u64;
        let stream = futures_util::stream::unfold(opened, |mut f| async move {
            let mut buf = vec![0u8; 256 * 1024];
            match tokio::io::AsyncReadExt::read(&mut f, &mut buf).await {
                Ok(0) => None,
                Ok(n) => {
                    buf.truncate(n);
                    Some((Ok::<_, std::io::Error>(buf), f))
                }
                Err(e) => Some((Err(e), f)),
            }
        })
        .inspect(move |c| {
            if let Ok(c) = c {
                sent += c.len() as u64;
                progress(sent as f64 / total.max(1) as f64);
            }
        });
        let req = self
            .request(server, method, path)
            .timeout(Duration::from_secs(3600))
            .header("Content-Type", mime)
            .header("Content-Length", total)
            .body(reqwest::Body::wrap_stream(stream));
        Ok(self.finish(path, req).await?.1)
    }

    /// Скачать ответ сервера в файл (выгрузка медиатеки, видео истории).
    pub async fn download(&self, server: &str, path: &str, to: &Path) -> AppResult<()> {
        let res = self
            .request(server, Method::GET, path)
            .timeout(Duration::from_secs(3600))
            .send()
            .await?;
        let status = res.status().as_u16();
        if !(200..300).contains(&status) {
            return Err(AppError::from_response(status, &res.bytes().await?));
        }
        let mut file = tokio::fs::File::create(to)
            .await
            .map_err(AppError::internal)?;
        let mut stream = res.bytes_stream();
        while let Some(chunk) = stream.next().await {
            file.write_all(&chunk?).await.map_err(AppError::internal)?;
        }
        file.flush().await.map_err(AppError::internal)
    }
}
