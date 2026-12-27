# Translating YouTube Music Rust

Thank you for helping localize **YouTube Music Rust**! All user-facing interface strings live in `locales/`, organized by BCP-47 locale folder. English (`locales/en-US/`) is the canonical source.

## How to Add or Update a Translation

1. Copy `locales/en-US/` to your language folder (for example `locales/id-ID/`, `locales/es-ES/`, or `locales/ja-JP/`), or edit the existing folder.
2. In `app.ftl`, set `language-name` to the native name of the language (e.g. `Bahasa Indonesia`, `Español`, `日本語`).
3. Translate only the text after `=` and preserve message IDs and `{ $variable }` placeholders intact.
4. Open a pull request against `main` — partial translations are welcome and automatically fall back to English for untranslated keys.

## Testing Locally

```bash
cargo test --locked i18n
cargo run
```

Switch languages under **Settings › General › Language** and restart the app. You can also test layout overflow with `YTM_PSEUDO_LOCALE=1`.
