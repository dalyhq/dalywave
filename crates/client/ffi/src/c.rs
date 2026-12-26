//! C ABI для Swift и C# — `include/dalywave.h`.

use std::{
    ffi::{CStr, CString, c_char, c_void},
    panic::{AssertUnwindSafe, catch_unwind},
    sync::Arc,
};

use crate::{Core, Platform};

type Slot = Option<Vec<u8>>;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DwHost {
    ctx: *mut c_void,
    event: extern "C" fn(*mut c_void, *const c_char, *const u8, usize),
    reply: extern "C" fn(*mut c_void, u64, i32, *const u8, usize),
    ask: extern "C" fn(*mut c_void, *const c_char, *const u8, usize, *mut c_void),
}

// SAFETY: договор `dalywave.h`: колбэки и `ctx` приложения годятся для вызова из любого потока
unsafe impl Send for DwHost {}
// SAFETY: то же
unsafe impl Sync for DwHost {}

impl Platform for DwHost {
    fn event(&self, name: &str, json: &[u8]) {
        let name = CString::new(name).unwrap_or_default();
        (self.event)(self.ctx, name.as_ptr(), json.as_ptr(), json.len());
    }
    fn reply(&self, id: u64, ok: bool, json: &[u8]) {
        (self.reply)(self.ctx, id, i32::from(ok), json.as_ptr(), json.len());
    }
    fn ask(&self, what: &str, json: &[u8]) -> Option<Vec<u8>> {
        let what = CString::new(what).unwrap_or_default();
        let mut slot: Slot = None;
        let to = (&raw mut slot).cast::<c_void>();
        (self.ask)(self.ctx, what.as_ptr(), json.as_ptr(), json.len(), to);
        slot
    }
}

/// # Safety
/// `ptr` — `len` байт или NULL.
unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if ptr.is_null() || len == 0 {
        return &[];
    }
    // SAFETY: обещано вызывающим
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

/// # Safety
/// `ptr` — строка C или NULL.
unsafe fn text<'a>(ptr: *const c_char) -> &'a str {
    if ptr.is_null() {
        return "";
    }
    // SAFETY: обещано вызывающим
    unsafe { CStr::from_ptr(ptr) }.to_str().unwrap_or("")
}

/// Паника ядра не должна пересечь границу языков.
fn guard<T>(f: impl FnOnce() -> T) -> Option<T> {
    catch_unwind(AssertUnwindSafe(f))
        .inspect_err(|_| log::error!("паника ядра на границе"))
        .ok()
}

/// # Safety
/// `config` — `len` байт JSON; колбэки `host` живут до [`dw_stop`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dw_start(config: *const u8, len: usize, host: DwHost) -> *mut c_void {
    // SAFETY: обещано вызывающим
    let config = unsafe { bytes(config, len) };
    guard(|| Core::start(config, Arc::new(host)))
        .flatten()
        .map_or(std::ptr::null_mut(), |c| Box::into_raw(Box::new(c)).cast())
}

/// # Safety
/// `client` — из [`dw_start`]; `name` — строка C; `json` — `len` байт или NULL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dw_call(
    client: *const c_void,
    id: u64,
    name: *const c_char,
    json: *const u8,
    len: usize,
) {
    // SAFETY: обещано вызывающим
    let (core, name, json) = unsafe { (&*client.cast::<Core>(), text(name), bytes(json, len)) };
    guard(|| core.call(id, name, json));
}

/// # Safety
/// Как у [`dw_call`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dw_signal(
    client: *const c_void,
    name: *const c_char,
    json: *const u8,
    len: usize,
) {
    // SAFETY: обещано вызывающим
    let (core, name, json) = unsafe { (&*client.cast::<Core>(), text(name), bytes(json, len)) };
    guard(|| core.signal(name, json));
}

/// # Safety
/// `client` — из [`dw_start`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dw_close(client: *const c_void) {
    // SAFETY: обещано вызывающим
    let core = unsafe { &*client.cast::<Core>() };
    guard(|| core.client.close());
}

/// # Safety
/// `client` — из [`dw_start`], больше им не пользуются.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dw_stop(client: *mut c_void) {
    // SAFETY: обещано вызывающим
    let core = unsafe { Box::from_raw(client.cast::<Core>()) };
    guard(|| drop(core));
}

/// # Safety
/// Только из колбэка `ask`, с его `slot`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dw_answer(slot: *mut c_void, json: *const u8, len: usize) {
    // SAFETY: `slot` — переменная `ask`, который ждёт возврата колбэка
    unsafe { *slot.cast::<Slot>() = Some(bytes(json, len).to_vec()) };
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use serde_json::{Value, json};

    use super::*;

    type Heard = (String, Value);

    extern "C" fn on_event(ctx: *mut c_void, name: *const c_char, p: *const u8, len: usize) {
        // SAFETY: `ctx` — отправитель из проверки, он живёт дольше ядра
        let (tx, name, b) = unsafe {
            (
                &*ctx.cast::<mpsc::Sender<Heard>>(),
                text(name),
                bytes(p, len),
            )
        };
        let _ = tx.send((name.into(), serde_json::from_slice(b).unwrap()));
    }
    extern "C" fn on_reply(ctx: *mut c_void, id: u64, ok: i32, p: *const u8, len: usize) {
        // SAFETY: как в `on_event`
        let (tx, b) = unsafe { (&*ctx.cast::<mpsc::Sender<Heard>>(), bytes(p, len)) };
        let _ = tx.send((format!("{id}:{ok}"), serde_json::from_slice(b).unwrap()));
    }
    extern "C" fn on_ask(
        _: *mut c_void,
        what: *const c_char,
        _: *const u8,
        _: usize,
        slot: *mut c_void,
    ) {
        // SAFETY: `slot` из `ask`
        unsafe {
            let reply = match text(what) {
                "secret.load" => json!({ "ok": null }),
                "network" => json!("wifi"),
                _ => return,
            }
            .to_string();
            dw_answer(slot, reply.as_ptr(), reply.len());
        }
    }

    #[test]
    fn calls_and_events_cross_the_border() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel::<Heard>();
        // Потоки ядра могут прислать событие и после остановки
        let tx: &'static _ = Box::leak(Box::new(tx));
        let wait = |what: &str| loop {
            let (name, v) = rx.recv_timeout(Duration::from_secs(10)).expect(what);
            if name == what {
                break v;
            }
        };
        let host = DwHost {
            ctx: std::ptr::from_ref(tx).cast_mut().cast(),
            event: on_event,
            reply: on_reply,
            ask: on_ask,
        };
        let cfg = json!({
            "dataDir": dir.path(), "configDir": dir.path(), "platform": "macos", "kind": "laptop",
            "version": "1.0.0", "deviceName": "Мак", "silent": true,
            "defaultServer": "https://wave.example",
            "desktop": { "fetcherPath": dir.path().join("dalywave-fetcher") },
        })
        .to_string();
        // SAFETY: данные живут до возврата, `tx` — до конца проверки
        unsafe {
            assert!(dw_start(b"{}".as_ptr(), 2, host).is_null());
            assert_eq!(wait("fatal")["code"], "invalid");
            let c = dw_start(cfg.as_ptr(), cfg.len(), host);
            assert!(!c.is_null());
            let desktop = cfg!(any(target_os = "macos", target_os = "windows"));
            if desktop {
                assert_eq!(wait("downloader.state")["phase"], "signed-out");
            }
            dw_call(c, 1, c"state".as_ptr(), std::ptr::null(), 0);
            let s = wait("1:1");
            assert_eq!(s["server"]["url"], "https://wave.example");
            assert_eq!(s["session"], Value::Null);
            let seek = br#"{"positionMs":"x"}"#;
            dw_call(c, 2, c"player.seek".as_ptr(), seek.as_ptr(), seek.len());
            assert_eq!(wait("2:0")["code"], "invalid");
            dw_call(c, 3, c"nothing".as_ptr(), std::ptr::null(), 0);
            assert_eq!(wait("3:0")["code"], "invalid");
            if desktop {
                dw_call(c, 4, c"updates.state".as_ptr(), std::ptr::null(), 0);
                assert_eq!(wait("4:0")["code"], "unsupported");
                dw_call(c, 5, c"screensaver.state".as_ptr(), std::ptr::null(), 0);
                assert_eq!(wait("5:1")["available"], false);
            }
            dw_signal(c, c"visible".as_ptr(), b"false".as_ptr(), 5);
            dw_close(c);
            dw_stop(c);
        }
    }
}
