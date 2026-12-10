use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use thiserror::Error;

/// Errores del módulo `ahb`.
///
/// Conforme a `CAMB-LAYOUT-005` y `MPC-SEC-001`, ninguna variante expone bytes de
/// `Preimage`, fragmentos `XSS`, triples de Beaver ni claves privadas efímeras.
#[derive(Debug, Error)]
pub enum AhbError {
    #[error("parámetro inválido: {0}")]
    BadRequest(String),

    #[error("decisión de veredicto inválida ({0}): solo se permite 1 (aprobado) o 2 (rechazado)")]
    InvalidVerdictDecision(u8),

    #[error("acceso no autorizado: {0}")]
    Forbidden(String),

    #[error("verificador no autorizado: firma recuperada {recovered}, se esperaba {expected}")]
    UnauthorizedVerifier { recovered: String, expected: String },

    #[error("conflicto de estado: {0}")]
    Conflict(String),

    #[error("veredicto expirado o fuera de margen de seguridad: {0}")]
    Expired(String),

    #[error("error criptográfico E2EE: {0}")]
    E2ee(String),

    #[error("error de autenticación peer-to-peer Ed25519: {0}")]
    PeerAuth(String),

    #[error("error de MPC de SHA-256: {0}")]
    Mpc(#[from] cambalache_mpc::MpcError),

    #[error("error de lectura HTLC on-chain: {0}")]
    Htlc(#[from] cambalache_htlc::HtlcError),

    #[error("validación on-chain de HTLC fallida: {0}")]
    HtlcValidation(String),

    #[error("error de transporte HTTP: {0}")]
    Http(String),

    #[error("error de configuración: {0}")]
    Config(String),

    #[error("error de runtime/orquestador AHB: {0}")]
    Orchestrator(String),

    #[error("error interno: {0}")]
    Internal(String),
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
    code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    state: Option<String>,
}

impl AhbError {
    pub fn status_code(&self) -> StatusCode {
        match self {
            Self::BadRequest(_) | Self::InvalidVerdictDecision(_) | Self::E2ee(_) => {
                StatusCode::BAD_REQUEST
            }
            Self::Forbidden(_) | Self::UnauthorizedVerifier { .. } | Self::PeerAuth(_) => {
                StatusCode::FORBIDDEN
            }
            Self::Conflict(_) | Self::Expired(_) => StatusCode::CONFLICT,
            Self::HtlcValidation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Mpc(_) | Self::Htlc(_) | Self::Http(_) => StatusCode::BAD_GATEWAY,
            Self::Config(_) | Self::Orchestrator(_) | Self::Internal(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        }
    }

    pub fn error_code(&self) -> &'static str {
        match self {
            Self::BadRequest(_) => "BAD_REQUEST",
            Self::InvalidVerdictDecision(_) => "INVALID_VERDICT_DECISION",
            Self::Forbidden(_) => "FORBIDDEN",
            Self::UnauthorizedVerifier { .. } => "UNAUTHORIZED_VERIFIER",
            Self::Conflict(_) => "CONFLICT",
            Self::Expired(_) => "EXPIRED",
            Self::E2ee(_) => "E2EE_ERROR",
            Self::PeerAuth(_) => "PEER_AUTH_ERROR",
            Self::Mpc(_) => "MPC_ERROR",
            Self::Htlc(_) => "HTLC_RPC_ERROR",
            Self::HtlcValidation(_) => "HTLC_VALIDATION_FAILED",
            Self::Http(_) => "HTTP_ERROR",
            Self::Config(_) => "CONFIG_ERROR",
            Self::Orchestrator(_) => "ORCHESTRATOR_ERROR",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }
}

impl IntoResponse for AhbError {
    fn into_response(self) -> Response {
        let status = self.status_code();
        let state = match &self {
            Self::Expired(_) => Some("EXPIRED".to_string()),
            _ => None,
        };
        let body = ErrorBody {
            error: self.to_string(),
            code: self.error_code(),
            state,
        };
        (status, Json(body)).into_response()
    }
}
