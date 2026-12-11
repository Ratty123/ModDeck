<p align="left">
  <img src="public/favicon.svg" width="52" height="52" alt="ModDeck icon" />
</p>

# ModDeck

**ModDeck** is a standalone desktop command center for [Nexus Mods](https://www.nexusmods.com/) authors, built with **Tauri 2**, **Rust**, and **Svelte 5** for Windows (primary target), macOS, and Linux.

It brings mod portfolio management, analytics, bug triage, BBCode/Markdown authoring, archive publishing, comment alerts, and approval-gated AI/MCP automation into a single local-first desktop app backed by the official Nexus Mods v1/v3 REST and v2 GraphQL APIs.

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
- **AI Assistant & MCP Server**: Connects either local AI CLIs (`claude`, `codex`, `agy`, `gemini`) or OpenAI-compatible HTTP endpoints (Ollama, LM Studio, OpenAI, OpenRouter, Gemini), and exposes an MCP server over stdio (`moddeck.exe --mcp`) and localhost HTTP (`127.0.0.1`) with bearer auth. Any AI/MCP write proposal queues into an approval dialog and requires explicit human confirmation.
- **Themes, Density & System Tray**: 7 curated themes (`ModDeck`, `ModDeck Light`, `Graphite`, `Obsidian`, `Nordic Slate`, `Daylight`, `Warm Paper`) plus `System`, Compact/Standard density modes, minimize-to-tray background polling, local SQLite write audit log, and signed Tauri updater support.

---

See the [author workflow guide](docs/WORKFLOWS.md) for examples, optional dependencies, notification timing and recovery behavior.

## Security & Privacy

- **Strict Credential Isolation**: API keys never leave Rust (`src-tauri/src/auth/`) and are wrapped in `secrecy::SecretString` in memory. They are never written to SQLite, settings files, or logs, and are never readable from JavaScript.
- **Approved Hosts Only**: By default, ModDeck contacts only `api.nexusmods.com`, `nexusmods.com` (image assets), and S3 presigned upload URLs issued by Nexus. Optional AI endpoints are contacted only when configured by the user. An explicit editor link check also contacts the reviewed public HTTPS destinations. Zero telemetry, zero external fonts, and zero third-party trackers.
- **Human-Approved Writes**: Every remote write (`PATCH`, `POST`, `PUT`) requires explicit confirmation and records a metadata entry (never credentials) in the local `write_audit_log` table.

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

# 4. Build release installer / binary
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

## Distribution Checklist

Before publishing public signed releases from a fork or release workflow:

1. Generate Tauri updater signing keys (`pnpm tauri signer generate`) and configure `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` in GitHub Secrets plus `plugins.updater.pubkey` in [src-tauri/tauri.conf.json](src-tauri/tauri.conf.json).
2. Verify compliance with Nexus Mods' API Acceptable Use Policy and consider registering for Nexus SSO (`BearerJwt` behind `src-tauri/src/auth/`) before broad multi-author distribution.

---

## Contributing

Contributions are welcome. Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

MIT License. See [LICENSE](LICENSE).
