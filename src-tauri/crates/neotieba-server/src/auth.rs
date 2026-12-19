use crate::AppState;
use axum::extract::{Query, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct TokenQuery {
    pub token: Option<String>,
}

/// Checks constant-time-ish equality for the configured bearer token.
fn token_matches(expected: &str, provided: &str) -> bool {
    if expected.len() != provided.len() {
        return false;
    }
    expected
        .bytes()
        .zip(provided.bytes())
        .fold(0u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

fn extract_token(req: &Request) -> Option<String> {
    if let Some(auth) = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(rest) = auth.strip_prefix("Bearer ").or_else(|| auth.strip_prefix("bearer ")) {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    if let Some(query_str) = req.uri().query() {
        if let Ok(q) = Query::<TokenQuery>::try_from_uri(req.uri()) {
            if let Some(token) = q.0.token.filter(|t| !t.trim().is_empty()) {
                return Some(token.trim().to_string());
            }
        }
        let _ = query_str;
    }
    None
}

pub async fn require_auth(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    if state.token.is_empty() {
        return next.run(req).await;
    }
    match extract_token(&req) {
        Some(provided) if token_matches(&state.token, &provided) => next.run(req).await,
        _ => (
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({ "error": "未授权：请提供正确的访问密码或 Token" })),
        )
            .into_response(),
    }
}

/// Adds `Access-Control-Allow-Private-Network: true` when requested by Chromium
/// (allows `https://tieba.vkango.top` to talk to `http://localhost:<port>`).
pub async fn private_network_access(req: Request, next: Next) -> Response {
    let asked_pna = req
        .headers()
        .get("access-control-request-private-network")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("true"));
    let mut res = next.run(req).await;
    if asked_pna {
        res.headers_mut().insert(
            "access-control-allow-private-network",
            HeaderValue::from_static("true"),
        );
    }
    res
}
