//! Android platform bridge (`app.aeri.music.AeriBridge`).
//!
//! Handles data directories, Keystore-encrypted vault storage, WebView Google/Spotify
//! sign-in & Turnstile verification, Foreground `MediaPlaybackService` (`MediaSessionCompat`),
//! Storage Access Framework file pickers, safe-area insets / IME keyboard height, and intents.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use crossbeam_channel::{Sender, unbounded};
use jni::objects::{GlobalRef, JClass, JObject, JObjectArray, JString, JValue};
use jni::sys::{jboolean, jfloat, jint, jlong};
use jni::{JNIEnv, JavaVM};

use crate::media::{Direct, MediaControlEvent};

const BRIDGE_CLASS: &str = "app/aeri/music/AeriBridge";

/// Safe-area insets reported from Android `WindowInsetsCompat`, in dp.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    pub ime_bottom: f32,
}

static JVM: OnceLock<JavaVM> = OnceLock::new();
static BRIDGE: RwLock<Option<GlobalRef>> = RwLock::new(None);
static FILES_DIR: OnceLock<PathBuf> = OnceLock::new();
static MUSIC_DIR: OnceLock<PathBuf> = OnceLock::new();
static LOCALE: OnceLock<String> = OnceLock::new();
static TIMEZONE: OnceLock<String> = OnceLock::new();
static INSETS: Mutex<Insets> = Mutex::new(Insets { top: 0.0, bottom: 0.0, left: 0.0, right: 0.0, ime_bottom: 0.0 });
static WAKE: RwLock<Option<Arc<dyn Fn() + Send + Sync>>> = RwLock::new(None);
static MEDIA_TX: RwLock<Option<(Sender<MediaControlEvent>, Direct)>> = RwLock::new(None);
static NEXT_REQ: AtomicI64 = AtomicI64::new(1);
static AT_ROOT: AtomicBool = AtomicBool::new(true);
static BACK_PENDING: AtomicBool = AtomicBool::new(false);

type LoginWaiter = Sender<Result<Option<String>, String>>;
type TurnstileWaiter = Sender<Result<String, String>>;
type PickWaiter = Sender<Vec<PathBuf>>;

static LOGIN_WAITERS: OnceLock<Mutex<HashMap<i64, LoginWaiter>>> = OnceLock::new();
static TURNSTILE_WAITERS: OnceLock<Mutex<HashMap<i64, TurnstileWaiter>>> = OnceLock::new();
static PICK_WAITERS: OnceLock<Mutex<HashMap<i64, PickWaiter>>> = OnceLock::new();

fn login_waiters() -> &'static Mutex<HashMap<i64, LoginWaiter>> {
    LOGIN_WAITERS.get_or_init(Default::default)
}

fn turnstile_waiters() -> &'static Mutex<HashMap<i64, TurnstileWaiter>> {
    TURNSTILE_WAITERS.get_or_init(Default::default)
}

fn pick_waiters() -> &'static Mutex<HashMap<i64, PickWaiter>> {
    PICK_WAITERS.get_or_init(Default::default)
}

pub fn init_logging() {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Aeri"),
    );
}

pub fn set_android_app(app: &winit::platform::android::activity::AndroidApp) {
    if let Some(dir) = app.internal_data_path() {
        let _ = FILES_DIR.set(dir);
    }
    if let Some(dir) = app.external_data_path() {
        let _ = MUSIC_DIR.set(dir.join("Music").join("Aeri"));
    }
    // SAFETY: `vm_as_ptr` is owned by AndroidApp for the process lifetime.
    if JVM.get().is_none()
        && let Ok(vm) = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }
    {
        let _ = JVM.set(vm);
    }
}

pub fn set_wake(wake: Arc<dyn Fn() + Send + Sync>) {
    *WAKE.write().unwrap_or_else(|e| e.into_inner()) = Some(wake);
}

pub fn clear_wake() {
    *WAKE.write().unwrap_or_else(|e| e.into_inner()) = None;
}

pub fn set_media_channel(tx: Sender<MediaControlEvent>, direct: Direct) {
    *MEDIA_TX.write().unwrap_or_else(|e| e.into_inner()) = Some((tx, direct));
}

fn wake_ui() {
    let wake = WAKE.read().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(w) = wake {
        w();
    }
}

pub fn files_dir() -> Option<PathBuf> {
    FILES_DIR.get().cloned()
}

pub fn music_dir() -> Option<PathBuf> {
    MUSIC_DIR.get().cloned()
}

pub fn locale() -> Option<String> {
    LOCALE.get().cloned()
}

pub fn timezone() -> Option<String> {
    TIMEZONE.get().cloned()
}

pub fn insets() -> Insets {
    *INSETS.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn set_at_root(at_root: bool) {
    AT_ROOT.store(at_root, Ordering::Relaxed);
}

pub fn take_back_request() -> bool {
    BACK_PENDING.swap(false, Ordering::AcqRel)
}

fn with_env<T>(f: impl FnOnce(&mut JNIEnv, &JObject) -> anyhow::Result<T>) -> anyhow::Result<T> {
    let vm = JVM.get().ok_or_else(|| anyhow::anyhow!("Android JVM not initialized"))?;
    let bridge = BRIDGE
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or_else(|| anyhow::anyhow!("AeriBridge not initialized"))?;
    let mut env = vm.attach_current_thread()?;
    f(&mut env, bridge.as_obj())
}

fn get_string_opt(env: &mut JNIEnv, jstr: &JString) -> Option<String> {
    if jstr.is_null() {
        return None;
    }
    env.get_string(jstr).ok().map(Into::into)
}

// ---------------------------------------------------------------- JNI exports

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aeri_music_AeriBridge_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    bridge: JObject,
    files_dir: JString,
    music_dir: JString,
    locale: JString,
    timezone: JString,
) {
    if let Ok(vm) = env.get_java_vm() {
        let _ = JVM.set(vm);
    }
    if !bridge.is_null()
        && let Ok(g) = env.new_global_ref(bridge)
    {
        *BRIDGE.write().unwrap_or_else(|e| e.into_inner()) = Some(g);
    }
    if let Some(s) = get_string_opt(&mut env, &files_dir) {
        let _ = FILES_DIR.set(PathBuf::from(s));
    }
    if let Some(s) = get_string_opt(&mut env, &music_dir) {
        let _ = MUSIC_DIR.set(PathBuf::from(s));
    }
    if let Some(s) = get_string_opt(&mut env, &locale) {
        let _ = LOCALE.set(s);
    }
    if let Some(s) = get_string_opt(&mut env, &timezone) {
        let _ = TIMEZONE.set(s);
    }
    log::info!("AeriBridge nativeInit complete");
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aeri_music_AeriBridge_nativeOnInsets(
    _env: JNIEnv,
    _class: JClass,
    top: jfloat,
    bottom: jfloat,
    left: jfloat,
    right: jfloat,
    ime_bottom: jfloat,
) {
    if let Ok(mut guard) = INSETS.lock() {
        *guard = Insets { top, bottom, left, right, ime_bottom };
    }
    wake_ui();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aeri_music_AeriBridge_nativeOnDeepLink(
    mut env: JNIEnv,
    _class: JClass,
    uri: JString,
) {
    let Some(text) = get_string_opt(&mut env, &uri) else { return };
    if let Some(link) = crate::link::parse(&text) {
        crate::deeplink::push(link);
    } else {
        crate::deeplink::show_pending();
    }
    wake_ui();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aeri_music_AeriBridge_nativeOnMediaCommand(
    _env: JNIEnv,
    _class: JClass,
    cmd: jint,
    arg: jlong,
) {
    let media = MEDIA_TX.read().unwrap_or_else(|e| e.into_inner()).clone();
    let Some((tx, direct)) = media else { return };
    let ev = match cmd {
        1 => MediaControlEvent::Play,
        2 => MediaControlEvent::Pause,
        3 => MediaControlEvent::Toggle,
        4 => MediaControlEvent::Stop,
        5 => MediaControlEvent::Next,
        6 => MediaControlEvent::Previous,
        7 => MediaControlEvent::SetPosition(crate::media::MediaPosition(std::time::Duration::from_millis(arg.max(0) as u64))),
        8 => MediaControlEvent::SetShuffle(arg != 0),
        9 => MediaControlEvent::SetLoopStatus(match arg {
            1 => crate::media::LoopStatus::Track,
            2 => crate::media::LoopStatus::Playlist,
            _ => crate::media::LoopStatus::None,
        }),
        _ => return,
    };
    if !direct.handle(&ev) {
        let _ = tx.send(ev);
    }
    wake_ui();
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aeri_music_AeriBridge_nativeOnLoginResult(
    mut env: JNIEnv,
    _class: JClass,
    req_id: jlong,
    status: jint,
    payload: JString,
) {
    let text = get_string_opt(&mut env, &payload).unwrap_or_default();
    let waiter = login_waiters().lock().unwrap_or_else(|e| e.into_inner()).remove(&req_id);
    if let Some(tx) = waiter {
        let res = match status {
            0 => Ok(Some(text)),
            1 => Ok(None),
            _ => Err(text),
        };
        let _ = tx.send(res);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aeri_music_AeriBridge_nativeOnTurnstileResult(
    mut env: JNIEnv,
    _class: JClass,
    req_id: jlong,
    status: jint,
    payload: JString,
) {
    let text = get_string_opt(&mut env, &payload).unwrap_or_default();
    let waiter = turnstile_waiters().lock().unwrap_or_else(|e| e.into_inner()).remove(&req_id);
    if let Some(tx) = waiter {
        let res = if status == 0 { Ok(text) } else { Err(text) };
        let _ = tx.send(res);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aeri_music_AeriBridge_nativeOnFilePicked(
    mut env: JNIEnv,
    _class: JClass,
    req_id: jlong,
    paths: JObjectArray,
) {
    let mut out = Vec::new();
    if !paths.is_null()
        && let Ok(len) = env.get_array_length(&paths)
    {
        for i in 0..len {
            if let Ok(obj) = env.get_object_array_element(&paths, i) {
                let s = JString::from(obj);
                if let Some(path) = get_string_opt(&mut env, &s)
                    && !path.is_empty()
                {
                    out.push(PathBuf::from(path));
                }
            }
        }
    }
    let waiter = pick_waiters().lock().unwrap_or_else(|e| e.into_inner()).remove(&req_id);
    if let Some(tx) = waiter {
        let _ = tx.send(out);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aeri_music_AeriBridge_nativeOnBack(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    if AT_ROOT.load(Ordering::Relaxed) {
        return 0;
    }
    BACK_PENDING.store(true, Ordering::Release);
    wake_ui();
    1
}

// --------------------------------------------------------- Rust -> Kotlin API

pub fn vault_get(key: &str) -> anyhow::Result<Option<Vec<u8>>> {
    with_env(|env, bridge| {
        let jkey = env.new_string(key)?;
        let res = env.call_method(bridge, "vaultGet", "(Ljava/lang/String;)[B", &[JValue::Object(&jkey)])?.l()?;
        if res.is_null() {
            return Ok(None);
        }
        let arr = jni::objects::JByteArray::from(res);
        Ok(Some(env.convert_byte_array(arr)?))
    })
}

pub fn vault_set(key: &str, secret: &[u8]) -> anyhow::Result<()> {
    with_env(|env, bridge| {
        let jkey = env.new_string(key)?;
        let jbytes = env.byte_array_from_slice(secret)?;
        env.call_method(bridge, "vaultSet", "(Ljava/lang/String;[B)V", &[JValue::Object(&jkey), JValue::Object(&jbytes)])?;
        Ok(())
    })
}

pub fn vault_delete(key: &str) -> anyhow::Result<()> {
    with_env(|env, bridge| {
        let jkey = env.new_string(key)?;
        env.call_method(bridge, "vaultDelete", "(Ljava/lang/String;)V", &[JValue::Object(&jkey)])?;
        Ok(())
    })
}

pub fn open_login(site: &str) -> anyhow::Result<Option<String>> {
    let req_id = NEXT_REQ.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = unbounded();
    login_waiters().lock().unwrap_or_else(|e| e.into_inner()).insert(req_id, tx);
    let start = with_env(|env, bridge| {
        let jsite = env.new_string(site)?;
        env.call_method(bridge, "openLogin", "(JLjava/lang/String;)V", &[JValue::Long(req_id), JValue::Object(&jsite)])?;
        Ok(())
    });
    if let Err(e) = start {
        login_waiters().lock().unwrap_or_else(|e| e.into_inner()).remove(&req_id);
        return Err(e);
    }
    match rx.recv_timeout(std::time::Duration::from_secs(300)) {
        Ok(Ok(opt)) => Ok(opt),
        Ok(Err(e)) => Err(anyhow::anyhow!("{e}")),
        Err(_) => {
            login_waiters().lock().unwrap_or_else(|e| e.into_inner()).remove(&req_id);
            Err(anyhow::anyhow!("sign-in timed out"))
        }
    }
}

pub fn obtain_turnstile() -> anyhow::Result<String> {
    let req_id = NEXT_REQ.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = unbounded();
    turnstile_waiters().lock().unwrap_or_else(|e| e.into_inner()).insert(req_id, tx);
    let start = with_env(|env, bridge| {
        env.call_method(bridge, "openTurnstile", "(J)V", &[JValue::Long(req_id)])?;
        Ok(())
    });
    if let Err(e) = start {
        turnstile_waiters().lock().unwrap_or_else(|e| e.into_inner()).remove(&req_id);
        return Err(e);
    }
    match rx.recv_timeout(std::time::Duration::from_secs(120)) {
        Ok(Ok(token)) => Ok(token),
        Ok(Err(e)) => Err(anyhow::anyhow!("{e}")),
        Err(_) => {
            turnstile_waiters().lock().unwrap_or_else(|e| e.into_inner()).remove(&req_id);
            Err(anyhow::anyhow!("verification timed out"))
        }
    }
}

pub fn media_update(
    title: &str,
    artist: &str,
    album: &str,
    cover: &str,
    duration_ms: i64,
    position_ms: i64,
    playing: bool,
    shuffle: bool,
    repeat: i32,
) {
    let _ = with_env(|env, bridge| {
        let jtitle = env.new_string(title)?;
        let jartist = env.new_string(artist)?;
        let jalbum = env.new_string(album)?;
        let jcover = env.new_string(cover)?;
        env.call_method(
            bridge,
            "updateMedia",
            "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;JJZZI)V",
            &[
                JValue::Object(&jtitle),
                JValue::Object(&jartist),
                JValue::Object(&jalbum),
                JValue::Object(&jcover),
                JValue::Long(duration_ms),
                JValue::Long(position_ms),
                JValue::Bool(if playing { 1 } else { 0 }),
                JValue::Bool(if shuffle { 1 } else { 0 }),
                JValue::Int(repeat),
            ],
        )?;
        Ok(())
    });
}

pub fn media_stop() {
    let _ = with_env(|env, bridge| {
        env.call_method(bridge, "stopMedia", "()V", &[])?;
        Ok(())
    });
}

pub fn set_keep_screen_on(on: bool) {
    let _ = with_env(|env, bridge| {
        env.call_method(bridge, "setKeepScreenOn", "(Z)V", &[JValue::Bool(if on { 1 } else { 0 })])?;
        Ok(())
    });
}

pub fn show_keyboard() {
    let _ = with_env(|env, bridge| {
        env.call_method(bridge, "showKeyboard", "()V", &[])?;
        Ok(())
    });
}

pub fn hide_keyboard() {
    let _ = with_env(|env, bridge| {
        env.call_method(bridge, "hideKeyboard", "()V", &[])?;
        Ok(())
    });
}

pub fn open_url(url: &str) -> std::io::Result<()> {
    with_env(|env, bridge| {
        let jurl = env.new_string(url)?;
        env.call_method(bridge, "openUrl", "(Ljava/lang/String;)V", &[JValue::Object(&jurl)])?;
        Ok(())
    })
    .map_err(|e| std::io::Error::other(e.to_string()))
}

pub fn open_folder(dir: &Path) {
    let _ = open_url(&dir.to_string_lossy());
}

/// Storage Access Framework file picker shim matching the subset of `rfd::FileDialog` used by Aeri.
pub mod file_dialog {
    use super::*;

    #[derive(Default)]
    pub struct FileDialog {
        title: String,
        file_name: String,
        exts: Vec<String>,
    }

    impl FileDialog {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn set_title(mut self, title: impl Into<String>) -> Self {
            self.title = title.into();
            self
        }

        pub fn set_directory(self, _path: impl AsRef<Path>) -> Self {
            self
        }

        pub fn add_filter(mut self, _name: impl Into<String>, extensions: &[impl AsRef<str>]) -> Self {
            for ext in extensions {
                self.exts.push(ext.as_ref().to_owned());
            }
            self
        }

        pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
            self.file_name = name.into();
            self
        }

        pub fn pick_file(self) -> Option<PathBuf> {
            pick(1, &self.title, &self.file_name, &self.exts, false).into_iter().next()
        }

        pub fn pick_files(self) -> Option<Vec<PathBuf>> {
            let v = pick(1, &self.title, &self.file_name, &self.exts, true);
            (!v.is_empty()).then_some(v)
        }

        pub fn pick_folder(self) -> Option<PathBuf> {
            pick(2, &self.title, &self.file_name, &[], false).into_iter().next()
        }

        pub fn save_file(self) -> Option<PathBuf> {
            pick(3, &self.title, &self.file_name, &self.exts, false).into_iter().next()
        }
    }

    fn pick(mode: i32, title: &str, file_name: &str, exts: &[String], multiple: bool) -> Vec<PathBuf> {
        let req_id = NEXT_REQ.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = unbounded();
        pick_waiters().lock().unwrap_or_else(|e| e.into_inner()).insert(req_id, tx);
        let ext_csv = exts.join(",");
        let start = with_env(|env, bridge| {
            let jtitle = env.new_string(title)?;
            let jname = env.new_string(file_name)?;
            let jexts = env.new_string(&ext_csv)?;
            env.call_method(
                bridge,
                "pickFile",
                "(JILjava/lang/String;Ljava/lang/String;Ljava/lang/String;Z)V",
                &[
                    JValue::Long(req_id),
                    JValue::Int(mode),
                    JValue::Object(&jtitle),
                    JValue::Object(&jname),
                    JValue::Object(&jexts),
                    JValue::Bool(if multiple { 1 } else { 0 }),
                ],
            )?;
            Ok(())
        });
        if start.is_err() {
            pick_waiters().lock().unwrap_or_else(|e| e.into_inner()).remove(&req_id);
            return Vec::new();
        }
        rx.recv_timeout(std::time::Duration::from_secs(300)).unwrap_or_default()
    }
}

/// Ensures unused import warning stays quiet when compiling `BRIDGE_CLASS` helper notes.
#[allow(dead_code)]
pub fn bridge_class_name() -> &'static str {
    BRIDGE_CLASS
}
