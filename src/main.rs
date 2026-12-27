#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn main() -> eframe::Result {
    ytm_rs::desktop_main()
}

#[cfg(any(target_os = "android", target_os = "ios"))]
fn main() {}
