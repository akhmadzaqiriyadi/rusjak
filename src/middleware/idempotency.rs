use axum::{
    body::{Body, to_bytes},
    extract::{Request, State},
    http::{Method, StatusCode, header},
    middleware::Next,
    response::Response,
};
use serde::{Deserialize, Serialize};

use crate::{state::AppState, utils::cache};

const IDEMPOTENCY_TTL_SECS: u64 = 24 * 60 * 60;
const MAX_CACHED_BODY_BYTES: usize = 1024 * 1024; // 1 MB

#[derive(Debug, Serialize, Deserialize)]
struct CachedResponse {
    status: u16,
    content_type: String,
    body: String,
}

/// Deterministic 64-bit FNV-1a hash so idempotency keys are isolated per auth token across Redis restarts.
pub fn actor_fingerprint(auth_header: Option<&str>) -> String {
    let input = auth_header.unwrap_or("anon").as_bytes();
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in input {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

/// Middleware preventing duplicate execution when `Idempotency-Key` header is sent on mutating requests.
/// Scoped per authenticated actor (`Authorization` fingerprint) to prevent cross-user cache leaks.
pub async fn idempotency_guard(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let method = req.method().clone();
    if !matches!(method, Method::POST | Method::PUT | Method::PATCH) {
        return next.run(req).await;
    }

    let Some(idem_key) = req
        .headers()
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
    else {
        return next.run(req).await;
    };

    let actor = actor_fingerprint(
        req.headers()
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok()),
    );
    let cache_key = format!("idem:{actor}:{}:{}:{idem_key}", method, req.uri().path());

    if let Some(cached) =
        cache::get_json::<CachedResponse>(&state.redis, &state.cache, &cache_key).await
    {
        let status = StatusCode::from_u16(cached.status).unwrap_or(StatusCode::OK);
        return Response::builder()
            .status(status)
            .header(header::CONTENT_TYPE, cached.content_type)
            .header("x-idempotent-replayed", "true")
            .body(Body::from(cached.body))
            .unwrap_or_else(|_| Response::new(Body::empty()));
    }

    let response = next.run(req).await;
    let status = response.status();

    if status.is_success() {
        let content_type = response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("application/json")
            .to_string();

        let (parts, body) = response.into_parts();
        if let Ok(bytes) = to_bytes(body, MAX_CACHED_BODY_BYTES).await {
            if let Ok(body_str) = std::str::from_utf8(&bytes) {
                let record = CachedResponse {
                    status: status.as_u16(),
                    content_type,
                    body: body_str.to_string(),
                };
                cache::set_json_ex(
                    &state.redis,
                    &state.cache,
                    &cache_key,
                    &record,
                    IDEMPOTENCY_TTL_SECS,
                )
                .await;
            }
            return Response::from_parts(parts, Body::from(bytes));
        }
        return Response::from_parts(parts, Body::empty());
    }

    response
}
