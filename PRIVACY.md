# Privacy Policy

**YouTube Music Rust** has no proprietary accounts, sends zero analytics or telemetry, and collects no personal data. The application communicates only with the external services required for the features you actively use:

- **YouTube Music & Google** (`music.youtube.com`, `youtube.com`, `youtubei.googleapis.com`, `googlevideo.com`, `googleusercontent.com`, `accounts.google.com`) — Used for browsing, playback, likes, playlists, library sync, and optional Google sign-in. Sign-in cookies are stored locally in your OS secure storage (Windows Credential Manager, Android Keystore, iOS Keychain, macOS Keychain, or Linux Secret Service).
- **SponsorBlock** (`sponsor.ajay.app`) — Receives only the first 4 hex characters of a SHA-256 hash of a video ID to skip non-music segments when enabled.
- **Synced Lyrics Providers** (LRCLIB, Better Lyrics, and optional lyrics proxy/cache) — Receives song metadata (YouTube video ID, title, artist, album, duration) to fetch synchronized lyrics when enabled.
- **Optional Third-Party Integrations** — Last.fm (`ws.audioscrobbler.com`), ListenBrainz (`api.listenbrainz.org`), Discord Rich Presence (local IPC), Spotify playlist import, and AirPlay/Chromecast discovery are contacted **only** when explicitly enabled or invoked by you.
- **Offline Downloads, Local Albums & History** — Downloaded audio files (`.m4a`, `.opus`, `.mp3`), custom local albums/playlists, and local listening history (`history.db`) stay **100% local on your device** and are never uploaded anywhere.
- **GitHub Releases** (`github.com`, `api.github.com`) — Used when checking for application updates (can be disabled in Settings) or downloading `yt-dlp` if needed for age-restricted streams.
