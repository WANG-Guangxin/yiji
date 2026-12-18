# Contributing to Yiji

Thanks for taking a look. Yiji is a small project; keep changes small too.

## Before you start

- Open an issue before a large change (new feature, refactor, new dependency). It saves both of us a rejected pull request.
- Bug reports are most useful with the OS/architecture, the version from `Cargo.toml`, and the exact steps.

## Development

Yiji is a pure Rust native desktop app using `eframe`/`egui`. Requires a stable Rust toolchain (Linux also needs the X11/Wayland/GL dev packages listed in the README).

```bash
cargo test --locked
cargo build --locked --release
./target/release/yiji path/to/note.md
```

If you change paragraph splitting, placeholder handling, prompt building, token accounting or storage, add or update tests next to the change (`src/translate_tests.rs`, `#[cfg(test)]` modules in `src/storage.rs` and `src/scroll.rs`). Run the whole test suite before opening a pull request.

## Ground rules

- **Do not break the document.** Any change to the translation pipeline must keep code blocks byte-identical, restore every placeholder, and preserve block count/order. The tests encode this.
- **Stay out of the user's way.** No auto-retranslation on settings change, no telemetry, no network calls other than the endpoint the user configured.
- **Keep it simple.** No new runtime dependency without a good reason; comments only where the code cannot say it itself.
- **Privacy.** Never commit real API keys, personal paths, internal domains/IPs, credentials or audit logs. CI artifacts and release files must contain only the application binary and checksums.

## Pull requests

- One topic per PR, with a short description of the problem and the approach.
- `cargo test --locked` must pass.
- Keep the README/README.zh-CN feature lists and shortcuts up to date when behavior changes.
