//! Localhost-only Axum 0.8 HTTP/RPC server exposing `la-engine` and static web assets.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;

use anyhow::{Context as _, bail};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, FromRequest, Multipart, Path, Query, Request, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, ETAG, HeaderName, HeaderValue};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use la_engine::Engine;
use la_model::{ErrorCode, RpcRequest, RpcResponse};
use serde::Serialize;
use tower_http::cors::{Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;

pub use la_engine;
pub use la_model;

/// Default localhost host for the local development and preview server.
pub const DEFAULT_HOST: &str = "127.0.0.1";

/// Default TCP port for the local development and preview server.
pub const DEFAULT_PORT: u16 = 4177;

/// Default localhost bind address for the local development and preview server.
pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:4177";

/// Default data directory when neither `--data-dir` nor `LA_DATA_DIR` is supplied.
pub const DEFAULT_DATA_DIR: &str = "./.la-data";

/// Crate identifier constant.
pub const CRATE_NAME: &str = "la-server";

/// Maximum accepted HTTP request body size (64 MiB) for blobs and workspace ZIP archives.
const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;

/// Runtime configuration parsed from CLI flags and environment variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub data_dir: PathBuf,
    pub web_dir: Option<PathBuf>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: DEFAULT_HOST.to_owned(),
            port: DEFAULT_PORT,
            data_dir: PathBuf::from(DEFAULT_DATA_DIR),
            web_dir: None,
        }
    }
}

impl ServerConfig {
    /// Parse server configuration from process environment (`LA_HOST`, `LA_PORT`, `LA_DATA_DIR`,
    /// `LA_WEB_DIR`) overridden by CLI flags (`--host`, `--port`, `--data-dir`, `--web-dir`).
    pub fn from_env_and_args<I, S>(args: I) -> anyhow::Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut cfg = Self::default();

        if let Ok(host) = std::env::var("LA_HOST")
            && !host.trim().is_empty()
        {
            cfg.host = host;
        }
        if let Ok(port_str) = std::env::var("LA_PORT")
            && !port_str.trim().is_empty()
        {
            cfg.port = port_str
                .trim()
                .parse::<u16>()
                .with_context(|| format!("invalid LA_PORT '{port_str}'"))?;
        }
        if let Ok(data_dir) = std::env::var("LA_DATA_DIR")
            && !data_dir.trim().is_empty()
        {
            cfg.data_dir = PathBuf::from(data_dir);
        }
        if let Ok(web_dir) = std::env::var("LA_WEB_DIR")
            && !web_dir.trim().is_empty()
        {
            cfg.web_dir = Some(PathBuf::from(web_dir));
        }

        let mut iter = args.into_iter().map(|s| s.as_ref().to_owned()).peekable();
        while let Some(arg) = iter.next() {
            if let Some(val) = arg.strip_prefix("--port=") {
                cfg.port = val
                    .parse::<u16>()
                    .with_context(|| format!("invalid --port '{val}'"))?;
            } else if arg == "--port" {
                let val = iter
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing value for --port"))?;
                cfg.port = val
                    .parse::<u16>()
                    .with_context(|| format!("invalid --port '{val}'"))?;
            } else if let Some(val) = arg.strip_prefix("--host=") {
                cfg.host = val.to_owned();
            } else if arg == "--host" {
                cfg.host = iter
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing value for --host"))?;
            } else if let Some(val) = arg.strip_prefix("--data-dir=") {
                cfg.data_dir = PathBuf::from(val);
            } else if arg == "--data-dir" {
                let val = iter
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing value for --data-dir"))?;
                cfg.data_dir = PathBuf::from(val);
            } else if let Some(val) = arg.strip_prefix("--web-dir=") {
                cfg.web_dir = Some(PathBuf::from(val));
            } else if arg == "--web-dir" {
                let val = iter
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("missing value for --web-dir"))?;
                cfg.web_dir = Some(PathBuf::from(val));
            } else {
                bail!("unrecognized argument: '{arg}'");
            }
        }

        Ok(cfg)
    }

    /// Format the `host:port` socket bind address.
    #[must_use]
    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HttpHealthResponse {
    ok: bool,
    version: String,
    engine: String,
    local_only: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct HttpErrorBody {
    status: &'static str,
    code: ErrorCode,
    message: String,
}

fn json_error(status: StatusCode, code: ErrorCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(HttpErrorBody {
            status: "error",
            code,
            message: message.into(),
        }),
    )
        .into_response()
}

fn sanitize_header_value(raw: &str) -> String {
    raw.chars()
        .filter(|&c| c != '\r' && c != '\n' && c != '\0' && (c.is_ascii_graphic() || c == ' '))
        .collect()
}

async fn handle_health(State(engine): State<Engine>) -> Json<HttpHealthResponse> {
    let info = engine.health();
    Json(HttpHealthResponse {
        ok: true,
        version: info.version,
        engine: info.engine,
        local_only: info.local_only,
    })
}

async fn handle_rpc(State(engine): State<Engine>, body: Bytes) -> Response {
    let req: RpcRequest = match serde_json::from_slice(&body) {
        Ok(req) => req,
        Err(err) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(RpcResponse::err(
                    ErrorCode::InvalidRequest,
                    format!("invalid RPC request JSON: {err}"),
                )),
            )
                .into_response();
        }
    };

    let response = tokio::task::spawn_blocking(move || engine.dispatch(req))
        .await
        .unwrap_or_else(|err| {
            RpcResponse::err(
                ErrorCode::InternalError,
                format!("RPC worker task failed: {err}"),
            )
        });

    (StatusCode::OK, Json(response)).into_response()
}

async fn handle_upload_blob(
    State(engine): State<Engine>,
    Query(query): Query<HashMap<String, String>>,
    request: Request,
) -> Response {
    let content_type = request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();

    let (workspace_id, filename, mime, bytes) =
        if content_type.to_ascii_lowercase().starts_with("multipart/form-data") {
            let mut multipart = match Multipart::from_request(request, &()).await {
                Ok(mp) => mp,
                Err(err) => {
                    return json_error(
                        StatusCode::BAD_REQUEST,
                        ErrorCode::InvalidRequest,
                        format!("invalid multipart payload: {err}"),
                    );
                }
            };

            let mut ws_id = query.get("workspaceId").cloned();
            let mut fname: Option<String> = None;
            let mut file_mime: Option<String> = None;
            let mut file_bytes: Option<Vec<u8>> = None;

            loop {
                let next_field = match multipart.next_field().await {
                    Ok(f) => f,
                    Err(err) => {
                        return json_error(
                            StatusCode::BAD_REQUEST,
                            ErrorCode::InvalidRequest,
                            format!("failed to read multipart field: {err}"),
                        );
                    }
                };
                let Some(field) = next_field else {
                    break;
                };
                let field_name = field.name().unwrap_or("").to_owned();
                match field_name.as_str() {
                    "workspaceId" | "workspace_id" => match field.text().await {
                        Ok(val) => ws_id = Some(val),
                        Err(err) => {
                            return json_error(
                                StatusCode::BAD_REQUEST,
                                ErrorCode::InvalidRequest,
                                format!("invalid workspaceId field: {err}"),
                            );
                        }
                    },
                    "filename" => {
                        if let Ok(val) = field.text().await
                            && !val.trim().is_empty()
                        {
                            fname = Some(val);
                        }
                    }
                    "mime" => {
                        if let Ok(val) = field.text().await
                            && !val.trim().is_empty()
                        {
                            file_mime = Some(val);
                        }
                    }
                    "file" => {
                        if fname.is_none() {
                            fname = field.file_name().map(str::to_owned);
                        }
                        if file_mime.is_none() {
                            file_mime = field.content_type().map(str::to_owned);
                        }
                        match field.bytes().await {
                            Ok(b) => file_bytes = Some(b.to_vec()),
                            Err(err) => {
                                return json_error(
                                    StatusCode::BAD_REQUEST,
                                    ErrorCode::IoError,
                                    format!("failed to read uploaded file bytes: {err}"),
                                );
                            }
                        }
                    }
                    _ => {
                        let _ = field.bytes().await;
                    }
                }
            }

            let Some(ws_id) = ws_id.filter(|s| !s.trim().is_empty()) else {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    ErrorCode::ValidationFailed,
                    "missing required multipart field 'workspaceId'",
                );
            };
            let Some(bytes) = file_bytes else {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    ErrorCode::ValidationFailed,
                    "missing required multipart field 'file'",
                );
            };
            (
                ws_id,
                fname.unwrap_or_else(|| "blob".to_owned()),
                file_mime.unwrap_or_else(|| "application/octet-stream".to_owned()),
                bytes,
            )
        } else {
            let headers = request.headers().clone();
            let ws_id = headers
                .get("x-workspace-id")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
                .or_else(|| query.get("workspaceId").cloned())
                .filter(|s| !s.trim().is_empty());

            let Some(ws_id) = ws_id else {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    ErrorCode::ValidationFailed,
                    "missing required 'X-Workspace-Id' header or 'workspaceId' query parameter",
                );
            };

            let fname = headers
                .get("x-filename")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned)
                .or_else(|| query.get("filename").cloned())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "blob".to_owned());

            let mime = if content_type.trim().is_empty() {
                "application/octet-stream".to_owned()
            } else {
                content_type
            };

            let raw = match axum::body::to_bytes(request.into_body(), MAX_BODY_BYTES).await {
                Ok(b) => b.to_vec(),
                Err(err) => {
                    return json_error(
                        StatusCode::BAD_REQUEST,
                        ErrorCode::IoError,
                        format!("failed to read raw blob body: {err}"),
                    );
                }
            };
            (ws_id, fname, mime, raw)
        };

    let result = tokio::task::spawn_blocking(move || {
        engine.upload_blob(&workspace_id, &filename, &mime, &bytes)
    })
    .await;

    match result {
        Ok(Ok(meta)) => (StatusCode::OK, Json(meta)).into_response(),
        Ok(Err(err)) => {
            let msg = err.to_string();
            let (status, code) = if msg.contains("not found") {
                (StatusCode::NOT_FOUND, ErrorCode::NotFound)
            } else {
                (StatusCode::BAD_REQUEST, ErrorCode::IoError)
            };
            json_error(status, code, msg)
        }
        Err(err) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::InternalError,
            format!("blob upload task failed: {err}"),
        ),
    }
}

async fn handle_get_blob(
    State(engine): State<Engine>,
    Path(hash): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let workspace_id = query
        .get("workspaceId")
        .cloned()
        .filter(|s| !s.trim().is_empty());

    let result = tokio::task::spawn_blocking(move || {
        if let Some(ws_id) = workspace_id {
            engine
                .get_blob_for_workspace(&ws_id, &hash)
                .or_else(|_| engine.get_blob(&hash))
        } else {
            engine.get_blob(&hash)
        }
    })
    .await;

    match result {
        Ok(Ok((meta, bytes))) => {
            let mut headers = HeaderMap::new();
            let mime_val = HeaderValue::from_str(&meta.mime)
                .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
            headers.insert(CONTENT_TYPE, mime_val);
            headers.insert(
                CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
            if let Ok(etag) = HeaderValue::from_str(&format!("\"{}\"", meta.hash)) {
                headers.insert(ETAG, etag);
            }
            if let Ok(ws_hdr) = HeaderValue::from_str(&sanitize_header_value(&meta.workspace_id)) {
                headers.insert(HeaderName::from_static("x-workspace-id"), ws_hdr);
            }
            if let Ok(fn_hdr) = HeaderValue::from_str(&sanitize_header_value(&meta.filename)) {
                headers.insert(HeaderName::from_static("x-filename"), fn_hdr);
            }
            (StatusCode::OK, headers, bytes).into_response()
        }
        Ok(Err(err)) => {
            let msg = err.to_string();
            let (status, code) = if msg.contains("invalid blob hash") {
                (StatusCode::BAD_REQUEST, ErrorCode::ValidationFailed)
            } else {
                (StatusCode::NOT_FOUND, ErrorCode::NotFound)
            };
            json_error(status, code, msg)
        }
        Err(err) => json_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            ErrorCode::InternalError,
            format!("blob fetch task failed: {err}"),
        ),
    }
}

async fn handle_api_not_found() -> Response {
    json_error(
        StatusCode::NOT_FOUND,
        ErrorCode::NotFound,
        "API endpoint not found",
    )
}

/// Construct the Axum 0.8 [`Router`] exposing all Looseleaf AFFiNE HTTP endpoints and optional
/// static frontend serving with SPA `index.html` fallback.
pub fn build_router(engine: Engine, web_dir: Option<PathBuf>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([Method::GET, Method::POST, Method::OPTIONS])
        .allow_headers(Any)
        .expose_headers([
            HeaderName::from_static("x-workspace-id"),
            HeaderName::from_static("x-filename"),
            ETAG,
        ]);

    let mut router = Router::new()
        .route("/api/health", get(handle_health))
        .route("/api/rpc", post(handle_rpc))
        .route("/api/blobs", post(handle_upload_blob))
        .route("/api/blobs/{hash}", get(handle_get_blob))
        .route("/blobs", post(handle_upload_blob))
        .route("/blobs/{hash}", get(handle_get_blob))
        .route("/api/{*rest}", get(handle_api_not_found).post(handle_api_not_found))
        .with_state(engine)
        .layer(DefaultBodyLimit::max(MAX_BODY_BYTES))
        .layer(cors)
        .layer(TraceLayer::new_for_http());

    if let Some(dir) = web_dir {
        let index_file = dir.join("index.html");
        let spa_service = ServeDir::new(dir).fallback(ServeFile::new(index_file));
        router = router.fallback_service(spa_service);
    }

    router
}

/// Open [`Engine`] for `config.data_dir` and serve HTTP until Ctrl-C / SIGTERM.
pub async fn serve(config: ServerConfig) -> anyhow::Result<()> {
    let engine = Engine::open(&config.data_dir)
        .with_context(|| format!("failed to open engine at {}", config.data_dir.display()))?;
    let router = build_router(engine, config.web_dir.clone());
    let addr_str = config.bind_addr();
    let listener = tokio::net::TcpListener::bind(&addr_str)
        .await
        .with_context(|| format!("failed to bind {addr_str}"))?;
    let local_addr: SocketAddr = listener.local_addr()?;

    tracing::info!(
        addr = %local_addr,
        data_dir = %config.data_dir.display(),
        web_dir = ?config.web_dir,
        "Looseleaf AFFiNE local server listening"
    );

    axum::serve(listener, router)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("HTTP server exited with error")?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("shutting down la-server gracefully");
}
