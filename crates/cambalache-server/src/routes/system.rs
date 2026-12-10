use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use cambalache_htlc::HtlcReader;

use crate::config::ServerPublicConfig;
use crate::models::HealthResponse;
use crate::state::AppState;

/// `GET /api/v1/config` — Configuración pública segura para `ui` y `wallet` (`SRV-DEPLOY-002`, `SRV-AUTH-002`).
pub async fn get_config(State(state): State<AppState>) -> Json<ServerPublicConfig> {
    Json(state.config.public_config())
}

/// `GET /api/v1/health` — Verifica SQLite, RPC EVM, contrato HTLC y estado del driver **AHB** (`SRV-DEPLOY-002`).
pub async fn get_health(State(state): State<AppState>) -> (StatusCode, Json<HealthResponse>) {
    let sqlite_ok = state.db.ping().is_ok();

    let latest_block_timestamp = state.htlc_adapter.current_block_timestamp().await.ok();
    let rpc_connected = latest_block_timestamp.is_some();

    let contract_verified = if rpc_connected {
        state
            .htlc_adapter
            .verify_contract_deployed()
            .await
            .unwrap_or(false)
    } else {
        false
    };

    let ahb_driver = state.ahb_driver.driver_kind().to_string();
    let ahb_driver_ready = state.ahb_driver_ready;

    let all_ok = sqlite_ok && rpc_connected && contract_verified && ahb_driver_ready;
    let status = if all_ok {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };

    let body = HealthResponse {
        status: if all_ok { "ok" } else { "degraded" }.to_string(),
        sqlite_ok,
        rpc_connected,
        contract_verified,
        ahb_driver,
        ahb_driver_ready,
        chain_id: state.config.chain_id,
        latest_block_timestamp,
        retention_mode: state.config.retention_mode,
        version: state.config.version.clone(),
    };

    (status, Json(body))
}
