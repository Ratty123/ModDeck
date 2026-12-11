<p align="left">
  <img src="public/favicon.svg" width="52" height="52" alt="ModDeck icon" />
</p>

# ModDeck

[![CI](https://github.com/Ratty123/ModDeck/actions/workflows/ci.yml/badge.svg)](https://github.com/Ratty123/ModDeck/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Ratty123/ModDeck)](https://github.com/Ratty123/ModDeck/releases/latest)

**ModDeck** is a desktop workspace for [Nexus Mods](https://www.nexusmods.com/) authors. Track your mods across games, triage reports, draft page edits and prepare releases. Review proposed changes before they go live. ModDeck is an independent project built with Tauri 2, Rust, Svelte 5 and TypeScript.

## Get started

1. Download the package for your system from the [latest release](https://github.com/Ratty123/ModDeck/releases/latest). See the platform notes below.
2. Open ModDeck and enter your personal key from [Nexus Mods API keys](https://next.nexusmods.com/settings/api-keys). Keep this key private.
3. Choose a mod in **Dashboard**. Use **Row buttons** to pick shortcuts and **Settings & Audit** to adjust font size or check for a new release.

| Platform | Package | Notes |
| --- | --- | --- |
| Windows x64 | `*_x64-setup.exe` | Run the installer to set up ModDeck and WebView2 if needed. Windows may show an unknown publisher because the installer has no Authenticode certificate. |
| Linux x64 | `.deb` or `.AppImage` | Experimental. Choose the Debian package or the standalone AppImage. |
| macOS, Intel and Apple Silicon | Universal `.dmg` | Experimental. The app has an ad hoc signature and has not been notarized by Apple. |

The Linux and macOS builds have not had manual desktop testing. The maintainer adds experimental packages and their SHA-256 checksums to the release after review. Install updates manually. The Tauri update manifest covers Windows x64 only.

On Windows, compare the installer hash with `SHA256SUMS.txt` by running `Get-FileHash .\ModDeck_*_x64-setup.exe -Algorithm SHA256` in PowerShell from the download folder.

[Author guide](docs/WORKFLOWS.md) · [Changelog](CHANGELOG.md) · [Report a bug or suggest a feature](https://github.com/Ratty123/ModDeck/issues/new/choose) · [Contributing](CONTRIBUTING.md)

---

## Features

- **OS Keychain Sign-In**: Validates a personal Nexus Mods API key via `GET /v1/users/validate.json` and stores it strictly in the OS credential store (Windows Credential Manager, macOS Keychain, or Linux Secret Service). Account email is discarded and never persisted.
- **Author Dashboard**: Lists owned and team mods across games (including Nexus-hidden mods) in dense Table or Card views with pinning, local hiding, custom ordering, game grouping, optional `Hide Nexus-hidden mods` filtering, a persistent `Columns` picker, and customizable `Row buttons`. Click a mod name or thumbnail to go straight to its Nexus page or your preferred tool. Font size is adjustable under `Settings & Audit > Appearance`.
- **Stats History & Analytics**: Captures daily SQLite stat snapshots with trend charts (downloads, unique downloads, endorsements, comments) and CSV export, alongside live Nexus v2 GraphQL monthly analytics, per-month mod breakdowns, Donation Points, and recent endorsers.
- **Cross-Mod Bug Inbox**: Aggregates bug reports across mods with status/priority filtering, unread tracking, triage actions, reusable reply templates, and a BBCode composer with live sanitized preview.
- **Description Editor** lets you edit summaries and BBCode with a live preview, convert between Markdown and BBCode, and remove HTML with `Clean HTML`. Drafts save locally. You can compare published revisions and reuse blocks across mods.
- **Release Manager** saves multi-file drafts and publishing presets, compares archive contents, checks for duplicate versions, imports Git or Markdown changes and links selected bug fixes. You can review page changes, files, release notes and replies together. Background publishing checkpoints each step for recovery.
- **Projects & Tasks** links local folders, build output, Git repositories and documentation. Keep private notes and reminders, define template variables, or opt into one-way README sync to a draft.
- **Activity Center** tracks changes in comments, bug reports, replies, files, pending media, quarantine counts and download milestones. Configure quiet hours, digests and per-mod notifications, or snooze individual events.
- **Authoring tools** include three-way page comparisons, before/after history, BBCode and optional link checks, reviewed bulk edits, full-inbox search with optional reply indexing, saved filters, private notes and bulk triage.
- **Performance reports** compare growth, endorsements and new reports across releases and custom date ranges.
- **Backup & restore** exports local authoring data and preferences to a portable JSON file. Restoring makes a local safety copy first.
- **Comment Alerts & Default Browser Links**: Polls politely on a configurable schedule with desktop notifications when comment counts increase, and opens mod Posts, mod pages, and external links directly in the system default browser (no HTML scraping).
- **AI Assistant & MCP Server**: Connects either local AI CLIs (`claude`, `codex`, `agy`, `gemini`) or OpenAI-compatible HTTP endpoints (Ollama, LM Studio, OpenAI, OpenRouter, Gemini), and exposes an MCP server over stdio (`moddeck.exe --mcp`) and localhost HTTP (`127.0.0.1`) with bearer auth. AI proposals that change Nexus require your approval. Local drafts and templates can be saved directly.
- **Themes, Density & System Tray**: 7 curated themes (`ModDeck`, `ModDeck Light`, `Graphite`, `Obsidian`, `Nordic Slate`, `Daylight`, `Warm Paper`) plus `System`, Compact/Standard density modes, minimize-to-tray background polling, local SQLite write audit log, and manual update checks.

---

## Security & privacy

- The sign-in form sends the key to Rust for validation and storage in the OS credential manager. ModDeck stores local drafts, project data and history in SQLite.
- The app uses the Nexus Mods APIs, image hosts and upload destinations supplied by Nexus. Preview images, optional AI tools, link checks and GitHub update checks can contact other services.
- Review Nexus changes before submitting them. Keep workspace backups private. Use [private reporting](SECURITY.md) for sensitive issues.

See [docs/PRIVACY.md](docs/PRIVACY.md) and [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for details.

---

## Project Structure

```text
.
├── src/                    # Svelte 5 + TypeScript frontend
│   ├── lib/api/            # Typed Tauri IPC command wrappers
│   ├── lib/bbcode/         # Sanitized BBCode parser, MD <-> BBCode converter, diff, blocks
│   ├── lib/components/     # BrandLogo, NavIcon, Sidebar, Editor, Charts, Modals
│   ├── lib/stores/         # Reactive Svelte 5 application store & theme registry
│   └── routes/             # Dashboard, Activity, Projects, Stats, Bugs, Editor, Publish, AI, Settings, SignIn
├── src-tauri/              # Rust backend & Tauri 2 host
│   ├── migrations/         # Versioned SQLite WAL schema migrations (0001..0004)
│   ├── src/ai/             # Shared 21-tool registry, MCP server (stdio + HTTP), CLI/chat runners
│   ├── src/auth/           # AuthProvider trait + OS keyring credential store
│   ├── src/commands/       # Tauri IPC handlers
│   ├── src/db/             # rusqlite repositories & local write audit log
│   ├── src/nexus/          # v1 REST, v2 GraphQL, v3 REST, rate limiter, multipart uploader
│   ├── src/posts/          # Default-browser Posts launcher (no scraping)
│   └── src/services/       # Background poller & release upload orchestrator
├── docs/                   # Architecture & Privacy documentation
└── scripts/                # High-DPI brand icon generator (PIL -> PNG/ICO/ICNS/SVG)
```

---

## Development Setup

### Prerequisites

- **Rust** stable toolchain (`rustup`, `cargo`)
- **Node.js** 22+ and **pnpm** 10+
- **Windows**: Microsoft Edge WebView2 Runtime and Visual Studio C++ Build Tools (macOS/Linux require standard Tauri system libraries; see [ci.yml](.github/workflows/ci.yml))

### Quick Start

```sh
# 1. Install frontend dependencies
pnpm install

# 2. Run checks and offline tests
pnpm check
pnpm test
cargo test --manifest-path src-tauri/Cargo.toml

# 3. Launch in development mode
pnpm tauri dev

# 4. Build a local installer / binary
pnpm tauri build
```

For local debug builds only, `NEXUS_API_KEY` can be set in your environment to bypass typing a key at startup.

### Connecting an External MCP Client

ModDeck supports stdio MCP clients directly via `moddeck.exe --mcp` (or `moddeck --mcp` on macOS/Linux):

```json
{
  "mcpServers": {
    "moddeck": {
      "command": "C:\\Path\\To\\moddeck.exe",
      "args": ["--mcp"]
    }
  }
}
```

Or enable the localhost HTTP JSON-RPC MCP server inside the **AI & MCP** tab (bound exclusively to `127.0.0.1` with a generated bearer token stored in the OS keychain).

---

## Releases

Read [Releasing ModDeck](docs/RELEASING.md) for versioning, signing, verification and the owner review process. Forks must use their own updater keys and release URLs before distributing their builds. Check the [Nexus Mods API policies](https://www.nexusmods.com/api) before distributing a client.

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

MIT License. See [LICENSE](LICENSE).
