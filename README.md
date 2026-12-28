<div align="center">
  <img src="assets/icon/icon.png" alt="YouTube Music Rust Icon" width="112" height="112" />

  <h1>YouTube Music Rust</h1>

  <p>
    <strong>A fast, ad-free, native cross-platform YouTube Music client written in Rust</strong><br />
    One Rust core compiled natively for <strong>Windows</strong>, <strong>Android</strong>, <strong>iOS (Metal)</strong>, <strong>Linux</strong>, and <strong>macOS</strong> — ~48 MB RAM, offline downloads, and custom local albums.
  </p>

  <p>
    <a href="https://github.com/nandanannn24/youtube-music-rust/releases/latest">
      <img src="https://img.shields.io/github/v/release/nandanannn24/youtube-music-rust?style=for-the-badge&color=FF0000&label=Release" alt="Latest Release" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/github/license/nandanannn24/youtube-music-rust?style=for-the-badge&color=22C55E" alt="GPL-3.0 License" />
    </a>
    <a href="https://github.com/nandanannn24/youtube-music-rust/actions/workflows/tests.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/nandanannn24/youtube-music-rust/tests.yml?style=for-the-badge&label=CI" alt="CI Status" />
    </a>
    <a href="https://github.com/nandanannn24/youtube-music-rust/stargazers">
      <img src="https://img.shields.io/github/stars/nandanannn24/youtube-music-rust?style=for-the-badge&color=F59E0B" alt="GitHub Stars" />
    </a>
  </p>

  <p>
    <a href="#-downloads">Downloads</a> •
    <a href="#-why-native-rust">Benchmarks</a> •
    <a href="#-features">Features</a> •
    <a href="#-architecture">Architecture</a> •
    <a href="#-building-from-source">Build from Source</a> •
    <a href="CONTRIBUTING.md">Contributing</a>
  </p>

  <br />

  <img src="docs/screenshot-windows.png" alt="YouTube Music Rust Desktop Screenshot" width="900" />
</div>

---

## Why Native Rust?

Most modern desktop music clients bundle an entire Chromium browser just to play audio, consuming over 1 GB of RAM at idle. **YouTube Music Rust** compiles directly to native machine code with GPU-accelerated rendering and zero Electron overhead:

| Metric | Typical Web / Electron Music App | YouTube Music Rust (Native) |
| :--- | :---: | :---: |
| **Idle / Playback RAM** | `~1,100 MB` | **`~48 MB`** *(~22× leaner)* |
| **Windows Installer Size** | `~148 MB` | **`15.8 MB`** |
| **Ad-Free + SponsorBlock** | Requires plugins / subscription | **Built-in out of the box** |
| **Offline Local Albums (Signed Out)** | Limited / account-gated | **100% local & offline** |
| **Platforms from 1 Core** | Desktop web wrapper | **Windows · Android · iOS (Metal) · Linux · macOS** |

---

## Downloads

Grab prebuilt packages and checksums from **[GitHub Releases](https://github.com/nandanannn24/youtube-music-rust/releases/latest)**:

| Platform | Asset | How to Install |
| :--- | :--- | :--- |
| **Windows 10 / 11 (x64 Installer)** | `youtube-music-rust-2.0.0-windows-x64-setup.exe` | Run the installer (`More info → Run anyway` if SmartScreen prompts). Self-contained with DirectX 12 + Vulkan + OpenGL fallback. |
| **Windows 10 / 11 (x64 Portable)** | `youtube-music-rust-2.0.0-windows-x64-portable.zip` | Unzip anywhere (or launch `ytm-rs.exe` directly) — zero DLL dependencies. |
| **Windows 11 (ARM64)** | `youtube-music-rust-2.0.0-windows-arm64-setup.exe` | Native ARM64 installer & portable `.zip` for Snapdragon / Copilot+ PCs. |
| **Android (Universal 64-bit & 32-bit)** | `youtube-music-rust-2.0.0-android-universal.apk` | Enable *Install unknown apps* and open the APK (Android 8.0–16, `arm64-v8a` + `armeabi-v7a`). |
| **iOS (iPhone / iPad)** | `youtube-music-rust-2.0.0-ios.ipa` | Sideload free with SideStore or Sideloadly — see [ios/INSTALL_IOS.md](ios/INSTALL_IOS.md). |
| **macOS (Apple Silicon / Intel)** | `youtube-music-rust-2.0.0-macos-arm64.dmg` / `x86_64.dmg` | Open `.dmg` and drag into Applications (`xattr -dr com.apple.quarantine` on first launch). |
| **Linux (x86_64)** | `youtube-music-rust-2.0.0-linux-x86_64.tar.gz` | Extract and run `./install.sh` or launch `./ytm-rs` directly. |

Verify every download against the attached `SHA256SUMS.txt` on the Release page.

---

## Features

- **Authentic YouTube Music Premium Dark UI** — Pitch-black `#030303` obsidian stage, elevated `#212121` bars, `#FF0000` YouTube Red accents, crisp Inter typography, and subtle album-art ambient glow.
- **Ad-Free Streaming & SponsorBlock** — Built-in ad-free playback and automatic SponsorBlock non-music segment skipping.
- **Offline Downloads & Custom Local Albums** — Save individual songs, albums, or playlists locally as tagged `.m4a`, `.opus`, or `.mp3` files with cover art and synced lyrics. Create unlimited local albums & playlists that work even without signing in.
- **Reliable Cross-Platform Google Sign-In** — Native WebView sign-in across Windows (`WebView2`), Android (Chrome Mobile UA + Client Hints override), and iOS (`WKWebView`), plus browser cookie import fallback.
- **Native Background Audio & System Media Controls** — Windows SMTC + system tray, Android Foreground `MediaPlaybackService`, iOS `AVAudioSession` + Lock Screen / Control Center, Linux MPRIS, and macOS Now Playing.
- **Synced Lyrics, Multi-Band EQ, Music Videos & Listen Together** — Time-synced karaoke lyrics, equalizer, video playback, and real-time shared listening sessions.

---

## Architecture

```mermaid
flowchart TD
    Core["YouTube Music Rust Core (1x Codebase)<br/>Innertube API · Rodio/Symphonia Audio · Local Collections · SponsorBlock"]
    Core --> Win["Windows x64 (.exe / .zip)<br/>Win32 · OpenGL/ANGLE · SMTC · WebView2"]
    Core --> And["Android ARM64 (.apk)<br/>GameActivity · GLES · MediaPlaybackService · Keystore"]
    Core --> Ios["iOS ARM64 (.ipa)<br/>UIKit · Apple Metal · AVAudioSession · WKWebView"]
    Core --> Unix["Linux & macOS<br/>Wayland/X11/AppKit · MPRIS/NowPlaying"]
```

---

## Building from Source

### Prerequisites
- **Rust** stable toolchain ([rustup.rs](https://rustup.rs))
- **Windows installer (optional):** Inno Setup 6 (`ISCC.exe installer\ytm-rs.iss`)
- **Android:** Android SDK 35, NDK `28.2.13676358`, `aarch64-linux-android` target, `cargo-ndk`, JDK 17
- **iOS:** macOS with Xcode 16+, `aarch64-apple-ios` target, `xcodegen`

### Commands

```bash
# Desktop (Windows / Linux / macOS)
cargo build --release --locked
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings

# Android APK (arm64-v8a)
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release --locked --lib
cd android && ./gradlew assembleRelease

# iOS IPA (macOS)
./ios/build-ios.sh release
```

---

## Documentation & Community

- [Changelog](CHANGELOG.md) — Version history and release highlights
- [Contributing Guide](CONTRIBUTING.md) — PR workflow, testing rules, and coding standards
- [Translation Guide](TRANSLATING.md) — Help localize the interface under `locales/`
- [Privacy Policy](PRIVACY.md) — Zero telemetry; transparent list of network endpoints
- [Security Policy](SECURITY.md) — Responsible disclosure via GitHub Security Advisories
- [Code of Conduct](CODE_OF_CONDUCT.md) — Community standards

---

## License & Attribution

Licensed under the **[GNU General Public License v3.0](LICENSE)** (`GPL-3.0-only`).

Maintained by **[@nandanannn24](https://github.com/nandanannn24)**. See [NOTICE](NOTICE) for copyright and upstream GPL-3.0 attribution details.
