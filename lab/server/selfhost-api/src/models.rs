use cambalache_ahb::{DealLeg as AhbDealLeg, SettlementMode};
use serde::{Deserialize, Serialize};

use crate::config::RetentionMode;
use crate::error::ServerError;

/// Tipo de trato soportado (`SRV-DEAL-001`, alineado con `lab/ui/web-app/src/types/cambalache.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DealKind {
    Bien,
    Servicio,
    ActivoPorActivo,
}

impl DealKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Bien => "bien",
            Self::Servicio => "servicio",
            Self::ActivoPorActivo => "activo_por_activo",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ServerError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "bien" => Ok(Self::Bien),
            "servicio" => Ok(Self::Servicio),
            "activo_por_activo" => Ok(Self::ActivoPorActivo),
            other => Err(ServerError::BadRequest(format!(
                "kind inválido '{other}': se espera bien | servicio | activo_por_activo"
            ))),
        }
    }
}

/// Máquina de estados del trato en el portal (alineada 1:1 con `DealState` de `ui`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DealState {
    Draft,
    Accepted,
    AhbReady,
    SharesPending,
    MpcVerifying,
    FundingPending,
    AwaitingVerifier,
    Approved,
    Released,
    Rejected,
    Expired,
    Aborted,
    DeletingSelf,
    Destroyed,
}

impl DealState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::Accepted => "ACCEPTED",
            Self::AhbReady => "AHB_READY",
            Self::SharesPending => "SHARES_PENDING",
            Self::MpcVerifying => "MPC_VERIFYING",
            Self::FundingPending => "FUNDING_PENDING",
            Self::AwaitingVerifier => "AWAITING_VERIFIER",
            Self::Approved => "APPROVED",
            Self::Released => "RELEASED",
            Self::Rejected => "REJECTED",
            Self::Expired => "EXPIRED",
            Self::Aborted => "ABORTED",
            Self::DeletingSelf => "DELETING_SELF",
            Self::Destroyed => "DESTROYED",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ServerError> {
        match raw {
            "DRAFT" => Ok(Self::Draft),
            "ACCEPTED" => Ok(Self::Accepted),
            "AHB_READY" => Ok(Self::AhbReady),
            "SHARES_PENDING" => Ok(Self::SharesPending),
            "MPC_VERIFYING" => Ok(Self::MpcVerifying),
            "FUNDING_PENDING" => Ok(Self::FundingPending),
            "AWAITING_VERIFIER" => Ok(Self::AwaitingVerifier),
            "APPROVED" => Ok(Self::Approved),
            "RELEASED" => Ok(Self::Released),
            "REJECTED" => Ok(Self::Rejected),
            "EXPIRED" => Ok(Self::Expired),
            "ABORTED" => Ok(Self::Aborted),
            "DELETING_SELF" => Ok(Self::DeletingSelf),
            "DESTROYED" => Ok(Self::Destroyed),
            other => Err(ServerError::Internal(format!(
                "estado de trato desconocido en SQLite: {other}"
            ))),
        }
    }

    pub fn is_cancellable(&self) -> bool {
        matches!(
            self,
            Self::Draft
                | Self::Accepted
                | Self::AhbReady
                | Self::SharesPending
                | Self::MpcVerifying
                | Self::FundingPending
        )
    }
}

/// Estado visible de cada nodo efímero **AHB** en la sala del trato (`EphemeralNodeStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EphemeralNodeStatus {
    Pending,
    Active,
    Wiping,
    Destroyed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EphemeralNodeInfo {
    pub party_id: u8,
    pub label: String,
    pub container_id: String,
    pub x25519_pubkey: String,
    pub ed25519_pubkey: String,
    pub status: EphemeralNodeStatus,
    pub mpc_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthenticatedUser {
    pub address: String,
    pub display_name: String,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthNonceResponse {
    pub nonce: String,
    pub domain: String,
    pub uri: String,
    pub chain_id: u64,
    pub statement: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifySiweRequest {
    pub message: String,
    pub signature: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateProfileRequest {
    #[serde(alias = "display_name")]
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DealLegView {
    pub token: String,
    pub token_symbol: String,
    pub token_decimals: u8,
    pub amount_wei: String,
    pub sender: String,
    pub recipient: String,
    pub timelock_unix: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hashlock: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lock_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim_tx_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refund_tx_hash: Option<String>,
    pub shares_submitted: bool,
    pub funded: bool,
    pub claimed: bool,
    pub refunded: bool,
}

/// Representación completa de un trato alineada 1:1 con `DealRecord` de `lab/ui/web-app/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DealRecord {
    pub id: String,
    pub kind: DealKind,
    pub settlement_mode: SettlementMode,
    pub title: String,
    pub description: String,
    pub verification_condition: String,
    pub party_a: String,
    pub party_a_alias: String,
    pub party_b: String,
    pub party_b_alias: String,
    pub verifier: String,
    pub verifier_alias: String,
    pub chain_id: u64,
    pub rpc_url: String,
    pub htlc_contract_address: String,
    pub leg_a: DealLegView,
    pub leg_b: DealLegView,
    pub timelock_duration_secs: u64,
    pub guarantee_extra_secs: u64,
    pub state: DealState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub verdict_decision: Option<u8>,
    pub mpc_verified: bool,
    pub nodes: Vec<EphemeralNodeInfo>,
    pub created_at: String,
    pub updated_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub destroyed_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDealLegInput {
    pub token: String,
    #[serde(alias = "amount_wei")]
    pub amount_wei: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDealRequest {
    pub kind: DealKind,
    #[serde(alias = "settlement_mode")]
    pub settlement_mode: SettlementMode,
    pub title: String,
    pub description: String,
    #[serde(alias = "verification_condition")]
    pub verification_condition: String,
    #[serde(alias = "party_b_address")]
    pub party_b_address: String,
    #[serde(default, alias = "party_b_alias")]
    pub party_b_alias: Option<String>,
    #[serde(alias = "verifier_address")]
    pub verifier_address: String,
    #[serde(default, alias = "verifier_alias")]
    pub verifier_alias: Option<String>,
    #[serde(alias = "leg_a")]
    pub leg_a: CreateDealLegInput,
    #[serde(alias = "leg_b")]
    pub leg_b: CreateDealLegInput,
    #[serde(alias = "timelock_duration_secs")]
    pub timelock_duration_secs: u64,
    #[serde(default, alias = "guarantee_extra_secs")]
    pub guarantee_extra_secs: Option<u64>,
}

/// Payload opaco recibido en `POST /api/v1/deals/{id}/ahb/node/{party_id}/shares` (`SRV-DEAL-002`).
///
/// Acepta tanto `camelCase` (`ui`) como `snake_case`. Su `Debug` redacta el sobre cifrado.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitShareProxyRequest {
    pub leg: AhbDealLeg,
    #[serde(alias = "hashlock_hex")]
    pub hashlock_hex: String,
    #[serde(alias = "sender_address")]
    pub sender_address: String,
    #[serde(alias = "sender_signature_eip191")]
    pub sender_signature_eip191: String,
    #[serde(alias = "e2ee_ephemeral_pubkey")]
    pub e2ee_ephemeral_pubkey: String,
    pub nonce: String,
    pub ciphertext: String,
}

impl std::fmt::Debug for SubmitShareProxyRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SubmitShareProxyRequest")
            .field("leg", &self.leg)
            .field("hashlock_hex", &self.hashlock_hex)
            .field("sender_address", &self.sender_address)
            .field("ciphertext", &"[REDACTED]")
            .finish()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterHtlcRequest {
    pub leg: AhbDealLeg,
    #[serde(alias = "lock_id")]
    pub lock_id: String,
    #[serde(alias = "tx_hash")]
    pub tx_hash: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmitVerdictProxyRequest {
    #[serde(default, alias = "deal_commitment")]
    pub deal_commitment: Option<String>,
    #[serde(default, alias = "hashlock_a")]
    pub hashlock_a: Option<String>,
    #[serde(default, alias = "hashlock_b")]
    pub hashlock_b: Option<String>,
    pub decision: u8,
    #[serde(alias = "issued_at")]
    pub issued_at: u64,
    #[serde(alias = "expires_at")]
    pub expires_at: u64,
    pub signature: String,
}

/// Elemento en tránsito de `GET /api/v1/deals/{id}/release` (`SRV-DEAL-002`).
/// Jamás se persiste en SQLite ni se registra en logs.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleasedShareItem {
    pub party_id: u8,
    pub total_parties: u8,
    pub share_hex: String,
}

impl std::fmt::Debug for ReleasedShareItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReleasedShareItem")
            .field("party_id", &self.party_id)
            .field("total_parties", &self.total_parties)
            .field("share_hex", &"[REDACTED]")
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DealReleaseResponse {
    pub deal_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leg_a_shares: Option<Vec<ReleasedShareItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leg_b_shares: Option<Vec<ReleasedShareItem>>,
}

impl std::fmt::Debug for DealReleaseResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DealReleaseResponse")
            .field("deal_id", &self.deal_id)
            .field("leg_a_count", &self.leg_a_shares.as_ref().map(Vec::len))
            .field("leg_b_count", &self.leg_b_shares.as_ref().map(Vec::len))
            .finish()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeAckSignature {
    #[serde(alias = "party_id")]
    pub party_id: u8,
    #[serde(alias = "signature_eip191")]
    pub signature: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AckReleaseRequest {
    #[serde(default)]
    pub leg: Option<AhbDealLeg>,
    #[serde(default, alias = "tx_hash")]
    pub tx_hash: Option<String>,
    #[serde(default)]
    pub signature: Option<String>,
    #[serde(default, alias = "node_signatures")]
    pub node_signatures: Vec<NodeAckSignature>,
}

/// Evento SSE en tiempo real alineado 1:1 con `DealSseEvent` en `lab/ui/web-app/`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DealSseEvent {
    #[serde(rename = "type")]
    pub event_type: String,
    pub deal_id: String,
    pub timestamp: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub party_id: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deal: Option<DealRecord>,
}

/// Respuesta de observabilidad `GET /api/v1/health` (`SRV-DEPLOY-002`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub sqlite_ok: bool,
    pub rpc_connected: bool,
    pub contract_verified: bool,
    pub ahb_driver: String,
    pub ahb_driver_ready: bool,
    pub chain_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_block_timestamp: Option<u64>,
    pub retention_mode: RetentionMode,
    pub version: String,
}
