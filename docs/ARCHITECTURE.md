# ModDeck Architecture

## Trust Boundaries

1. **Rust Backend (`src-tauri/src/`)**:
   - Owns the `AuthProvider`, OS keychain access (`keyring`), SQLite database (`rusqlite`), HTTP client (`reqwest`), local AI CLI runner, MCP server, and default-browser launch helpers.
   - Never exposes raw credentials to the frontend IPC boundary.
2. **Svelte 5 Frontend (`src/`)**:
   - Communicates exclusively via typed Tauri IPC commands (`src/lib/api/commands.ts`).
   - Enforces confirmation modals (`ConfirmWriteDialog.svelte`) before invoking any Nexus write command.
   - Sanitizes all rendered BBCode output (`src/lib/bbcode/parser.ts`) by decoding allowlisted Nexus entities and escaping raw HTML before converting allowlisted BBCode tags.

## Module Overview

- `src-tauri/src/auth/`: `AuthProvider` trait (`ApiKeyProvider` today, extensible to `BearerJwt` for Nexus SSO) backed by `OsKeyringStore` and `secrecy::SecretString`.
- `src-tauri/src/nexus/`: v1 REST, v2 GraphQL, and v3 REST clients, rate-limit header tracker, 429 backoff, and single-part/S3-multipart release uploader.
- `src-tauri/src/db/`: SQLite WAL database, versioned migrations (`0001_init.sql`, `0002_ai_mcp.sql`, `0003_branded_theme.sql`), and repositories for mods, daily snapshots, bug read state, drafts/history/blocks, uploads, AI approvals, settings, and write audit logs.
- `src-tauri/src/ai/`: shared 19-tool registry (`tools.rs`), stdio + localhost `127.0.0.1` HTTP MCP server (`mcp.rs`), OpenAI-compatible HTTP chat client (`chat.rs`), and local AI CLI runner (`cli.rs` for `claude`, `codex`, `agy`, and `gemini`). All AI/MCP Nexus write proposals queue into `pending_ai_actions` and require explicit author confirmation before executing.
- `src-tauri/src/posts/`: `PostsProvider` trait (`BrowserPostsProvider`) opening `https://www.nexusmods.com/<domain>/mods/<id>?tab=posts` in the OS default browser via `tauri-plugin-opener` without scraping HTML.
- `src-tauri/src/services/`: background polling loop with comment delta alerts and desktop notifications, plus the release publishing pipeline.
- `src/lib/bbcode/`: sanitized BBCode renderer (`parser.ts`), two-way Markdown <-> Nexus BBCode converter (`converter.ts`), line diff (`diff.ts`), and reusable block expansion (`blocks.ts`).
