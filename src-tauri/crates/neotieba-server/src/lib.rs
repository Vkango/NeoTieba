pub mod auth;
pub mod config;
pub mod routes;

use axum::http::{header, HeaderValue, Method};
use axum::middleware;
use axum::routing::{get, post};
use axum::Router;
pub use config::ServerConfig;
use neotieba_core::request;
use neotieba_core::thread_archive::ArchivePaths;
use neotieba_core::thread_save::{SaveJobs, SaveProgress};
use std::fs;
use std::net::SocketAddr;
use tokio::sync::{broadcast, watch};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
pub struct AppState {
    pub archive_paths: ArchivePaths,
    pub save_jobs: SaveJobs,
    pub progress_tx: broadcast::Sender<SaveProgress>,
    pub token: String,
    pub default_proxy: Option<String>,
}

fn build_cors(origins: &[String]) -> CorsLayer {
    let allowed: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|o| o.parse::<HeaderValue>().ok())
        .collect();
    let allow_origin = if origins.iter().any(|o| o == "*") {
        AllowOrigin::any()
    } else {
        AllowOrigin::list(allowed)
    };
    CorsLayer::new()
        .allow_origin(allow_origin)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::PATCH,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
        ])
}

pub fn build_router(config: &ServerConfig, archive_paths: ArchivePaths) -> Router {
    let (progress_tx, _) = broadcast::channel::<SaveProgress>(128);
    let state = AppState {
        archive_paths,
        save_jobs: SaveJobs::default(),
        progress_tx,
        token: config.token.clone(),
        default_proxy: config.proxy_url.clone(),
    };

    if let Some(proxy) = &config.proxy_url {
        request::set_image_proxy(Some(proxy.clone()));
    }

    let protected = Router::new()
        .route("/api/request", post(routes::api_request))
        .route("/api/probe", post(routes::api_probe))
        .route("/api/proto/{endpoint}", post(routes::api_proto))
        .route("/api/media", get(routes::api_media))
        .route("/api/image-base64", post(routes::api_image_base64))
        .route("/api/image-proxy", post(routes::api_set_image_proxy))
        .route("/api/archive", get(routes::api_archive_list))
        .route("/api/archive/dir", get(routes::api_archive_get_dir))
        .route(
            "/api/archive/{tid}",
            get(routes::api_archive_meta).delete(routes::api_archive_delete),
        )
        .route("/api/archive/{tid}/page/{page}", get(routes::api_archive_page))
        .route(
            "/api/archive/{tid}/floor/{pid}/{pn}",
            get(routes::api_archive_floor),
        )
        .route(
            "/api/archive/{tid}/media/{hash}",
            get(routes::api_archive_media),
        )
        .route(
            "/api/archive/{tid}/save",
            post(routes::api_archive_save_start),
        )
        .route(
            "/api/archive/{tid}/save/cancel",
            post(routes::api_archive_save_cancel),
        )
        .route(
            "/api/archive/{tid}/save/status",
            get(routes::api_archive_save_status),
        )
        .route(
            "/api/archive/{tid}/save/events",
            get(routes::api_archive_save_events),
        )
        .route(
            "/api/storage/{name}",
            get(routes::api_storage_get).put(routes::api_storage_put),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_auth,
        ));

    let mut app = Router::new()
        .route("/api/health", get(routes::health))
        .merge(protected)
        .with_state(state)
        .layer(build_cors(&config.cors_origins))
        .layer(middleware::from_fn(auth::private_network_access));

    if let Some(static_dir) = &config.static_dir {
        if static_dir.is_dir() {
            let index = static_dir.join("index.html");
            app = app.fallback_service(ServeDir::new(static_dir).fallback(ServeFile::new(index)));
        }
    }

    app
}

/// Runs the HTTP server until `shutdown` receives `true` or the listener stops.
pub async fn run_server(
    mut config: ServerConfig,
    archive_paths: ArchivePaths,
    mut shutdown: watch::Receiver<bool>,
) -> Result<(), String> {
    config.normalize();
    let generated = config.ensure_token_if_exposed();
    fs::create_dir_all(&archive_paths.data_dir)
        .map_err(|e| format!("无法创建数据目录 {}: {e}", archive_paths.data_dir.display()))?;
    fs::create_dir_all(&archive_paths.config_dir)
        .map_err(|e| format!("无法创建配置目录 {}: {e}", archive_paths.config_dir.display()))?;

    let addr: SocketAddr = config
        .bind_addr()
        .parse()
        .map_err(|e| format!("无效的监听地址 {}: {e}", config.bind_addr()))?;
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("绑定端口 {addr} 失败: {e}"))?;

    log::info!("NeoTieba server listening on http://{addr}");
    log::info!("Allowed CORS origins: {:?}", config.cors_origins);
    if generated {
        log::warn!(
            "监听非本机地址且未配置 token，已自动生成临时访问密码: {}",
            config.token
        );
    }

    let router = build_router(&config, archive_paths);
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            while !*shutdown.borrow() {
                if shutdown.changed().await.is_err() {
                    break;
                }
            }
        })
        .await
        .map_err(|e| format!("服务器异常退出: {e}"))
}
