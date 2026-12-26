//! Мост к Android (JNI → `rest.daly.wave.DalyWaveBridge` и обратные вызовы из сервиса плеера):
//! защищённое хранилище токена в AndroidKeyStore, вход в Chrome Custom Tabs, системный пульт
//! MediaSessionCompat + уведомление ForegroundService, фокус звука, наушники, маршруты звука,
//! отклик VibrationEffect, состояние сети и push-уведомления (FCM).

use std::sync::{
    Mutex, OnceLock,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use dalywave_audio::PlaybackState;
use jni::{
    JNIEnv, JavaVM,
    objects::{GlobalRef, JClass, JObject, JString, JValue},
    sys::{jboolean, jint, jlong},
};
use serde::Deserialize;
use tauri::{AppHandle, Manager};
use tokio::sync::oneshot;
use url::Url;

use crate::{
    error::{ShellError, ShellResult},
    media::{Command, NowPlaying, RepeatMode, Source},
    offline::net::Kind as NetKind,
    player::Player,
    push::{Permission, PushToken},
    settings::ThemeChoice,
};

static APP: OnceLock<AppHandle> = OnceLock::new();
static JVM: OnceLock<JavaVM> = OnceLock::new();
static BRIDGE: OnceLock<GlobalRef> = OnceLock::new();
static WAS_PLAYING_BEFORE_FOCUS: AtomicBool = AtomicBool::new(false);
static PUSH_WAITERS: Mutex<Vec<oneshot::Sender<Option<String>>>> = Mutex::new(Vec::new());
static LAST_PUSH_TOKEN: Mutex<Option<String>> = Mutex::new(None);

pub fn init(app: &AppHandle) {
    let _ = APP.set(app.clone());
    // Подхватить JVM заранее из ndk_context, если `MainActivity.onCreate` ещё не звал nativeInit.
    if JVM.get().is_none() {
        let ptr = ndk_context::android_context().vm();
        if !ptr.is_null() {
            // SAFETY: указатель JavaVM живёт всё время процесса Android (управляется ART).
            if let Ok(vm) = unsafe { JavaVM::from_raw(ptr.cast()) } {
                let _ = JVM.set(vm);
            }
        }
    }
}

fn jvm() -> Option<&'static JavaVM> {
    if let Some(vm) = JVM.get() {
        return Some(vm);
    }
    let ptr = ndk_context::android_context().vm();
    if ptr.is_null() {
        return None;
    }
    // SAFETY: ART гарантирует валидность JavaVM пока жив процесс.
    if let Ok(vm) = unsafe { JavaVM::from_raw(ptr.cast()) } {
        let _ = JVM.set(vm);
    }
    JVM.get()
}

fn resolve_bridge_class<'a>(env: &mut JNIEnv<'a>) -> jni::errors::Result<JClass<'a>> {
    if let Some(global) = BRIDGE.get() {
        let obj = env.new_local_ref(global.as_obj())?;
        return Ok(JClass::from(obj));
    }
    // Запасной путь до `nativeInit`: загрузить класс через ClassLoader объекта Context.
    let ctx_ptr = ndk_context::android_context().context();
    if !ctx_ptr.is_null() {
        // SAFETY: ndk_context хранит глобальную ссылку на Android Context/Application.
        let ctx_obj = unsafe { JObject::from_raw(ctx_ptr.cast()) };
        let loader = env
            .call_method(&ctx_obj, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
            .l()?;
        std::mem::forget(ctx_obj);
        if !loader.is_null() {
            let name = env.new_string("rest.daly.wave.DalyWaveBridge")?;
            let cls_obj = env
                .call_method(
                    &loader,
                    "loadClass",
                    "(Ljava/lang/String;)Ljava/lang/Class;",
                    &[JValue::Object(&name)],
                )?
                .l()?;
            if !cls_obj.is_null() {
                if let Ok(global) = env.new_global_ref(&cls_obj) {
                    let _ = BRIDGE.set(global);
                }
                return Ok(JClass::from(cls_obj));
            }
        }
    }
    env.find_class("rest/daly/wave/DalyWaveBridge")
}

fn clear_exception(env: &mut JNIEnv<'_>, where_: &str) {
    if env.exception_check().unwrap_or(false) {
        log::warn!("android jni exception in {where_}");
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
}

fn with_bridge<T>(
    where_: &str,
    f: impl for<'a> FnOnce(&mut JNIEnv<'a>, JClass<'a>) -> jni::errors::Result<T>,
) -> Result<T, String> {
    let vm = jvm().ok_or_else(|| format!("android: JVM is unavailable ({where_})"))?;
    let mut guard = vm
        .attach_current_thread()
        .map_err(|e| format!("android attach_current_thread ({where_}): {e}"))?;
    let cls = resolve_bridge_class(&mut guard).map_err(|e| {
        clear_exception(&mut guard, where_);
        format!("android class ({where_}): {e}")
    })?;
    match f(&mut guard, cls) {
        Ok(v) => Ok(v),
        Err(e) => {
            clear_exception(&mut guard, where_);
            Err(format!("android call ({where_}): {e}"))
        }
    }
}

pub fn token_store(server: &str, token: &str) -> ShellResult<()> {
    let ok = with_bridge("tokenStore", |env, cls| {
        let s = env.new_string(server)?;
        let t = env.new_string(token)?;
        env.call_static_method(
            &cls,
            "tokenStore",
            "(Ljava/lang/String;Ljava/lang/String;)Z",
            &[JValue::Object(&s), JValue::Object(&t)],
        )?
        .z()
    })
    .map_err(ShellError::Keychain)?;
    if ok {
        Ok(())
    } else {
        Err(ShellError::Keychain("не удалось сохранить ключ в Android Keystore".into()))
    }
}

pub fn token_load(server: &str) -> ShellResult<Option<String>> {
    with_bridge("tokenLoad", |env, cls| {
        let s = env.new_string(server)?;
        let val = env
            .call_static_method(
                &cls,
                "tokenLoad",
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&s)],
            )?
            .l()?;
        if val.is_null() {
            return Ok(None);
        }
        let jstr = JString::from(val);
        let text: String = env.get_string(&jstr)?.into();
        Ok((!text.is_empty()).then_some(text))
    })
    .map_err(ShellError::Keychain)
}

pub fn token_delete(server: &str) -> ShellResult<()> {
    with_bridge("tokenDelete", |env, cls| {
        let s = env.new_string(server)?;
        env.call_static_method(
            &cls,
            "tokenDelete",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&s)],
        )?
        .v()
    })
    .map_err(ShellError::Keychain)
}

pub fn open_auth_tab(start: &Url) -> bool {
    match with_bridge("openAuthTab", |env, cls| {
        let url = env.new_string(start.as_str())?;
        env.call_static_method(
            &cls,
            "openAuthTab",
            "(Ljava/lang/String;)Z",
            &[JValue::Object(&url)],
        )?
        .z()
    }) {
        Ok(started) => started,
        Err(e) => {
            log::warn!("{e}");
            false
        }
    }
}

pub fn device_model() -> String {
    match with_bridge("deviceModel", |env, cls| {
        let val = env
            .call_static_method(&cls, "deviceModel", "()Ljava/lang/String;", &[])?
            .l()?;
        if val.is_null() {
            return Ok(String::new());
        }
        let jstr = JString::from(val);
        let text: String = env.get_string(&jstr)?.into();
        Ok(text)
    }) {
        Ok(name) if !name.trim().is_empty() => name,
        _ => "Android".into(),
    }
}

pub fn apply_theme(choice: ThemeChoice) {
    let code = match choice {
        ThemeChoice::System => 0,
        ThemeChoice::Dark => 1,
        ThemeChoice::Light => 2,
    };
    if let Err(e) = with_bridge("applyTheme", |env, cls| {
        env.call_static_method(&cls, "applyTheme", "(I)V", &[JValue::Int(code)])?
            .v()
    }) {
        log::debug!("{e}");
    }
}

pub fn haptic(kind: &str) {
    if let Err(e) = with_bridge("haptic", |env, cls| {
        let k = env.new_string(kind)?;
        env.call_static_method(&cls, "haptic", "(Ljava/lang/String;)V", &[JValue::Object(&k)])?
            .v()
    }) {
        log::debug!("{e}");
    }
}

pub fn network_kind() -> NetKind {
    match with_bridge("networkKind", |env, cls| {
        env.call_static_method(&cls, "networkKind", "()I", &[])?.i()
    }) {
        Ok(0) => NetKind::None,
        Ok(1) => NetKind::Wifi,
        Ok(2) => NetKind::Cellular,
        _ => NetKind::Unknown,
    }
}

pub fn update_now_playing(now: Option<&NowPlaying>, track_changed: bool) {
    let res = match now {
        None => with_bridge("clearNowPlaying", |env, cls| {
            env.call_static_method(&cls, "clearNowPlaying", "()V", &[])?
                .v()
        }),
        Some(n) => with_bridge("updateNowPlaying", |env, cls| {
            let title = env.new_string(&n.title)?;
            let artist = env.new_string(&n.artist)?;
            let album = env.new_string(n.album.as_deref().unwrap_or(""))?;
            let artwork = env.new_string(n.artwork_url.as_deref().unwrap_or(""))?;
            let duration = n.duration_ms.unwrap_or(0) as i64;
            let position = n.position_ms as i64;
            env.call_static_method(
                &cls,
                "updateNowPlaying",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;JJZZ)V",
                &[
                    JValue::Object(&title),
                    JValue::Object(&artist),
                    JValue::Object(&album),
                    JValue::Object(&artwork),
                    JValue::Long(duration),
                    JValue::Long(position),
                    JValue::Bool(u8::from(n.playing)),
                    JValue::Bool(u8::from(track_changed)),
                ],
            )?
            .v()
        }),
    };
    if let Err(e) = res {
        log::warn!("{e}");
    }
}

pub fn set_media_modes(shuffle: bool, repeat: RepeatMode) {
    let mode = match repeat {
        RepeatMode::Off => 0,
        RepeatMode::One => 1,
        RepeatMode::All => 2,
    };
    if let Err(e) = with_bridge("setMediaModes", |env, cls| {
        env.call_static_method(
            &cls,
            "setMediaModes",
            "(ZI)V",
            &[JValue::Bool(u8::from(shuffle)), JValue::Int(mode)],
        )?
        .v()
    }) {
        log::debug!("{e}");
    }
}

#[derive(Deserialize)]
pub struct RouteItem {
    pub id: String,
    pub name: String,
    pub kind: String,
}

pub fn current_audio_routes() -> Vec<RouteItem> {
    let json = match with_bridge("audioRoutes", |env, cls| {
        let val = env
            .call_static_method(&cls, "audioRoutes", "()Ljava/lang/String;", &[])?
            .l()?;
        if val.is_null() {
            return Ok(String::from("[]"));
        }
        let jstr = JString::from(val);
        Ok(String::from(env.get_string(&jstr)?))
    }) {
        Ok(s) => s,
        Err(e) => {
            log::debug!("{e}");
            return Vec::new();
        }
    };
    serde_json::from_str(&json).unwrap_or_default()
}

pub fn show_output_picker() -> Result<(), String> {
    let ok = with_bridge("showOutputPicker", |env, cls| {
        env.call_static_method(&cls, "showOutputPicker", "()Z", &[])?
            .z()
    })?;
    if ok {
        Ok(())
    } else {
        Err("системное окно вывода звука недоступно".into())
    }
}

pub fn push_supported() -> bool {
    with_bridge("pushSupported", |env, cls| {
        env.call_static_method(&cls, "pushSupported", "()Z", &[])?
            .z()
    })
    .unwrap_or(false)
}

pub fn push_permission() -> Permission {
    match with_bridge("pushPermission", |env, cls| {
        env.call_static_method(&cls, "pushPermission", "()I", &[])?
            .i()
    }) {
        Ok(1) => Permission::Denied,
        Ok(2) => Permission::Granted,
        _ => Permission::Default,
    }
}

pub async fn push_register(prompt: bool) -> Option<PushToken> {
    if !push_supported() {
        return None;
    }
    let perm = push_permission();
    if perm == Permission::Denied || (perm == Permission::Default && !prompt) {
        return None;
    }
    let (tx, rx) = oneshot::channel();
    PUSH_WAITERS.lock().unwrap_or_else(|e| e.into_inner()).push(tx);
    if let Err(e) = with_bridge("pushRequestToken", |env, cls| {
        env.call_static_method(
            &cls,
            "pushRequestToken",
            "(Z)V",
            &[JValue::Bool(u8::from(prompt))],
        )?
        .v()
    }) {
        log::warn!("{e}");
        return None;
    }
    let token = match tokio::time::timeout(Duration::from_secs(10), rx).await {
        Ok(Ok(token)) => token,
        _ => LAST_PUSH_TOKEN.lock().unwrap_or_else(|e| e.into_inner()).clone(),
    }?;
    Some(PushToken {
        token,
        environment: crate::push::Environment::Production,
    })
}

fn jstring_to_string(env: &mut JNIEnv<'_>, s: JString<'_>) -> Option<String> {
    if s.is_null() {
        return None;
    }
    env.get_string(&s).ok().map(String::from)
}

// ---- JNI обратные вызовы из Kotlin ----

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_DalyWaveBridge_nativeInit(
    env: JNIEnv<'_>,
    bridge_class: JClass<'_>,
) {
    if let Ok(vm) = env.get_java_vm() {
        let _ = JVM.set(vm);
    }
    if !bridge_class.is_null()
        && let Ok(global) = env.new_global_ref(bridge_class)
    {
        let _ = BRIDGE.set(global);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_DalyWaveBridge_nativeMediaCommand(
    mut env: JNIEnv<'_>,
    _cls: JClass<'_>,
    action: JString<'_>,
    value: jlong,
) {
    let Some(app) = APP.get() else { return };
    let Some(action) = jstring_to_string(&mut env, action) else {
        return;
    };
    let command = match action.as_str() {
        "play" => Command::Play,
        "pause" => Command::Pause,
        "toggle" => Command::Toggle,
        "next" => Command::Next,
        "previous" => Command::Previous,
        "stop" => Command::Stop,
        "seek" => Command::Seek {
            position_ms: value.max(0) as u64,
        },
        "setShuffle" => Command::SetShuffle { shuffle: value != 0 },
        "setRepeat" => Command::SetRepeat {
            mode: match value {
                1 => RepeatMode::One,
                2 => RepeatMode::All,
                _ => RepeatMode::Off,
            },
        },
        _ => return,
    };
    crate::player::remote(app, command, Source::System);
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_DalyWaveBridge_nativeAudioFocus(
    _env: JNIEnv<'_>,
    _cls: JClass<'_>,
    state: jint,
) {
    let Some(app) = APP.get() else { return };
    let player = app.state::<Player>();
    let Some(engine) = player.engine() else {
        return;
    };
    match state {
        // AUDIOFOCUS_LOSS
        0 => {
            player.set_ducked(false);
            WAS_PLAYING_BEFORE_FOCUS.store(false, Ordering::SeqCst);
            engine.pause();
        }
        // AUDIOFOCUS_LOSS_TRANSIENT
        1 => {
            player.set_ducked(false);
            let playing = engine.snapshot().state == PlaybackState::Playing;
            WAS_PLAYING_BEFORE_FOCUS.store(playing, Ordering::SeqCst);
            engine.pause();
        }
        // AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK
        2 => {
            player.set_ducked(true);
        }
        // AUDIOFOCUS_GAIN
        3 => {
            player.set_ducked(false);
            if WAS_PLAYING_BEFORE_FOCUS.swap(false, Ordering::SeqCst) {
                engine.play();
            }
        }
        _ => {}
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_DalyWaveBridge_nativeBecomingNoisy(
    _env: JNIEnv<'_>,
    _cls: JClass<'_>,
) {
    let Some(app) = APP.get() else { return };
    if let Some(engine) = app.state::<Player>().engine() {
        engine.pause();
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_DalyWaveBridge_nativeRouteChanged(
    _env: JNIEnv<'_>,
    _cls: JClass<'_>,
) {
    if let Some(app) = APP.get() {
        crate::audio::changed(app);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_DalyWaveBridge_nativeAppBackground(
    _env: JNIEnv<'_>,
    _cls: JClass<'_>,
    background: jboolean,
) {
    if let Some(app) = APP.get() {
        app.state::<Player>().set_background(app, background != 0);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_DalyWaveBridge_nativePushOpen(
    mut env: JNIEnv<'_>,
    _cls: JClass<'_>,
    link: JString<'_>,
) {
    if let Some(link) = jstring_to_string(&mut env, link) {
        crate::push::open(&link);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_rest_daly_wave_DalyWaveBridge_nativePushToken(
    mut env: JNIEnv<'_>,
    _cls: JClass<'_>,
    token: JString<'_>,
) {
    let value = jstring_to_string(&mut env, token).filter(|t| !t.trim().is_empty());
    if let Some(t) = &value {
        *LAST_PUSH_TOKEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(t.clone());
    }
    for tx in PUSH_WAITERS.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
        let _ = tx.send(value.clone());
    }
}
