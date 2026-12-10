use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use alloy::primitives::Address;
use cambalache_ahb::{
    AhbClusterHandle, AhbRuntimeDriver, DealLeg as AhbDealLeg, DockerAhbConfig, DockerAhbDriver,
    DockerNodeAccess,
    ProcessAhbDriver,
};
use cambalache_htlc::{parse_evm_address, EvmHtlcAdapter, HtlcReader};
use chrono::Utc;
use tokio::sync::{broadcast, RwLock};

use crate::config::{AhbDriverKind, ServerConfig};
use crate::db::{Database, DealRow};
use crate::error::ServerError;
use crate::models::{
    DealLegView, DealRecord, DealSseEvent, DealState, EphemeralNodeInfo, EphemeralNodeStatus,
};

/// Estado en RAM de un clúster efímero **AHB** activo para un trato.
///
/// Jamás almacena `preimages`, fragmentos **XSS** ni claves privadas efímeras de los nodos (`SRV-DEAL-002`).
#[derive(Debug, Clone)]
pub struct ActiveDealCluster {
    pub handle: AhbClusterHandle,
    pub node_statuses: [EphemeralNodeStatus; 3],
    pub node_mpc_verified: [bool; 3],
    pub shares_a_received: [bool; 3],
    pub shares_b_received: [bool; 3],
    pub cleanup_started: bool,
}

impl ActiveDealCluster {
    pub fn from_handle(handle: AhbClusterHandle) -> Self {
        Self {
            handle,
            node_statuses: [EphemeralNodeStatus::Active; 3],
            node_mpc_verified: [false; 3],
            shares_a_received: [false; 3],
            shares_b_received: [false; 3],
            cleanup_started: false,
        }
    }

    pub fn node_infos(&self) -> Vec<EphemeralNodeInfo> {
        self.handle
            .nodes
            .iter()
            .map(|node| {
                let idx = (node.party_id as usize).min(2);
                EphemeralNodeInfo {
                    party_id: node.party_id,
                    label: format!("Nodo temporal {}", node.party_id + 1),
                    container_id: node.name.clone(),
                    x25519_pubkey: node.x25519_pubkey.clone(),
                    ed25519_pubkey: node.ed25519_pubkey.clone(),
                    status: self.node_statuses[idx],
                    mpc_verified: self.node_mpc_verified[idx],
                }
            })
            .collect()
    }
}

/// Estado compartido del servidor **Cambalache** autoalojado.
#[derive(Clone)]
pub struct AppState {
    pub config: ServerConfig,
    pub db: Database,
    pub htlc_adapter: EvmHtlcAdapter,
    pub ahb_driver: Arc<dyn AhbRuntimeDriver>,
    pub ahb_driver_ready: bool,
    pub http: reqwest::Client,
    pub callback_base_url: Arc<RwLock<Option<String>>>,
    pub active_clusters: Arc<RwLock<HashMap<String, ActiveDealCluster>>>,
    pub sse_channels: Arc<RwLock<HashMap<String, broadcast::Sender<DealSseEvent>>>>,
}

impl AppState {
    /// Inicializa el estado completo a partir de `ServerConfig`, resolviendo el driver **AHB** configurado.
    pub async fn from_config(config: ServerConfig) -> Result<Self, ServerError> {
        let db = Database::open(&config.database_path)?;
        let htlc_adapter =
            EvmHtlcAdapter::new(&config.rpc_url, config.htlc_contract_address, config.chain_id)?;

        let (ahb_driver, ahb_driver_ready): (Arc<dyn AhbRuntimeDriver>, bool) =
            match config.ahb_driver {
                AhbDriverKind::Process => {
                    let bin_opt = discover_ahb_node_binary();
                    let ready = bin_opt.is_some();
                    let driver = match bin_opt {
                        Some(path) => ProcessAhbDriver::new(path)?,
                        None => ProcessAhbDriver::discover()?,
                    };
                    (Arc::new(driver), ready)
                }
                AhbDriverKind::Docker => {
                    let docker_cfg = DockerAhbConfig {
                        image: config.ahb_node_image.clone(),
                        extra_network: config.ahb_docker_extra_network.clone(),
                        container_rpc_url: config.ahb_docker_rpc_url.clone(),
                        container_callback_url: config.ahb_docker_callback_url.clone(),
                        node_access: if config.ahb_docker_reach_by_network {
                            DockerNodeAccess::ExtraNetwork
                        } else {
                            DockerNodeAccess::HostPort
                        },
                        ..DockerAhbConfig::default()
                    };
                    let driver = DockerAhbDriver::connect(docker_cfg).await?;
                    (Arc::new(driver), true)
                }
            };

        Self::with_components(config, db, htlc_adapter, ahb_driver, ahb_driver_ready)
    }

    /// Construye `AppState` inyectando explícitamente `Database`, `EvmHtlcAdapter` y `AhbRuntimeDriver`.
    pub fn with_components(
        config: ServerConfig,
        db: Database,
        htlc_adapter: EvmHtlcAdapter,
        ahb_driver: Arc<dyn AhbRuntimeDriver>,
        ahb_driver_ready: bool,
    ) -> Result<Self, ServerError> {
        let http = reqwest::Client::builder()
            .tcp_nodelay(true)
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| ServerError::Internal(format!("no se pudo crear cliente HTTP: {e}")))?;

        let initial_callback = config.ahb_callback_base_url.clone();

        Ok(Self {
            config,
            db,
            htlc_adapter,
            ahb_driver,
            ahb_driver_ready,
            http,
            callback_base_url: Arc::new(RwLock::new(initial_callback)),
            active_clusters: Arc::new(RwLock::new(HashMap::new())),
            sse_channels: Arc::new(RwLock::new(HashMap::new())),
        })
    }

    /// Configura la URL base interna para webhooks `/api/v1/internal/ahb-events` (útil con puerto efímero `:0`).
    pub async fn set_callback_base_url(&self, base_url: impl Into<String>) {
        let cleaned = base_url.into().trim_end_matches('/').to_string();
        *self.callback_base_url.write().await = Some(cleaned);
    }

    /// Construye la URL completa del webhook interno para nodos **AHB**.
    pub async fn internal_webhook_url(&self) -> Option<String> {
        if let Some(base) = self.callback_base_url.read().await.as_ref() {
            return Some(format!("{base}/api/v1/internal/ahb-events"));
        }
        None
    }

    /// Obtiene o crea el canal broadcast SSE para un trato.
    pub async fn subscribe_deal_sse(&self, deal_id: &str) -> broadcast::Receiver<DealSseEvent> {
        let mut channels = self.sse_channels.write().await;
        let tx = channels
            .entry(deal_id.to_string())
            .or_insert_with(|| broadcast::channel(64).0);
        tx.subscribe()
    }

    /// Emite un evento SSE a todos los participantes suscritos a `deal_id`.
    pub async fn emit_deal_event(
        &self,
        deal_id: &str,
        event_type: &str,
        party_id: Option<u8>,
        deal: Option<DealRecord>,
    ) {
        let tx_opt = self.sse_channels.read().await.get(deal_id).cloned();
        if let Some(tx) = tx_opt {
            let _ = tx.send(DealSseEvent {
                event_type: event_type.to_string(),
                deal_id: deal_id.to_string(),
                timestamp: Utc::now().to_rfc3339(),
                party_id,
                deal,
            });
        }
    }

    /// Consulta el timestamp de cadena actual con fallback seguro al reloj del sistema.
    pub async fn current_chain_or_wall_timestamp(&self) -> u64 {
        if let Ok(ts) = self.htlc_adapter.current_block_timestamp().await {
            return ts;
        }
        Utc::now().timestamp().max(0) as u64
    }

    /// Proyecta un `DealRow` de SQLite + estado vivo del clúster **AHB** en el contrato JSON `DealRecord`.
    pub async fn build_deal_record(&self, row: &DealRow) -> Result<DealRecord, ServerError> {
        let party_a_addr = parse_evm_address(&row.party_a)?;
        let party_b_addr = parse_evm_address(&row.party_b)?;
        let token_a_addr = parse_evm_address(&row.token_a)?;
        let token_b_addr = parse_evm_address(&row.token_b)?;

        let (sender_a, recipient_a) = row.settlement_mode.expected_htlc_parties(
            AhbDealLeg::A,
            party_a_addr,
            party_b_addr,
        );
        let (sender_b, recipient_b) = row.settlement_mode.expected_htlc_parties(
            AhbDealLeg::B,
            party_a_addr,
            party_b_addr,
        );

        let (sym_a, dec_a) = self.config.resolve_token_meta(token_a_addr);
        let (sym_b, dec_b) = self.config.resolve_token_meta(token_b_addr);

        let party_a_alias = self.resolve_alias(&row.party_a, None);
        let party_b_alias = self.resolve_alias(&row.party_b, row.party_b_alias_hint.as_deref());
        let (verifier_str, verifier_alias) = match &row.verifier {
            Some(addr) => (
                addr.clone(),
                self.resolve_alias(addr, row.verifier_alias_hint.as_deref()),
            ),
            None => (String::new(), String::new()),
        };

        let nodes = {
            let guard = self.active_clusters.read().await;
            if let Some(active) = guard.get(&row.id) {
                active.node_infos()
            } else if row.state == DealState::Destroyed {
                (0u8..3)
                    .map(|pid| EphemeralNodeInfo {
                        party_id: pid,
                        label: format!("Nodo temporal {}", pid + 1),
                        container_id: "destroyed".to_string(),
                        x25519_pubkey: String::new(),
                        ed25519_pubkey: String::new(),
                        status: EphemeralNodeStatus::Destroyed,
                        mpc_verified: row.mpc_verified,
                    })
                    .collect()
            } else {
                Vec::new()
            }
        };

        Ok(DealRecord {
            id: row.id.clone(),
            kind: row.kind,
            settlement_mode: row.settlement_mode,
            title: row.title.clone(),
            description: row.description.clone().unwrap_or_default(),
            verification_condition: row.verification_condition.clone().unwrap_or_default(),
            party_a: row.party_a.clone(),
            party_a_alias,
            party_b: row.party_b.clone(),
            party_b_alias,
            verifier: verifier_str,
            verifier_alias,
            chain_id: self.config.chain_id,
            rpc_url: self.config.rpc_public_url.clone(),
            htlc_contract_address: self.config.htlc_contract_address.to_checksum(None),
            leg_a: DealLegView {
                token: row.token_a.clone(),
                token_symbol: sym_a,
                token_decimals: dec_a,
                amount_wei: row.amount_a.clone(),
                sender: sender_a.to_checksum(None),
                recipient: recipient_a.to_checksum(None),
                timelock_unix: row.timelock_a,
                hashlock: row.hashlock_a.clone(),
                lock_id: row.lock_id_a.clone(),
                tx_hash: row.tx_hash_a.clone(),
                claim_tx_hash: row.claim_tx_hash_a.clone(),
                refund_tx_hash: None,
                shares_submitted: row.shares_submitted_a,
                funded: row.lock_id_a.is_some(),
                claimed: row.claim_tx_hash_a.is_some(),
                refunded: false,
            },
            leg_b: DealLegView {
                token: row.token_b.clone(),
                token_symbol: sym_b,
                token_decimals: dec_b,
                amount_wei: row.amount_b.clone(),
                sender: sender_b.to_checksum(None),
                recipient: recipient_b.to_checksum(None),
                timelock_unix: row.timelock_b,
                hashlock: row.hashlock_b.clone(),
                lock_id: row.lock_id_b.clone(),
                tx_hash: row.tx_hash_b.clone(),
                claim_tx_hash: row.claim_tx_hash_b.clone(),
                refund_tx_hash: None,
                shares_submitted: row.shares_submitted_b,
                funded: row.lock_id_b.is_some(),
                claimed: row.claim_tx_hash_b.is_some(),
                refunded: false,
            },
            timelock_duration_secs: row.timelock_duration_secs,
            guarantee_extra_secs: row.guarantee_extra_secs,
            state: row.state,
            verdict_decision: row.verdict_decision,
            mpc_verified: row.mpc_verified,
            nodes,
            created_at: row.created_at.clone(),
            updated_at: row.updated_at.clone(),
            destroyed_at: row.destroyed_at.clone(),
        })
    }

    /// Aplica `RETENTION_MODE` (`SRV-DEAL-003`), marca el trato `DESTROYED` y emite `AHB_CLUSTER_DESTROYED` por SSE.
    pub async fn finalize_cluster_destroyed(&self, deal_id: &str) -> Result<Option<DealRecord>, ServerError> {
        let already_destroyed = {
            match self.db.get_deal(deal_id)? {
                Some(row) => row.state == DealState::Destroyed,
                None => return Ok(None),
            }
        };

        if let Some(active) = self.active_clusters.write().await.get_mut(deal_id) {
            active.node_statuses = [EphemeralNodeStatus::Destroyed; 3];
        }

        if !already_destroyed {
            let now_iso = Utc::now().to_rfc3339();
            self.db
                .finalize_deal_destroyed(deal_id, self.config.retention_mode, &now_iso)?;
        }

        self.active_clusters.write().await.remove(deal_id);

        let Some(row) = self.db.get_deal(deal_id)? else {
            return Ok(None);
        };
        let record = self.build_deal_record(&row).await?;
        if !already_destroyed {
            self.emit_deal_event(deal_id, "AHB_CLUSTER_DESTROYED", None, Some(record.clone()))
                .await;
        }
        Ok(Some(record))
    }

    fn resolve_alias(&self, address: &str, hint: Option<&str>) -> String {
        if let Ok(Some(user)) = self.db.get_user(address) {
            if !user.display_name.trim().is_empty() {
                return user.display_name;
            }
        }
        if let Some(h) = hint.map(str::trim).filter(|s| !s.is_empty()) {
            return h.to_string();
        }
        shorten_address(address)
    }
}

/// Acorta una dirección EVM como alias por defecto legible (`0x1234...abcd`).
pub fn shorten_address(address: &str) -> String {
    if address.len() < 12 {
        return address.to_string();
    }
    format!("{}...{}", &address[..6], &address[address.len() - 4..])
}

/// Resuelve la ubicación del binario `cambalache-ahb-node` para `ProcessAhbDriver` sin exponer rutas en logs.
pub fn discover_ahb_node_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("CAMBALACHE_AHB_NODE_BIN") {
        let p = PathBuf::from(explicit);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let candidate = dir.join("cambalache-ahb-node");
            if candidate.is_file() {
                return Some(candidate);
            }
            if let Some(parent) = dir.parent() {
                let candidate = parent.join("cambalache-ahb-node");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for profile in ["release", "debug"] {
        let candidate = manifest_dir
            .join("../../target")
            .join(profile)
            .join("cambalache-ahb-node");
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for entry in std::env::split_paths(&path_var) {
            let candidate = entry.join("cambalache-ahb-node");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }

    None
}

/// Verifica si una dirección pertenece al trato (`party_a`, `party_b` o `verifier` si no fue purgado).
pub fn is_deal_member(row: &DealRow, addr: Address) -> bool {
    let checksum = addr.to_checksum(None);
    row.party_a.eq_ignore_ascii_case(&checksum)
        || row.party_b.eq_ignore_ascii_case(&checksum)
        || row
            .verifier
            .as_deref()
            .is_some_and(|v| v.eq_ignore_ascii_case(&checksum))
}
