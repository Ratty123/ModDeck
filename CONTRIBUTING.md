# Contributing to ModDeck

Bug reports, feature ideas, documentation fixes and code changes are welcome.

## Report a problem or suggest a feature

Search [existing issues](https://github.com/Ratty123/ModDeck/issues) first. If you find a match, add any new details there. Otherwise, [open an issue](https://github.com/Ratty123/ModDeck/issues/new/choose) and describe the workflow. For problems with an individual mod, contact its author on Nexus Mods.

Issues and pull requests are public. Use sample data and remove keys, tokens, private bug reports, usernames and local paths from screenshots and error messages. Never attach a database or workspace backup.

## Submit a change

1. For a larger change, consider opening an issue first to discuss the approach.
2. Fork [Ratty123/ModDeck](https://github.com/Ratty123/ModDeck) and create a branch from `main`. Keep each pull request focused on one change.
3. Add a regression test for a bug fix when practical. For layout changes, check both small and large windows at different font sizes.
4. Open a pull request against `Ratty123/ModDeck` on `main`. Explain what changed, link any related issue and list the checks you ran.

[@Ratty123](https://github.com/Ratty123) reviews contributions and decides which changes to merge.

## Development prerequisites

- Rust stable (`rustup`, `cargo`, `rustfmt`, `clippy`)
- Node.js 22+ and `pnpm` 10+
- Windows (WebView2 + MSVC build tools), macOS (Xcode CLI tools), or Linux (`libwebkit2gtk-4.1-dev`, `libsecret-1-dev`, `libayatana-appindicator3-dev`)

From your checkout, run `pnpm install --frozen-lockfile` to install dependencies and `pnpm tauri dev` to start ModDeck.

## Local verification

Run the relevant checks from the repository root. The [CI workflow](.github/workflows/ci.yml) runs the full set.

```sh
pnpm check
pnpm test
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
```

## Guidelines

- Keep stored credentials in Rust. Never return API keys or bearer tokens to JavaScript through IPC, or put them in app state, SQLite or logs.
- Require explicit confirmation for every Nexus write through `ConfirmWriteDialog` or a `pending_ai_actions` approval. Record the operation in `write_audit_log`.
- Keep tests offline. Mock frontend IPC calls and use `wiremock` and in-memory SQLite fixtures for Rust integration tests in `src-tauri/tests/`.
- Avoid em dashes in source and documentation. CI rejects the character `U+2014`.
- Open mod comments and web-only actions in the user's default browser with `tauri-plugin-opener`. Do not scrape HTML.
