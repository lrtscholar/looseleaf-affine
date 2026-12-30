//! Minimal zero-bloat JSON-RPC 2.0 Model Context Protocol (MCP) stdio server for Looseleaf AFFiNE.
//!
//! Exposes workspace search, Hybrid GraphRAG, document read/write, undoable agent actions,
//! database querying, knowledge graph inspection, and Markdown export over stdin/stdout.

use la_engine::Engine;
use la_model::{
    AgentActionHint, BlockKind, DocMode, ExportFormat, RichTextSpan, RpcData, RpcRequest,
    RpcResponse,
};
use serde_json::{Value, json};

/// MCP protocol version advertised during `initialize`.
pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// Crate/server name constant.
pub const SERVER_NAME: &str = "looseleaf-affine-mcp";

/// JSON-RPC 2.0 error codes.
const ERR_PARSE: i32 = -32700;
const ERR_INVALID_REQUEST: i32 = -32600;
const ERR_METHOD_NOT_FOUND: i32 = -32601;
const ERR_INVALID_PARAMS: i32 = -32602;

/// Handle a single newline-delimited JSON-RPC 2.0 message against `engine`.
///
/// Returns `None` for notifications (messages without an `id`), matching the JSON-RPC 2.0
/// and MCP specifications.
#[must_use]
pub fn handle_jsonrpc_message(engine: &Engine, raw_line: &str) -> Option<Value> {
    let trimmed = raw_line.trim();
    if trimmed.is_empty() {
        return None;
    }

    let msg: Value = match serde_json::from_str(trimmed) {
        Ok(v) => v,
        Err(err) => {
            return Some(jsonrpc_error(
                Value::Null,
                ERR_PARSE,
                &format!("invalid JSON: {err}"),
            ));
        }
    };

    let Some(obj) = msg.as_object() else {
        return Some(jsonrpc_error(
            Value::Null,
            ERR_INVALID_REQUEST,
            "JSON-RPC message must be an object",
        ));
    };

    let id = obj.get("id").cloned();
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return id.map(|req_id| {
            jsonrpc_error(req_id, ERR_INVALID_REQUEST, "missing string 'method' field")
        });
    };

    // Notifications carry no `id` and never produce a response frame.
    let req_id = id?;

    let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));

    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {
                "tools": {},
                "resources": {}
            },
            "serverInfo": {
                "name": SERVER_NAME,
                "version": env!("CARGO_PKG_VERSION")
            }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": list_tools_schema() })),
        "tools/call" => handle_tools_call(engine, &params),
        "resources/list" => handle_resources_list(engine),
        "resources/read" => handle_resources_read(engine, &params),
        other => Err((ERR_METHOD_NOT_FOUND, format!("unknown MCP method '{other}'"))),
    };

    Some(match result {
        Ok(val) => json!({
            "jsonrpc": "2.0",
            "id": req_id,
            "result": val
        }),
        Err((code, message)) => jsonrpc_error(req_id, code, &message),
    })
}

fn jsonrpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": {
            "code": code,
            "message": message
        }
    })
}

fn tool_text_result(value: &Value, is_error: bool) -> Value {
    let text = serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string());
    json!({
        "content": [
            {
                "type": "text",
                "text": text
            }
        ],
        "isError": is_error
    })
}

fn rpc_to_tool_result(resp: RpcResponse) -> Value {
    match resp {
        RpcResponse::Ok { data } => {
            let val = serde_json::to_value(data).unwrap_or(Value::Null);
            tool_text_result(&val, false)
        }
        RpcResponse::Error {
            code,
            message,
            details,
        } => {
            let err_val = json!({
                "code": code,
                "message": message,
                "details": details
            });
            tool_text_result(&err_val, true)
        }
    }
}

fn req_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, (i32, String)> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| (ERR_INVALID_PARAMS, format!("missing required string '{key}'")))
}

fn opt_str(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
}

fn handle_tools_call(engine: &Engine, params: &Value) -> Result<Value, (i32, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| (ERR_INVALID_PARAMS, "missing tool 'name'".to_owned()))?;
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

    let resp = match name {
        "list_workspaces" => engine.dispatch(RpcRequest::ListWorkspaces),
        "search_hybrid" => {
            let workspace_id = req_str(&args, "workspaceId")?.to_owned();
            let query = req_str(&args, "query")?.to_owned();
            let scope_doc_id = opt_str(&args, "scopeDocId");
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .map(|n| n as usize)
                .unwrap_or(8);
            match engine.hybrid_search_only(&workspace_id, &query, scope_doc_id.as_deref(), limit) {
                Ok(hits) => {
                    return Ok(tool_text_result(
                        &serde_json::to_value(hits).unwrap_or(Value::Null),
                        false,
                    ));
                }
                Err(err) => err.into_rpc_response(),
            }
        }
        "ask_workspace_rag" => {
            let workspace_id = req_str(&args, "workspaceId")?.to_owned();
            let query = req_str(&args, "query")?.to_owned();
            let scope_doc_id = opt_str(&args, "scopeDocId");
            let limit = args
                .get("limit")
                .and_then(Value::as_u64)
                .map(|n| n as usize);
            engine.dispatch(RpcRequest::HybridRagQuery {
                workspace_id,
                query,
                scope_doc_id,
                limit,
            })
        }
        "get_doc" => {
            let workspace_id = req_str(&args, "workspaceId")?.to_owned();
            let doc_id = req_str(&args, "docId")?.to_owned();
            engine.dispatch(RpcRequest::GetDoc {
                workspace_id,
                doc_id,
            })
        }
        "create_doc" => {
            let workspace_id = req_str(&args, "workspaceId")?.to_owned();
            let title = opt_str(&args, "title");
            let mode = match opt_str(&args, "mode").as_deref() {
                Some("edgeless") => Some(DocMode::Edgeless),
                Some("page") | None => Some(DocMode::Page),
                Some(other) => {
                    return Err((
                        ERR_INVALID_PARAMS,
                        format!("invalid mode '{other}': expected 'page' or 'edgeless'"),
                    ));
                }
            };
            let tags = args
                .get("tags")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            engine.dispatch(RpcRequest::CreateDoc {
                workspace_id,
                title,
                mode,
                folder_id: None,
                template_id: None,
                tags,
                is_template: false,
            })
        }
        "add_block" => {
            let workspace_id = req_str(&args, "workspaceId")?.to_owned();
            let doc_id = req_str(&args, "docId")?.to_owned();
            let text = req_str(&args, "text")?.to_owned();
            let parent_id = opt_str(&args, "parentId");
            let after_block_id = opt_str(&args, "afterBlockId");
            let kind = match opt_str(&args, "kind").as_deref() {
                Some("heading1") => BlockKind::Heading {
                    level: 1,
                    collapsed: false,
                },
                Some("heading2") => BlockKind::Heading {
                    level: 2,
                    collapsed: false,
                },
                Some("heading3") => BlockKind::Heading {
                    level: 3,
                    collapsed: false,
                },
                Some("bulletedList") => BlockKind::BulletedList { collapsed: false },
                Some("numberedList") => BlockKind::NumberedList { collapsed: false },
                Some("todoList") => BlockKind::TodoList {
                    checked: false,
                    collapsed: false,
                },
                Some("quote") => BlockKind::Quote,
                _ => BlockKind::Paragraph,
            };
            engine.dispatch(RpcRequest::InsertBlock {
                workspace_id,
                doc_id,
                parent_id,
                after_block_id,
                kind: Box::new(kind),
                content: vec![RichTextSpan::plain(text)],
            })
        }
        "run_agent_action" => {
            let workspace_id = req_str(&args, "workspaceId")?.to_owned();
            let doc_id = opt_str(&args, "docId");
            let prompt = req_str(&args, "prompt")?.to_owned();
            let action_hint: Option<AgentActionHint> = match args.get("actionHint") {
                Some(v) if !v.is_null() => Some(
                    serde_json::from_value(v.clone())
                        .map_err(|e| (ERR_INVALID_PARAMS, format!("invalid actionHint: {e}")))?,
                ),
                _ => None,
            };
            let confirmed = args.get("confirmed").and_then(Value::as_bool);
            engine.dispatch(RpcRequest::RunAgentAction {
                workspace_id,
                doc_id,
                prompt,
                action_hint,
                confirmed,
            })
        }
        "query_database" => {
            let workspace_id = req_str(&args, "workspaceId")?.to_owned();
            let database_id = req_str(&args, "databaseId")?.to_owned();
            let view_id = match opt_str(&args, "viewId") {
                Some(vid) => vid,
                None => match engine.dispatch(RpcRequest::GetDatabase {
                    workspace_id: workspace_id.clone(),
                    database_id: database_id.clone(),
                }) {
                    RpcResponse::Ok {
                        data: RpcData::Database(db),
                    } => db.active_view_id,
                    other => return Ok(rpc_to_tool_result(other)),
                },
            };
            engine.dispatch(RpcRequest::QueryDatabaseView {
                workspace_id,
                database_id,
                view_id,
            })
        }
        "get_link_graph" => {
            let workspace_id = req_str(&args, "workspaceId")?.to_owned();
            engine.dispatch(RpcRequest::GetLinkGraph { workspace_id })
        }
        "export_markdown" => {
            let workspace_id = req_str(&args, "workspaceId")?.to_owned();
            let doc_id = req_str(&args, "docId")?.to_owned();
            engine.dispatch(RpcRequest::ExportDoc {
                workspace_id,
                doc_id,
                format: ExportFormat::Markdown,
            })
        }
        other => {
            return Err((ERR_INVALID_PARAMS, format!("unknown MCP tool '{other}'")));
        }
    };

    Ok(rpc_to_tool_result(resp))
}

fn handle_resources_list(engine: &Engine) -> Result<Value, (i32, String)> {
    let workspaces = match engine.dispatch(RpcRequest::ListWorkspaces) {
        RpcResponse::Ok {
            data: RpcData::Workspaces(ws),
        } => ws,
        _ => return Ok(json!({ "resources": [] })),
    };

    let mut resources = Vec::new();
    for ws in workspaces {
        if let RpcResponse::Ok {
            data: RpcData::Docs(docs),
        } = engine.dispatch(RpcRequest::ListDocs {
            workspace_id: ws.id.clone(),
            include_trashed: false,
            folder_id: None,
            tag_id: None,
            templates_only: false,
            journals_only: false,
        }) {
            for doc in docs {
                resources.push(json!({
                    "uri": format!("looseleaf://{}/{}", ws.id, doc.id),
                    "name": doc.title,
                    "description": doc.excerpt,
                    "mimeType": "text/markdown"
                }));
            }
        }
    }

    Ok(json!({ "resources": resources }))
}

fn handle_resources_read(engine: &Engine, params: &Value) -> Result<Value, (i32, String)> {
    let uri = params
        .get("uri")
        .and_then(Value::as_str)
        .ok_or_else(|| (ERR_INVALID_PARAMS, "missing resource 'uri'".to_owned()))?;
    let stripped = uri
        .strip_prefix("looseleaf://")
        .ok_or_else(|| (ERR_INVALID_PARAMS, format!("invalid resource URI '{uri}'")))?;
    let Some((workspace_id, doc_id)) = stripped.split_once('/') else {
        return Err((
            ERR_INVALID_PARAMS,
            format!("resource URI must be looseleaf://<workspaceId>/<docId>, got '{uri}'"),
        ));
    };

    match engine.dispatch(RpcRequest::ExportDoc {
        workspace_id: workspace_id.to_owned(),
        doc_id: doc_id.to_owned(),
        format: ExportFormat::Markdown,
    }) {
        RpcResponse::Ok {
            data: RpcData::ExportedFile(file),
        } => Ok(json!({
            "contents": [
                {
                    "uri": uri,
                    "mimeType": "text/markdown",
                    "text": file.content_utf8.unwrap_or_default()
                }
            ]
        })),
        RpcResponse::Error { message, .. } => Err((ERR_INVALID_PARAMS, message)),
        _ => Err((ERR_INVALID_PARAMS, "failed to export resource".to_owned())),
    }
}

/// JSON Schema descriptors for all 10 Looseleaf MCP tools.
#[must_use]
pub fn list_tools_schema() -> Vec<Value> {
    vec![
        json!({
            "name": "list_workspaces",
            "description": "List all local Looseleaf AFFiNE workspaces.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false }
        }),
        json!({
            "name": "search_hybrid",
            "description": "Run 3-signal Hybrid GraphRAG search (FTS5 BM25 + 256-d INT8 vector KNN + 1-hop LinkGraph boost).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspaceId": { "type": "string" },
                    "query": { "type": "string" },
                    "scopeDocId": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 32 }
                },
                "required": ["workspaceId", "query"]
            }
        }),
        json!({
            "name": "ask_workspace_rag",
            "description": "Ask a grounded question over the workspace and receive citations [1], [2].",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspaceId": { "type": "string" },
                    "query": { "type": "string" },
                    "scopeDocId": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 32 }
                },
                "required": ["workspaceId", "query"]
            }
        }),
        json!({
            "name": "get_doc",
            "description": "Load a full Looseleaf document (blocks, canvas elements, comments, metadata).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspaceId": { "type": "string" },
                    "docId": { "type": "string" }
                },
                "required": ["workspaceId", "docId"]
            }
        }),
        json!({
            "name": "create_doc",
            "description": "Create a new Page or Edgeless document inside a workspace.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspaceId": { "type": "string" },
                    "title": { "type": "string" },
                    "mode": { "type": "string", "enum": ["page", "edgeless"] },
                    "tags": { "type": "array", "items": { "type": "string" } }
                },
                "required": ["workspaceId"]
            }
        }),
        json!({
            "name": "add_block",
            "description": "Insert a text block (paragraph, heading, list, todo, quote) into a document.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspaceId": { "type": "string" },
                    "docId": { "type": "string" },
                    "kind": { "type": "string", "enum": ["paragraph", "heading1", "heading2", "heading3", "bulletedList", "numberedList", "todoList", "quote"] },
                    "text": { "type": "string" },
                    "parentId": { "type": "string" },
                    "afterBlockId": { "type": "string" }
                },
                "required": ["workspaceId", "docId", "text"]
            }
        }),
        json!({
            "name": "run_agent_action",
            "description": "Run an undoable workspace agent action (mindmap, slides, kanban, frames, smart collection, auto-tag & link, verify database, margin review).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspaceId": { "type": "string" },
                    "docId": { "type": "string" },
                    "prompt": { "type": "string" },
                    "actionHint": { "type": "string" },
                    "confirmed": { "type": "boolean" }
                },
                "required": ["workspaceId", "prompt"]
            }
        }),
        json!({
            "name": "query_database",
            "description": "Query a structured inline database view (defaults to its active view).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspaceId": { "type": "string" },
                    "databaseId": { "type": "string" },
                    "viewId": { "type": "string" }
                },
                "required": ["workspaceId", "databaseId"]
            }
        }),
        json!({
            "name": "get_link_graph",
            "description": "Retrieve the workspace bidirectional document link graph.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspaceId": { "type": "string" }
                },
                "required": ["workspaceId"]
            }
        }),
        json!({
            "name": "export_markdown",
            "description": "Export a document as clean portable Markdown.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "workspaceId": { "type": "string" },
                    "docId": { "type": "string" }
                },
                "required": ["workspaceId", "docId"]
            }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mcp_handshake_tools_list_and_grounded_rag_calls() {
        let engine = Engine::open_in_memory_seeded().expect("seeded engine");

        // initialize
        let init_resp = handle_jsonrpc_message(
            &engine,
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
        )
        .expect("init response");
        assert_eq!(init_resp["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);

        // notification emits nothing
        assert!(
            handle_jsonrpc_message(
                &engine,
                r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
            )
            .is_none()
        );

        // ping
        let ping = handle_jsonrpc_message(&engine, r#"{"jsonrpc":"2.0","id":2,"method":"ping"}"#)
            .expect("ping");
        assert_eq!(ping["id"], 2);

        // tools/list contains all 10 required tools
        let tools_resp =
            handle_jsonrpc_message(&engine, r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#)
                .expect("tools/list");
        let tools = tools_resp["result"]["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), 10);

        // list_workspaces
        let ws_resp = handle_jsonrpc_message(
            &engine,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"list_workspaces","arguments":{}}}"#,
        )
        .expect("list_workspaces");
        let ws_text = ws_resp["result"]["content"][0]["text"].as_str().expect("text");
        let ws_val: Value = serde_json::from_str(ws_text).expect("parse ws");
        let ws_id = ws_val["value"][0]["id"].as_str().expect("ws id").to_owned();

        // search_hybrid
        let search_msg = json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "search_hybrid",
                "arguments": { "workspaceId": ws_id, "query": "Looseleaf CRDT architecture", "limit": 5 }
            }
        });
        let search_resp =
            handle_jsonrpc_message(&engine, &search_msg.to_string()).expect("search_hybrid");
        assert_eq!(search_resp["result"]["isError"], false);
        let hits_val: Value =
            serde_json::from_str(search_resp["result"]["content"][0]["text"].as_str().unwrap())
                .expect("parse hits");
        assert!(!hits_val.as_array().unwrap().is_empty());

        // ask_workspace_rag
        let rag_msg = json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "ask_workspace_rag",
                "arguments": { "workspaceId": ws_id, "query": "Looseleaf" }
            }
        });
        let rag_resp =
            handle_jsonrpc_message(&engine, &rag_msg.to_string()).expect("ask_workspace_rag");
        assert_eq!(rag_resp["result"]["isError"], false);
        let rag_val: Value =
            serde_json::from_str(rag_resp["result"]["content"][0]["text"].as_str().unwrap())
                .expect("parse rag");
        assert_eq!(rag_val["value"]["grounded"], true);
        assert!(!rag_val["value"]["citations"].as_array().unwrap().is_empty());

        // resources/list & resources/read
        let res_list = handle_jsonrpc_message(
            &engine,
            r#"{"jsonrpc":"2.0","id":7,"method":"resources/list"}"#,
        )
        .expect("resources/list");
        let uri = res_list["result"]["resources"][0]["uri"]
            .as_str()
            .expect("uri")
            .to_owned();
        let res_read = handle_jsonrpc_message(
            &engine,
            &json!({"jsonrpc":"2.0","id":8,"method":"resources/read","params":{"uri":uri}})
                .to_string(),
        )
        .expect("resources/read");
        assert!(!res_read["result"]["contents"][0]["text"].as_str().unwrap().is_empty());
    }
}
