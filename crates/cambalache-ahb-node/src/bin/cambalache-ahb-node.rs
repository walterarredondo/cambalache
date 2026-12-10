use std::io::Write;
use std::process::ExitCode;

use cambalache_ahb_node::{AhbNodeRuntime, NodeConfig};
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

    let config = match NodeConfig::from_env() {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("error de configuración del nodo AHB: {err}");
            return ExitCode::from(2);
        }
    };

    let bind_addr = config.bind_addr.clone();
    let party_id = config.party_id;
    let deal_id = config.deal_id.clone();

    let runtime = match AhbNodeRuntime::new_evm(config) {
        Ok(rt) => rt,
        Err(err) => {
            eprintln!("error inicializando nodo AHB {party_id}: {err}");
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
            eprintln!("no se pudo leer dirección local enlazada: {err}");
            return ExitCode::from(5);
        }
    };

    // Anunciar dirección enlazada por stdout para descubrimiento determinista (ProcessAhbDriver :0)
    println!("AHB_NODE_LISTENING={local_addr}");
    let _ = std::io::stdout().flush();

    tracing::info!(
        deal_id = %deal_id,
        party_id,
        addr = %local_addr,
        "nodo efímero AHB activo en RAM"
    );

    if let Err(err) = runtime.serve_on_listener(listener).await {
        eprintln!("error durante ejecución del nodo AHB {party_id}: {err}");
        return ExitCode::from(1);
    }

    tracing::info!(
        deal_id = %deal_id,
        party_id,
        "nodo efímero AHB finalizado limpiamente tras delete(self) (exit 0)"
    );
    ExitCode::SUCCESS
}
