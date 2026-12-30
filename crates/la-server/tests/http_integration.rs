//! End-to-end HTTP integration tests for `la-server` (Axum 0.8 router, RPC, multipart & raw
//! blob upload/download, static SPA fallback, CLI/env config, and error envelopes).

use std::net::SocketAddr;

use la_engine::Engine;
use la_model::{BlobMeta, RpcData, RpcRequest, RpcResponse};
use la_server::{ServerConfig, build_router};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};

struct RawHttpResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl RawHttpResponse {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

async fn send_http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    extra_headers: &[(&str, &str)],
    body: &[u8],
) -> RawHttpResponse {
    let mut stream = TcpStream::connect(addr).await.expect("connect");
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n");
    for (k, v) in extra_headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    if !body.is_empty() || method == "POST" {
        req.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    req.push_str("\r\n");

    stream.write_all(req.as_bytes()).await.expect("write head");
    if !body.is_empty() {
        stream.write_all(body).await.expect("write body");
    }
    stream.flush().await.expect("flush");

    let mut raw = Vec::new();
    stream.read_to_end(&mut raw).await.expect("read resp");

    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("HTTP header separator");
    let head_str = String::from_utf8_lossy(&raw[..split]);
    let body = raw[split + 4..].to_vec();

    let mut lines = head_str.lines();
    let status_line = lines.next().expect("status line");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .expect("status code")
        .parse()
        .expect("u16 status");

    let mut headers = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }

    RawHttpResponse {
        status,
        headers,
        body,
    }
}

async fn spawn_test_server(engine: Engine, web_dir: Option<std::path::PathBuf>) -> SocketAddr {
    let router = build_router(engine, web_dir);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("local addr");
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    addr
}

#[tokio::test]
async fn health_endpoint_returns_ok_and_health_info() {
    let engine = Engine::open_in_memory_seeded().expect("seeded");
    let addr = spawn_test_server(engine, None).await;

    let res = send_http(addr, "GET", "/api/health", &[], &[]).await;
    assert_eq!(res.status, 200);
    let val: serde_json::Value = serde_json::from_slice(&res.body).expect("json");
    assert_eq!(val["ok"], true);
    assert_eq!(val["engine"], "la-engine");
    assert_eq!(val["localOnly"], true);
    assert_eq!(val["version"], "0.1.0");
}

#[tokio::test]
async fn rpc_endpoint_lists_seeded_workspace_searches_and_handles_invalid_json() {
    let engine = Engine::open_in_memory_seeded().expect("seeded");
    let addr = spawn_test_server(engine, None).await;

    // 1. ListWorkspaces
    let req_bytes = serde_json::to_vec(&RpcRequest::ListWorkspaces).expect("ser");
    let res = send_http(
        addr,
        "POST",
        "/api/rpc",
        &[("Content-Type", "application/json")],
        &req_bytes,
    )
    .await;
    assert_eq!(res.status, 200);
    let rpc_res: RpcResponse = serde_json::from_slice(&res.body).expect("rpc resp");
    let RpcResponse::Ok {
        data: RpcData::Workspaces(workspaces),
    } = rpc_res
    else {
        panic!("expected Workspaces");
    };
    assert_eq!(workspaces.len(), 1);
    assert_eq!(workspaces[0].meta.name, "My Looseleaf Studio");
    let ws_id = workspaces[0].id.clone();

    // 2. Search FTS5 over HTTP
    let search_req = serde_json::to_vec(&RpcRequest::Search {
        workspace_id: ws_id,
        query: la_model::SearchQuery {
            query: "Looseleaf".to_owned(),
            ..Default::default()
        },
    })
    .expect("ser");
    let search_res = send_http(
        addr,
        "POST",
        "/api/rpc",
        &[("Content-Type", "application/json")],
        &search_req,
    )
    .await;
    assert_eq!(search_res.status, 200);
    let RpcResponse::Ok {
        data: RpcData::SearchHits(hits),
    } = serde_json::from_slice(&search_res.body).expect("hits")
    else {
        panic!("expected SearchHits");
    };
    assert!(!hits.is_empty());

    // 3. Malformed JSON returns 400 with structured RpcResponse::Error
    let bad = send_http(
        addr,
        "POST",
        "/api/rpc",
        &[("Content-Type", "application/json")],
        b"{invalid json",
    )
    .await;
    assert_eq!(bad.status, 400);
    let bad_resp: RpcResponse = serde_json::from_slice(&bad.body).expect("err json");
    assert!(matches!(
        bad_resp,
        RpcResponse::Error {
            code: la_model::ErrorCode::InvalidRequest,
            ..
        }
    ));
}

#[tokio::test]
async fn blobs_multipart_and_raw_upload_and_both_download_routes_work() {
    let engine = Engine::open_in_memory_seeded().expect("seeded");
    let RpcResponse::Ok {
        data: RpcData::Workspaces(workspaces),
    } = engine.dispatch(RpcRequest::ListWorkspaces)
    else {
        panic!("expected workspaces");
    };
    let ws_id = workspaces[0].id.clone();
    let addr = spawn_test_server(engine, None).await;

    // 1. Multipart upload to POST /blobs (exact match for apps/web/src/api/client.ts)
    let boundary = "----LooseleafBoundary1234";
    let file_bytes = b"PNG-BINARY-TEST-CONTENT";
    let mut mp_body = Vec::new();
    mp_body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"workspaceId\"\r\n\r\n{ws_id}\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"sketch.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    mp_body.extend_from_slice(file_bytes);
    mp_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let mp_ct = format!("multipart/form-data; boundary={boundary}");
    let up1 = send_http(addr, "POST", "/blobs", &[("Content-Type", &mp_ct)], &mp_body).await;
    assert_eq!(up1.status, 200);
    let meta1: BlobMeta = serde_json::from_slice(&up1.body).expect("BlobMeta");
    assert_eq!(meta1.filename, "sketch.png");
    assert_eq!(meta1.mime, "image/png");
    assert_eq!(meta1.size_bytes, file_bytes.len() as u64);

    // 2. Download via GET /blobs/{hash} AND GET /api/blobs/{hash}
    for route in [
        format!("/blobs/{}?workspaceId={ws_id}", meta1.hash),
        format!("/api/blobs/{}", meta1.hash),
    ] {
        let dl = send_http(addr, "GET", &route, &[], &[]).await;
        assert_eq!(dl.status, 200);
        assert_eq!(dl.body, file_bytes);
        assert_eq!(dl.header("content-type"), Some("image/png"));
        assert_eq!(
            dl.header("cache-control"),
            Some("public, max-age=31536000, immutable")
        );
        assert_eq!(dl.header("x-workspace-id"), Some(ws_id.as_str()));
        assert_eq!(dl.header("x-filename"), Some("sketch.png"));
    }

    // 3. Raw binary upload to POST /api/blobs
    let raw_bytes = b"hello raw svg blob";
    let up2 = send_http(
        addr,
        "POST",
        "/api/blobs",
        &[
            ("Content-Type", "image/svg+xml"),
            ("X-Workspace-Id", &ws_id),
            ("X-Filename", "diagram.svg"),
        ],
        raw_bytes,
    )
    .await;
    assert_eq!(up2.status, 200);
    let meta2: BlobMeta = serde_json::from_slice(&up2.body).expect("BlobMeta 2");
    assert_eq!(meta2.filename, "diagram.svg");
    assert_eq!(meta2.mime, "image/svg+xml");

    // 4. Missing & invalid hash error responses
    let missing = send_http(
        addr,
        "GET",
        "/blobs/0000000000000000000000000000000000000000000000000000000000000000",
        &[],
        &[],
    )
    .await;
    assert_eq!(missing.status, 404);

    let bad_hash = send_http(addr, "GET", "/blobs/not-a-valid-sha256", &[], &[]).await;
    assert_eq!(bad_hash.status, 400);
}

#[tokio::test]
async fn static_web_dir_serves_assets_and_spa_fallback_but_keeps_api_404_json() {
    let web_dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(
        web_dir.path().join("index.html"),
        "<!doctype html><html><body>Looseleaf SPA</body></html>",
    )
    .expect("write index");
    std::fs::create_dir_all(web_dir.path().join("assets")).expect("mkdir assets");
    std::fs::write(web_dir.path().join("assets/app.js"), "console.log('ok');").expect("write js");

    let engine = Engine::open_in_memory().expect("open");
    let addr = spawn_test_server(engine, Some(web_dir.path().to_path_buf())).await;

    // Root serves index.html
    let root = send_http(addr, "GET", "/", &[], &[]).await;
    assert_eq!(root.status, 200);
    assert!(String::from_utf8_lossy(&root.body).contains("Looseleaf SPA"));

    // Static asset served verbatim
    let js = send_http(addr, "GET", "/assets/app.js", &[], &[]).await;
    assert_eq!(js.status, 200);
    assert_eq!(js.body, b"console.log('ok');");

    // Deep SPA client-side route falls back to index.html
    let spa = send_http(addr, "GET", "/workspace/123/doc/456", &[], &[]).await;
    assert_eq!(spa.status, 200);
    assert!(String::from_utf8_lossy(&spa.body).contains("Looseleaf SPA"));

    // Unknown /api/* route returns 404 JSON, NOT index.html
    let api_404 = send_http(addr, "GET", "/api/nonexistent", &[], &[]).await;
    assert_eq!(api_404.status, 404);
    let val: serde_json::Value = serde_json::from_slice(&api_404.body).expect("json 404");
    assert_eq!(val["status"], "error");
    assert_eq!(val["code"], "notFound");
}

#[test]
fn server_config_parses_cli_flags_cleanly() {
    let cfg = ServerConfig::from_env_and_args([
        "--host",
        "127.0.0.1",
        "--port=5123",
        "--data-dir",
        "/tmp/la-test-data",
        "--web-dir=/tmp/la-web",
    ])
    .expect("parse cfg");
    assert_eq!(cfg.host, "127.0.0.1");
    assert_eq!(cfg.port, 5123);
    assert_eq!(cfg.bind_addr(), "127.0.0.1:5123");
    assert_eq!(cfg.data_dir, std::path::PathBuf::from("/tmp/la-test-data"));
    assert_eq!(cfg.web_dir, Some(std::path::PathBuf::from("/tmp/la-web")));

    assert!(ServerConfig::from_env_and_args(["--unknown-flag"]).is_err());
    assert!(ServerConfig::from_env_and_args(["--port", "abc"]).is_err());
}
