use std::env;
use std::fmt;

use alloy::primitives::Address;
use cambalache_htlc::{parse_bytes32_hex, parse_evm_address};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::AhbError;

type HmacSha256 = Hmac<Sha256>;

/// Modalidades de bloqueo **HTLC** soportadas en Cambalache v1 (tabla 4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettlementMode {
    Intercambio,
    PagoConGarantia,
    GarantiaMutua,
}

impl SettlementMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Intercambio => "intercambio",
            Self::PagoConGarantia => "pago_con_garantia",
            Self::GarantiaMutua => "garantia_mutua",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, AhbError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "intercambio" => Ok(Self::Intercambio),
            "pago_con_garantia" => Ok(Self::PagoConGarantia),
            "garantia_mutua" => Ok(Self::GarantiaMutua),
            other => Err(AhbError::Config(format!(
                "SETTLEMENT_MODE inválido '{other}': se espera intercambio | pago_con_garantia | garantia_mutua"
            ))),
        }
    }

    /// Parte autorizada a generar y enviar los fragmentos **XSS** de `leg` (tabla 4.1).
    pub fn authorized_share_sender(&self, leg: DealLeg, party_a: Address, party_b: Address) -> Address {
        match (self, leg) {
            (Self::Intercambio, DealLeg::A) => party_a,
            (Self::Intercambio, DealLeg::B) => party_b,
            (Self::PagoConGarantia, DealLeg::A | DealLeg::B) => party_a,
            (Self::GarantiaMutua, DealLeg::A) => party_b,
            (Self::GarantiaMutua, DealLeg::B) => party_a,
        }
    }

    /// Par `(sender, recipient)` esperado en el contrato **HTLC** on-chain para `leg` (tabla 4.1).
    pub fn expected_htlc_parties(
        &self,
        leg: DealLeg,
        party_a: Address,
        party_b: Address,
    ) -> (Address, Address) {
        match (self, leg) {
            (Self::Intercambio, DealLeg::A) => (party_a, party_b),
            (Self::Intercambio, DealLeg::B) => (party_b, party_a),
            (Self::PagoConGarantia, DealLeg::A) => (party_a, party_b),
            (Self::PagoConGarantia, DealLeg::B) => (party_b, party_b),
            (Self::GarantiaMutua, DealLeg::A) => (party_a, party_a),
            (Self::GarantiaMutua, DealLeg::B) => (party_b, party_b),
        }
    }
}

/// Pierna del trato (`A` corresponde a `X_A` / `H_A` / `HTLC_A`; `B` a `X_B` / `H_B` / `HTLC_B`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DealLeg {
    #[serde(rename = "A")]
    A,
    #[serde(rename = "B")]
    B,
}

impl DealLeg {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
        }
    }
}

impl fmt::Display for DealLeg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Máquina de estados de un nodo efímero **AHB** (`AHB-LIFE-001`..`003`, `AHB-DEL-001`..`002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NodeState {
    Init,
    SharesReceived,
    MpcVerified,
    HtlcsLocked,
    AwaitingVerifier,
    ApprovedReleasing,
    Released,
    Rejected,
    Expired,
    Aborted,
    DeletingSelf,
    Destroyed,
}

impl NodeState {
    pub fn is_terminal_or_destroying(&self) -> bool {
        matches!(
            self,
            Self::Rejected
                | Self::Expired
                | Self::Aborted
                | Self::DeletingSelf
                | Self::Destroyed
        )
    }
}

/// Acción de consenso intercambiada en `NodeVote` (`AHB-LIFE-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum VoteAction {
    Release,
    Reject,
    Expire,
}

impl VoteAction {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Release => "RELEASE",
            Self::Reject => "REJECT",
            Self::Expire => "EXPIRE",
        }
    }
}

/// Configuración pública e inmutable de un nodo efímero **AHB** (sección 5.4).
#[derive(Clone)]
pub struct NodeConfig {
    pub deal_id: String,
    pub party_id: u8,
    pub total_parties: u8,
    pub bind_addr: String,
    pub peer_urls: Vec<String>,
    pub chain_id: u64,
    pub rpc_url: String,
    pub htlc_contract: Address,
    pub party_a: Address,
    pub party_b: Address,
    pub verifier: Address,
    pub settlement_mode: SettlementMode,
    /// `None` = ETH nativo (`address(0)`); `Some(addr)` = token ERC-20.
    pub expected_token_a: Option<Address>,
    pub expected_amount_a: String,
    pub expected_token_b: Option<Address>,
    pub expected_amount_b: String,
    pub timelock_a: u64,
    pub timelock_b: u64,
    pub safety_margin_secs: u64,
    pub callback_event_url: Option<String>,
    pub callback_hmac_secret: String,
    pub watcher_poll_ms: u64,
    pub ack_grace_ms: u64,
}

impl fmt::Debug for NodeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NodeConfig")
            .field("deal_id", &self.deal_id)
            .field("party_id", &self.party_id)
            .field("total_parties", &self.total_parties)
            .field("bind_addr", &self.bind_addr)
            .field("peer_urls", &self.peer_urls)
            .field("chain_id", &self.chain_id)
            .field("rpc_url", &self.rpc_url)
            .field("htlc_contract", &self.htlc_contract)
            .field("party_a", &self.party_a)
            .field("party_b", &self.party_b)
            .field("verifier", &self.verifier)
            .field("settlement_mode", &self.settlement_mode)
            .field("expected_token_a", &self.expected_token_a)
            .field("expected_amount_a", &self.expected_amount_a)
            .field("expected_token_b", &self.expected_token_b)
            .field("expected_amount_b", &self.expected_amount_b)
            .field("timelock_a", &self.timelock_a)
            .field("timelock_b", &self.timelock_b)
            .field("safety_margin_secs", &self.safety_margin_secs)
            .field("callback_event_url", &self.callback_event_url)
            .field("callback_hmac_secret", &"[REDACTED]")
            .field("watcher_poll_ms", &self.watcher_poll_ms)
            .field("ack_grace_ms", &self.ack_grace_ms)
            .finish()
    }
}

impl NodeConfig {
    /// Carga y valida la configuración del nodo desde variables de entorno estándar (sección 5.4).
    pub fn from_env() -> Result<Self, AhbError> {
        let deal_id = req_env("DEAL_ID")?;
        let party_id: u8 = req_env("PARTY_ID")?
            .parse()
            .map_err(|e| AhbError::Config(format!("PARTY_ID inválido: {e}")))?;
        let total_parties: u8 = env::var("TOTAL_PARTIES")
            .unwrap_or_else(|_| "3".to_string())
            .parse()
            .map_err(|e| AhbError::Config(format!("TOTAL_PARTIES inválido: {e}")))?;

        if total_parties < 2 {
            return Err(AhbError::Config(format!(
                "TOTAL_PARTIES debe ser >= 2 (recibido {total_parties})"
            )));
        }
        if party_id >= total_parties {
            return Err(AhbError::Config(format!(
                "PARTY_ID ({party_id}) debe ser < TOTAL_PARTIES ({total_parties})"
            )));
        }

        let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:9100".to_string());

        let peer_urls_raw = env::var("PEER_URLS").unwrap_or_default();
        let peer_urls: Vec<String> = peer_urls_raw
            .split(',')
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !peer_urls.is_empty() && peer_urls.len() != total_parties as usize {
            return Err(AhbError::Config(format!(
                "PEER_URLS contiene {} entradas, se esperaban {total_parties} (o vacío si se inyecta por bootstrap)",
                peer_urls.len()
            )));
        }

        let chain_id: u64 = req_env("CHAIN_ID")?
            .parse()
            .map_err(|e| AhbError::Config(format!("CHAIN_ID inválido: {e}")))?;
        let rpc_url = req_env("RPC_URL")?;
        let htlc_contract = parse_evm_address(&req_env("HTLC_CONTRACT")?)?;
        let party_a = parse_evm_address(&req_env("PARTY_A_ADDR")?)?;
        let party_b = parse_evm_address(&req_env("PARTY_B_ADDR")?)?;
        let verifier = parse_evm_address(&req_env("VERIFIER_ADDR")?)?;
        crate::verdict::validate_distinct_roles(party_a, party_b, verifier)?;

        let settlement_mode = SettlementMode::parse(&req_env("SETTLEMENT_MODE")?)?;
        let expected_token_a = parse_optional_token(&env::var("EXPECTED_TOKEN_A").unwrap_or_default())?;
        let expected_amount_a = req_env("EXPECTED_AMOUNT_A")?;
        let expected_token_b = parse_optional_token(&env::var("EXPECTED_TOKEN_B").unwrap_or_default())?;
        let expected_amount_b = req_env("EXPECTED_AMOUNT_B")?;

        let timelock_a: u64 = req_env("TIMELOCK_A")?
            .parse()
            .map_err(|e| AhbError::Config(format!("TIMELOCK_A inválido: {e}")))?;
        let timelock_b: u64 = req_env("TIMELOCK_B")?
            .parse()
            .map_err(|e| AhbError::Config(format!("TIMELOCK_B inválido: {e}")))?;
        let safety_margin_secs: u64 = env::var("SAFETY_MARGIN_SECS")
            .unwrap_or_else(|_| "60".to_string())
            .parse()
            .map_err(|e| AhbError::Config(format!("SAFETY_MARGIN_SECS inválido: {e}")))?;

        let callback_event_url = env::var("CALLBACK_EVENT_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let callback_hmac_secret = env::var("CALLBACK_HMAC_SECRET")
            .unwrap_or_else(|_| "cambalache-lab-hmac-secret".to_string());

        let watcher_poll_ms: u64 = env::var("WATCHER_POLL_MS")
            .unwrap_or_else(|_| "500".to_string())
            .parse()
            .map_err(|e| AhbError::Config(format!("WATCHER_POLL_MS inválido: {e}")))?;
        let ack_grace_ms: u64 = env::var("ACK_GRACE_MS")
            .unwrap_or_else(|_| "500".to_string())
            .parse()
            .map_err(|e| AhbError::Config(format!("ACK_GRACE_MS inválido: {e}")))?;

        Ok(Self {
            deal_id,
            party_id,
            total_parties,
            bind_addr,
            peer_urls,
            chain_id,
            rpc_url,
            htlc_contract,
            party_a,
            party_b,
            verifier,
            settlement_mode,
            expected_token_a,
            expected_amount_a,
            expected_token_b,
            expected_amount_b,
            timelock_a,
            timelock_b,
            safety_margin_secs,
            callback_event_url,
            callback_hmac_secret,
            watcher_poll_ms,
            ack_grace_ms,
        })
    }

    /// Exporta la configuración como vector de pares `(clave, valor)` para subprocesos/contenedores.
    pub fn to_env_pairs(&self) -> Vec<(String, String)> {
        let mut vars = vec![
            ("DEAL_ID".to_string(), self.deal_id.clone()),
            ("PARTY_ID".to_string(), self.party_id.to_string()),
            ("TOTAL_PARTIES".to_string(), self.total_parties.to_string()),
            ("BIND_ADDR".to_string(), self.bind_addr.clone()),
            ("PEER_URLS".to_string(), self.peer_urls.join(",")),
            ("CHAIN_ID".to_string(), self.chain_id.to_string()),
            ("RPC_URL".to_string(), self.rpc_url.clone()),
            (
                "HTLC_CONTRACT".to_string(),
                self.htlc_contract.to_checksum(None),
            ),
            ("PARTY_A_ADDR".to_string(), self.party_a.to_checksum(None)),
            ("PARTY_B_ADDR".to_string(), self.party_b.to_checksum(None)),
            ("VERIFIER_ADDR".to_string(), self.verifier.to_checksum(None)),
            (
                "SETTLEMENT_MODE".to_string(),
                self.settlement_mode.as_str().to_string(),
            ),
            (
                "EXPECTED_TOKEN_A".to_string(),
                self.expected_token_a
                    .map(|a| a.to_checksum(None))
                    .unwrap_or_else(|| Address::ZERO.to_checksum(None)),
            ),
            (
                "EXPECTED_AMOUNT_A".to_string(),
                self.expected_amount_a.clone(),
            ),
            (
                "EXPECTED_TOKEN_B".to_string(),
                self.expected_token_b
                    .map(|a| a.to_checksum(None))
                    .unwrap_or_else(|| Address::ZERO.to_checksum(None)),
            ),
            (
                "EXPECTED_AMOUNT_B".to_string(),
                self.expected_amount_b.clone(),
            ),
            ("TIMELOCK_A".to_string(), self.timelock_a.to_string()),
            ("TIMELOCK_B".to_string(), self.timelock_b.to_string()),
            (
                "SAFETY_MARGIN_SECS".to_string(),
                self.safety_margin_secs.to_string(),
            ),
            (
                "CALLBACK_HMAC_SECRET".to_string(),
                self.callback_hmac_secret.clone(),
            ),
            (
                "WATCHER_POLL_MS".to_string(),
                self.watcher_poll_ms.to_string(),
            ),
            ("ACK_GRACE_MS".to_string(), self.ack_grace_ms.to_string()),
        ];

        if let Some(url) = &self.callback_event_url {
            vars.push(("CALLBACK_EVENT_URL".to_string(), url.clone()));
        }
        vars
    }
}

fn req_env(name: &str) -> Result<String, AhbError> {
    env::var(name)
        .map(|v| v.trim().to_string())
        .ok()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| AhbError::Config(format!("variable de entorno obligatoria faltante: {name}")))
}

fn parse_optional_token(raw: &str) -> Result<Option<Address>, AhbError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case("native") {
        return Ok(None);
    }
    let addr = parse_evm_address(trimmed)?;
    if addr == Address::ZERO {
        Ok(None)
    } else {
        Ok(Some(addr))
    }
}

/// Certificado efímero firmado con `Ed25519` al completar **MPC de SHA-256** (`AHB-LIFE-002`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MpcVerifiedCert {
    pub deal_id: String,
    pub party_id: u8,
    pub hashlock_a: String,
    pub hashlock_b: String,
    pub signature_hex: String,
}

/// Respuesta pública de `GET /node/info` (cero secretos).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeInfoResponse {
    pub party_id: u8,
    pub total_parties: u8,
    pub deal_id: String,
    pub state: NodeState,
    pub x25519_pubkey: String,
    pub ed25519_pubkey: String,
    pub hashlock_a: Option<String>,
    pub hashlock_b: Option<String>,
    pub mpc_verified: bool,
    pub mpc_certificate: Option<MpcVerifiedCert>,
    pub triples_loaded: bool,
    pub htlcs_locked: bool,
    pub lock_id_a: Option<String>,
    pub lock_id_b: Option<String>,
    pub verdict_decision: Option<u8>,
    pub votes_received: usize,
    pub ack_a: bool,
    pub ack_b: bool,
}

/// Petición interna autenticada por HMAC (`POST /node/internal/bootstrap`) para provisionar
/// en RAM los triples de Beaver offline (y opcionalmente las `peer_urls` efímeras en `ProcessAhbDriver`).
#[derive(Clone, Serialize, Deserialize)]
pub struct BootstrapNodeRequest {
    #[serde(default)]
    pub peer_urls: Option<Vec<String>>,
    /// Triples de Beaver de fase offline para pierna A (12 bytes LE por triple en hex).
    pub triples_a_hex: String,
    /// Triples de Beaver de fase offline para pierna B (12 bytes LE por triple en hex).
    pub triples_b_hex: String,
}

impl fmt::Debug for BootstrapNodeRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BootstrapNodeRequest")
            .field("peer_urls", &self.peer_urls)
            .field("triples_a_hex", &"[REDACTED]")
            .field("triples_b_hex", &"[REDACTED]")
            .finish()
    }
}

/// Petición `POST /node/shares` con sobre E2EE y firma EIP-191 del remitente autorizado (`AHB-LIFE-002`).
#[derive(Clone, Serialize, Deserialize)]
pub struct SubmitShareRequest {
    pub leg: DealLeg,
    pub hashlock_hex: String,
    pub sender_address: String,
    pub sender_signature_eip191: String,
    pub e2ee_ephemeral_pubkey: String,
    pub nonce: String,
    pub ciphertext: String,
}

impl fmt::Debug for SubmitShareRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SubmitShareRequest")
            .field("leg", &self.leg)
            .field("hashlock_hex", &self.hashlock_hex)
            .field("sender_address", &self.sender_address)
            .field("ciphertext", &"[REDACTED]")
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitShareResponse {
    pub party_id: u8,
    pub leg: DealLeg,
    pub state: NodeState,
    pub mpc_triggered: bool,
}

/// Mensaje de ronda MPC firmado con `Ed25519` (`POST /node/mpc/round`).
#[derive(Clone, Serialize, Deserialize)]
pub struct MpcRoundMessage {
    pub deal_id: String,
    pub session_id: String,
    pub round_id: u32,
    pub sender_party_id: u8,
    pub payload_hex: String,
    pub signature_hex: String,
}

impl fmt::Debug for MpcRoundMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MpcRoundMessage")
            .field("deal_id", &self.deal_id)
            .field("session_id", &self.session_id)
            .field("round_id", &self.round_id)
            .field("sender_party_id", &self.sender_party_id)
            .field("payload_hex", &"[REDACTED]")
            .finish()
    }
}

/// Voto de consenso unánime firmado con `Ed25519` (`POST /node/vote`, `AHB-LIFE-003`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeVote {
    pub deal_id: String,
    pub party_id: u8,
    pub verdict_hash: String,
    pub action: VoteAction,
    pub signature_hex: String,
}

/// Petición `POST /node/htlcs/register`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterHtlcsRequest {
    pub lock_id_a: String,
    pub lock_id_b: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterHtlcsResponse {
    pub party_id: u8,
    pub state: NodeState,
    pub lock_id_a: String,
    pub lock_id_b: String,
    pub block_timestamp: u64,
    pub remaining_margin_secs: u64,
}

/// Petición `POST /node/verdict` con veredicto binario EIP-712 (`AHB-VERIF-001`, `AHB-VERIF-002`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitVerdictRequest {
    pub deal_commitment: String,
    pub hashlock_a: String,
    pub hashlock_b: String,
    pub decision: u8,
    pub issued_at: u64,
    pub expires_at: u64,
    pub signature: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubmitVerdictResponse {
    pub party_id: u8,
    pub state: NodeState,
    pub decision: u8,
    pub verdict_hash: String,
    pub votes_received: usize,
    pub deleting_self: bool,
}

/// Respuesta de `GET /node/release`: libera simultáneamente ambos fragmentos de este nodo (`AHB-LIFE-003`).
#[derive(Clone, Serialize, Deserialize)]
pub struct ReleaseResponse {
    pub deal_id: String,
    pub party_id: u8,
    pub total_parties: u8,
    pub state: NodeState,
    pub share_a_hex: String,
    pub share_b_hex: String,
    pub hashlock_a: String,
    pub hashlock_b: String,
}

impl fmt::Debug for ReleaseResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReleaseResponse")
            .field("deal_id", &self.deal_id)
            .field("party_id", &self.party_id)
            .field("total_parties", &self.total_parties)
            .field("state", &self.state)
            .field("share_a_hex", &"[REDACTED]")
            .field("share_b_hex", &"[REDACTED]")
            .field("hashlock_a", &self.hashlock_a)
            .field("hashlock_b", &self.hashlock_b)
            .finish()
    }
}

/// Petición `POST /node/ack-received` firmada EIP-191 por Parte A o Parte B (`AHB-DEL-001`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AckReceivedRequest {
    pub sender_address: String,
    pub signature_eip191: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AckReceivedResponse {
    pub party_id: u8,
    pub state: NodeState,
    pub ack_a: bool,
    pub ack_b: bool,
}

/// Petición `POST /node/delete-self`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DeleteSelfRequest {
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeleteSelfResponse {
    pub party_id: u8,
    pub state: NodeState,
    pub reason: String,
}

/// Eventos firmados HMAC-SHA256 emitidos por los nodos y el orquestador (`AHB-DEL-002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WebhookEventKind {
    MpcVerified,
    HtlcsLocked,
    Released,
    Rejected,
    Expired,
    Aborted,
    AhbNodeSelfDestructing,
    AhbClusterDestroyed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AhbWebhookEvent {
    pub event: WebhookEventKind,
    pub deal_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub party_id: Option<u8>,
    pub state: NodeState,
    pub reason: String,
    pub zeroized: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub destroyed_nodes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub removed_network: Option<String>,
    pub timestamp_unix: u64,
}

/// Calcula la etiqueta HMAC-SHA256 en hex con prefijo `0x` sobre `body`.
pub fn compute_hmac_hex(secret: &str, body: &[u8]) -> Result<String, AhbError> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| AhbError::Internal(format!("clave HMAC inválida: {e}")))?;
    mac.update(body);
    let tag = mac.finalize().into_bytes();
    Ok(format!("0x{}", hex::encode(tag)))
}

/// Verifica una firma HMAC-SHA256 en tiempo constante.
pub fn verify_hmac_hex(secret: &str, body: &[u8], provided_hex: &str) -> Result<bool, AhbError> {
    let provided = parse_bytes32_hex(provided_hex)
        .map_err(|e| AhbError::Forbidden(format!("cabecera HMAC malformada: {e}")))?;
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| AhbError::Internal(format!("clave HMAC inválida: {e}")))?;
    mac.update(body);
    Ok(mac.verify_slice(&provided).is_ok())
}

/// Mensaje canónico firmado por EIP-191 al entregar un fragmento E2EE (`POST /node/shares`).
pub fn canonical_share_auth_message(
    deal_id: &str,
    party_id: u8,
    leg: DealLeg,
    hashlock: &[u8; 32],
    e2ee_ephemeral_pubkey: &[u8; 32],
    nonce: &[u8; 12],
    ciphertext: &[u8],
) -> String {
    let mut hasher = Sha256::new();
    hasher.update(e2ee_ephemeral_pubkey);
    hasher.update(nonce);
    hasher.update(ciphertext);
    let env_hash = hex::encode(hasher.finalize());
    format!(
        "cambalache-ahb-share-auth-v1|{deal_id}|{party_id}|{leg}|0x{}|0x{env_hash}",
        hex::encode(hashlock)
    )
}

/// Mensaje canónico firmado por EIP-191 para autenticar `GET /node/release`.
pub fn canonical_release_auth_message(deal_id: &str, party_id: u8) -> String {
    format!("cambalache-ahb-release-v1|{deal_id}|{party_id}")
}

/// Mensaje canónico firmado por EIP-191 para confirmar recepción (`POST /node/ack-received`).
pub fn canonical_ack_auth_message(deal_id: &str, party_id: u8) -> String {
    format!("cambalache-ahb-ack-v1|{deal_id}|{party_id}")
}

/// Decodifica una cadena hexadecimal (con o sin `0x`) a `Vec<u8>`.
pub fn decode_hex_bytes(input: &str) -> Result<Vec<u8>, AhbError> {
    let trimmed = input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
        .unwrap_or(input);
    hex::decode(trimmed).map_err(|e| AhbError::BadRequest(format!("hex inválido: {e}")))
}

/// Decodifica una cadena hexadecimal de longitud exacta `N` bytes.
pub fn decode_hex_fixed<const N: usize>(input: &str, field: &str) -> Result<[u8; N], AhbError> {
    let bytes = decode_hex_bytes(input)?;
    if bytes.len() != N {
        return Err(AhbError::BadRequest(format!(
            "campo '{field}' inválido: se esperaban {N} bytes, se recibieron {}",
            bytes.len()
        )));
    }
    let mut out = [0u8; N];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// Formatea bytes como cadena hexadecimal con prefijo `0x`.
pub fn encode_hex_0x(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(bytes))
}

/// Normaliza un `deal_id` a un sufijo seguro para nombres de red/contenedores Docker (12 chars alfanuméricos).
pub fn short_deal_slug(deal_id: &str) -> String {
    let digest = Sha256::digest(deal_id.as_bytes());
    hex::encode(&digest[..6])
}
