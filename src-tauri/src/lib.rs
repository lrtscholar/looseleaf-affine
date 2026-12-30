//! Looseleaf AFFiNE Tauri v2 desktop and mobile shell.
//!
//! Embeds the local-first `la_engine::Engine` directly inside the native process
//! and exposes the exact IPC command contract consumed by `apps/web/src/api/client.ts`:
//!
//! - `la_rpc({ request }) -> RpcResponse`
//! - `la_upload_blob({ workspaceId, filename, mime, dataBase64 }) -> BlobMeta`
//! - `la_get_blob_base64({ workspaceId, hash }) -> BlobData`
//! - `la_health() -> TauriHealth`

#[cfg(desktop)]
pub mod menu;

use anyhow::Context;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use la_engine::Engine;
use la_model::{BlobData, BlobMeta, ErrorCode, RpcRequest, RpcResponse};
use serde::Serialize;
use tauri::{Manager, State};

/// Runtime health metadata returned by the `la_health` Tauri IPC command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TauriHealth {
    pub ok: bool,
    pub version: String,
    pub engine: &'static str,
    pub runtime: &'static str,
    pub local_only: bool,
}

impl TauriHealth {
    /// Construct the default local-only Tauri shell health payload.
    #[must_use]
    pub fn current() -> Self {
        Self {
            ok: true,
            version: env!("CARGO_PKG_VERSION").to_string(),
            engine: "la-engine",
            runtime: "tauri",
            local_only: true,
        }
    }
}

/// Dispatch any typed `la_model::RpcRequest` through the embedded local `Engine`.
///
/// Matches `invoke<RpcResponse>("la_rpc", { request })` in `apps/web/src/api/client.ts`.
#[tauri::command]
async fn la_rpc(engine: State<'_, Engine>, request: RpcRequest) -> Result<RpcResponse, String> {
    let engine = engine.inner().clone();
    let response = match tauri::async_runtime::spawn_blocking(move || engine.dispatch(request)).await
    {
        Ok(response) => response,
        Err(err) => {
            tracing::error!(error = %err, "la_rpc worker task panicked or was cancelled");
            RpcResponse::err(
                ErrorCode::InternalError,
                format!("local engine worker task failed: {err}"),
            )
        }
    };
    Ok(response)
}

/// Decode a base64 binary payload and store it in the local SHA-256 content-addressed blob store.
///
/// Matches `invoke<BlobMeta>("la_upload_blob", { workspaceId, filename, mime, dataBase64 })`
/// in `apps/web/src/api/client.ts`.
#[tauri::command]
async fn la_upload_blob(
    engine: State<'_, Engine>,
    workspace_id: String,
    filename: String,
    mime: String,
    data_base64: String,
) -> Result<BlobMeta, String> {
    let bytes = decode_blob_base64(&data_base64)?;
    let engine = engine.inner().clone();

    tauri::async_runtime::spawn_blocking(move || {
        engine
            .upload_blob(&workspace_id, &filename, &mime, &bytes)
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| format!("local engine blob upload task failed: {err}"))?
}

/// Read a content-addressed binary blob and return its metadata + base64 payload.
///
/// Matches `invoke<BlobData>("la_get_blob_base64", { workspaceId, hash })`
/// in `apps/web/src/api/client.ts`.
#[tauri::command]
async fn la_get_blob_base64(
    engine: State<'_, Engine>,
    workspace_id: Option<String>,
    hash: String,
) -> Result<BlobData, String> {
    let engine = engine.inner().clone();

    tauri::async_runtime::spawn_blocking(move || {
        let (meta, bytes) = match workspace_id.as_deref().filter(|ws| !ws.trim().is_empty()) {
            Some(ws) => engine
                .get_blob_for_workspace(ws, &hash)
                .or_else(|_| engine.get_blob(&hash)),
            None => engine.get_blob(&hash),
        }
        .map_err(|err| err.to_string())?;
        Ok(encode_blob_data(meta, &bytes))
    })
    .await
    .map_err(|err| format!("local engine blob read task failed: {err}"))?
}

/// Report native shell and embedded engine liveness.
#[tauri::command]
fn la_health(engine: State<'_, Engine>) -> TauriHealth {
    let _ = engine;
    TauriHealth::current()
}

fn decode_blob_base64(data_base64: &str) -> Result<Vec<u8>, String> {
    BASE64_STANDARD
        .decode(data_base64.trim())
        .map_err(|err| format!("invalid base64 blob payload: {err}"))
}

fn encode_blob_data(meta: BlobMeta, bytes: &[u8]) -> BlobData {
    BlobData {
        meta,
        data_base64: BASE64_STANDARD.encode(bytes),
    }
}

/// Boot the Looseleaf AFFiNE Tauri v2 runtime (desktop and mobile entry point).
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .context("failed to resolve platform app data directory")?;
            std::fs::create_dir_all(&data_dir).with_context(|| {
                format!(
                    "failed to create local app data directory at {}",
                    data_dir.display()
                )
            })?;

            let engine = Engine::open(&data_dir).with_context(|| {
                format!(
                    "failed to open local Looseleaf engine at {}",
                    data_dir.display()
                )
            })?;
            app.manage(engine);

            tracing::info!(
                data_dir = %data_dir.display(),
                "Looseleaf AFFiNE local engine ready"
            );

            #[cfg(desktop)]
            {
                let app_menu = menu::build_app_menu(app.handle())?;
                app.set_menu(app_menu)?;
            }

            Ok(())
        });

    #[cfg(desktop)]
    let builder = builder.on_menu_event(|app, event| {
        menu::handle_menu_event(app, event);
    });

    builder
        .invoke_handler(tauri::generate_handler![
            la_rpc,
            la_upload_blob,
            la_get_blob_base64,
            la_health,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Looseleaf AFFiNE");
}

#[cfg(test)]
mod tests {
    use super::*;
    use la_model::RpcData;

    #[test]
    fn health_payload_matches_wire_contract() {
        let health = TauriHealth::current();
        let json = serde_json::to_value(&health).unwrap();
        assert_eq!(json["ok"], serde_json::json!(true));
        assert_eq!(json["version"], serde_json::json!(env!("CARGO_PKG_VERSION")));
        assert_eq!(json["engine"], serde_json::json!("la-engine"));
        assert_eq!(json["runtime"], serde_json::json!("tauri"));
        assert_eq!(json["localOnly"], serde_json::json!(true));
    }

    #[test]
    fn blob_base64_helpers_round_trip() {
        let raw = b"looseleaf stationery ink bytes \x00\xff";
        let encoded = BASE64_STANDARD.encode(raw);
        let decoded = decode_blob_base64(&format!("  {encoded}\n")).unwrap();
        assert_eq!(decoded, raw);

        let err = decode_blob_base64("!!!not-valid-base64!!!").unwrap_err();
        assert!(err.contains("invalid base64 blob payload"));
    }

    #[test]
    fn embedded_engine_rpc_and_blob_wire_shapes_round_trip() {
        let engine = Engine::open_in_memory_seeded().unwrap();

        let workspaces = match engine.dispatch(RpcRequest::ListWorkspaces) {
            RpcResponse::Ok {
                data: RpcData::Workspaces(ws),
            } => ws,
            other => panic!("expected workspaces, got {other:?}"),
        };
        assert!(!workspaces.is_empty());
        let ws_id = &workspaces[0].id;

        let raw = b"hello from tauri shell";
        let b64 = BASE64_STANDARD.encode(raw);
        let decoded = decode_blob_base64(&b64).unwrap();
        let meta = engine
            .upload_blob(ws_id, "sketch.txt", "text/plain", &decoded)
            .unwrap();
        let (fetched_meta, fetched_bytes) =
            engine.get_blob_for_workspace(ws_id, &meta.hash).unwrap();
        let blob_data = encode_blob_data(fetched_meta, &fetched_bytes);

        let wire = serde_json::to_value(&blob_data).unwrap();
        assert_eq!(wire["dataBase64"], serde_json::json!(b64));
        assert_eq!(wire["meta"]["workspaceId"], serde_json::json!(ws_id));
        assert_eq!(wire["meta"]["filename"], serde_json::json!("sketch.txt"));
        assert_eq!(wire["meta"]["mime"], serde_json::json!("text/plain"));
    }
}
