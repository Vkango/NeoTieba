use crate::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::Json;
use base64::{engine::general_purpose, Engine as _};
use neotieba_core::protobuf_api;
use neotieba_core::request::{self, RequestSchema};
use neotieba_core::thread_archive::{self, validate_tid};
use neotieba_core::thread_save::{self, ProgressSink, SaveOptions};
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;

fn err_response(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(json!({ "error": msg.into() }))).into_response()
}

pub async fn health(State(state): State<AppState>) -> Json<Value> {
    Json(json!({
        "status": "ok",
        "name": "neotieba-server",
        "version": env!("CARGO_PKG_VERSION"),
        "authRequired": !state.token.is_empty(),
    }))
}

pub async fn api_request(
    State(state): State<AppState>,
    Json(mut req): Json<RequestSchema>,
) -> Response {
    if req.proxy_url.as_deref().is_none_or(|p| p.trim().is_empty()) {
        req.proxy_url = state.default_proxy.clone();
    }
    match request::http_request(req).await {
        Ok(data) => Json(data).into_response(),
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeRequest {
    pub proxy_url: Option<String>,
}

pub async fn api_probe(
    State(state): State<AppState>,
    body: Option<Json<ProbeRequest>>,
) -> Response {
    let proxy = body
        .and_then(|b| b.0.proxy_url)
        .filter(|p| !p.trim().is_empty())
        .or_else(|| state.default_proxy.clone());
    match request::test_connection(proxy).await {
        Ok(status) => Json(json!({ "status": status })).into_response(),
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProtoBody {
    pub request: Value,
    pub proxy_url: Option<String>,
    pub bduss: Option<String>,
    pub stoken: Option<String>,
}

pub async fn api_proto(
    State(state): State<AppState>,
    Path(endpoint): Path<String>,
    Json(body): Json<ProtoBody>,
) -> Response {
    let proxy = body
        .proxy_url
        .filter(|p| !p.trim().is_empty())
        .or_else(|| state.default_proxy.clone());
    match protobuf_api::protobuf_call(endpoint, body.request, proxy, body.bduss, body.stoken).await {
        Ok(val) => Json(val).into_response(),
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

#[derive(Deserialize)]
pub struct MediaQuery {
    pub url: String,
}

pub async fn api_media(Query(q): Query<MediaQuery>) -> Response {
    if !(q.url.starts_with("http://") || q.url.starts_with("https://")) {
        return err_response(StatusCode::BAD_REQUEST, "仅支持 http/https 图片地址");
    }
    match request::fetch_media_image(q.url).await {
        Ok((mime, bytes)) => (
            StatusCode::OK,
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "max-age=86400".to_string()),
            ],
            bytes,
        )
            .into_response(),
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageBase64Body {
    pub url: String,
    pub proxy_url: Option<String>,
}

pub async fn api_image_base64(
    State(state): State<AppState>,
    Json(body): Json<ImageBase64Body>,
) -> Response {
    let proxy = body
        .proxy_url
        .filter(|p| !p.trim().is_empty())
        .or_else(|| state.default_proxy.clone());
    match request::fetch_image(&body.url, proxy.as_deref()).await {
        Ok((mime, bytes)) => Json(json!({
            "dataUrl": format!("data:{mime};base64,{}", general_purpose::STANDARD.encode(bytes))
        }))
        .into_response(),
        Err(e) => err_response(StatusCode::BAD_GATEWAY, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyBody {
    pub proxy_url: Option<String>,
}

pub async fn api_set_image_proxy(Json(body): Json<ProxyBody>) -> Json<Value> {
    request::set_image_proxy(body.proxy_url);
    Json(json!({ "ok": true }))
}

// ---------------------------------------------------------------------------
// Archive endpoints
// ---------------------------------------------------------------------------

pub async fn api_archive_list(State(state): State<AppState>) -> Response {
    match thread_archive::archive_list(&state.archive_paths) {
        Ok(list) => Json(list).into_response(),
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn api_archive_get_dir(State(state): State<AppState>) -> Response {
    match thread_archive::archive_get_dir(&state.archive_paths) {
        Ok(dir) => Json(json!({ "dir": dir })).into_response(),
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

pub async fn api_archive_meta(State(state): State<AppState>, Path(tid): Path<String>) -> Response {
    match thread_archive::archive_read_meta(&state.archive_paths, &tid) {
        Ok(meta) => Json(meta).into_response(),
        Err(e) => err_response(StatusCode::BAD_REQUEST, e),
    }
}

pub async fn api_archive_delete(State(state): State<AppState>, Path(tid): Path<String>) -> Response {
    match thread_archive::archive_delete(&state.archive_paths, &tid) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => err_response(StatusCode::BAD_REQUEST, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchivePageQuery {
    pub only_author: Option<bool>,
}

pub async fn api_archive_page(
    State(state): State<AppState>,
    Path((tid, page)): Path<(String, u32)>,
    Query(q): Query<ArchivePageQuery>,
) -> Response {
    match thread_archive::archive_read_page(
        &state.archive_paths,
        &tid,
        page,
        q.only_author.unwrap_or(false),
    ) {
        Ok(text) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
            text,
        )
            .into_response(),
        Err(e) => err_response(StatusCode::NOT_FOUND, e),
    }
}

pub async fn api_archive_floor(
    State(state): State<AppState>,
    Path((tid, pid, pn)): Path<(String, String, u32)>,
) -> Response {
    match thread_archive::archive_read_floor(&state.archive_paths, &tid, &pid, pn) {
        Ok(text) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
            text,
        )
            .into_response(),
        Err(e) => err_response(StatusCode::NOT_FOUND, e),
    }
}

pub async fn api_archive_media(
    State(state): State<AppState>,
    Path((tid, hash)): Path<(String, String)>,
) -> Response {
    if validate_tid(&tid).is_err() || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return err_response(StatusCode::BAD_REQUEST, "无效的归档媒体路径");
    }
    let member = format!("media/{hash}");
    match thread_archive::read_member_by_tid(&state.archive_paths, &tid, &member) {
        Ok(Some(bytes)) => {
            let mime = thread_archive::sniff_mime(&bytes);
            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, mime),
                    (header::CACHE_CONTROL, "max-age=31536000, immutable"),
                ],
                bytes,
            )
                .into_response()
        }
        Ok(None) => err_response(StatusCode::NOT_FOUND, "未找到归档媒体"),
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveStartBody {
    pub options: Option<SaveOptions>,
    pub bduss: Option<String>,
    pub stoken: Option<String>,
    pub proxy_url: Option<String>,
}

pub async fn api_archive_save_start(
    State(state): State<AppState>,
    Path(tid): Path<String>,
    Json(body): Json<SaveStartBody>,
) -> Response {
    let tx = state.progress_tx.clone();
    let sink: ProgressSink = Arc::new(move |progress| {
        let _ = tx.send(progress);
    });
    let proxy = body
        .proxy_url
        .filter(|p| !p.trim().is_empty())
        .or_else(|| state.default_proxy.clone());
    match thread_save::start_save(
        state.archive_paths.clone(),
        &state.save_jobs,
        sink,
        tid,
        body.options,
        body.bduss,
        body.stoken,
        proxy,
    ) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => err_response(StatusCode::CONFLICT, e),
    }
}

pub async fn api_archive_save_cancel(
    State(state): State<AppState>,
    Path(tid): Path<String>,
) -> Response {
    match state.save_jobs.cancel(&tid) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => err_response(StatusCode::NOT_FOUND, e),
    }
}

pub async fn api_archive_save_status(
    State(state): State<AppState>,
    Path(tid): Path<String>,
) -> Json<Value> {
    Json(json!({ "running": state.save_jobs.is_running(&tid) }))
}

pub async fn api_archive_save_events(
    State(state): State<AppState>,
    Path(tid): Path<String>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let rx = state.progress_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(move |item| match item {
        Ok(progress) if progress.tid == tid || tid == "all" => {
            let data = serde_json::to_string(&progress).unwrap_or_default();
            Some(Ok(Event::default().data(data)))
        }
        _ => None,
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

// ---------------------------------------------------------------------------
// Simple key-value file storage for Web clients (accounts, etc.)
// ---------------------------------------------------------------------------

fn storage_file_path(state: &AppState, name: &str) -> Result<PathBuf, String> {
    let clean = name.trim();
    if clean.is_empty()
        || clean.contains("..")
        || clean.contains('/')
        || clean.contains('\\')
        || !clean
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err("无效的文件名".to_string());
    }
    let dir = state.archive_paths.data_dir.join("web_storage");
    fs::create_dir_all(&dir).map_err(|e| format!("无法创建存储目录: {e}"))?;
    Ok(dir.join(clean))
}

pub async fn api_storage_get(State(state): State<AppState>, Path(name): Path<String>) -> Response {
    let path = match storage_file_path(&state, &name) {
        Ok(p) => p,
        Err(e) => return err_response(StatusCode::BAD_REQUEST, e),
    };
    match fs::read_to_string(&path) {
        Ok(content) => Json(json!({ "content": content })).into_response(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Json(json!({ "content": "" })).into_response()
        }
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(Deserialize)]
pub struct StoragePutBody {
    pub content: String,
}

pub async fn api_storage_put(
    State(state): State<AppState>,
    Path(name): Path<String>,
    Json(body): Json<StoragePutBody>,
) -> Response {
    let path = match storage_file_path(&state, &name) {
        Ok(p) => p,
        Err(e) => return err_response(StatusCode::BAD_REQUEST, e),
    };
    match fs::write(&path, body.content) {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}
