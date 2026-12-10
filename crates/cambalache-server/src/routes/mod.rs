pub mod auth;
pub mod deals;
pub mod system;

use axum::http::StatusCode;
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use serde_json::json;
use tower_http::services::{ServeDir, ServeFile};

use crate::state::AppState;

/// Construye el `Router` completo de **Cambalache** incluyendo la API v1 y soporte opcional `STATIC_UI_DIR` (`SRV-DEPLOY-001`).
pub fn build_router(state: AppState) -> Router {
    let api_router = Router::new()
        .route("/config", get(system::get_config))
        .route("/health", get(system::get_health))
        .route("/auth/nonce", post(auth::post_nonce))
        .route("/auth/verify", post(auth::post_verify))
        .route("/auth/me", get(auth::get_me))
        .route("/auth/profile", patch(auth::patch_profile))
        .route("/auth/logout", post(auth::post_logout))
        .route("/deals", post(deals::create_deal).get(deals::list_deals))
        .route("/deals/{id}", get(deals::get_deal))
        .route("/deals/{id}/accept", post(deals::accept_deal))
        .route("/deals/{id}/cancel", post(deals::cancel_deal))
        .route(
            "/deals/{id}/ahb/node/{party_id}/shares",
            post(deals::proxy_submit_share),
        )
        .route("/deals/{id}/htlcs", post(deals::register_htlc))
        .route("/deals/{id}/verdict", post(deals::submit_verdict))
        .route("/deals/{id}/release", get(deals::get_release))
        .route("/deals/{id}/ack-release", post(deals::ack_release))
        .route("/deals/{id}/events", get(deals::deal_events_sse))
        .route("/internal/ahb-events", post(deals::internal_ahb_events))
        .fallback(api_not_found);

    let mut router = Router::new()
        .nest("/api/v1", api_router)
        .with_state(state.clone());

    if let Some(static_dir) = &state.config.static_ui_dir {
        if static_dir.is_dir() {
            let index_file = static_dir.join("index.html");
            let serve_service = ServeDir::new(static_dir)
                .append_index_html_on_directories(true)
                .fallback(ServeFile::new(index_file));
            router = router.fallback_service(serve_service);
        }
    }

    router
}

async fn api_not_found() -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::NOT_FOUND,
        Json(json!({ "error": "endpoint no encontrado" })),
    )
}
