# Changelog

All notable changes to **YouTube Music Rust** will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

## [2.0.0] — 2026-12-28

### Fixed
- **Windows 10 & Windows 11 Startup Reliability (`0xC000007b` / Missing DLL / GPU Fallback):**
  - Enabled **DirectX 12 (`wgpu::Backends::DX12`) + Vulkan + Microsoft WARP software fallback** alongside OpenGL so the app opens reliably on every Windows 10 & Windows 11 machine (Intel HD/UHD, AMD, NVIDIA, ARM64, VMs, and fresh OS installs).
  - Windows CI releases now build with **MSVC static CRT (`+crt-static`) + statically linked `WebView2LoaderStatic.lib`** — a single self-contained executable with zero external runtime DLL dependencies.
  - Fixed silent startup failure when initialization failed inside the app creation closure (`started` flag & automatic `data_dir` creation + non-panicking fallback path).
  - Isolated the single-instance named pipe (`youtube-music-rust-<user>`) so other forks/variants never hijack launch focus.
  - Fixed SemVer comparison & canonical asset matching in the in-app updater (`src/update.rs`) so `v2.0.0+` upgrades work cleanly.
- **Android Reopen While Playing Music (Critical Lifecycle Fix):**
  - Fixed the permanent Android Java main-thread deadlock in `vendor/winit` where `MainEvent::Destroy` ignored exit while `MediaPlaybackService` kept the process alive in the background, preventing the app from reopening until Force-Stopped.
  - Fixed `eframe` `save_and_destroy()` panic on `MainEvent::Destroy` after `Event::Suspended` and added automatic EGL context recovery on mobile GPUs (Mali / Adreno / PowerVR) when returning from background.
  - Made `android_main()` fully re-entrant with live **App Session Parking (`PARKED_APP`)**: when Android destroys `MainActivity` while music plays, OpenGL handles detach cleanly while audio, queue, and backend stay alive — reopening from launcher or media notification reattaches instantaneously with zero stutter or duplicate audio streams.
  - Hardened `MainActivity`, `MediaPlaybackService` (`onTaskRemoved`, `FLAG_ACTIVITY_NEW_TASK | ACTION_MAIN | CATEGORY_LAUNCHER` notification intent), and `AndroidManifest.xml` (`alwaysRetainTaskState="true"`, `stopWithTask="false"`).
- **iOS Background Audio Interruption Recovery:** Added `AVAudioSession.interruptionNotification` handling for phone calls, alarms, and Siri.

### Added
- **Full All-Device Release Matrix:** Windows 10/11 x64 (`setup.exe` + portable `.zip`), Windows 11 ARM64 (`setup.exe` + portable `.zip`), Android Universal APK (`arm64-v8a` + `armeabi-v7a`), iOS ARM64/Metal (`.ipa`), macOS Apple Silicon & Intel (`.dmg`), and Linux x86_64 (`.tar.gz`).

## [1.0.0] — 2026-12-27

### Added
- **Authentic YouTube Music Premium Dark Theme** (`#030303` pitch-black canvas, `#212121` elevated bars, `#FF0000` YouTube Red highlights, and dynamic album-art ambient glow).
- **Cross-Platform Native Releases** from a single Rust codebase:
  - **Windows x64** (`setup.exe` installer & portable `.zip` with bundled `WebView2Loader.dll`).
  - **Android ARM64** (`.apk` with native GLES UI, Foreground `MediaPlaybackService`, and hardware-backed Keystore).
  - **iOS ARM64** (`.ipa` with native Apple Metal GPU rendering, `AVAudioSession`, Lock Screen controls, and `WKWebView` sign-in).
- **Offline Downloads & Custom Local Albums / Playlists** (`src/local_collections.rs`, `src/ui/local_albums.rs`) — create unlimited local albums & playlists, reorder tracks, and save audio offline (`.m4a`, `.opus`, `.mp3`) with cover art and synced lyrics — works even when signed out.
- **Hardened Google / YouTube Music Sign-In** across Windows (WebView2), Android (Chrome Mobile UA + Client Hints override), and iOS (WKWebView), plus browser cookie import fallback.
- **Ad-Free Playback & SponsorBlock** enabled out of the box.
- **Automated Multi-Platform Release Workflows** and verifiable `SHA256SUMS.txt` checksums.
