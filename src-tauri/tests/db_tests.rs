use moddeck_lib::db::audit_repo::{AppSettings, NewWriteAudit};
use moddeck_lib::db::Database;
use moddeck_lib::nexus::models::{MinimalGame, MinimalMod, ModStats, TeamModRaw};

fn sample_team_mod(id: &str, name: &str, comments: u64, downloads: u64) -> TeamModRaw {
    TeamModRaw {
        mod_item: MinimalMod {
            id: id.to_string(),
            game_scoped_id: "3768".to_string(),
            name: name.to_string(),
            game: MinimalGame {
                id: "6500".to_string(),
                name: "Crimson Desert".to_string(),
                domain_name: "crimsondesert".to_string(),
            },
            thumbnail_url: None,
            status: "published".to_string(),
            adult_content: Some(false),
        },
        affiliation: "owner".to_string(),
        bug_tracker: "open".to_string(),
        open_bug_count: 2,
        stats: ModStats {
            downloads,
            unique_downloads: downloads / 2,
            views: 0,
            endorsements: 50,
        },
        comment_count: comments,
        ..Default::default()
    }
}

#[test]
fn comment_alerts_initialize_seen_count_and_trigger_on_increment() {
    let db = Database::open_in_memory().unwrap();

    // First sync: seen_comment_count starts at comment_count so no false alerts.
    let first = db
        .upsert_team_mods(&[sample_team_mod("m1", "Mod One", 25, 100)])
        .unwrap();
    assert!(first.is_empty());

    // Second sync with +3 comments: triggers alert of 3.
    let second = db
        .upsert_team_mods(&[sample_team_mod("m1", "Mod One", 28, 120)])
        .unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].new_comments, 3);

    // Marking comments seen clears the badge.
    db.mark_comments_seen("m1").unwrap();
    let mods = db.get_dashboard_mods().unwrap();
    assert_eq!(mods[0].new_comment_count, 0);
}

#[test]
fn daily_snapshots_and_csv_export() {
    let db = Database::open_in_memory().unwrap();
    let m1 = sample_team_mod("m1", "Mod One", 10, 500);
    db.record_snapshots_for_date(&[m1], "2026-12-10").unwrap();
    let m1_next = sample_team_mod("m1", "Mod One", 12, 650);
    db.record_snapshots_for_date(&[m1_next], "2026-12-11")
        .unwrap();

    let history = db.get_stat_history(Some("m1"), None).unwrap();
    assert_eq!(history.len(), 2);
    assert_eq!(history[1].downloads, 650);

    let csv = db.build_stats_csv(Some("m1")).unwrap();
    assert!(csv.contains("2026-12-10,500"));
    assert!(csv.contains("2026-12-11,650"));
}

#[test]
fn drafts_history_blocks_templates_and_audit_log() {
    let db = Database::open_in_memory().unwrap();

    db.save_draft("m1", Some("Short summary"), Some("[b]Desc[/b]"))
        .unwrap();
    let draft = db.get_draft("m1").unwrap().unwrap();
    assert_eq!(draft.summary.as_deref(), Some("Short summary"));

    db.record_description_publish("m1", Some("Short summary"), Some("[b]Desc[/b]"))
        .unwrap();
    let hist = db.list_description_history("m1").unwrap();
    assert_eq!(hist.len(), 1);

    let block = db
        .save_reusable_block(None, "support", "Support Section", "[b]Support[/b]")
        .unwrap();
    assert_eq!(block.slug, "support");
    assert_eq!(db.list_reusable_blocks().unwrap().len(), 1);

    let tpl = db
        .save_reply_template(None, "Need log", "Please attach your log.")
        .unwrap();
    assert_eq!(tpl.title, "Need log");
    assert_eq!(db.list_reply_templates().unwrap().len(), 1);

    db.record_write_audit(NewWriteAudit {
        method: "PATCH",
        endpoint: "/v3/mods/m1",
        mod_id: Some("m1"),
        summary: "Updated summary",
        status_code: Some(204),
        success: true,
        result_message: "OK",
    })
    .unwrap();
    let audit = db.list_write_audit_log(10).unwrap();
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].method, "PATCH");

    let saved = db
        .save_settings(&AppSettings {
            theme: "light".into(),
            polling_enabled: true,
            polling_interval_minutes: 2, // should clamp to 5
            desktop_notifications: false,
            minimize_to_tray: true,
            hide_nexus_hidden_mods: true,
            ..AppSettings::default()
        })
        .unwrap();
    assert_eq!(saved.polling_interval_minutes, 5);
    let loaded = db.get_settings().unwrap();
    assert_eq!(loaded.theme, "daylight");
    assert!(loaded.hide_nexus_hidden_mods);
}

#[test]
fn font_size_defaults_to_density_and_clamps_explicit_sizes() {
    let db = Database::open_in_memory().unwrap();
    assert_eq!(db.get_settings().unwrap().font_size, None);
    let mut settings: AppSettings = serde_json::from_str(r#"{"density":"standard"}"#).unwrap();
    assert_eq!(settings.font_size, None);

    for (input, expected) in [(0, 11), (11, 11), (16, 16), (20, 20), (255, 20)] {
        settings.font_size = Some(input);
        let saved = db.save_settings(&settings).unwrap();
        assert_eq!(saved.font_size, Some(expected));
        assert_eq!(db.get_settings().unwrap().font_size, Some(expected));
    }

    settings.font_size = None;
    db.save_settings(&settings).unwrap();
    let loaded = db.get_settings().unwrap();
    assert_eq!(loaded.font_size, None);
    assert_eq!(loaded.density, "standard");
}

#[test]
fn font_size_restores_from_portable_backups_and_handles_legacy_settings() {
    let db = Database::open_in_memory().unwrap();
    let mut settings = AppSettings::default();
    db.save_settings(&settings).unwrap();
    let legacy = db.export_workspace(1).unwrap();
    assert!(!legacy.contains("font_size"));

    settings.font_size = Some(17);
    db.save_settings(&settings).unwrap();
    let backup = db.export_workspace(1).unwrap();
    db.import_workspace(1, &legacy).unwrap();
    assert_eq!(db.get_settings().unwrap().font_size, None);
    db.import_workspace(1, &backup).unwrap();
    assert_eq!(db.get_settings().unwrap().font_size, Some(17));

    let mut data: serde_json::Value = serde_json::from_str(&legacy).unwrap();
    let settings = data["tables"]["app_settings"].as_array_mut().unwrap();
    settings.push(serde_json::json!(["font_size", "invalid"]));
    db.import_workspace(1, &data.to_string()).unwrap();
    assert_eq!(db.get_settings().unwrap().font_size, None);
}

#[test]
fn activity_baselines_repeated_sync_and_milestones() {
    let db = Database::open_in_memory().unwrap();
    let mut m = sample_team_mod("one", "One", 5, 999);
    db.sync_portfolio(10, &[m.clone()]).unwrap();
    assert!(db.events(10).unwrap().is_empty());
    m.comment_count = 7;
    m.stats.downloads = 1000;
    m.pending_media_count = 3;
    m.quarantined_file_count = 1;
    assert_eq!(
        db.sync_portfolio(10, &[m.clone()]).unwrap()[0].new_comments,
        2
    );
    assert!(db.sync_portfolio(10, &[m]).unwrap().is_empty());
    assert_eq!(db.events(10).unwrap().len(), 4);
    assert_eq!(db.get_dashboard_mods().unwrap()[0].new_comment_count, 2);
    assert!(db.events(11).unwrap().is_empty());
    assert!(db
        .notifications(10, true, chrono::Local::now())
        .unwrap()
        .is_some());
    assert!(db
        .notifications(10, true, chrono::Local::now())
        .unwrap()
        .is_none());
    use moddeck_lib::db::activity::quiet;
    assert!(quiet("22:00", "07:00", "00:45"));
    assert!(!quiet("22:00", "07:00", "07:00"));
}

#[test]
fn thread_index_tracks_replies_without_marking_threads_read() {
    use moddeck_lib::nexus::models::ModBug;
    let db = Database::open_in_memory().unwrap();
    let mut b = ModBug {
        id: "b".into(),
        last_activity_at: "2026-01-02".into(),
        ..Default::default()
    };
    db.index_bugs(1, &[b.clone()], true).unwrap();
    db.cache_replies(1, &b, &[]).unwrap();
    assert!(db.cached_replies(1, &b).unwrap().is_some());
    b.reply_count = 1;
    b.last_activity_at = "2026-01-03".into();
    db.index_bugs(1, &[b.clone()], false).unwrap();
    assert_eq!(db.bug_watermark(1).unwrap().unwrap(), "2026-01-02");
    assert!(db.cached_replies(1, &b).unwrap().is_none());
    let mut b2 = b.clone();
    b2.id = "new".into();
    db.index_bugs(1, &[b, b2], true).unwrap();
    let events = db.events(1).unwrap();
    assert_eq!(events[0].kind, "bug");
    assert_eq!(events[1].kind, "reply");
    assert!(db.get_bug_read_states().unwrap().is_empty());
}

#[test]
fn revision_consumes_only_the_reviewed_draft() {
    use moddeck_lib::db::editor_repo::TextBase;
    let db = Database::open_in_memory().unwrap();
    let base = TextBase {
        summary: "old".into(),
        description: "original".into(),
    };
    let draft = db
        .save_based_draft("a", Some("new"), Some("local"), Some(base.clone()))
        .unwrap();
    db.record_revision(
        "a",
        Some("old"),
        Some("bulk"),
        Some(&base),
        Some("Block"),
        None,
    )
    .unwrap();
    assert_eq!(
        db.get_draft("a")
            .unwrap()
            .unwrap()
            .base_description
            .as_deref(),
        Some("original")
    );
    db.record_revision(
        "a",
        Some("new"),
        Some("local"),
        Some(&base),
        None,
        Some("stale"),
    )
    .unwrap();
    assert!(db.get_draft("a").unwrap().is_some());
    db.record_revision(
        "a",
        Some("new"),
        Some("local"),
        Some(&base),
        None,
        Some(&draft.updated_at),
    )
    .unwrap();
    assert!(db.get_draft("a").unwrap().is_none());
    let latest = &db.list_description_history("a").unwrap()[0];
    assert_eq!(latest.previous_summary.as_deref(), Some("old"));
    assert_eq!(latest.description.as_deref(), Some("local"));
}

#[test]
fn portable_backup_is_author_checked_selective_and_atomic() {
    let db = Database::open_in_memory().unwrap();
    db.save_settings(&AppSettings {
        theme: "paper".into(),
        ai_cli_path: "untrusted-path".into(),
        ..Default::default()
    })
    .unwrap();
    db.save_draft("one", None, Some("original")).unwrap();
    db.save_reply_template(None, "Reply", "Hi").unwrap();
    let data = db.export_workspace(1).unwrap();
    assert!(!data.contains("untrusted-path"));
    db.save_draft("one", None, Some("updated")).unwrap();
    assert!(db.import_workspace(2, &data).is_err());
    let mut partial: serde_json::Value = serde_json::from_str(&data).unwrap();
    partial["tables"]["upload_history"] = serde_json::json!([[123]]);
    assert!(db.import_workspace(1, &partial.to_string()).is_err());
    assert_eq!(
        db.get_draft("one").unwrap().unwrap().description.as_deref(),
        Some("updated")
    );
    db.import_workspace(1, &data).unwrap();
    assert_eq!(
        db.get_draft("one").unwrap().unwrap().description.as_deref(),
        Some("original")
    );
    assert_eq!(db.list_reply_templates().unwrap()[0].body, "Hi");
    assert_eq!(db.get_settings().unwrap().ai_cli_path, "untrusted-path");
}

#[test]
fn database_upgrade_preserves_drafts_and_is_repeatable() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("old.sqlite");
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(include_str!("../migrations/0001_init.sql"))
        .unwrap();
    conn.execute(
        "INSERT INTO description_drafts VALUES('m','summary','copy','day')",
        [],
    )
    .unwrap();
    drop(conn);
    for _ in 0..2 {
        let db = Database::open(&path).unwrap();
        let draft = db.get_draft("m").unwrap().unwrap();
        assert_eq!(draft.description.as_deref(), Some("copy"));
        assert!(draft.base_description.is_none());
    }
}
