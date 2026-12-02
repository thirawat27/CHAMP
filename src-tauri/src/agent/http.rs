//! The localhost HTTP endpoint and its JSON-RPC envelope.

use super::handlers::{respond, SUPPORTED_PROTOCOL_VERSIONS};
use super::token::constant_time_eq;
use super::Context;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::{
    HeaderMap, HeaderValue, ALLOW, AUTHORIZATION, CONTENT_TYPE, ORIGIN, WWW_AUTHENTICATE,
};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde_json::{json, Value};
use std::convert::Infallible;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;

pub(super) const MAX_BODY_BYTES: usize = 1024 * 1024;

/// Header carrying the negotiated MCP protocol version (case-insensitive).
const MCP_PROTOCOL_VERSION: &str = "mcp-protocol-version";

pub(super) type HttpResponse = Response<Full<Bytes>>;

// JSON-RPC 2.0 error codes.
pub(super) const RPC_PARSE_ERROR: i64 = -32700;

pub(super) const RPC_INVALID_REQUEST: i64 = -32600;

pub(super) const RPC_METHOD_NOT_FOUND: i64 = -32601;

pub(super) const RPC_INVALID_PARAMS: i64 = -32602;

pub(super) const BIND_RETRY_ATTEMPTS: usize = 10;

pub(super) const BIND_RETRY_DELAY: Duration = Duration::from_millis(100);

/// Pause after a failed `accept` before trying again.
const ACCEPT_ERROR_BACKOFF: Duration = Duration::from_millis(100);

/// A client that has not finished sending headers by then is dropped.
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);

/// Open connections at once. Agents use one or two; this only caps abuse.
const MAX_CONNECTIONS: usize = 32;

/// Reject browser-originated and unauthenticated requests.
pub(crate) fn check_headers(
    headers: &HeaderMap,
    token: &str,
) -> Result<(), (StatusCode, &'static str)> {
    if headers.contains_key(ORIGIN) {
        return Err((StatusCode::FORBIDDEN, "Browser requests are not allowed"));
    }
    let presented = headers
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        // RFC 9110: the auth scheme is case-insensitive ("bearer" is valid).
        .and_then(|value| value.split_once(' '))
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("Bearer"))
        .map(|(_, credentials)| credentials)
        .unwrap_or_default();
    if constant_time_eq(presented.trim().as_bytes(), token.as_bytes()) {
        Ok(())
    } else {
        Err((
            StatusCode::UNAUTHORIZED,
            "Missing or invalid bearer token. Copy the setup again from CHAMP Settings -> AI agent connector (the token changes when you create a new one).",
        ))
    }
}

pub(super) fn text_response(status: StatusCode, message: &str) -> HttpResponse {
    let mut response = Response::new(Full::new(Bytes::from(message.to_string())));
    *response.status_mut() = status;
    response
}

pub(super) fn json_response(body: &Value) -> HttpResponse {
    let mut response = Response::new(Full::new(Bytes::from(body.to_string())));
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    response
}

pub(super) fn rpc_result(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

pub(super) fn rpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

pub(super) async fn handle(request: Request<Incoming>, ctx: Arc<Context>) -> HttpResponse {
    if request.uri().path() != "/mcp" {
        return text_response(
            StatusCode::NOT_FOUND,
            "Not found. The CHAMP MCP endpoint is /mcp",
        );
    }
    if let Err((status, message)) = check_headers(request.headers(), &ctx.token) {
        let mut response = text_response(status, message);
        if status == StatusCode::UNAUTHORIZED {
            response.headers_mut().insert(
                WWW_AUTHENTICATE,
                HeaderValue::from_static("Bearer realm=\"CHAMP\""),
            );
        }
        return response;
    }
    if request.method() != Method::POST {
        let mut response = text_response(
            StatusCode::METHOD_NOT_ALLOWED,
            "Use POST (MCP Streamable HTTP, JSON responses only)",
        );
        response
            .headers_mut()
            .insert(ALLOW, HeaderValue::from_static("POST"));
        return response;
    }

    // Clients send the negotiated version on every request after initialize
    // (2025-06-18+). An unknown one means the client expects a protocol this
    // server does not speak; the spec asks for a 400 rather than guessing.
    if let Some(version) = request.headers().get(MCP_PROTOCOL_VERSION) {
        let supported = version
            .to_str()
            .is_ok_and(|version| SUPPORTED_PROTOCOL_VERSIONS.contains(&version));
        if !supported {
            return text_response(
                StatusCode::BAD_REQUEST,
                &format!(
                    "Unsupported MCP-Protocol-Version. Supported: {}",
                    SUPPORTED_PROTOCOL_VERSIONS.join(", ")
                ),
            );
        }
    }

    let body = match Limited::new(request.into_body(), MAX_BODY_BYTES)
        .collect()
        .await
    {
        Ok(collected) => collected.to_bytes(),
        Err(_) => return text_response(StatusCode::PAYLOAD_TOO_LARGE, "Request too large"),
    };
    let message: Value = match serde_json::from_slice(&body) {
        Ok(message) => message,
        Err(_) => {
            let mut response =
                json_response(&rpc_error(Value::Null, RPC_PARSE_ERROR, "Parse error"));
            *response.status_mut() = StatusCode::BAD_REQUEST;
            return response;
        }
    };

    match respond(&ctx, &message).await {
        Some(reply) => json_response(&reply),
        None => text_response(StatusCode::ACCEPTED, ""),
    }
}

pub(super) async fn accept_loop(
    listener: TcpListener,
    ctx: Arc<Context>,
    cancel: CancellationToken,
) {
    let connections = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    loop {
        let stream = tokio::select! {
            _ = cancel.cancelled() => break,
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => stream,
                // Errors such as running out of file handles repeat at once;
                // retrying immediately would spin a core until they clear.
                Err(_) => {
                    tokio::select! {
                        _ = cancel.cancelled() => break,
                        _ = tokio::time::sleep(ACCEPT_ERROR_BACKOFF) => continue,
                    }
                }
            },
        };

        // Auth is checked only once headers arrive, so any local process could
        // otherwise hold unlimited idle sockets open and use up file handles.
        // Past the cap a new connection is closed at once.
        let Ok(permit) = Arc::clone(&connections).try_acquire_owned() else {
            drop(stream);
            continue;
        };
        let ctx = Arc::clone(&ctx);
        let cancel = cancel.clone();
        tauri::async_runtime::spawn(async move {
            let _permit = permit;
            let service = service_fn(move |request| {
                let ctx = Arc::clone(&ctx);
                async move { Ok::<_, Infallible>(handle(request, ctx).await) }
            });
            let connection = http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(HEADER_READ_TIMEOUT)
                .serve_connection(TokioIo::new(stream), service);
            tokio::select! {
                _ = connection => {}
                _ = cancel.cancelled() => {}
            }
        });
    }
}

pub(super) async fn bind(port: u16) -> Result<TcpListener, String> {
    // A server that was just cancelled may still hold the port for a moment.
    let mut last_error = None;
    for _ in 0..BIND_RETRY_ATTEMPTS {
        match TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await {
            Ok(listener) => return Ok(listener),
            Err(error) => last_error = Some(error),
        }
        tokio::time::sleep(BIND_RETRY_DELAY).await;
    }
    Err(format!(
        "Port {} is not available ({}). Another program may be using it; choose a different port.",
        port,
        last_error.map(|e| e.to_string()).unwrap_or_default()
    ))
}
