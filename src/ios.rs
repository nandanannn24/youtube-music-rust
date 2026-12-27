//! iOS platform bridge (`extern "C"` FFI paired with `ios/Sources/AeriIosBridge.swift`).
//!
//! Mirrors `src/android.rs` 1-to-1 so core music, audio, login, Keychain vault, safe-area
//! insets, keyboard control, and Lock Screen / Control Center media controls work natively
//! on iPhone and iPad.

#![cfg(target_os = "ios")]

use std::collections::HashMap;
use std::ffi::{CStr, CString, c_char};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use crossbeam_channel::Sender;

use crate::media::{Direct, MediaControlEvent, MediaPosition};

#[derive(Clone, Copy, Debug, Default)]
pub struct Insets {
    pub top: f32,
    pub bottom: f32,
    pub left: f32,
    pub right: f32,
    pub ime_bottom: f32,
}

static INSETS: Mutex<Insets> = Mutex::new(Insets { top: 48.0, bottom: 34.0, left: 0.0, right: 0.0, ime_bottom: 0.0 });
static WAKE: OnceLock<Arc<dyn Fn() + Send + Sync>> = OnceLock::new();
static MEDIA_TX: OnceLock<Sender<MediaControlEvent>> = OnceLock::new();
static DIRECT: OnceLock<Direct> = OnceLock::new();
static BACK_REQUESTED: AtomicBool = AtomicBool::new(false);
static NEXT_REQ_ID: AtomicI64 = AtomicI64::new(1);
static AUTH_WAITERS: OnceLock<Mutex<HashMap<i64, std::sync::mpsc::Sender<anyhow::Result<Option<String>>>>>> = OnceLock::new();

unsafe extern "C" {
    fn aeri_ios_log(level: i32, msg: *const c_char);
    fn aeri_ios_init_audio_session();
    fn aeri_ios_files_dir() -> *mut c_char;
    fn aeri_ios_music_dir() -> *mut c_char;
    fn aeri_ios_locale() -> *mut c_char;
    fn aeri_ios_timezone() -> *mut c_char;
    fn aeri_ios_free_str(ptr: *mut c_char);

    fn aeri_ios_vault_get(key: *const c_char, out_len: *mut usize) -> *mut u8;
    fn aeri_ios_vault_free_bytes(ptr: *mut u8, len: usize);
    fn aeri_ios_vault_set(key: *const c_char, data: *const u8, len: usize) -> i32;
    fn aeri_ios_vault_delete(key: *const c_char) -> i32;

    fn aeri_ios_open_auth(req_id: i64, mode: *const c_char);
    fn aeri_ios_media_update(
        title: *const c_char,
        artist: *const c_char,
        album: *const c_char,
        art_url: *const c_char,
        playing: i32,
        pos_ms: i64,
        dur_ms: i64,
    );
    fn aeri_ios_media_stop();
    fn aeri_ios_set_keep_screen_on(on: i32);
    fn aeri_ios_show_keyboard();
    fn aeri_ios_hide_keyboard();
    fn aeri_ios_open_url(url: *const c_char) -> i32;
}

fn take_c_string(ptr: *mut c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: Swift allocates via strdup; freed immediately via `aeri_ios_free_str`.
    let s = unsafe { CStr::from_ptr(ptr) }.to_string_lossy().into_owned();
    unsafe { aeri_ios_free_str(ptr) };
    (!s.is_empty()).then_some(s)
}

struct IosLogger;

impl log::Log for IosLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = match record.level() {
            log::Level::Error => 3,
            log::Level::Warn => 2,
            log::Level::Info => 1,
            _ => 0,
        };
        let line = format!("{}: {}", record.target(), record.args());
        if let Ok(c) = CString::new(line.replace('\0', " ")) {
            unsafe { aeri_ios_log(level, c.as_ptr()) };
        }
    }

    fn flush(&self) {}
}

static LOGGER: IosLogger = IosLogger;

pub fn init_logging() {
    let _ = log::set_logger(&LOGGER).map(|()| log::set_max_level(log::LevelFilter::Info));
}

pub fn init_audio_session() {
    unsafe { aeri_ios_init_audio_session() };
}

pub fn set_wake(wake: Arc<dyn Fn() + Send + Sync>) {
    let _ = WAKE.set(wake);
}

fn wake_ui() {
    if let Some(w) = WAKE.get() {
        w();
    }
}

pub fn set_media_channel(tx: Sender<MediaControlEvent>, direct: Direct) {
    let _ = MEDIA_TX.set(tx);
    let _ = DIRECT.set(direct);
}

pub fn files_dir() -> Option<PathBuf> {
    take_c_string(unsafe { aeri_ios_files_dir() }).map(PathBuf::from)
}

pub fn music_dir() -> Option<PathBuf> {
    take_c_string(unsafe { aeri_ios_music_dir() }).map(PathBuf::from)
}

pub fn locale() -> Option<String> {
    take_c_string(unsafe { aeri_ios_locale() })
}

pub fn timezone() -> Option<String> {
    take_c_string(unsafe { aeri_ios_timezone() })
}

pub fn insets() -> Insets {
    *INSETS.lock().unwrap()
}

pub fn take_back_request() -> bool {
    BACK_REQUESTED.swap(false, Ordering::AcqRel)
}

pub fn vault_get(key: &str) -> anyhow::Result<Option<Vec<u8>>> {
    let ckey = CString::new(key)?;
    let mut len: usize = 0;
    let ptr = unsafe { aeri_ios_vault_get(ckey.as_ptr(), &mut len) };
    if ptr.is_null() {
        return Ok(None);
    }
    let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
    let out = slice.to_vec();
    unsafe { aeri_ios_vault_free_bytes(ptr, len) };
    Ok(Some(out))
}

pub fn vault_set(key: &str, secret: &[u8]) -> anyhow::Result<()> {
    let ckey = CString::new(key)?;
    let rc = unsafe { aeri_ios_vault_set(ckey.as_ptr(), secret.as_ptr(), secret.len()) };
    anyhow::ensure!(rc == 0, "iOS Keychain write failed (status {rc})");
    Ok(())
}

pub fn vault_delete(key: &str) -> anyhow::Result<()> {
    let ckey = CString::new(key)?;
    let rc = unsafe { aeri_ios_vault_delete(ckey.as_ptr()) };
    anyhow::ensure!(rc == 0, "iOS Keychain delete failed (status {rc})");
    Ok(())
}

fn waiters() -> &'static Mutex<HashMap<i64, std::sync::mpsc::Sender<anyhow::Result<Option<String>>>>> {
    AUTH_WAITERS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn open_login(site: &str) -> anyhow::Result<Option<String>> {
    let req_id = NEXT_REQ_ID.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = std::sync::mpsc::channel();
    waiters().lock().unwrap().insert(req_id, tx);
    let cmode = CString::new(site)?;
    unsafe { aeri_ios_open_auth(req_id, cmode.as_ptr()) };
    match rx.recv_timeout(Duration::from_secs(600)) {
        Ok(res) => res,
        Err(_) => {
            waiters().lock().unwrap().remove(&req_id);
            Ok(None)
        }
    }
}

pub fn obtain_turnstile() -> anyhow::Result<String> {
    match open_login("turnstile")? {
        Some(token) if !token.is_empty() => Ok(token),
        _ => anyhow::bail!("verification cancelled"),
    }
}

pub fn media_update(
    title: &str,
    artist: &str,
    album: &str,
    art_url: Option<&str>,
    playing: bool,
    pos_ms: u64,
    dur_ms: u64,
) {
    let ctitle = CString::new(title.replace('\0', " ")).unwrap_or_default();
    let cartist = CString::new(artist.replace('\0', " ")).unwrap_or_default();
    let calbum = CString::new(album.replace('\0', " ")).unwrap_or_default();
    let cart = CString::new(art_url.unwrap_or("").replace('\0', "")).unwrap_or_default();
    unsafe {
        aeri_ios_media_update(
            ctitle.as_ptr(),
            cartist.as_ptr(),
            calbum.as_ptr(),
            cart.as_ptr(),
            i32::from(playing),
            pos_ms as i64,
            dur_ms as i64,
        );
    }
}

pub fn media_stop() {
    unsafe { aeri_ios_media_stop() };
}

pub fn set_keep_screen_on(on: bool) {
    unsafe { aeri_ios_set_keep_screen_on(i32::from(on)) };
}

pub fn show_keyboard() {
    unsafe { aeri_ios_show_keyboard() };
}

pub fn hide_keyboard() {
    unsafe { aeri_ios_hide_keyboard() };
}

pub fn open_url(url: &str) -> std::io::Result<()> {
    let curl = CString::new(url).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    let rc = unsafe { aeri_ios_open_url(curl.as_ptr()) };
    if rc == 0 {
        Ok(())
    } else {
        Err(std::io::Error::other("iOS could not open URL"))
    }
}

pub fn open_folder(_dir: &Path) {
    // Open the Files app at the app's shared Documents directory if available.
    let _ = open_url("shareddocuments://");
}

// ------------------------------------------------------------------ Swift -> Rust callbacks

#[unsafe(no_mangle)]
pub extern "C" fn aeri_ios_on_insets_changed(top: f32, bottom: f32, left: f32, right: f32, ime_bottom: f32) {
    *INSETS.lock().unwrap() = Insets {
        top: top.max(0.0),
        bottom: bottom.max(0.0),
        left: left.max(0.0),
        right: right.max(0.0),
        ime_bottom: ime_bottom.max(0.0),
    };
    wake_ui();
}

#[unsafe(no_mangle)]
pub extern "C" fn aeri_ios_on_back_swipe() {
    BACK_REQUESTED.store(true, Ordering::Release);
    wake_ui();
}

#[unsafe(no_mangle)]
pub extern "C" fn aeri_ios_on_auth_result(req_id: i64, ok: i32, payload: *const c_char) {
    let val = if payload.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(payload) }.to_string_lossy().into_owned())
    };
    if let Some(tx) = waiters().lock().unwrap().remove(&req_id) {
        let res = if ok != 0 {
            Ok(val.filter(|s| !s.is_empty()))
        } else {
            Err(anyhow::anyhow!("{}", val.unwrap_or_else(|| "sign-in failed".to_owned())))
        };
        let _ = tx.send(res);
    }
    wake_ui();
}

#[unsafe(no_mangle)]
pub extern "C" fn aeri_ios_on_media_action(action: *const c_char, pos_ms: i64) {
    if action.is_null() {
        return;
    }
    let name = unsafe { CStr::from_ptr(action) }.to_string_lossy();
    let event = match name.as_ref() {
        "play" => MediaControlEvent::Play,
        "pause" => MediaControlEvent::Pause,
        "toggle" => MediaControlEvent::Toggle,
        "next" => MediaControlEvent::Next,
        "prev" => MediaControlEvent::Previous,
        "stop" => MediaControlEvent::Stop,
        "seek" => MediaControlEvent::SetPosition(MediaPosition(Duration::from_millis(pos_ms.max(0) as u64))),
        _ => return,
    };
    if DIRECT.get().is_none_or(|d| !d.handle(&event))
        && let Some(tx) = MEDIA_TX.get()
    {
        let _ = tx.send(event);
    }
    wake_ui();
}

/// Stub file dialog matching `android::file_dialog` API (downloads go directly to Documents/Downloads).
pub mod file_dialog {
    use super::*;

    #[derive(Default)]
    pub struct FileDialog {
        _title: String,
        _file_name: String,
        _exts: Vec<String>,
    }

    impl FileDialog {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn set_title(mut self, title: impl Into<String>) -> Self {
            self._title = title.into();
            self
        }

        pub fn set_directory(self, _path: impl AsRef<Path>) -> Self {
            self
        }

        pub fn add_filter(mut self, _name: impl Into<String>, extensions: &[impl AsRef<str>]) -> Self {
            for ext in extensions {
                self._exts.push(ext.as_ref().to_owned());
            }
            self
        }

        pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
            self._file_name = name.into();
            self
        }

        pub fn pick_file(self) -> Option<PathBuf> {
            None
        }

        pub fn pick_files(self) -> Option<Vec<PathBuf>> {
            None
        }

        pub fn pick_folder(self) -> Option<PathBuf> {
            None
        }

        pub fn save_file(self) -> Option<PathBuf> {
            None
        }
    }
}
