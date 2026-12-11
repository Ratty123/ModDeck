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
- `src-tauri/src/db/`: SQLite WAL database, versioned migrations (`0001_init.sql` through `0004_author.sql`), and repositories for mods, daily snapshots, bug read state, drafts/history/blocks, uploads, AI approvals, settings, and write audit logs.
- `src-tauri/src/ai/`: shared 21-tool registry (`tools.rs`), stdio + localhost `127.0.0.1` HTTP MCP server (`mcp.rs`), OpenAI-compatible HTTP chat client (`chat.rs`), and local AI CLI runner (`cli.rs` for `claude`, `codex`, `agy`, and `gemini`). All AI/MCP Nexus write proposals queue into `pending_ai_actions` and require explicit author confirmation before executing.
- `src-tauri/src/posts/`: `PostsProvider` trait (`BrowserPostsProvider`) opening `https://www.nexusmods.com/<domain>/mods/<id>?tab=posts` in the OS default browser via `tauri-plugin-opener` without scraping HTML.
- `src-tauri/src/services/`: background polling loop with comment delta alerts and desktop notifications, plus the release publishing pipeline.
- `src/lib/bbcode/`: sanitized BBCode renderer (`parser.ts`), two-way Markdown <-> Nexus BBCode converter (`converter.ts`), line diff (`diff.ts`), and reusable block expansion (`blocks.ts`).

## Author workflows

- `commands/workspace.rs` stores personal records under the current Nexus user ID. SQLite holds the activity feed, bug index and release checkpoints. Backup and restore use a fixed list of tables and preferences and restore within a transaction.
- `services/poller.rs` observes mod and bug changes. The first complete inbox scan sets a baseline. Subsequent scans walk activity-sorted pages back to the last complete sync. Reading a filtered inbox never advances that global watermark. Thread indexing caches replies by activity and reply count without marking reports read.
- `stores/releases.svelte.ts` runs the confirmed release across route changes. Rust validates and uploads each archive, checks the reviewed digest and records the attachment before the optional changelog. Changelog, page, triage and reply steps each persist their own completion. An interrupted write is checked against Nexus on the next approved attempt.
- `stores/workspace.svelte.ts` serializes local saves and checks linked README files. The editor keeps a base snapshot for each draft. Text publication requires the current Nexus copy to match the reviewed base, and only consumes the exact draft timestamp supplied by the single-page or release workflow.
- `commands/project.rs` runs fixed local Git and archive listing commands. It never extracts archives. Link checks use a separate HTTP client and never attach Nexus credentials.
