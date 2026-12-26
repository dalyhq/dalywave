//! Приложение DalyWave без экранов: одно ядро для iPhone, iPad, Mac, Android и Windows.
//!
//! Экраны — нативные; они вызывают ядро через `dalywave-ffi` и получают от него события.

use std::sync::{Mutex, MutexGuard};

pub mod app;
pub mod auth;
mod backend;
pub mod client;
pub mod config;
#[cfg(any(target_os = "macos", target_os = "windows"))]
mod desktop;
mod engine;
pub mod error;
pub mod journal;
pub mod live;
mod mixes;
pub mod net;
mod network;
pub mod offline;
pub mod outbox;
pub mod peaks;
pub mod queue;
pub mod server;
pub mod settings;

/// Замок, который не ломается после паники в другом потоке.
pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
