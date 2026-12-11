use std::sync::Arc;

use serde::Serialize;
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, Mutex, RwLock};

use crate::ai::tools::{all_tool_definitions, execute_tool, ToolContext};

const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Debug, Clone, Serialize)]
pub struct McpActivityEvent {
    pub timestamp: String,
    pub transport: String,
    pub method: String,
    pub tool_name: Option<String>,
    pub ok: bool,
    pub detail: String,
}

#[derive(Default)]
pub struct McpHttpRuntime {
    shutdown_tx: Option<watch::Sender<bool>>,
    bound_port: Option<u16>,
    recent_activity: Vec<McpActivityEvent>,
}

impl McpHttpRuntime {
    pub fn is_running(&self) -> bool {
        self.shutdown_tx.is_some()
    }

    pub fn recent(&self) -> Vec<McpActivityEvent> {
        self.recent_activity.clone()
    }
}

pub type McpServerState = Arc<Mutex<McpHttpRuntime>>;

pub async fn handle_mcp_jsonrpc(ctx: &ToolContext, req: Value) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    if method == "notifications/initialized" || method.starts_with("notifications/") {
        return None;
    }

    let id_val = id?;

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {
                "tools": { "listChanged": false }
            },
            "serverInfo": {
                "name": "ModDeck",
                "version": env!("CARGO_PKG_VERSION")
            },
            "instructions": "Use ModDeck tools to inspect mods, stats, bug reports, files, and changelogs. Write tools queue pending proposals that the author must confirm inside ModDeck."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({
            "tools": all_tool_definitions()
        })),
        "tools/call" => {
            let tool_name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match execute_tool(ctx, "mcp", tool_name, args).await {
                Ok(output) => {
                    let pretty = serde_json::to_string_pretty(&output).unwrap_or_default();
                    Ok(json!({
                        "content": [{ "type": "text", "text": pretty }],
                        "isError": false
                    }))
                }
                Err(err) => Ok(json!({
                    "content": [{ "type": "text", "text": err.to_string() }],
                    "isError": true
                })),
            }
        }
        other => Err((-32601, format!("Method not found: {other}"))),
    };

    Some(match result {
        Ok(res) => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "result": res
        }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0",
            "id": id_val,
            "error": { "code": code, "message": message }
        }),
    })
}

/// Runs a newline-delimited JSON-RPC 2.0 MCP server on stdin/stdout (`moddeck.exe --mcp`).
pub async fn run_stdio_server(ctx: ToolContext) -> Result<(), String> {
    let stdin = tokio::io::stdin();
    let mut stdout = tokio::io::stdout();
    let mut reader = BufReader::new(stdin).lines();

    while let Some(line) = reader
        .next_line()
        .await
        .map_err(|e| format!("stdin read failed: {e}"))?
    {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let parsed: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err_resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                let out_line = format!("{err_resp}\n");
                stdout
                    .write_all(out_line.as_bytes())
                    .await
                    .map_err(|e| format!("stdout write failed: {e}"))?;
                stdout.flush().await.ok();
                continue;
            }
        };

        if let Some(resp) = handle_mcp_jsonrpc(&ctx, parsed).await {
            let out_line = format!("{resp}\n");
            stdout
                .write_all(out_line.as_bytes())
                .await
                .map_err(|e| format!("stdout write failed: {e}"))?;
            stdout
                .flush()
                .await
                .map_err(|e| format!("stdout flush failed: {e}"))?;
        }
    }

    Ok(())
}

pub async fn start_http_server(
    runtime: McpServerState,
    ctx: ToolContext,
    port: u16,
    token: Arc<RwLock<String>>,
    on_event: Option<Arc<dyn Fn(McpActivityEvent) + Send + Sync>>,
) -> Result<u16, String> {
    stop_http_server(runtime.clone()).await;

    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("Could not bind MCP HTTP server on {addr}: {e}"))?;
    let actual_port = listener.local_addr().map_err(|e| e.to_string())?.port();

    let (tx, mut rx) = watch::channel(false);
    {
        let mut guard = runtime.lock().await;
        guard.shutdown_tx = Some(tx);
        guard.bound_port = Some(actual_port);
    }

    let runtime_bg = runtime.clone();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = rx.changed() => {
                    if *rx.borrow() {
                        break;
                    }
                }
                accept_res = listener.accept() => {
                    match accept_res {
                        Ok((stream, _)) => {
                            let ctx_c = ctx.clone();
                            let token_c = token.clone();
                            let rt_c = runtime_bg.clone();
                            let ev_c = on_event.clone();
                            tokio::spawn(async move {
                                let _ = handle_http_connection(stream, ctx_c, token_c, rt_c, ev_c).await;
                            });
                        }
                        Err(_) => break,
                    }
                }
            }
        }
    });

    Ok(actual_port)
}

pub async fn stop_http_server(runtime: McpServerState) {
    let mut guard = runtime.lock().await;
    if let Some(tx) = guard.shutdown_tx.take() {
        let _ = tx.send(true);
    }
    guard.bound_port = None;
}

async fn handle_http_connection(
    mut stream: TcpStream,
    ctx: ToolContext,
    token: Arc<RwLock<String>>,
    runtime: McpServerState,
    on_event: Option<Arc<dyn Fn(McpActivityEvent) + Send + Sync>>,
) -> Result<(), String> {
    let mut buf = Vec::with_capacity(8192);
    let mut tmp = [0u8; 4096];

    let header_end;
    loop {
        let n = stream.read(&mut tmp).await.map_err(|e| e.to_string())?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_subslice(&buf, b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buf.len() > 64 * 1024 {
            write_http_response(
                &mut stream,
                431,
                "application/json",
                r#"{"error":"Headers too large"}"#,
            )
            .await?;
            return Ok(());
        }
    }

    let header_text = String::from_utf8_lossy(&buf[..header_end]);
    let mut lines = header_text.lines();
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut content_len: usize = 0;
    let mut auth_header = String::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let kl = k.trim().to_ascii_lowercase();
            if kl == "content-length" {
                content_len = v.trim().parse::<usize>().unwrap_or(0);
            } else if kl == "authorization" {
                auth_header = v.trim().to_string();
            }
        }
    }

    if path == "/health" && method == "GET" {
        write_http_response(
            &mut stream,
            200,
            "application/json",
            r#"{"status":"ok","server":"ModDeck"}"#,
        )
        .await?;
        return Ok(());
    }

    if path != "/mcp" {
        write_http_response(
            &mut stream,
            404,
            "application/json",
            r#"{"error":"Not found"}"#,
        )
        .await?;
        return Ok(());
    }

    if method == "OPTIONS" {
        write_http_response(&mut stream, 204, "text/plain", "").await?;
        return Ok(());
    }

    if method != "POST" {
        write_http_response(
            &mut stream,
            405,
            "application/json",
            r#"{"error":"Use POST /mcp"}"#,
        )
        .await?;
        return Ok(());
    }

    let expected_token = token.read().await.clone();
    let provided = auth_header.strip_prefix("Bearer ").unwrap_or("");
    if expected_token.is_empty() || provided != expected_token {
        write_http_response(
            &mut stream,
            401,
            "application/json",
            r#"{"error":"Invalid or missing bearer token"}"#,
        )
        .await?;
        return Ok(());
    }

    if content_len > 2 * 1024 * 1024 {
        write_http_response(
            &mut stream,
            413,
            "application/json",
            r#"{"error":"Payload too large"}"#,
        )
        .await?;
        return Ok(());
    }

    while buf.len() < header_end + content_len {
        let n = stream.read(&mut tmp).await.map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
    }
    let body_slice = &buf[header_end..(header_end + content_len).min(buf.len())];
    let parsed: Value = match serde_json::from_slice(body_slice) {
        Ok(v) => v,
        Err(e) => {
            let err_json = json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": { "code": -32700, "message": format!("Parse error: {e}") }
            })
            .to_string();
            write_http_response(&mut stream, 400, "application/json", &err_json).await?;
            return Ok(());
        }
    };

    let rpc_method = parsed
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let tool_name = parsed
        .get("params")
        .and_then(|p| p.get("name"))
        .and_then(|n| n.as_str())
        .map(|s| s.to_string());

    let resp_opt = handle_mcp_jsonrpc(&ctx, parsed).await;
    let is_err = resp_opt
        .as_ref()
        .and_then(|r| r.get("result"))
        .and_then(|res| res.get("isError"))
        .and_then(|b| b.as_bool())
        .unwrap_or(false);

    let event = McpActivityEvent {
        timestamp: chrono::Utc::now().to_rfc3339(),
        transport: "http".to_string(),
        method: rpc_method,
        tool_name,
        ok: !is_err,
        detail: if is_err {
            "Tool returned error".to_string()
        } else {
            "OK".to_string()
        },
    };
    {
        let mut guard = runtime.lock().await;
        guard.recent_activity.insert(0, event.clone());
        guard.recent_activity.truncate(40);
    }
    if let Some(cb) = on_event {
        cb(event);
    }

    match resp_opt {
        Some(resp) => {
            let body = serde_json::to_string(&resp).unwrap_or_default();
            write_http_response(&mut stream, 200, "application/json", &body).await?;
        }
        None => {
            write_http_response(&mut stream, 202, "application/json", "").await?;
        }
    }

    Ok(())
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

async fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &str,
) -> Result<(), String> {
    let reason = match status {
        200 => "OK",
        202 => "Accepted",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(head.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    if !body.is_empty() {
        stream
            .write_all(body.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
    }
    stream.flush().await.map_err(|e| e.to_string())?;
    Ok(())
}
