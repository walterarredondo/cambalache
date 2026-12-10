#![forbid(unsafe_code)]

use std::process::ExitCode;

use cambalache_server::{build_router, AppState, ServerConfig};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let config = match ServerConfig::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("error de configuración de cambalache-server: {err}");
            return ExitCode::from(2);
        }
    };

    let bind_addr = config.bind_addr.clone();
    let state = match AppState::from_config(config).await {
        Ok(st) => st,
        Err(err) => {
            eprintln!("error inicializando cambalache-server: {err}");
            return ExitCode::from(3);
        }
    };

    let listener = match TcpListener::bind(&bind_addr).await {
        Ok(l) => l,
        Err(err) => {
            eprintln!("no se pudo enlazar {bind_addr}: {err}");
            return ExitCode::from(4);
        }
    };

    let local_addr = match listener.local_addr() {
        Ok(addr) => addr,
        Err(err) => {
            eprintln!("no se pudo obtener dirección local: {err}");
            return ExitCode::from(5);
        }
    };

    if state.config.ahb_callback_base_url.is_none() {
        state
            .set_callback_base_url(format!("http://127.0.0.1:{}", local_addr.port()))
            .await;
    }

    tracing::info!(
        addr = %local_addr,
        chain_id = state.config.chain_id,
        ahb_driver = state.ahb_driver.driver_kind(),
        retention_mode = state.config.retention_mode.as_str(),
        dev_wallets_enabled = state.config.dev_wallets_enabled(),
        "cambalache-server escuchando"
    );

    let app = build_router(state);
    if let Err(err) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        eprintln!("error en ejecución HTTP de cambalache-server: {err}");
        return ExitCode::from(1);
    }

    tracing::info!("cambalache-server apagado limpiamente");
    ExitCode::SUCCESS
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
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}
