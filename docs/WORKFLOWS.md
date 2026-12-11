# Author workflows

## Personalize the workspace

Use **Settings & Audit > Appearance > Font size** to choose 11 to 20 px. **Default** follows the current density. Windows display scaling still applies.

In **Dashboard**, click a mod name or thumbnail to open its Nexus page. Under **Row buttons**, change **Mod click action** to open that mod in another tool. Choose any combination of shortcuts, **Show all** or **Menu only**. The remaining commands appear under **Actions**. Table and Cards share these settings. **Mark comments seen** appears only for mods with unread comments.

## Prepare a project

After syncing Nexus, open **Projects & Tasks** and select a mod. You can save the project folder, repository, build output directory, README and changelog independently. Git must be installed for commit imports. Archive inspection uses 7-Zip, bsdtar or tar when available. The archive tools can list different formats. A name-only listing detects added and missing files. Sizes and CRC values improve detection of changed files.

Development notes save automatically. Tasks can have an optional local reminder. Bug follow-ups appear with the mod's other tasks. Reminders and desktop notifications run while ModDeck is open, including when minimized to the tray.

For description templates, enter custom variables one per line, such as `support_url=https://example.com/help`. Insert `{{support_url}}`, `{{mod_name}}` or `{{version}}` in your text. Release plans use their planned version. The review shows the expanded values.

When enabled, README sync checks the local file every minute. It converts Markdown into a local BBCode draft, preserving unrelated edits and pausing for an open editor. Review changes in **Description Editor**. If the live page changed, check the original, draft and Nexus versions and save the resolution before publishing. **Reusable Blocks** can append, prepend or replace content across selected mods with a diff for each page.

## Publish an update

1. Open **Release Manager** and choose **Prepare release**. Select the mod and review the suggested version. Add the main file and any optional archives. Check each target, category, primary download flag and archive policy. Save frequently used settings as presets.
2. Expand each archive to check paths, unexpected folders and possible development files. ModDeck can compare with a saved manifest from a previous upload or a previous archive selected on disk. A matching MD5 in local history triggers a warning.
3. In **Release details**, expand **Fixes & replies** to select the reports fixed by this release. Optionally add individual replies. Private reports are excluded from generated changelog notes. Import a Markdown file, append selected Git commits or draft notes with the configured assistant.
4. To update the mod page, prepare a description draft and attach it under **Mod description**. Review all files and text changes together. Any public writes require confirmation.
5. The release continues across tabs. **Stop release** interrupts an active transfer or stops after the current Nexus write. An incomplete transfer restarts from the beginning of that file. Completed files stay recorded. Reopen the saved plan and review the remaining steps to continue.

You can check published versions and changelogs under **Nexus files**, or browse previous uploads in **Upload history**. Return to **Prepare release** to continue the draft.

If an attachment result was unclear, verify the published file on Nexus. **Verify on Nexus & mark complete** checks the target, version and size and asks for local confirmation. Use **Reset incomplete file** to reselect a changed archive or restart an expired upload. Discarding a local plan does not undo remote actions.

## Support and notifications

Use **Bug Inbox** to filter by affected version, search across matching pages and save searches. Turn on **Search replies** to index uncached threads. This can take one API request per report with replies. Cached results survive rate-limit pauses. Related links, notes and unsent replies are local. Bulk triage shows the affected reports before submitting changes. Completed items are removed from the selection if a later request fails.

**Activity Center** starts tracking after the first sync. It records comment count increases separately from unread totals. A post deleted between polls can mask a new post. Configure per-mod alerts and milestone intervals under **Notification rules**. An interval of zero disables milestones for the mod. Digest delivery starts after 09:00 local time, once per calendar day or ISO week with pending activity. Quiet hours defer delivery. Muting keeps events in the feed.

## Measure a release

**Stats & Analytics** uses daily UTC snapshots for comparisons. Select a mod for release markers on the daily chart and load earlier Nexus versions if needed. Growth compares downloads in two equal windows. New bug counts use report creation dates from the synced inbox. Release comparisons include release day in the second window and cover the entire mod. Missing boundary snapshots and ratios with zero denominators display as N/A. Daily gains skip gaps.

## Move or restore a workspace

Use **Settings & Audit** to export or restore a JSON backup for the signed-in author. Restore replaces the backed-up local data after saving a safety copy in the app data folder. Sync Nexus again for cached data, check machine-specific paths and re-enable README sync manually. See [Privacy](PRIVACY.md) for included and excluded data.
