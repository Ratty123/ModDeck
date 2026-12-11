# Contributing to ModDeck

Thanks for contributing to ModDeck!

## Development Prerequisites

- Rust stable (`rustup`, `cargo`, `rustfmt`, `clippy`)
- Node.js 22+ and `pnpm` 10+
- Windows (WebView2 + MSVC build tools), macOS (Xcode CLI tools), or Linux (`libwebkit2gtk-4.1-dev`, `libsecret-1-dev`, `libayatana-appindicator3-dev`)

## Local Verification

Run these checks before opening a pull request (they match [ci.yml](.github/workflows/ci.yml)):

```sh
pnpm check
pnpm test
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Guidelines

1. **Keep credentials in Rust**: Never pass API keys or bearer tokens into JavaScript state, IPC responses, SQLite tables, or log output.
2. **Gate all Nexus writes**: Remote `PATCH`, `POST`, and `PUT` actions must go through explicit user confirmation (UI `ConfirmWriteDialog` or `pending_ai_actions` approval) and write to `write_audit_log`.
3. **Offline tests only**: Rust integration tests in `src-tauri/tests/` must run against `wiremock` / SQLite in-memory fixtures without live network calls.
4. **No em-dashes (`U+2014`)**: CI rejects `U+2014` characters in source and documentation files; use colons, commas, semicolons, or parentheses instead.
5. **No HTML scraping**: Mod comments and web-only actions must open in the user's default browser via `tauri-plugin-opener`.
