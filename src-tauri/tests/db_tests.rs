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
