use crate::thread_archive::archive_paths;
use neotieba_server::{run_server, ServerConfig};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{command, AppHandle, Runtime, State};
use tokio::sync::watch;

struct RunningServer {
    host: String,
    port: u16,
    token: String,
    shutdown_tx: watch::Sender<bool>,
}

#[derive(Default)]
pub struct EmbeddedServerState(Arc<Mutex<Option<RunningServer>>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbeddedServerStatus {
    pub running: bool,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub token: Option<String>,
}

#[command]
pub fn server_status(state: State<'_, EmbeddedServerState>) -> EmbeddedServerStatus {
    let guard = state.0.lock().unwrap_or_else(|p| p.into_inner());
    match guard.as_ref() {
        Some(srv) => EmbeddedServerStatus {
            running: true,
            host: Some(srv.host.clone()),
            port: Some(srv.port),
            token: Some(srv.token.clone()),
        },
        None => EmbeddedServerStatus {
            running: false,
            host: None,
            port: None,
            token: None,
        },
    }
}

#[command]
pub async fn server_start<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, EmbeddedServerState>,
    host: Option<String>,
    port: Option<u16>,
    token: Option<String>,
) -> Result<EmbeddedServerStatus, String> {
    let mut config = ServerConfig {
        host: host.unwrap_or_else(|| "0.0.0.0".to_string()),
        port: port.unwrap_or(8080),
        token: token.unwrap_or_default(),
        ..ServerConfig::default()
    };
    config.normalize();
    // Always ensure a token exists when exposing the desktop app over the network.
    config.ensure_token_if_exposed();

    let paths = archive_paths(&app)?;
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    let info = EmbeddedServerStatus {
        running: true,
        host: Some(config.host.clone()),
        port: Some(config.port),
        token: Some(config.token.clone()),
    };

    {
        let mut guard = state.0.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(existing) = guard.take() {
            let _ = existing.shutdown_tx.send(true);
        }
        *guard = Some(RunningServer {
            host: config.host.clone(),
            port: config.port,
            token: config.token.clone(),
            shutdown_tx,
        });
    }

    let state_arc = state.0.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(err) = run_server(config, paths, shutdown_rx).await {
            log::error!("[embedded-server] exited with error: {err}");
        }
        let mut guard = state_arc.lock().unwrap_or_else(|p| p.into_inner());
        if guard.as_ref().is_some_and(|s| *s.shutdown_tx.borrow()) {
            *guard = None;
        }
    });

    Ok(info)
}

#[command]
pub fn server_stop(state: State<'_, EmbeddedServerState>) -> Result<(), String> {
    let mut guard = state.0.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(srv) = guard.take() {
        let _ = srv.shutdown_tx.send(true);
    }
    Ok(())
}
