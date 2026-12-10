//! # `cambalache-mpc` — XSS $n$-de-$n$ y MPC de SHA-256
//!
//! Primitivas criptográficas en Rust para el módulo `mpc` de Cambalache:
//!
//! - **XSS ($n$-de-$n$)** sobre `Preimage` de 32 bytes (`MPC-XSS-001`).
//! - **MPC de SHA-256** booleano completo (FIPS 180-4) sobre $\mathbb{F}_2$ con puertas
//!   lineales locales y puertas no lineales (`Ch`, `Maj`, suma modular Kogge-Stone `add32`)
//!   mediante triples de Beaver vectorizados (`MPC-SHA256-001`).
//! - Poda inmediata de estados intermedios en RAM ($O(1)$) y borrado seguro (`ZeroizeOnDrop`)
//!   (`MPC-SHA256-002`).
//! - Abstracciones `MpcTransport` y `TripleProvider` desacopladas (`MPC-API-001`).
//! - Redacción obligatoria `[REDACTED]` en `Debug`, `Display` y errores (`MPC-SEC-001`).
//!
//! ## Frontera de honestidad técnica (`CAMB-PRIN-008`, `MPC-SEC-002`)
//!
//! 1. La fase online de **MPC de SHA-256** sobre **XSS** es resistente a ataques cuánticos
//!    y privada frente a cualquier coalición de hasta $n - 1$ nodos.
//! 2. El esquema $n$-de-$n$ prioriza confidencialidad: si cae un nodo, la evaluación falla
//!    de forma segura hacia reembolso por `timelock`.
//! 3. En v1 los triples de Beaver se pregeneran mediante `OfflineDealerTripleProvider`
//!    (asumiendo aislamiento respecto al tráfico online); la generación mediante Oblivious
//!    Transfer post-cuántico queda prevista para v2 detrás del trait `TripleProvider`.

pub mod beaver;
pub mod error;
pub mod secret;
pub mod sha256;
pub mod transport;

pub use beaver::{BeaverTriple32, OfflineDealerTripleProvider, TripleProvider};
pub use error::MpcError;
pub use secret::{reconstruct_xss, split_xss, Preimage, XssShare, PREIMAGE_LEN};
pub use sha256::{
    eval_sha256_mpc, gates, run_local_mpc_verification, verify_preimage_hash,
    LocalVerificationReport, MpcEvalResult, MpcEvalStats, MpcSha256Engine, SHA256_IV, SHA256_K,
    SHA256_REQUIRED_ROUNDS, SHA256_REQUIRED_TRIPLES,
};
pub use transport::{
    InMemoryMeshTransport, MeshMetrics, MeshObserver, MpcTransport, TranscriptRound,
};
