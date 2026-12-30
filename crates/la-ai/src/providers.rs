//! Pure-Rust `tokio::net::TcpStream` HTTP/1.1 client for localhost AI provider discovery
//! and OpenAI-compatible `/v1/chat/completions` + `/v1/embeddings` endpoints.
//!
//! Zero OpenSSL, zero `reqwest`, zero native TLS crates — builds cleanly everywhere including
//! Android NDK (`aarch64`/`x86_64`), Windows, macOS, and Linux.

use std::time::{Duration, Instant};

use la_model::{AiConfig, AiProviderKind, DetectedProvider};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use url::Url;

use crate::{AiError, AiResult};

/// Default Ollama loopback endpoint.
pub const OLLAMA_ENDPOINT: &str = "http://127.0.0.1:11434";
/// Default LM Studio loopback endpoint.
pub const LM_STUDIO_ENDPOINT: &str = "http://127.0.0.1:1234";
/// Default `llama-server` / `mlx_lm.server` loopback endpoint.
pub const LLAMA_SERVER_ENDPOINT: &str = "http://127.0.0.1:8080";
/// Strict per-provider discovery probe timeout in milliseconds.
pub const PROBE_TIMEOUT_MS: u64 = 400;
/// Built-in offline provider ID.
pub const BUILTIN_PROVIDER_ID: &str = "builtin";
/// Built-in offline model identifier.
pub const BUILTIN_MODEL_NAME: &str = "looseleaf-deterministic-v1";

const CHAT_TIMEOUT_MS: u64 = 15_000;
const EMBED_TIMEOUT_MS: u64 = 5_000;
const MAX_HTTP_BODY_BYTES: usize = 8 * 1024 * 1024;

/// Return the always-available built-in zero-download offline provider descriptor.
#[must_use]
pub fn builtin_provider() -> DetectedProvider {
    DetectedProvider {
        id: BUILTIN_PROVIDER_ID.to_owned(),
        name: "Built-in Offline Engine (Zero Download)".to_owned(),
        kind: AiProviderKind::LocalBuiltin,
        endpoint_url: String::new(),
        available: true,
        models: vec![BUILTIN_MODEL_NAME.to_owned()],
        latency_ms: Some(0),
    }
}

/// Run a `'static + Send` future synchronously without panicking inside an existing Tokio runtime.
pub fn run_async<F, T>(fut: F) -> T
where
    F: std::future::Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    let build_and_run = |f: F| {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_io()
            .enable_time()
            .build()
            .expect("failed to create tokio current-thread runtime");
        rt.block_on(f)
    };

    if tokio::runtime::Handle::try_current().is_ok() {
        std::thread::spawn(move || build_and_run(fut))
            .join()
            .expect("local AI async worker panicked")
    } else {
        build_and_run(fut)
    }
}

/// Discover localhost AI providers in parallel (<=400ms probe timeout each), always appending
/// the built-in zero-download offline engine.
pub async fn discover_local_providers() -> Vec<DetectedProvider> {
    let (ollama, lm_studio, llama_server) = tokio::join!(
        probe_provider(
            "ollama",
            "Ollama",
            OLLAMA_ENDPOINT,
            "/api/tags",
            parse_ollama_models,
            PROBE_TIMEOUT_MS,
        ),
        probe_provider(
            "lmstudio",
            "LM Studio",
            LM_STUDIO_ENDPOINT,
            "/v1/models",
            parse_openai_models,
            PROBE_TIMEOUT_MS,
        ),
        probe_provider(
            "llama-server",
            "llama-server / MLX",
            LLAMA_SERVER_ENDPOINT,
            "/v1/models",
            parse_openai_models,
            PROBE_TIMEOUT_MS,
        ),
    );
    vec![ollama, lm_studio, llama_server, builtin_provider()]
}

/// Synchronous wrapper around [`discover_local_providers`].
#[must_use]
pub fn discover_local_providers_sync() -> Vec<DetectedProvider> {
    run_async(discover_local_providers())
}

/// Pick the active `(provider_id, endpoint_url, model_name)` for the current config and discovery list.
///
/// Returns `None` when the built-in offline deterministic engine should be used.
#[must_use]
pub fn resolve_active_provider(
    config: &AiConfig,
    providers: &[DetectedProvider],
) -> Option<(String, String, String)> {
    match config.provider_kind {
        AiProviderKind::LocalBuiltin => None,
        AiProviderKind::OpenaiCompat => {
            let endpoint = config.endpoint_url.trim();
            if endpoint.is_empty() {
                return None;
            }
            let model = if !config.model_name.trim().is_empty() {
                config.model_name.trim().to_owned()
            } else {
                providers
                    .iter()
                    .find(|p| {
                        p.available
                            && p.kind == AiProviderKind::OpenaiCompat
                            && p.endpoint_url.trim_end_matches('/')
                                == endpoint.trim_end_matches('/')
                    })
                    .and_then(|p| p.models.first().cloned())
                    .unwrap_or_default()
            };
            if model.is_empty() {
                return None;
            }
            Some(("openaiCompat".to_owned(), endpoint.to_owned(), model))
        }
        AiProviderKind::Auto => {
            // Prefer configured endpoint if explicitly provided and reachable.
            let cfg_ep = config.endpoint_url.trim().trim_end_matches('/');
            if !cfg_ep.is_empty()
                && let Some(p) = providers.iter().find(|p| {
                    p.available
                        && p.kind == AiProviderKind::OpenaiCompat
                        && p.endpoint_url.trim_end_matches('/') == cfg_ep
                })
            {
                let model = if !config.model_name.trim().is_empty() {
                    config.model_name.trim().to_owned()
                } else {
                    p.models.first().cloned().unwrap_or_default()
                };
                if !model.is_empty() {
                    return Some((p.id.clone(), p.endpoint_url.clone(), model));
                }
            }

            // Otherwise select the first live local provider with at least one model.
            for p in providers {
                if p.available && p.kind == AiProviderKind::OpenaiCompat {
                    let model = if !config.model_name.trim().is_empty()
                        && p.models.iter().any(|m| m == config.model_name.trim())
                    {
                        config.model_name.trim().to_owned()
                    } else if let Some(first) = p.models.first() {
                        first.clone()
                    } else {
                        continue;
                    };
                    return Some((p.id.clone(), p.endpoint_url.clone(), model));
                }
            }
            None
        }
    }
}

/// Probe a single localhost HTTP endpoint with a strict timeout.
async fn probe_provider(
    id: &str,
    name: &str,
    endpoint_url: &str,
    path: &str,
    parse_models: fn(&Value) -> Vec<String>,
    timeout_ms: u64,
) -> DetectedProvider {
    let url = format!("{}{}", endpoint_url.trim_end_matches('/'), path);
    let started = Instant::now();
    match http_request_json("GET", &url, None, timeout_ms).await {
        Ok((status, value)) if (200..300).contains(&status) => DetectedProvider {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: AiProviderKind::OpenaiCompat,
            endpoint_url: endpoint_url.to_owned(),
            available: true,
            models: parse_models(&value),
            latency_ms: Some(started.elapsed().as_millis() as u64),
        },
        _ => DetectedProvider {
            id: id.to_owned(),
            name: name.to_owned(),
            kind: AiProviderKind::OpenaiCompat,
            endpoint_url: endpoint_url.to_owned(),
            available: false,
            models: Vec::new(),
            latency_ms: None,
        },
    }
}

fn parse_ollama_models(val: &Value) -> Vec<String> {
    val.get("models")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|m| m.get("name").and_then(Value::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn parse_openai_models(val: &Value) -> Vec<String> {
    val.get("data")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|m| m.get("id").and_then(Value::as_str).map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// Send a pure-Rust HTTP/1.1 chat completion request to an OpenAI-compatible `/v1/chat/completions` endpoint.
pub async fn chat_completion_openai_compat(
    endpoint_url: &str,
    model: &str,
    system_prompt: &str,
    user_prompt: &str,
    temperature: f32,
) -> AiResult<String> {
    let base = endpoint_url.trim().trim_end_matches('/');
    let url = format!("{base}/v1/chat/completions");
    let body = json!({
        "model": model,
        "temperature": temperature.clamp(0.0, 2.0),
        "stream": false,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
        ]
    });
    let (status, resp) = http_request_json("POST", &url, Some(&body), CHAT_TIMEOUT_MS).await?;
    if !(200..300).contains(&status) {
        return Err(AiError::HttpStatus {
            status,
            body: resp.to_string(),
        });
    }
    resp.get("choices")
        .and_then(Value::as_array)
        .and_then(|c| c.first())
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| AiError::InvalidResponse("missing choices[0].message.content".to_owned()))
}

/// Send a pure-Rust HTTP/1.1 embeddings request to an OpenAI-compatible `/v1/embeddings` endpoint.
pub async fn embed_openai_compat(
    endpoint_url: &str,
    model: &str,
    text: &str,
) -> AiResult<Vec<f32>> {
    let base = endpoint_url.trim().trim_end_matches('/');
    let url = format!("{base}/v1/embeddings");
    let body = json!({
        "model": model,
        "input": text
    });
    let (status, resp) = http_request_json("POST", &url, Some(&body), EMBED_TIMEOUT_MS).await?;
    if !(200..300).contains(&status) {
        return Err(AiError::HttpStatus {
            status,
            body: resp.to_string(),
        });
    }
    let arr = resp
        .get("data")
        .and_then(Value::as_array)
        .and_then(|d| d.first())
        .and_then(|item| item.get("embedding"))
        .and_then(Value::as_array)
        .ok_or_else(|| AiError::InvalidResponse("missing data[0].embedding".to_owned()))?;
    let mut out = Vec::with_capacity(arr.len());
    for v in arr {
        let f = v
            .as_f64()
            .ok_or_else(|| AiError::InvalidResponse("non-numeric embedding value".to_owned()))?;
        out.push(f as f32);
    }
    Ok(out)
}

async fn http_request_json(
    method: &str,
    raw_url: &str,
    json_body: Option<&Value>,
    timeout_ms: u64,
) -> AiResult<(u16, Value)> {
    let parsed =
        Url::parse(raw_url).map_err(|e| AiError::InvalidUrl(raw_url.to_owned(), e.to_string()))?;
    if parsed.scheme() != "http" {
        return Err(AiError::UnsupportedScheme(raw_url.to_owned()));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| AiError::InvalidUrl(raw_url.to_owned(), "missing host".to_owned()))?;
    let port = parsed.port_or_known_default().unwrap_or(80);
    let path_and_query = match parsed.query() {
        Some(q) => format!("{}?{q}", parsed.path()),
        None => parsed.path().to_owned(),
    };
    let host_header = if parsed.port().is_some() {
        format!("{host}:{port}")
    } else {
        host.to_owned()
    };

    let body_bytes = match json_body {
        Some(val) => serde_json::to_vec(val)?,
        None => Vec::new(),
    };

    let mut request = format!(
        "{method} {path_and_query} HTTP/1.1\r\nHost: {host_header}\r\nConnection: close\r\nAccept: application/json\r\n"
    );
    if !body_bytes.is_empty() {
        request.push_str(&format!(
            "Content-Type: application/json\r\nContent-Length: {}\r\n",
            body_bytes.len()
        ));
    }
    request.push_str("\r\n");

    let addr = if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };

    let deadline = Duration::from_millis(timeout_ms);
    let raw_resp = tokio::time::timeout(deadline, async {
        let mut stream = TcpStream::connect(&addr).await?;
        stream.write_all(request.as_bytes()).await?;
        if !body_bytes.is_empty() {
            stream.write_all(&body_bytes).await?;
        }
        stream.flush().await?;

        let mut buf = Vec::with_capacity(4096);
        let mut chunk = [0u8; 4096];
        loop {
            let n = stream.read(&mut chunk).await?;
            if n == 0 {
                break;
            }
            if buf.len() + n > MAX_HTTP_BODY_BYTES {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    "HTTP response exceeded 8 MiB limit",
                ));
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        Ok::<Vec<u8>, std::io::Error>(buf)
    })
    .await
    .map_err(|_| AiError::Timeout(timeout_ms))??;

    let (status, body) = parse_http_response(&raw_resp)?;
    if body.is_empty() {
        return Ok((status, Value::Null));
    }
    let val: Value = serde_json::from_slice(&body)?;
    Ok((status, val))
}

fn parse_http_response(raw: &[u8]) -> AiResult<(u16, Vec<u8>)> {
    let header_end = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or_else(|| AiError::InvalidResponse("missing HTTP header terminator".to_owned()))?;
    let header_str = std::str::from_utf8(&raw[..header_end])
        .map_err(|_| AiError::InvalidResponse("non-UTF-8 HTTP headers".to_owned()))?;
    let mut lines = header_str.split("\r\n");
    let status_line = lines
        .next()
        .ok_or_else(|| AiError::InvalidResponse("empty HTTP response".to_owned()))?;
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| AiError::InvalidResponse(format!("bad status line '{status_line}'")))?
        .parse()
        .map_err(|_| AiError::InvalidResponse(format!("bad status code '{status_line}'")))?;

    let mut is_chunked = false;
    let mut content_length: Option<usize> = None;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "transfer-encoding" && val.to_ascii_lowercase().contains("chunked") {
                is_chunked = true;
            } else if key == "content-length" {
                content_length = val.parse::<usize>().ok();
            }
        }
    }

    let body_slice = &raw[header_end + 4..];
    let body = if is_chunked {
        decode_chunked_body(body_slice)?
    } else if let Some(len) = content_length {
        body_slice[..len.min(body_slice.len())].to_vec()
    } else {
        body_slice.to_vec()
    };
    Ok((status, body))
}

fn decode_chunked_body(mut data: &[u8]) -> AiResult<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let Some(pos) = data.windows(2).position(|w| w == b"\r\n") else {
            return Err(AiError::InvalidResponse("truncated chunk header".to_owned()));
        };
        let size_line = std::str::from_utf8(&data[..pos])
            .map_err(|_| AiError::InvalidResponse("invalid chunk size encoding".to_owned()))?;
        let hex_size = size_line.split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(hex_size, 16)
            .map_err(|_| AiError::InvalidResponse(format!("invalid chunk size '{hex_size}'")))?;
        data = &data[pos + 2..];
        if size == 0 {
            break;
        }
        if data.len() < size {
            return Err(AiError::InvalidResponse("truncated chunk body".to_owned()));
        }
        out.extend_from_slice(&data[..size]);
        data = &data[size..];
        if data.starts_with(b"\r\n") {
            data = &data[2..];
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

    async fn spawn_mock_server(response_body: String, chunked: bool) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut req_buf = [0u8; 4096];
            let _ = sock.read(&mut req_buf).await;
            let resp = if chunked {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{response_body}\r\n0\r\n\r\n",
                    response_body.len()
                )
            } else {
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{response_body}",
                    response_body.len()
                )
            };
            let _ = sock.write_all(resp.as_bytes()).await;
        });
        format!("http://127.0.0.1:{}", addr.port())
    }

    #[tokio::test]
    async fn probes_ollama_openai_and_handles_chunked_chat_and_embed() {
        let ollama_ep = spawn_mock_server(
            r#"{"models":[{"name":"gemma4:e4b"},{"name":"qwen3.5:4b"}]}"#.to_owned(),
            false,
        )
        .await;
        let probed = probe_provider(
            "ollama",
            "Ollama",
            &ollama_ep,
            "/api/tags",
            parse_ollama_models,
            PROBE_TIMEOUT_MS,
        )
        .await;
        assert!(probed.available);
        assert_eq!(probed.models, vec!["gemma4:e4b", "qwen3.5:4b"]);

        let chat_ep = spawn_mock_server(
            r#"{"choices":[{"message":{"content":"Grounded answer [1]."}}]}"#.to_owned(),
            true,
        )
        .await;
        let reply = chat_completion_openai_compat(&chat_ep, "gemma4:e4b", "sys", "usr", 0.1)
            .await
            .expect("chat completion");
        assert_eq!(reply, "Grounded answer [1].");

        let embed_ep = spawn_mock_server(
            r#"{"data":[{"embedding":[0.25, -0.5, 0.75]}]}"#.to_owned(),
            false,
        )
        .await;
        let vec = embed_openai_compat(&embed_ep, "embeddinggemma2", "hello")
            .await
            .expect("embed");
        assert_eq!(vec, vec![0.25, -0.5, 0.75]);

        // Discovery always includes builtin offline engine even when ports are closed.
        let list = discover_local_providers().await;
        assert!(list.iter().any(|p| p.id == BUILTIN_PROVIDER_ID && p.available));
        // Sync wrapper works safely even inside tokio::test!
        let sync_list = discover_local_providers_sync();
        assert!(sync_list.iter().any(|p| p.id == BUILTIN_PROVIDER_ID && p.available));
    }

    #[test]
    fn rejects_https_cleanly_without_tls_crate() {
        let err = run_async(chat_completion_openai_compat(
            "https://example.com",
            "m",
            "s",
            "u",
            0.2,
        ))
        .expect_err("https must fail cleanly");
        assert!(matches!(err, AiError::UnsupportedScheme(_)));
    }
}
