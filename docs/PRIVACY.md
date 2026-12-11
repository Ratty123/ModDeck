# ModDeck Privacy Policy

ModDeck is a local-first desktop client for Nexus Mods authors.

- **Network traffic** includes Nexus API requests and thumbnail images. Previews and reports can load images from third-party HTTPS hosts. Publishing uploads files to the destinations returned by Nexus. Selecting **Check Updates** contacts GitHub for the latest release metadata. The Windows installer may download WebView2 from Microsoft if it is missing.
- **No telemetry or third-party tracking**: ModDeck includes zero analytics SDKs, crash-upload services, ad networks, or external font/CDN requests.
- **Credential storage** uses the operating system's credential manager for personal Nexus API keys, optional AI provider API keys and the local MCP bearer token. The app passes keys entered through the UI to Rust for storage. Do not paste credentials into drafts, project notes, bug reports or chats.
- **Account email**: The `email` field returned by `GET /v1/users/validate.json` is ignored during JSON deserialization and never stored or rendered.
- **Localhost MCP boundary**: When enabled, the optional HTTP MCP server binds strictly to `127.0.0.1` and requires bearer authentication.
- **Local storage**: Cached mod metadata, daily stat snapshots, local drafts, publish history, reusable blocks, reply templates, upload history, pending AI approval actions, and the local write audit log are stored in `moddeck.sqlite3` inside your OS app data directory. Dashboard columns, row buttons and the mod click action are stored in webview `localStorage` and copied into the database for backups.

## Author data

Project settings, local paths, private notes, tasks, reply drafts, saved searches, archive manifests, release plans, notification preferences, activity and indexed bug data live in the local database. Indexed reports can include private material. Reply search fetches and caches thread contents on request. The app does not download comments from the Posts tab.

An enabled README link reads the selected file while ModDeck is open. It writes only a local draft. Git history and archive listings use local tools. The editor checks links only after confirmation, using unauthenticated HEAD requests to the reviewed public HTTPS destinations. This reveals your network address and the requested URL to each site. Redirects are not followed.

AI drafting displays the proposed material for review. Only click **Send to assistant** if you are comfortable sharing it with the configured provider or local CLI. Direct HTTP drafting does not expose ModDeck tools. The regular chat and separately configured MCP clients retain their own tool access.

Backups are plain JSON and can include file paths, drafts, private notes, report titles, tasks, templates and history. Store backups in a private location. Credentials, service configuration, pending approvals, write audit records, full thread caches, archive bytes and automatic README permissions are excluded. Restoring creates a safety copy named `<uuid>.before-restore.json` in the ModDeck application data folder. Review linked paths before turning README sync back on.
