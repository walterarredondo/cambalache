//! # `cambalache-ahb` — Clúster efímero AHB ($n = 3$), Verificador EIP-712 y `delete(self)`
//!
//! Implementación aislada del módulo `ahb` de **Cambalache** (`LAB-AHB-EPHEMERAL-CLUSTER`):
//!
//! - **Entrega E2EE de fragmentos XSS (`e2ee`):** `X25519` (`ZeroizeOnDrop`) + `HKDF-SHA256`
//!   (salt vacío, `info = "cambalache-ahb-share-v1|" || deal_id || "|" || party_id`) +
//!   `ChaCha20-Poly1305` (nonce 12 B, AAD vacío), interoperable con `@noble/*` en TypeScript (`AHB-LIFE-002`).
//! - **Transporte MPC HTTP autenticado con `Ed25519` (`peer_transport`):** implementa
//!   `cambalache_mpc::MpcTransport` sobre `POST /node/mpc/round` con provisión en RAM de triples
//!   de Beaver generados por `OfflineDealerTripleProvider` para ejecutar **MPC de SHA-256** real.
//! - **Veredicto binario EIP-712 (`verdict`):** dominio `CambalacheAHB` v`1`, decisión
//!   estrictamente binaria `1` (`aprobado`) o `2` (`rechazado`), compromiso anti-replay
//!   `dealCommitment`, separación de roles y `ecrecover` vía `alloy` (`AHB-VERIF-001`, `AHB-VERIF-002`).
//! - **Nodo efímero (`node`):** máquina de estados estrictamente en RAM, validación on-chain
//!   independiente vía `cambalache_htlc::EvmHtlcAdapter`, consenso unánime 3/3 con `NodeVote`
//!   firmado `Ed25519` y protocolo seguro `delete(self)` (`AHB-LIFE-001..003`, `AHB-DEL-001..002`).
//! - **Orquestador (`orchestrator`):** `ProcessAhbDriver` (3 subprocesos en `127.0.0.1:0`) y
//!   `DockerAhbDriver` (3 contenedores `--read-only` + red efímera destruidos al terminar).
//!
//! ## Frontera de honestidad técnica (`CAMB-PRIN-008`)
//!
//! - La verificación distribuida mediante **MPC de SHA-256** sobre **XSS** es resistente a ataques
//!   cuánticos. Las firmas EVM ECDSA/EIP-712 (`secp256k1`), el intercambio `X25519` y las firmas
//!   de transporte `Ed25519` no son post-cuánticas.
//! - En v1 los 3 nodos corren en el host autoalojado del operador con aislamiento por proceso/contenedor
//!   y entrega E2EE por nodo; la arquitectura HTTP peer-to-peer soporta operadores independientes en v2.

pub mod e2ee;
pub mod error;
pub mod node;
#[cfg(feature = "orchestrator")]
pub mod orchestrator;
pub mod peer_transport;
pub mod types;
pub mod verdict;

pub use e2ee::{
    decrypt_share_for_node, e2ee_hkdf_info, encrypt_share_for_node,
    encrypt_share_for_node_deterministic, E2eeEnvelope, NodeX25519Keypair, E2EE_NONCE_LEN,
    E2EE_SHARE_CIPHERTEXT_LEN,
};
pub use error::AhbError;
pub use node::AhbNodeRuntime;
#[cfg(feature = "orchestrator")]
pub use orchestrator::{
    AhbClusterHandle, AhbClusterSpec, AhbDestroyReport, AhbNodeEndpoint, AhbRuntimeDriver,
    DockerAhbConfig, DockerAhbDriver, ProcessAhbDriver, DOCKER_NODE_INTERNAL_PORT,
    NODE_LISTENING_PREFIX,
};
pub use peer_transport::{
    generate_offline_deal_triples_hex, sign_mpc_round_message, sign_mpc_verified_cert,
    sign_node_vote, verify_mpc_round_message, verify_mpc_verified_cert, verify_node_vote,
    HttpSignedMpcTransport, MpcRoundInbox, StoredTripleProvider,
};
pub use types::{
    canonical_ack_auth_message, canonical_release_auth_message, canonical_share_auth_message,
    compute_hmac_hex, decode_hex_bytes, decode_hex_fixed, encode_hex_0x, short_deal_slug,
    verify_hmac_hex, AckReceivedRequest, AckReceivedResponse, AhbWebhookEvent,
    BootstrapNodeRequest, DealLeg, DeleteSelfRequest, DeleteSelfResponse, MpcRoundMessage,
    MpcVerifiedCert, NodeConfig, NodeInfoResponse, NodeState, NodeVote, RegisterHtlcsRequest,
    RegisterHtlcsResponse, ReleaseResponse, SettlementMode, SubmitShareRequest,
    SubmitShareResponse, SubmitVerdictRequest, SubmitVerdictResponse, VoteAction, WebhookEventKind,
};
pub use verdict::{
    compute_deal_commitment, parse_and_verify_eip191_party, sign_eip191_sync, sign_verdict_sync,
    validate_distinct_roles, verdict_eip712_domain, verdict_signing_hash, verify_eip191_signature,
    verify_verdict_request, Verdict, VerdictDecision, VerdictExpectation, VerifiedVerdict,
    DEAL_COMMITMENT_PREFIX, VERDICT_DOMAIN_NAME, VERDICT_DOMAIN_VERSION,
};
