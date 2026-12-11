use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use secrecy::SecretString;
use serde_json::json;
use tokio::sync::RwLock;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use moddeck_lib::ai::cli::build_cli_invocation;
use moddeck_lib::ai::mcp::handle_mcp_jsonrpc;
use moddeck_lib::ai::tools::{approve_and_execute_pending_action, ToolContext};
use moddeck_lib::auth::{AuthHeader, AuthKind, AuthProvider};
use moddeck_lib::db::Database;
use moddeck_lib::error::AppError;
use moddeck_lib::nexus::models::{MinimalGame, MinimalMod, ModStats, TeamModRaw};
use moddeck_lib::nexus::NexusClient;

struct StaticAuth;

#[async_trait]
impl AuthProvider for StaticAuth {
    fn kind(&self) -> AuthKind {
        AuthKind::ApiKey
    }

    async fn auth_header(&self) -> Result<AuthHeader, AppError> {
        Ok(AuthHeader::ApiKey(SecretString::from(
            "test-key".to_string(),
        )))
    }

    async fn is_configured(&self) -> bool {
        true
    }
}

fn setup_ctx(server: &MockServer) -> ToolContext {
    let db = Arc::new(Database::open_in_memory().unwrap());
    db.upsert_team_mods(&[TeamModRaw {
        mod_item: MinimalMod {
            id: "mod-3852".to_string(),
            game_scoped_id: "2771".to_string(),
            name: "Kliff Swords".to_string(),
            game: MinimalGame {
                id: "8969".to_string(),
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
            downloads: 900,
            unique_downloads: 600,
            views: 0,
            endorsements: 45,
        },
        comment_count: 10,
        ..Default::default()
    }])
    .unwrap();

    let nexus = Arc::new(
        NexusClient::with_base_urls(
            Arc::new(StaticAuth),
            format!("{}/v1", server.uri()),
            format!("{}/v2/graphql", server.uri()),
            format!("{}/v3", server.uri()),
        )
        .unwrap(),
    );

    ToolContext {
        db,
        nexus,
        current_user: Arc::new(RwLock::new(None)),
    }
}

#[tokio::test]
async fn mcp_initialize_and_tools_list() {
    let server = MockServer::start().await;
    let ctx = setup_ctx(&server);

    let init = handle_mcp_jsonrpc(
        &ctx,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }),
    )
    .await
    .unwrap();
    assert_eq!(init["result"]["serverInfo"]["name"], "ModDeck");

    let list = handle_mcp_jsonrpc(
        &ctx,
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list"
        }),
    )
    .await
    .unwrap();
    let tools = list["result"]["tools"].as_array().unwrap();
    assert!(tools.iter().any(|t| t["name"] == "list_mods"));
    assert!(tools.iter().any(|t| t["name"] == "propose_bug_triage"));
}

#[tokio::test]
async fn mcp_propose_writes_only_queue_pending_actions_until_approved() {
    let server = MockServer::start().await;

    Mock::given(method("PATCH"))
        .and(path("/v3/mod-bugs/99"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                json!({
                    "data": {
                        "id": "99",
                        "title": "Crash",
                        "description": "Body",
                        "status": "fixed",
                        "priority": "high",
                        "is_private": false,
                        "is_locked": false,
                        "reporter": { "id": "1", "name": "User" },
                        "reply_count": 0,
                        "created_at": "2026-12-10T00:00:00Z",
                        "last_activity_at": "2026-12-10T00:00:00Z",
                        "url": "https://www.nexusmods.com"
                    }
                })
                .to_string(),
            ),
        )
        .expect(1)
        .mount(&server)
        .await;

    let ctx = setup_ctx(&server);

    // Call propose_bug_triage via MCP; must NOT hit PATCH /v3/mod-bugs/99 yet.
    let call_resp = handle_mcp_jsonrpc(
        &ctx,
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "propose_bug_triage",
                "arguments": {
                    "bug_id": "99",
                    "mod_id": "mod-3852",
                    "status": "fixed",
                    "reason": "Fixed in v1.2.0"
                }
            }
        }),
    )
    .await
    .unwrap();
    assert_eq!(call_resp["result"]["isError"], false);

    let pending = ctx.db.list_pending_ai_actions(Some("pending")).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].source, "mcp");

    // Approve explicitly -> now executes PATCH /v3/mod-bugs/99 and logs to write_audit_log.
    let resolved = approve_and_execute_pending_action(&ctx.db, &ctx.nexus, pending[0].id)
        .await
        .expect("approve pending action");
    assert_eq!(resolved.status, "executed");

    let audit = ctx.db.list_write_audit_log(10).unwrap();
    assert_eq!(audit.len(), 1);
    assert_eq!(audit[0].method, "PATCH");
}

#[test]
fn cli_invocations_build_proper_flags_for_claude_codex_agy_gemini() {
    let mcp_cfg = Path::new("C:/temp/mcp.json");
    let claude = build_cli_invocation(
        "claude_cli",
        "claude",
        "sonnet",
        "Check bugs",
        "System",
        Some(mcp_cfg),
    )
    .unwrap();
    assert_eq!(claude.program, "claude");
    assert!(claude.args.contains(&"--mcp-config".to_string()));
    assert!(claude.args.contains(&"--strict-mcp-config".to_string()));
    assert!(claude.args.contains(&"mcp__moddeck__*".to_string()));
    assert!(claude.args.contains(&"sonnet".to_string()));
    assert_eq!(claude.stdin_payload.as_deref(), Some("Check bugs"));

    let codex =
        build_cli_invocation("codex_cli", "codex", "", "Check bugs", "System", None).unwrap();
    assert_eq!(codex.args[0], "exec");
    assert_eq!(codex.args.last().map(String::as_str), Some("-"));
    assert!(codex.stdin_payload.unwrap().contains("Check bugs"));

    let agy = build_cli_invocation("agy_cli", "agy", "", "Check bugs", "System", None).unwrap();
    assert!(agy.args.contains(&"-p".to_string()));
    assert!(agy.args.contains(&"--disable-slash-commands".to_string()));

    let gemini =
        build_cli_invocation("gemini_cli", "gemini", "gemini-2.5-pro", "Hi", "Sys", None).unwrap();
    assert!(gemini.args.contains(&"-p".to_string()));
    assert!(gemini.args.contains(&"gemini-2.5-pro".to_string()));
}
