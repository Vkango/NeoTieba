use neotieba_core::thread_archive::ArchivePaths;
use neotieba_server::{run_server, ServerConfig};
use std::path::PathBuf;
use tokio::sync::watch;

fn parse_config_arg() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--config" || arg == "-c" {
            return args.next().map(PathBuf::from);
        }
        if let Some(rest) = arg.strip_prefix("--config=") {
            return Some(PathBuf::from(rest));
        }
    }
    None
}

#[tokio::main]
async fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let config_path = parse_config_arg();
    let config = match ServerConfig::load(config_path.as_deref()) {
        Ok(cfg) => cfg,
        Err(err) => {
            log::error!("{err}");
            std::process::exit(1);
        }
    };

    let archive_paths = ArchivePaths::from_single_dir(config.data_dir.clone());
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    tokio::spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        log::info!("收到退出信号，正在优雅关闭...");
        let _ = shutdown_tx.send(true);
    });

    if let Err(err) = run_server(config, archive_paths, shutdown_rx).await {
        log::error!("{err}");
        std::process::exit(1);
    }
}
