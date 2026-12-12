# Changelog

## v0.2.2 (2026-12-12)

- Fixed clipped labels and buttons in the Dashboard’s **Columns** menu. It now opens on the side with more room and uses two columns in short windows.
- **Show All** and **Reset** stay visible while the list scrolls. The menu adjusts as you resize the window or scroll the dashboard.

## v0.2.1 (2026-12-12)

First public release of ModDeck. Sign in with a personal Nexus Mods API key to manage your mods across games.

Windows x64 is the primary platform. Experimental packages for this version target Linux x64 (`.deb` and AppImage) and macOS (universal `.dmg` for Intel and Apple Silicon). Neither experimental build has had manual desktop testing. The macOS app has an ad hoc signature and has not been notarized by Apple.

### Changes since the v0.2.0 build

- ModDeck now has a custom MD icon and wordmark across the installer, app, system tray and sidebar. The sign-in screen puts the key field and the link to Nexus together.
- Developers can rebuild all desktop icons from one SVG with `pnpm icons`. The test runner has also been updated.

### Highlights

- Customize dashboard columns, shortcuts and text size. Open a mod’s bug reports, daily stats, description or release draft directly from the dashboard.
- Track activity across mods, set quiet hours and schedule digests. Save bug searches, triage multiple reports and keep private notes and reply drafts for each report.
- Link project folders, track tasks and turn a README into a local BBCode draft. Preview changes and compare your draft with the published page before updating Nexus.
- Prepare multiple archives, a changelog, page edits and bug fixes in one release. Review the changes together and pick up unfinished steps from the saved plan.
- Compare daily snapshots with release dates, explore monthly downloads by mod and export snapshot history to CSV.
- Optionally connect an AI assistant or MCP client. Proposed changes to Nexus require your approval.

### Before you start

- Keep ModDeck open or minimized to the tray for polling and reminders. Comment alerts use changes in post counts. Read and reply to comments in your browser.
- Importing commits requires Git. Archive inspection depends on a compatible local tool such as 7-Zip, bsdtar or tar.
- An interrupted upload restarts from the beginning of that file. Discarding the draft leaves completed Nexus changes in place.
- Workspace backups are plain JSON and can include private notes and local paths. Store them somewhere private.

See the [author workflow guide](docs/WORKFLOWS.md) and [privacy notes](docs/PRIVACY.md) for details.
