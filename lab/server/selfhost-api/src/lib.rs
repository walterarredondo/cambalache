#![forbid(unsafe_code)]

//! # `cambalache-server` — Servidor Cambalache autoalojado (`Axum` + `SQLite`)
//!
//! Implementación aislada del módulo `server` de **Cambalache** (`LAB-SERVER-SELFHOST-API`):
//!
//! - **Configuración y salud (`SRV-DEPLOY-002`):** `GET /api/v1/config` y `GET /api/v1/health`.
//! - **Autenticación sin custodia SIWE / EIP-4361 (`SRV-AUTH-001`, `SRV-AUTH-002`):**
//!   nonces CSPRNG de un solo uso (consumo atómico), sesiones por hash SHA-256 en SQLite,
//!   cookies `HttpOnly; SameSite=Strict` (+ `Secure` bajo HTTPS), `ALLOWED_WALLETS` y
//!   `CAMBALACHE_DEV_WALLETS` restringido estrictamente a `chainId == 31337`.
//! - **API de tratos, RBAC estricto y SSE (`SRV-DEAL-001`):** `bien`, `servicio` y
//!   `activo_por_activo` con modalidades **HTLC** `intercambio`, `pago_con_garantia` y
//!   `garantia_mutua`; 3 direcciones distintas obligatorias; `404 Not Found` a terceros.
//! - **Proxy opaco E2EE y cero persistencia de secretos (`SRV-DEAL-002`):** reenvía sobres
//!   cifrados E2EE y recolecta fragmentos liberados en tránsito sin almacenar ni registrar
//!   jamás `preimages`, fragmentos **XSS** ni claves privadas.
//! - **Purga post-cierre (`SRV-DEAL-003`):** webhook interno autenticado HMAC-SHA256 que
//!   aplica `RETENTION_MODE` (`ephemeral` purga metadatos sensibles en SQLite con
//!   `PRAGMA secure_delete = ON`; `minimal` conserva resumen histórico no sensible).

pub mod config;
pub mod db;
pub mod error;
pub mod models;
pub mod routes;
pub mod siwe;
pub mod state;

pub use config::{
    AhbDriverKind, RetentionMode, ServerConfig, ServerPublicConfig, SupportedTokenConfig,
    ANVIL_CHAIN_ID,
};
pub use db::{Database, DealRow, UserRow};
pub use error::ServerError;
pub use models::{
    AckReleaseRequest, AuthNonceResponse, AuthenticatedUser, CreateDealLegInput, CreateDealRequest,
    DealKind, DealLegView, DealRecord, DealReleaseResponse, DealSseEvent, DealState,
    EphemeralNodeInfo, EphemeralNodeStatus, HealthResponse, NodeAckSignature, RegisterHtlcRequest,
    ReleasedShareItem, SubmitShareProxyRequest, SubmitVerdictProxyRequest, UpdateProfileRequest,
    VerifySiweRequest,
};
pub use routes::auth::SESSION_COOKIE_NAME;
pub use routes::build_router;
pub use siwe::{
    build_siwe_message, parse_siwe_message, verify_siwe_signature, ParsedSiweMessage,
    SIWE_HUMAN_STATEMENT,
};
pub use state::{discover_ahb_node_binary, shorten_address, ActiveDealCluster, AppState};
