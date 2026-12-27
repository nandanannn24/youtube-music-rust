# Notes for Coding Agents

Read [CONTRIBUTING.md](CONTRIBUTING.md) before modifying code or opening a pull request in **YouTube Music Rust**.

- Keep user-facing text in American English (`color`, `center`, `canceled`) through `tr!` and `locales/en-US/`.
- Keep pull requests focused on one change and fill in [.github/pull_request_template.md](.github/pull_request_template.md).
- Before opening a PR or releasing, both `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked` must pass cleanly.
- Never commit secrets, signing keystores, or local `launch-kit/` assets.
