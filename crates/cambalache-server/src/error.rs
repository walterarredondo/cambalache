use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;
use thiserror::Error;

/// Errores de dominio y HTTP del servidor autoalojado **Cambalache**.
///
/// Todos los mensajes mantienen trazabilidad clara sin filtrar secretos (`SRV-DEAL-002`, `CAMB-LAYOUT-005`).
#[derive(Debug, Error)]
pub enum ServerError {
    #[error("{0}")]
    BadRequest(String),

    #[error("{0}")]
    Unauthorized(String),

    #[error("{0}")]
    Forbidden(String),

    #[error("{0}")]
    NotFound(String),

    #[error("{0}")]
    Conflict(String),

    #[error("{0}")]
    Upstream(String),

    #[error("{0}")]
    ServiceUnavailable(String),

    #[error("{0}")]
    Internal(String),
}

impl ServerError {
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Unauthorized(_) => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::NotFound(_) => StatusCode::NOT_FOUND,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Upstream(_) => StatusCode::BAD_GATEWAY,
            Self::ServiceUnavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            Self::Internal(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// Traduce un error HTTP devuelto por un nodo **AHB** preservando el código semántico relevante.
    pub fn from_ahb_response(status: reqwest::StatusCode, raw_body: &str) -> Self {
        let extracted = serde_json::from_str::<serde_json::Value>(raw_body)
            .ok()
            .and_then(|v| {
                v.get("error")
                    .or_else(|| v.get("message"))
                    .and_then(|m| m.as_str())
                    .map(ToOwned::to_owned)
            })
            .unwrap_or_else(|| {
                let trimmed = raw_body.trim();
                if trimmed.is_empty() {
                    format!("error del nodo AHB (HTTP {status})")
                } else {
                    trimmed.chars().take(240).collect()
                }
            });

        match status.as_u16() {
            400 => Self::BadRequest(extracted),
            401 => Self::Unauthorized(extracted),
            403 => Self::Forbidden(extracted),
            404 => Self::NotFound(extracted),
            409 | 410 => Self::Conflict(extracted),
            _ => Self::Upstream(format!("error de nodo AHB ({status}): {extracted}")),
        }
    }
}

impl IntoResponse for ServerError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let message = self.to_string();
        (status, Json(json!({ "error": message }))).into_response()
    }
}

impl From<cambalache_htlc::HtlcError> for ServerError {
    fn from(err: cambalache_htlc::HtlcError) -> Self {
        match err {
            cambalache_htlc::HtlcError::InvalidAddress(_)
            | cambalache_htlc::HtlcError::InvalidBytes32(_)
            | cambalache_htlc::HtlcError::InvalidRpcUrl(_) => Self::BadRequest(err.to_string()),
            _ => Self::Upstream(err.to_string()),
        }
    }
}

impl From<cambalache_ahb::AhbError> for ServerError {
    fn from(err: cambalache_ahb::AhbError) -> Self {
        match err {
            cambalache_ahb::AhbError::BadRequest(_)
            | cambalache_ahb::AhbError::InvalidVerdictDecision(_)
            | cambalache_ahb::AhbError::HtlcValidation(_) => Self::BadRequest(err.to_string()),
            cambalache_ahb::AhbError::Forbidden(_)
            | cambalache_ahb::AhbError::UnauthorizedVerifier { .. } => {
                Self::Forbidden(err.to_string())
            }
            cambalache_ahb::AhbError::Conflict(_) | cambalache_ahb::AhbError::Expired(_) => {
                Self::Conflict(err.to_string())
            }
            cambalache_ahb::AhbError::Http(_) | cambalache_ahb::AhbError::Orchestrator(_) => {
                Self::Upstream(err.to_string())
            }
            _ => Self::Internal(err.to_string()),
        }
    }
}

impl From<rusqlite::Error> for ServerError {
    fn from(err: rusqlite::Error) -> Self {
        Self::Internal(format!("error de almacenamiento SQLite: {err}"))
    }
}
