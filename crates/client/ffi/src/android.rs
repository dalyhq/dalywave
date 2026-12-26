//! JNI для Kotlin: `rest.daly.wave.core.Native`. Методы приложения — интерфейс `NativeHost`:
//! `event(String, byte[])`, `reply(long, boolean, byte[])`, `ask(String, byte[]): byte[]?`.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, Once},
};

use jni::{
    JNIEnv, JavaVM,
    objects::{GlobalRef, JByteArray, JClass, JObject, JString, JValue},
    sys::{jboolean, jlong},
};

use crate::{Core, Platform};

struct Kotlin {
    vm: JavaVM,
    host: GlobalRef,
}

impl Kotlin {
    /// Выполнить с JNI; локальные ссылки освобождаются сразу: потоки ядра в Java не возвращаются.
    fn with<T>(
        &self,
        f: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> jni::errors::Result<T>,
    ) -> Option<T> {
        let mut env = self.vm.attach_current_thread_as_daemon().ok()?;
        let r = env.with_local_frame(8, |env| f(env, self.host.as_obj()));
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        r.ok()
    }
}

impl Platform for Kotlin {
    fn event(&self, name: &str, json: &[u8]) {
        self.with(|env, host| {
            let (name, json) = (env.new_string(name)?, env.byte_array_from_slice(json)?);
            let args = [JValue::Object(&name), JValue::Object(&json)];
            env.call_method(host, "event", "(Ljava/lang/String;[B)V", &args)
                .map(|_| ())
        });
    }
    fn reply(&self, id: u64, ok: bool, json: &[u8]) {
        self.with(|env, host| {
            let json = env.byte_array_from_slice(json)?;
            let args = [
                JValue::Long(id.cast_signed()),
                JValue::Bool(ok.into()),
                JValue::Object(&json),
            ];
            env.call_method(host, "reply", "(JZ[B)V", &args).map(|_| ())
        });
    }
    fn ask(&self, what: &str, json: &[u8]) -> Option<Vec<u8>> {
        self.with(|env, host| {
            let (what, json) = (env.new_string(what)?, env.byte_array_from_slice(json)?);
            let args = [JValue::Object(&what), JValue::Object(&json)];
            let r = env
                .call_method(host, "ask", "(Ljava/lang/String;[B)[B", &args)?
                .l()?;
            if r.is_null() {
                return Ok(None);
            }
            env.convert_byte_array(JByteArray::from(r)).map(Some)
        })
        .flatten()
    }
}

fn start(
    env: &mut JNIEnv<'_>,
    context: &JObject<'_>,
    config: &JByteArray<'_>,
    host: &JObject<'_>,
) -> jni::errors::Result<Option<Core>> {
    static CONTEXT: Once = Once::new();
    let vm = env.get_java_vm()?;
    let context = env.new_global_ref(context)?;
    CONTEXT.call_once(|| {
        // SAFETY: виртуальная машина живёт до конца процесса, ссылка на контекст не освобождается
        unsafe {
            ndk_context::initialize_android_context(
                vm.get_java_vm_pointer().cast(),
                context.as_obj().as_raw().cast(),
            );
        }
        std::mem::forget(context);
    });
    let host = env.new_global_ref(host)?;
    let config = env.convert_byte_array(config)?;
    Ok(Core::start(&config, Arc::new(Kotlin { vm, host })))
}

fn body(env: &JNIEnv<'_>, b: &JByteArray<'_>) -> Vec<u8> {
    if b.is_null() {
        return vec![];
    }
    env.convert_byte_array(b).unwrap_or_default()
}

fn name(env: &mut JNIEnv<'_>, s: &JString<'_>) -> String {
    env.get_string(s).map(String::from).unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_core_Native_start(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    context: JObject<'_>,
    config: JByteArray<'_>,
    host: JObject<'_>,
) -> jlong {
    let r = catch_unwind(AssertUnwindSafe(|| {
        start(&mut env, &context, &config, &host).ok().flatten()
    }));
    match r {
        Ok(Some(c)) => Box::into_raw(Box::new(c)) as jlong,
        _ => 0,
    }
}

/// # Safety
/// `handle` — из `start`, `stop` ещё не звали: за этим следит `Native` в Kotlin.
unsafe fn core<'a>(handle: jlong) -> &'a Core {
    // SAFETY: обещано вызывающим
    unsafe { &*(handle as *const Core) }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_core_Native_call(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    handle: jlong,
    id: jlong,
    what: JString<'_>,
    json: JByteArray<'_>,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let (what, json) = (name(&mut env, &what), body(&env, &json));
        // SAFETY: см. `core`
        unsafe { core(handle) }.call(id.cast_unsigned(), &what, &json);
    }));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_core_Native_signal(
    mut env: JNIEnv<'_>,
    _: JClass<'_>,
    handle: jlong,
    what: JString<'_>,
    json: JByteArray<'_>,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        let (what, json) = (name(&mut env, &what), body(&env, &json));
        // SAFETY: см. `core`
        unsafe { core(handle) }.signal(&what, &json);
    }));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_core_Native_close(
    _: JNIEnv<'_>,
    _: JClass<'_>,
    handle: jlong,
    stop: jboolean,
) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: см. `core`
        unsafe { core(handle) }.client.close();
        if stop != 0 {
            // SAFETY: указатель из `start`, больше им не пользуются
            drop(unsafe { Box::from_raw(handle as *mut Core) });
        }
    }));
}
