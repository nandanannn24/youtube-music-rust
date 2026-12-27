# YouTube Music Rust

A fast, ad-free, native cross-platform **YouTube Music Premium** client written in Rust for **Windows**, **Android**, and **iOS** (plus Linux & macOS).

Maintained by [@nandanannn24](https://github.com/nandanannn24) under the **GNU GPL-3.0** license.

![YouTube Music Rust Desktop](docs/screenshot-windows.png)

---

## Features

- **Authentic YouTube Music Premium Dark Interface** — Pitch-black `#030303` obsidian canvas, elevated `#212121` bars, YouTube Red `#FF0000` highlights, crisp typography, and subtle dynamic artwork ambient glow.
- **Ad-Free Playback & SponsorBlock** — Built-in ad-free streaming and SponsorBlock segment skipping enabled out of the box.
- **Offline Music Downloads** — Save songs, full albums, or playlists locally as tagged `.m4a`, `.opus`, or `.mp3` files with embedded cover art and synced lyrics.
- **Custom Local Albums & Playlists** — Create unlimited local albums and playlists, reorder tracks, download entire collections offline, and save any song from Home, Search, Queue, or Now Playing — works both signed out and offline alongside synced YouTube Music playlists.
- **Reliable Google / YouTube Sign-In** — Native WebView sign-in with complete cookie capture across Windows (WebView2), Android (Chrome Mobile UA + Client Hints override), and iOS (WKWebView), plus browser cookie import fallback.
- **Background Playback & System Media Controls** — Native Windows SMTC + system tray, Android Foreground `MediaPlaybackService`, and iOS `AVAudioSession` + Lock Screen / Control Center controls.
- **Synced Lyrics, Equalizer, Music Videos & Listen Together** — Time-synced karaoke lyrics, multi-band EQ, video playback, and shared listening rooms.

---

## Downloads (Windows, Android, iOS)

Grab the latest installers from **[GitHub Releases](https://github.com/nandanannn24/youtube-music-rust/releases/latest)**:

| Platform | Package | Install Guide |
| :--- | :--- | :--- |
| **Windows (x64)** | `youtube-music-rust-1.0.0-windows-x64-setup.exe` | Double-click installer (`More info → Run anyway` if SmartScreen prompts). Bundled with `WebView2Loader.dll` — no extra runtimes needed. |
| **Android (arm64-v8a)** | `youtube-music-rust-1.0.0-android-arm64-v8a.apk` | Enable *Install unknown apps* and tap the APK on Android 8.0+. |
| **iOS (iPhone / iPad)** | `youtube-music-rust-1.0.0-ios.ipa` | Sideload free via SideStore or Sideloadly — see [ios/INSTALL_IOS.md](ios/INSTALL_IOS.md). |

Verify package integrity against the `SHA256SUMS.txt` file attached to each GitHub Release.

---

## Building from Source

### Prerequisites
- Rust stable toolchain (`rustup.rs`)
- **Windows:** Inno Setup 6 (optional, for `.exe` installer via `ISCC.exe installer\ytm-rs.iss`)
- **Android:** Android SDK 35, Android NDK `28.2.13676358`, `aarch64-linux-android` target, `cargo-ndk`, JDK 17
- **iOS:** macOS + Xcode 16+, `aarch64-apple-ios` target, `xcodegen`

### Build Commands

```bash
# Desktop (Windows / Linux / macOS)
cargo build --release --locked
cargo test --locked --lib
cargo clippy --locked --all-targets -- -D warnings

# Android APK (arm64-v8a)
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release --locked --lib
cd android && ./gradlew assembleRelease

# iOS IPA (on macOS)
./ios/build-ios.sh release
```

---

## License & Attribution

Licensed under the **GNU General Public License v3.0 ([LICENSE](LICENSE))**.

This repository is an independent open-source project maintained by **[@nandanannn24](https://github.com/nandanannn24)**, originally derived from [`grapedjuice/ytm-rs`](https://github.com/grapedjuice/ytm-rs) (GPL-3.0-only). See [NOTICE](NOTICE) for full attribution and changelog details.
