# Installing YouTube Music Rust on iOS (iPhone & iPad)

YouTube Music Rust ships as an unsigned `.ipa` package (`youtube-music-rust-1.0.0-ios.ipa`) built with native Rust + Metal + `AVAudioSession` background audio. You can install it completely free using **SideStore** (recommended, no PC needed after setup) or **Sideloadly**.

## Option 1: SideStore (100% Free, Auto-Refresh on Wi-Fi)
1. Install **iTunes** (non-Microsoft Store installer from Apple) and **iCloud** on Windows, or use Finder on macOS.
2. Download **AltServer** from https://sidestore.io/ and install **SideStore** onto your iPhone via USB.
3. On iPhone, enable **Developer Mode** (`Settings → Privacy & Security → Developer Mode`, restart iPhone) and trust your Apple ID profile under `Settings → General → VPN & Device Management`.
4. Download `youtube-music-rust-1.0.0-ios.ipa` from [GitHub Releases](https://github.com/nandanannn24/youtube-music-rust/releases) directly in Safari on your iPhone.
5. Open **SideStore**, tap `+`, pick `youtube-music-rust-1.0.0-ios.ipa`, and wait for installation to complete.

## Option 2: Sideloadly (Fastest Direct USB Install)
1. Download **Sideloadly** from https://sideloadly.io/ (Windows or macOS).
2. Connect your iPhone via USB and tap **Trust This Computer**.
3. Drag `youtube-music-rust-1.0.0-ios.ipa` into Sideloadly, enter your Apple ID, and click **Start**.
4. Trust the app certificate in `Settings → General → VPN & Device Management` and enable **Developer Mode** if prompted.

## Notes
- Free Apple ID certificates require a 7-day refresh (automatic over Wi-Fi with SideStore).
- Audio continues playing cleanly in the background and on the Lock Screen via iOS `MPNowPlayingInfoCenter`.
