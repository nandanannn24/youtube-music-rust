# Changelog

All notable changes to **YouTube Music Rust** will be documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and [Semantic Versioning](https://semver.org/).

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
