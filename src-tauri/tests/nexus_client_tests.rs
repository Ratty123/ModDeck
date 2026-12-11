use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use secrecy::SecretString;
use wiremock::matchers::{body_json, body_string_contains, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use moddeck_lib::auth::{AuthHeader, AuthKind, AuthProvider};
use moddeck_lib::error::AppError;
use moddeck_lib::nexus::models::{CreateModFileRequest, CreateModFileVersionRequest, PatchField};
use moddeck_lib::nexus::v3_bugs::BugListQuery;
use moddeck_lib::nexus::v3_uploads::compute_file_digest;
use moddeck_lib::nexus::NexusClient;

struct StaticAuth {
    key: String,
}

#[async_trait]
impl AuthProvider for StaticAuth {
    fn kind(&self) -> AuthKind {
        AuthKind::ApiKey
    }

    async fn auth_header(&self) -> Result<AuthHeader, AppError> {
        Ok(AuthHeader::ApiKey(SecretString::from(self.key.clone())))
    }

    async fn is_configured(&self) -> bool {
        true
    }
}

fn client_for(server: &MockServer) -> NexusClient {
    let auth: Arc<dyn AuthProvider> = Arc::new(StaticAuth {
        key: "test-api-key".to_string(),
    });
    NexusClient::with_base_urls(
        auth,
        format!("{}/v1", server.uri()),
        format!("{}/v2/graphql", server.uri()),
        format!("{}/v3", server.uri()),
    )
    .expect("client init")
}

#[tokio::test]
async fn validate_key_drops_email_and_tracks_rate_limits() {
    let server = MockServer::start().await;
    let body = include_str!("fixtures/v1_validate.json");

    Mock::given(method("GET"))
        .and(path("/v1/users/validate.json"))
        .and(header("apikey", "my-secret-key"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(body)
                .insert_header("x-rl-hourly-limit", "500")
                .insert_header("x-rl-hourly-remaining", "499")
                .insert_header("x-rl-daily-limit", "20000")
                .insert_header("x-rl-daily-remaining", "19999"),
        )
        .mount(&server)
        .await;

    let client = client_for(&server);
    let user = client
        .validate_api_key("my-secret-key")
        .await
        .expect("validate");
    assert_eq!(user.user_id, 10042);
    assert_eq!(user.name, "ExampleAuthor");
    assert!(user.is_premium);

    let serialized = serde_json::to_string(&user).unwrap();
    assert!(!serialized.contains("private-must-not-be-stored"));

    let rl = client.rate_limit_status().await;
    assert_eq!(rl.hourly_limit, Some(500));
    assert_eq!(rl.hourly_remaining, Some(499));
    assert_eq!(rl.daily_limit, Some(20000));
    assert_eq!(rl.daily_remaining, Some(19999));
}

#[tokio::test]
async fn team_mods_ignores_unknown_fields_and_returns_mods() {
    let server = MockServer::start().await;
    let body = include_str!("fixtures/v3_team_mods.json");

    Mock::given(method("GET"))
        .and(path("/v3/team-mods"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(&server)
        .await;

    let client = client_for(&server);
    let mods = client.get_team_mods().await.expect("team mods");
    assert_eq!(mods.len(), 2);
    assert_eq!(mods[0].mod_item.id, "38521561681592");
    assert_eq!(mods[0].mod_item.game_scoped_id, "3768");
    assert_eq!(mods[0].comment_count, 42);
    assert_eq!(mods[0].bug_tracker, "open");
    assert!(mods[0].bug_tracker_enabled());
    assert_eq!(mods[1].mod_item.status, "hidden");
    assert!(!mods[1].bug_tracker_enabled());
}

#[tokio::test]
async fn bug_tracker_variants_and_null_fields_deserialize_cleanly() {
    let server = MockServer::start().await;
    let payload = serde_json::json!({
        "data": {
            "has_undeclared_ai_mods": null,
            "mods": [
                {
                    "mod": {
                        "id": "101",
                        "game_scoped_id": "1",
                        "name": "Tracker Private",
                        "game": { "id": "1", "name": "Game", "domain_name": "game" },
                        "status": "published"
                    },
                    "affiliation": "owner",
                    "bug_tracker": "private",
                    "open_bug_count": 0,
                    "stats": { "downloads": 0, "unique_downloads": 0, "views": 0, "endorsements": 0 },
                    "comment_count": 0
                },
                {
                    "mod": {
                        "id": "102",
                        "game_scoped_id": "2",
                        "name": "Tracker Null",
                        "game": { "id": "1", "name": "Game", "domain_name": "game" },
                        "status": "published"
                    },
                    "affiliation": "contributor",
                    "bug_tracker": null,
                    "open_bug_count": 0,
                    "stats": { "downloads": 0, "unique_downloads": 0, "views": 0, "endorsements": 0 },
                    "comment_count": 0
                }
            ]
        },
        "meta": { "page": 1, "page_size": 50, "total_count": 2 }
    });

    Mock::given(method("GET"))
        .and(path("/v3/team-mods"))
        .respond_with(ResponseTemplate::new(200).set_body_string(payload.to_string()))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/v3/mod-bugs"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                serde_json::json!({
                    "data": {
                        "bugs": [{
                            "id": "b1",
                            "mod": { "id": "101", "game_scoped_id": "1", "name": "Tracker Private", "game": { "id": "1", "name": "Game", "domain_name": "game" }, "status": "published" },
                            "title": "Deleted user bug",
                            "description": null,
                            "status": "new",
                            "priority": "not_set",
                            "is_private": false,
                            "is_locked": false,
                            "reporter": { "id": "0", "name": null },
                            "downloaded_version": null,
                            "fixed_version": null,
                            "reply_count": 0,
                            "created_at": "2026-12-10T00:00:00Z",
                            "last_activity_at": "2026-12-10T00:00:00Z",
                            "url": "https://www.nexusmods.com"
                        }]
                    }
                })
                .to_string(),
            ),
        )
        .mount(&server)
        .await;

    let client = client_for(&server);
    let mods = client.get_team_mods().await.expect("team mods null-safe");
    assert!(mods[0].bug_tracker_enabled());
    assert_eq!(mods[0].bug_tracker, "private");
    assert!(!mods[1].bug_tracker_enabled());

    let bugs = client
        .list_mod_bugs(&BugListQuery::default())
        .await
        .expect("bugs null-safe");
    assert_eq!(bugs.bugs[0].reporter.name, "");
    assert_eq!(bugs.bugs[0].description, "");
}

#[tokio::test]
async fn rate_limit_429_returns_structured_error_when_retry_exceeds_cap() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v3/team-mods"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "30")
                .insert_header("x-rl-hourly-reset", "2026-12-11T14:00:00Z"),
        )
        .mount(&server)
        .await;

    let client = client_for(&server);
    let err = client.get_team_mods().await.expect_err("must fail 429");
    match err {
        AppError::RateLimited {
            retry_after_secs,
            reset_at,
        } => {
            assert_eq!(retry_after_secs, 30);
            assert_eq!(reset_at.as_deref(), Some("2026-12-11T14:00:00Z"));
        }
        other => panic!("unexpected error: {other:?}"),
    }
}

#[tokio::test]
async fn patch_mod_text_and_bug_triage_requests() {
    let server = MockServer::start().await;

    Mock::given(method("PATCH"))
        .and(path("/v3/mods/99000000000001"))
        .and(body_json(serde_json::json!({
            "summary": "Collapsed whitespace summary"
        })))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;

    Mock::given(method("PATCH"))
        .and(path("/v3/mod-bugs/5501"))
        .and(body_json(serde_json::json!({
            "status": "fixed",
            "fixed_version": null
        })))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                serde_json::json!({
                    "data": {
                        "id": "5501",
                        "title": "Crash on equip",
                        "description": "Body",
                        "status": "fixed",
                        "priority": "high",
                        "is_private": false,
                        "is_locked": false,
                        "reporter": { "id": "777", "name": "PlayerOne" },
                        "fixed_version": null,
                        "reply_count": 1,
                        "created_at": "2026-12-09T10:00:00Z",
                        "last_activity_at": "2026-12-10T11:00:00Z",
                        "url": "https://www.nexusmods.com/crimsondesert/mods/3768?tab=bugs&bh=5501"
                    }
                })
                .to_string(),
            ),
        )
        .mount(&server)
        .await;

    let client = client_for(&server);
    client
        .edit_mod_text(
            "99000000000001",
            Some("Collapsed   whitespace\n  summary".to_string()),
            None,
        )
        .await
        .expect("patch mod");

    let updated = client
        .update_mod_bug("5501", Some("fixed".into()), None, PatchField::Null)
        .await
        .expect("patch bug");
    assert_eq!(updated.status, "fixed");
    assert!(updated.fixed_version.is_none());
}

#[tokio::test]
async fn list_bugs_parses_fixture() {
    let server = MockServer::start().await;
    let body = include_str!("fixtures/v3_mod_bugs.json");

    Mock::given(method("GET"))
        .and(path("/v3/mod-bugs"))
        .respond_with(ResponseTemplate::new(200).set_body_string(body))
        .mount(&server)
        .await;

    let client = client_for(&server);
    let res = client
        .list_mod_bugs(&BugListQuery::default())
        .await
        .expect("bugs");
    assert_eq!(res.bugs.len(), 1);
    assert_eq!(res.bugs[0].title, "Crash on equip");
}

#[tokio::test]
async fn graphql_parses_string_download_counts_and_endorsers() {
    let server = MockServer::start().await;
    let analytics = include_str!("fixtures/v2_graphql_analytics.json");
    let endorsers = include_str!("fixtures/v2_graphql_endorsers.json");

    Mock::given(method("POST"))
        .and(path("/v2/graphql"))
        .and(body_string_contains("modAnalyticsByMonth"))
        .respond_with(ResponseTemplate::new(200).set_body_string(analytics))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v2/graphql"))
        .and(body_string_contains("modEndorsers"))
        .respond_with(ResponseTemplate::new(200).set_body_string(endorsers))
        .mount(&server)
        .await;

    let client = client_for(&server);
    let data = client
        .get_monthly_analytics(10042, 1, 24)
        .await
        .expect("analytics");
    assert_eq!(data.unique_mod_downloads, 15432);
    assert_eq!(data.total_downloads, 24000);
    assert!(data.dp_opted_in);
    assert_eq!(data.months.len(), 2);
    assert_eq!(data.months[0].total_downloads, 12000);

    let page = client
        .get_mod_endorsers("38521561681592", 50, None)
        .await
        .expect("endorsers");
    assert_eq!(page.items.len(), 2);
    assert!(page.has_next_page);
    assert_eq!(page.end_cursor.as_deref(), Some("cursor-2"));
}

#[tokio::test]
async fn single_part_upload_sends_md5_and_disposition_headers_and_polls_available() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let file_path = dir.path().join("mod-v1.0.zip");
    tokio::fs::write(&file_path, b"mod-archive-bytes")
        .await
        .unwrap();

    let digest = compute_file_digest(&file_path).await.unwrap();
    let presigned_url = format!("{}/s3-put/upload-1", server.uri());

    Mock::given(method("POST"))
        .and(path("/v3/uploads"))
        .and(body_json(serde_json::json!({
            "size_bytes": digest.size_bytes,
            "filename": "mod-v1.0.zip",
            "md5": digest.md5_hex
        })))
        .respond_with(
            ResponseTemplate::new(201).set_body_string(
                serde_json::json!({
                    "data": {
                        "id": "up-123",
                        "state": "created",
                        "presigned_url": presigned_url
                    }
                })
                .to_string(),
            ),
        )
        .mount(&server)
        .await;

    Mock::given(method("PUT"))
        .and(path("/s3-put/upload-1"))
        .and(header(
            "content-disposition",
            "attachment; filename=\"mod-v1.0.zip\"",
        ))
        .and(header("content-md5", digest.md5_base64.as_str()))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v3/uploads/up-123/finalise"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                serde_json::json!({
                    "data": { "id": "up-123", "state": "created" }
                })
                .to_string(),
            ),
        )
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/v3/uploads/up-123"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                serde_json::json!({
                    "data": { "id": "up-123", "state": "available" }
                })
                .to_string(),
            ),
        )
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v3/mod-files"))
        .respond_with(
            ResponseTemplate::new(201).set_body_string(
                serde_json::json!({
                    "data": {
                        "id": "file-99",
                        "game_scoped_id": "101",
                        "name": "Main Mod",
                        "file_category": "main"
                    }
                })
                .to_string(),
            ),
        )
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/v3/mod-files/file-99/versions"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                serde_json::json!({
                    "data": {
                        "versions": [
                            {
                                "id": "ver-1",
                                "game_scoped_id": "201",
                                "name": "Main Mod",
                                "version": "1.0.0",
                                "category": "main",
                                "size_in_bytes": 1234
                            }
                        ]
                    }
                })
                .to_string(),
            ),
        )
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/v3/mod-files/file-99/versions"))
        .respond_with(
            ResponseTemplate::new(201).set_body_string(
                serde_json::json!({
                    "data": {
                        "file": {
                            "id": "file-99",
                            "game_scoped_id": "101",
                            "name": "Main Mod",
                            "file_category": "main"
                        },
                        "version": {
                            "id": "ver-42",
                            "position": "2"
                        }
                    }
                })
                .to_string(),
            ),
        )
        .mount(&server)
        .await;

    let client = client_for(&server);
    let sess = client
        .create_single_part_upload(digest.size_bytes, "mod-v1.0.zip", &digest.md5_hex)
        .await
        .expect("create upload");
    client
        .upload_single_part_bytes(
            sess.presigned_url.as_deref().unwrap(),
            &file_path,
            "mod-v1.0.zip",
            &digest,
        )
        .await
        .expect("put bytes");
    client.finalise_upload(&sess.id).await.expect("finalise");
    let avail = client
        .wait_until_upload_available(&sess.id, 3, Duration::from_millis(10))
        .await
        .expect("poll available");
    assert_eq!(avail.state, "available");

    let created = client
        .create_mod_file(CreateModFileRequest {
            upload_id: sess.id,
            mod_id: "99000000000001".to_string(),
            name: "Main Mod".to_string(),
            version: "1.0.0".to_string(),
            file_category: "main".to_string(),
            description: None,
            primary_mod_manager_download: true,
            allow_mod_manager_download: true,
            show_requirements_pop_up: false,
            update_mod_version: true,
        })
        .await
        .expect("create mod file");
    assert_eq!(created.id, "file-99");

    let versions = client
        .get_mod_file_versions("file-99")
        .await
        .expect("list file versions");
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].id, "ver-1");

    let new_ver = client
        .create_mod_file_version(
            "file-99",
            CreateModFileVersionRequest {
                upload_id: "up-123".to_string(),
                name: "Main Mod".to_string(),
                version: "1.1.0".to_string(),
                file_category: "main".to_string(),
                description: None,
                primary_mod_manager_download: Some(true),
                allow_mod_manager_download: true,
                show_requirements_pop_up: false,
                update_mod_version: true,
                archive_existing_file: true,
            },
        )
        .await
        .expect("create mod file version");
    assert_eq!(new_ver.id, "ver-42");
}

#[tokio::test]
async fn multipart_upload_collects_etags_and_completes_xml() {
    let server = MockServer::start().await;
    let dir = tempfile::tempdir().unwrap();
    let file_path = dir.path().join("big-mod.7z");
    tokio::fs::write(&file_path, b"0123456789").await.unwrap();

    let part1 = format!("{}/s3-part/1", server.uri());
    let part2 = format!("{}/s3-part/2", server.uri());
    let complete = format!("{}/s3-complete", server.uri());

    Mock::given(method("POST"))
        .and(path("/v3/uploads/multipart"))
        .respond_with(
            ResponseTemplate::new(201).set_body_string(
                serde_json::json!({
                    "data": {
                        "id": "mp-1",
                        "state": "created",
                        "part_size_bytes": 6,
                        "part_presigned_urls": [part1, part2],
                        "complete_presigned_url": complete
                    }
                })
                .to_string(),
            ),
        )
        .mount(&server)
        .await;

    Mock::given(method("PUT"))
        .and(path("/s3-part/1"))
        .respond_with(ResponseTemplate::new(200).insert_header("etag", "\"etag-1\""))
        .mount(&server)
        .await;

    Mock::given(method("PUT"))
        .and(path("/s3-part/2"))
        .respond_with(ResponseTemplate::new(200).insert_header("etag", "\"etag-2\""))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/s3-complete"))
        .and(body_string_contains(
            "<PartNumber>1</PartNumber><ETag>\"etag-1\"</ETag>",
        ))
        .and(body_string_contains(
            "<PartNumber>2</PartNumber><ETag>\"etag-2\"</ETag>",
        ))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;

    let client = client_for(&server);
    let session = client
        .create_multipart_upload(10, "big-mod.7z")
        .await
        .expect("create multipart");
    let mut progress_updates = 0;
    client
        .upload_multipart_parts(&session, &file_path, 10, |_, _| {
            progress_updates += 1;
        })
        .await
        .expect("upload parts");
    assert_eq!(progress_updates, 2);
}

#[tokio::test]
async fn non_main_category_cannot_be_primary_download() {
    let server = MockServer::start().await;
    let client = client_for(&server);
    let err = client
        .create_mod_file(CreateModFileRequest {
            upload_id: "u1".to_string(),
            mod_id: "m1".to_string(),
            name: "Patch".to_string(),
            version: "1.0.1".to_string(),
            file_category: "optional".to_string(),
            description: None,
            primary_mod_manager_download: true,
            allow_mod_manager_download: true,
            show_requirements_pop_up: false,
            update_mod_version: false,
        })
        .await
        .expect_err("must validate primary file category");
    assert!(matches!(err, AppError::ValidationFailed(_)));
}
#[tokio::test]
async fn bug_pages_walk_all_pages_and_deduplicate() {
    use wiremock::matchers::query_param;
    let server = MockServer::start().await;
    for (page, ids) in [("1", vec!["a", "b"]), ("2", vec!["b", "c"])] {
        let rows: Vec<_> = ids
            .into_iter()
            .map(|id| serde_json::json!({"id":id}))
            .collect();
        Mock::given(method("GET"))
            .and(path("/v3/mod-bugs"))
            .and(query_param("page", page))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"data":{"bugs":rows},"meta":{"total_count":3}}),
                ),
            )
            .expect(1)
            .mount(&server)
            .await;
    }
    let bugs = client_for(&server)
        .bug_pages(Default::default(), None)
        .await
        .unwrap();
    assert_eq!(
        bugs.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
}

#[tokio::test]
async fn completed_file_survives_changelog_failure_and_retries_without_reupload() {
    use moddeck_lib::{
        db::Database,
        services::release::{execute_release_publish, finish_changelog, ReleaseRequest},
    };
    use serde_json::json;
    let server = MockServer::start().await;
    let client = client_for(&server);
    let db = Database::open_in_memory().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let p = folder.path().join("mod.zip");
    std::fs::write(&p, b"sample archive").unwrap();
    let digest = compute_file_digest(&p).await.unwrap();
    let (_sender, cancel) = tokio::sync::watch::channel(());
    let req = ReleaseRequest {
        mod_id: "mod".into(),
        mod_name: "My Mod".into(),
        name: "File".into(),
        version: "1".into(),
        file_path: p.to_string_lossy().to_string(),
        existing_file_id: None,
        file_category: "main".into(),
        description: None,
        allow_mod_manager_download: true,
        primary_mod_manager_download: true,
        show_requirements_pop_up: false,
        archive_existing_file: false,
        update_mod_version: true,
        step_id: "file-step".into(),
        expected_md5: digest.md5_hex,
        changelog_pending: true,
    };
    for (verb, url, response) in [
        (
            "POST",
            "/v3/uploads",
            json!({"id":"session","presigned_url":format!("{}/storage",server.uri())}),
        ),
        ("PUT", "/storage", json!({})),
        (
            "POST",
            "/v3/uploads/session/finalise",
            json!({"id":"session"}),
        ),
        (
            "GET",
            "/v3/uploads/session",
            json!({"state":"available","id":"session"}),
        ),
        ("POST", "/v3/mod-files", json!({"id":"file","name":"File"})),
    ] {
        Mock::given(method(verb))
            .and(path(url))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":response})))
            .expect(1)
            .mount(&server)
            .await;
    }
    let result = execute_release_publish(None, &client, &db, req.clone(), 1, cancel.clone())
        .await
        .unwrap();
    assert_eq!(result.created_id, "file");
    let log_path = "/v3/mods/mod/changelogs";
    Mock::given(method("GET"))
        .and(path(log_path))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"data":[]})))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path(log_path))
        .respond_with(ResponseTemplate::new(500))
        .expect(1)
        .mount(&server)
        .await;
    let finish = || {
        finish_changelog(
            &client,
            &db,
            "mod".into(),
            "1".into(),
            "Fixed".into(),
            vec!["session".into()],
        )
    };
    assert!(finish().await.is_err());
    assert_eq!(
        db.list_upload_history(2).unwrap()[0].status,
        "changelog pending"
    );
    let again = execute_release_publish(None, &client, &db, req, 1, cancel)
        .await
        .unwrap();
    assert_eq!(again.created_id, "file");
    Mock::given(method("GET"))
        .and(path(log_path))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"data":[{"version":"1","entries":["Fixed"]}]})),
        )
        .mount(&server)
        .await;
    finish().await.unwrap();
    let history = db.list_upload_history(5).unwrap();
    assert_eq!(history.len(), 1);
    assert!(history[0].changelog_posted);
    assert_eq!(history[0].status, "published");
}
