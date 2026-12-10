use std::env;
use std::fmt;
use std::path::PathBuf;

use alloy::primitives::Address;
use cambalache_htlc::parse_evm_address;
use serde::{Deserialize, Serialize};

use crate::error::ServerError;

/// Chain ID local de pruebas (Anvil) donde únicamente se permite `CAMBALACHE_DEV_WALLETS=true` (`SRV-AUTH-002`).
pub const ANVIL_CHAIN_ID: u64 = 31337;

/// Política de retención local tras `AHB_CLUSTER_DESTROYED` (`SRV-DEAL-003`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetentionMode {
    /// Predeterminado: purga `description`, `verification_condition`, `verifier`, `hashlock_a`, `hashlock_b` y `ahb_cluster_ref`.
    #[default]
    Ephemeral,
    /// Conserva resumen no sensible del historial para el tablero (siempre sin secretos).
    Minimal,
}

impl RetentionMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ephemeral => "ephemeral",
            Self::Minimal => "minimal",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ServerError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ephemeral" => Ok(Self::Ephemeral),
            "minimal" => Ok(Self::Minimal),
            other => Err(ServerError::BadRequest(format!(
                "RETENTION_MODE inválido '{other}': se espera ephemeral | minimal"
            ))),
        }
    }
}

/// Runtime de ejecución para nodos efímeros **AHB** (`SRV-DEPLOY-001`, `SRV-DEPLOY-002`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AhbDriverKind {
    Docker,
    #[default]
    Process,
}

impl AhbDriverKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Docker => "docker",
            Self::Process => "process",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ServerError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "docker" => Ok(Self::Docker),
            "process" => Ok(Self::Process),
            other => Err(ServerError::BadRequest(format!(
                "AHB_DRIVER inválido '{other}': se espera docker | process"
            ))),
        }
    }
}

/// Token soportado expuesto en `GET /api/v1/config` (alineado 1:1 con `apps/web/src/types/cambalache.ts`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupportedTokenConfig {
    pub symbol: String,
    #[serde(default = "default_token_name")]
    pub name: String,
    pub address: String,
    pub decimals: u8,
    #[serde(default)]
    pub is_native: bool,
}

fn default_token_name() -> String {
    "Token ERC-20".to_string()
}

impl SupportedTokenConfig {
    pub fn native_eth() -> Self {
        Self {
            symbol: "ETH".to_string(),
            name: "Ether".to_string(),
            address: Address::ZERO.to_checksum(None),
            decimals: 18,
            is_native: true,
        }
    }
}

/// Respuesta pública segura de `GET /api/v1/config` (`SRV-DEPLOY-002`, `SRV-AUTH-002`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerPublicConfig {
    pub app_name: String,
    pub chain_id: u64,
    pub chain_name: String,
    pub rpc_public_url: String,
    pub htlc_contract_address: String,
    pub supported_tokens: Vec<SupportedTokenConfig>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wallet_connect_project_id: Option<String>,
    pub tangem_enabled: bool,
    pub dev_wallets_enabled: bool,
    pub retention_mode: RetentionMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explorer_url: Option<String>,
    pub version: String,
}

/// Configuración interna del servidor **Cambalache** autoalojado.
#[derive(Clone)]
pub struct ServerConfig {
    pub app_name: String,
    pub app_origin: String,
    pub siwe_domain: String,
    pub bind_addr: String,
    pub database_path: String,
    pub retention_mode: RetentionMode,
    pub session_ttl_secs: u64,
    pub nonce_ttl_secs: u64,
    pub allowed_wallets: Vec<Address>,
    pub chain_id: u64,
    pub chain_name: String,
    pub rpc_url: String,
    pub rpc_public_url: String,
    pub htlc_contract_address: Address,
    pub supported_tokens: Vec<SupportedTokenConfig>,
    pub wallet_connect_project_id: Option<String>,
    pub explorer_url: Option<String>,
    pub ahb_driver: AhbDriverKind,
    pub ahb_node_image: String,
    pub ahb_docker_extra_network: Option<String>,
    pub ahb_docker_rpc_url: Option<String>,
    pub ahb_docker_callback_url: Option<String>,
    /// `host` (predeterminado) o `network`: alcanzar los nodos por nombre en `AHB_DOCKER_EXTRA_NETWORK`.
    pub ahb_docker_reach_by_network: bool,
    pub ahb_callback_base_url: Option<String>,
    pub min_timelock_secs: u64,
    pub safety_margin_secs: u64,
    pub guarantee_extra_secs: u64,
    pub watcher_poll_ms: u64,
    pub ack_grace_ms: u64,
    pub dev_wallets_requested: bool,
    pub static_ui_dir: Option<PathBuf>,
    pub version: String,
}

impl fmt::Debug for ServerConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ServerConfig")
            .field("app_name", &self.app_name)
            .field("app_origin", &self.app_origin)
            .field("siwe_domain", &self.siwe_domain)
            .field("bind_addr", &self.bind_addr)
            .field("retention_mode", &self.retention_mode)
            .field("session_ttl_secs", &self.session_ttl_secs)
            .field("allowed_wallets_count", &self.allowed_wallets.len())
            .field("chain_id", &self.chain_id)
            .field("chain_name", &self.chain_name)
            .field("htlc_contract_address", &self.htlc_contract_address)
            .field("ahb_driver", &self.ahb_driver)
            .field("dev_wallets_enabled", &self.dev_wallets_enabled())
            .field("static_ui_configured", &self.static_ui_dir.is_some())
            .field("version", &self.version)
            .finish()
    }
}

impl ServerConfig {
    /// Evalúa la regla `SRV-AUTH-002`: `devWalletsEnabled` solo puede ser `true` cuando
    /// `CAMBALACHE_DEV_WALLETS=true` **Y** `chainId == 31337`.
    pub fn dev_wallets_enabled(&self) -> bool {
        self.dev_wallets_requested && self.chain_id == ANVIL_CHAIN_ID
    }

    /// Indica si la instancia corre bajo HTTPS (añade `; Secure` a la cookie de sesión `SRV-AUTH-001`).
    pub fn is_https(&self) -> bool {
        self.app_origin
            .trim()
            .to_ascii_lowercase()
            .starts_with("https://")
    }

    /// Verifica membresía contra `ALLOWED_WALLETS` (`SRV-AUTH-002`). Si la lista está vacía, el servidor es abierto.
    pub fn is_wallet_allowed(&self, address: Address) -> bool {
        self.allowed_wallets.is_empty() || self.allowed_wallets.contains(&address)
    }

    /// Genera la vista pública segura devuelta por `GET /api/v1/config` (`SRV-DEPLOY-002`).
    pub fn public_config(&self) -> ServerPublicConfig {
        ServerPublicConfig {
            app_name: self.app_name.clone(),
            chain_id: self.chain_id,
            chain_name: self.chain_name.clone(),
            rpc_public_url: self.rpc_public_url.clone(),
            htlc_contract_address: self.htlc_contract_address.to_checksum(None),
            supported_tokens: self.supported_tokens.clone(),
            wallet_connect_project_id: self.wallet_connect_project_id.clone(),
            tangem_enabled: self.wallet_connect_project_id.is_some(),
            dev_wallets_enabled: self.dev_wallets_enabled(),
            retention_mode: self.retention_mode,
            explorer_url: self.explorer_url.clone(),
            version: self.version.clone(),
        }
    }

    /// Busca metadatos de un token soportado (símbolo y decimales) por su dirección EVM.
    pub fn resolve_token_meta(&self, token: Address) -> (String, u8) {
        if token == Address::ZERO {
            if let Some(found) = self.supported_tokens.iter().find(|t| t.is_native) {
                return (found.symbol.clone(), found.decimals);
            }
            return ("ETH".to_string(), 18);
        }
        let target = token.to_checksum(None);
        if let Some(found) = self
            .supported_tokens
            .iter()
            .find(|t| t.address.eq_ignore_ascii_case(&target))
        {
            return (found.symbol.clone(), found.decimals);
        }
        ("ERC20".to_string(), 18)
    }

    /// Carga la configuración completa desde variables de entorno estándar (`deploy/.env.example`).
    pub fn from_env() -> Result<Self, ServerError> {
        let app_name = env_or("APP_NAME", "Mi Cambalache");
        let app_origin = env_or("APP_ORIGIN", "http://localhost:8080");
        let siwe_domain = env_or("SIWE_DOMAIN", "localhost");
        let bind_addr = env_or("BIND_ADDR", "0.0.0.0:8080");

        let db_raw = env_or("DATABASE_URL", "sqlite://./cambalache.db?mode=rwc");
        let database_path = parse_sqlite_path(&db_raw);

        let retention_mode = RetentionMode::parse(&env_or("RETENTION_MODE", "ephemeral"))?;
        let session_ttl_secs = parse_u64_env("SESSION_TTL_SECS", 86_400)?;
        let nonce_ttl_secs = parse_u64_env("NONCE_TTL_SECS", 300)?;

        let allowed_wallets = parse_allowed_wallets(&env::var("ALLOWED_WALLETS").unwrap_or_default())?;

        let chain_id = parse_u64_env("EVM_CHAIN_ID", ANVIL_CHAIN_ID)?;
        let chain_name = env_or("EVM_CHAIN_NAME", "Anvil Local");
        let rpc_url = env_or("EVM_RPC_URL", "http://127.0.0.1:8545");
        let rpc_public_url = env::var("EVM_RPC_PUBLIC_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| rpc_url.clone());

        let htlc_raw = env_or(
            "HTLC_CONTRACT_ADDRESS",
            "0x5FbDB2315678afecb367f032d93F642f64180aa3",
        );
        let htlc_contract_address = parse_evm_address(&htlc_raw)?;

        let supported_tokens =
            parse_supported_tokens(&env::var("SUPPORTED_TOKENS_JSON").unwrap_or_default())?;

        let wallet_connect_project_id = optional_env("WALLETCONNECT_PROJECT_ID");
        let explorer_url = optional_env("EXPLORER_URL");

        let ahb_driver = AhbDriverKind::parse(&env_or("AHB_DRIVER", "process"))?;
        let ahb_node_image = env_or("AHB_NODE_IMAGE", "cambalache-ahb-node:v1");
        let ahb_docker_extra_network = optional_env("AHB_DOCKER_EXTRA_NETWORK");
        let ahb_docker_rpc_url = optional_env("AHB_DOCKER_RPC_URL");
        let ahb_docker_callback_url = optional_env("AHB_DOCKER_CALLBACK_URL");
        let ahb_callback_base_url = optional_env("AHB_CALLBACK_BASE_URL");
        let ahb_docker_reach_by_network = match env_or("AHB_DOCKER_NODE_ACCESS", "host")
            .to_ascii_lowercase()
            .as_str()
        {
            "host" => false,
            "network" => true,
            other => {
                return Err(ServerError::BadRequest(format!(
                    "AHB_DOCKER_NODE_ACCESS inválido '{other}': se espera host | network"
                )))
            }
        };

        let min_timelock_secs = parse_u64_env("MIN_TIMELOCK_SECS", 180)?;
        let safety_margin_secs = parse_u64_env("SAFETY_MARGIN_SECS", 60)?;
        let guarantee_extra_secs = parse_u64_env("GUARANTEE_EXTRA_SECS", 120)?;
        let watcher_poll_ms = parse_u64_env("AHB_WATCHER_POLL_MS", 1_000)?;
        let ack_grace_ms = parse_u64_env("AHB_ACK_GRACE_MS", 1_000)?;

        let dev_wallets_requested = parse_bool_env("CAMBALACHE_DEV_WALLETS", false);
        let static_ui_dir = optional_env("STATIC_UI_DIR").map(PathBuf::from);

        Ok(Self {
            app_name,
            app_origin,
            siwe_domain,
            bind_addr,
            database_path,
            retention_mode,
            session_ttl_secs,
            nonce_ttl_secs,
            allowed_wallets,
            chain_id,
            chain_name,
            rpc_url,
            rpc_public_url,
            htlc_contract_address,
            supported_tokens,
            wallet_connect_project_id,
            explorer_url,
            ahb_driver,
            ahb_node_image,
            ahb_docker_extra_network,
            ahb_docker_rpc_url,
            ahb_docker_callback_url,
            ahb_docker_reach_by_network,
            ahb_callback_base_url,
            min_timelock_secs,
            safety_margin_secs,
            guarantee_extra_secs,
            watcher_poll_ms,
            ack_grace_ms,
            dev_wallets_requested,
            static_ui_dir,
            version: env!("CARGO_PKG_VERSION").to_string(),
        })
    }
}

/// Normaliza `DATABASE_URL` (`sqlite:///data/cambalache.db?mode=rwc` o ruta directa) a ruta para `rusqlite`.
pub fn parse_sqlite_path(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed == ":memory:" || trimmed == "sqlite::memory:" {
        return ":memory:".to_string();
    }
    let without_scheme = trimmed
        .strip_prefix("sqlite://")
        .or_else(|| trimmed.strip_prefix("sqlite:"))
        .unwrap_or(trimmed);
    let without_query = without_scheme
        .split('?')
        .next()
        .unwrap_or(without_scheme);
    if without_query.is_empty() {
        ":memory:".to_string()
    } else {
        without_query.to_string()
    }
}

pub fn parse_allowed_wallets(raw: &str) -> Result<Vec<Address>, ServerError> {
    let mut out = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        let addr = parse_evm_address(trimmed)?;
        if !out.contains(&addr) {
            out.push(addr);
        }
    }
    Ok(out)
}

pub fn parse_supported_tokens(raw: &str) -> Result<Vec<SupportedTokenConfig>, ServerError> {
    let trimmed = raw.trim();
    let mut parsed: Vec<SupportedTokenConfig> = if trimmed.is_empty() {
        Vec::new()
    } else {
        serde_json::from_str(trimmed).map_err(|e| {
            ServerError::BadRequest(format!("SUPPORTED_TOKENS_JSON inválido: {e}"))
        })?
    };

    for token in &mut parsed {
        let addr = parse_evm_address(&token.address)?;
        token.address = addr.to_checksum(None);
        token.is_native = addr == Address::ZERO;
        if token.name.trim().is_empty() {
            token.name = token.symbol.clone();
        }
    }

    if !parsed.iter().any(|t| t.is_native) {
        parsed.insert(0, SupportedTokenConfig::native_eth());
    }

    Ok(parsed)
}

fn env_or(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

fn optional_env(key: &str) -> Option<String> {
    env::var(key)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn parse_u64_env(key: &str, default: u64) -> Result<u64, ServerError> {
    match optional_env(key) {
        None => Ok(default),
        Some(v) => v
            .parse::<u64>()
            .map_err(|e| ServerError::BadRequest(format!("{key} inválido: {e}"))),
    }
}

fn parse_bool_env(key: &str, default: bool) -> bool {
    match optional_env(key) {
        None => default,
        Some(v) => matches!(
            v.to_ascii_lowercase().as_str(),
            "1" | "true" | "yes" | "on"
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_wallets_strictly_requires_anvil_chain_id() {
        let mut cfg = ServerConfig::from_env().unwrap();
        cfg.dev_wallets_requested = true;
        cfg.chain_id = 31337;
        assert!(cfg.dev_wallets_enabled());
        assert!(cfg.public_config().dev_wallets_enabled);

        // En cualquier otra cadena (Base 8453, Ethereum 1, Sepolia 11155111) se fuerza a false (SRV-AUTH-002)
        for non_local in [1u64, 137, 8453, 11155111] {
            cfg.chain_id = non_local;
            assert!(!cfg.dev_wallets_enabled());
            assert!(!cfg.public_config().dev_wallets_enabled);
        }

        // Si no fue solicitado explícitamente, siempre es false incluso en 31337
        cfg.chain_id = 31337;
        cfg.dev_wallets_requested = false;
        assert!(!cfg.dev_wallets_enabled());
    }

    #[test]
    fn parses_sqlite_urls_and_supported_tokens() {
        assert_eq!(
            parse_sqlite_path("sqlite:///data/cambalache.db?mode=rwc"),
            "/data/cambalache.db"
        );
        assert_eq!(parse_sqlite_path("sqlite::memory:"), ":memory:");

        let tokens = parse_supported_tokens(
            r#"[{"symbol":"USDC","address":"0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512","decimals":6}]"#,
        )
        .unwrap();
        assert_eq!(tokens.len(), 2);
        assert!(tokens[0].is_native);
        assert_eq!(tokens[1].symbol, "USDC");
        assert!(!tokens[1].is_native);
    }
}
