# Contributing to YouTube Music Rust

Thank you for contributing! Bug reports, feature ideas, platform fixes, performance improvements, and translations are all welcome.

## Ways to Contribute

- **Bug reports & feature requests:** [Open an issue](https://github.com/nandanannn24/youtube-music-rust/issues/new/choose) using the bug report or feature request template. Include your platform, app version, and reproduction steps.
- **Questions & community showcase:** Use [GitHub Discussions](https://github.com/nandanannn24/youtube-music-rust/discussions).
- **Pull requests:** Check existing [issues](https://github.com/nandanannn24/youtube-music-rust/issues) and [pull requests](https://github.com/nandanannn24/youtube-music-rust/pulls) before starting large changes.

## Local Verification Checklist

Before opening a pull request, make sure formatting, linting, and unit tests pass cleanly:

```bash
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Then run the application locally (desktop, Android, or iOS depending on your change) and describe what you manually verified in the pull request description.

## Coding & UI Guidelines

- **One PR, one focused change:** Keep diffs easy to review; separate bug fixes from unrelated refactors.
- **User-facing text:** Use American English (`color`, `center`, `canceled`) through `tr!` and `locales/en-US/` so all translations stay consistent.
- **Add tests for core logic:** Parsers, local album persistence, and state transitions should include focused unit tests.
- **Keep secrets out of Git:** Never commit API keys, signing keystores (`.jks`, `keystore.properties`), or personal cookies.

## Translations

Translations do not require a Rust toolchain — see [TRANSLATING.md](TRANSLATING.md) to add or improve a language pack in `locales/`.

## Code of Conduct

All contributors are expected to follow our [Code of Conduct](CODE_OF_CONDUCT.md).

## License

By contributing, you agree that your contributions will be licensed under the project's [GNU GPL-3.0](LICENSE) license.
