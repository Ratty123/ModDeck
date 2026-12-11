# ModDeck Privacy Policy

ModDeck is a local-first desktop client for Nexus Mods authors.

- **Network traffic**: By default, ModDeck sends requests only to `api.nexusmods.com`, `nexusmods.com` (thumbnail assets), and S3 presigned upload URLs returned by Nexus when publishing a mod archive. If you explicitly configure an optional AI HTTP endpoint or run a local AI CLI inside the AI & MCP tab, prompts and tool responses go only to the provider or local binary you configured.
- **No telemetry or third-party tracking**: ModDeck includes zero analytics SDKs, crash-upload services, ad networks, or external font/CDN requests.
- **Credential storage**: Personal Nexus API keys, optional AI provider API keys, and the generated local MCP bearer token are stored in the operating system's credential store (`keyring` crate) and wrapped in `secrecy::SecretString` in memory. Credentials are never written to SQLite, settings files, or logs.
- **Account email**: The `email` field returned by `GET /v1/users/validate.json` is ignored during JSON deserialization and never stored or rendered.
- **Localhost MCP boundary**: When enabled, the optional HTTP MCP server binds strictly to `127.0.0.1` and requires bearer authentication.
- **Local storage**: Cached mod metadata, daily stat snapshots, local drafts, publish history, reusable blocks, reply templates, upload history, pending AI approval actions, and the local write audit log are stored in `moddeck.sqlite3` inside your OS app data directory. Dashboard column visibility preferences are stored in webview `localStorage`.
