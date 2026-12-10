//! Adaptador de solo lectura agnóstico de cadena para los contratos **HTLC** de Cambalache.
//!
//! Cumple `CONT-ADAPT-001` y `CAMB-PRIN-001`:
//! - Expone el puerto `HtlcReader` (`get_lock`, `current_block_timestamp`) tipado con `ChainKind`
//!   y preparado para incorporar Solana en v2.
//! - Ningún tipo ni función en este crate custodia llaves privadas ni firma transacciones de fondos.

use alloy::eips::BlockNumberOrTag;
use alloy::primitives::{Address, FixedBytes, U256};
use alloy::providers::{Provider, ProviderBuilder, RootProvider};
use alloy::sol;
use alloy::sol_types::SolValue;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use url::Url;

sol! {
    #[sol(rpc)]
    interface ICambalacheHTLC {
        #[derive(Debug)]
        enum LockStatus {
            NONE,
            LOCKED,
            CLAIMED,
            REFUNDED
        }

        #[derive(Debug)]
        struct Lock {
            address sender;
            address recipient;
            address token;
            uint256 amount;
            bytes32 hashlock;
            uint64 timelock;
            LockStatus status;
        }

        function getLock(bytes32 lockId) external view returns (Lock memory);
    }
}

/// Cadena soportada por el puerto `HtlcReader` (preparado para añadir Solana en v2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChainKind {
    Evm { chain_id: u64 },
    // Futuro v2: Solana { cluster: String },
}

/// Estado observable de un bloqueo **HTLC** en cadena pública.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OnChainLockStatus {
    None,
    Locked,
    Claimed,
    Refunded,
}

impl TryFrom<u8> for OnChainLockStatus {
    type Error = HtlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::None),
            1 => Ok(Self::Locked),
            2 => Ok(Self::Claimed),
            3 => Ok(Self::Refunded),
            other => Err(HtlcError::UnknownLockStatus(other)),
        }
    }
}

impl TryFrom<ICambalacheHTLC::LockStatus> for OnChainLockStatus {
    type Error = HtlcError;

    fn try_from(value: ICambalacheHTLC::LockStatus) -> Result<Self, Self::Error> {
        match value {
            ICambalacheHTLC::LockStatus::NONE => Ok(Self::None),
            ICambalacheHTLC::LockStatus::LOCKED => Ok(Self::Locked),
            ICambalacheHTLC::LockStatus::CLAIMED => Ok(Self::Claimed),
            ICambalacheHTLC::LockStatus::REFUNDED => Ok(Self::Refunded),
            ICambalacheHTLC::LockStatus::__Invalid => Err(HtlcError::UnknownLockStatus(u8::MAX)),
        }
    }
}

/// Vista normalizada e independiente de cadena de un bloqueo en `CambalacheHTLC`.
///
/// No contiene metadatos de negocio ni dirección del **Verificador** (`CAMB-PRIN-004`, `CONT-HTLC-004`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnChainLock {
    #[serde(with = "hex_bytes32")]
    pub lock_id: [u8; 32],
    pub sender: String,
    pub recipient: String,
    /// `None` representa moneda nativa (`address(0)` en EVM); `Some(addr)` representa ERC-20.
    pub token: Option<String>,
    /// Monto en unidades mínimas (wei / unidades base del token) en decimal exacto.
    pub amount_wei: String,
    #[serde(with = "hex_bytes32")]
    pub hashlock: [u8; 32],
    pub timelock_unix: u64,
    pub status: OnChainLockStatus,
}

/// Errores del adaptador de lectura `HtlcReader`.
#[derive(Debug, Error)]
pub enum HtlcError {
    #[error("URL de RPC inválida: {0}")]
    InvalidRpcUrl(String),

    #[error("dirección EVM inválida: {0}")]
    InvalidAddress(String),

    #[error("valor bytes32 hexadecimal inválido: {0}")]
    InvalidBytes32(String),

    #[error("no existe código desplegado en la dirección de contrato {0}")]
    ContractNotDeployed(String),

    #[error("el bloque más reciente no fue devuelto por el nodo RPC")]
    LatestBlockUnavailable,

    #[error("código de estado LockStatus desconocido: {0}")]
    UnknownLockStatus(u8),

    #[error("error de transporte o RPC EVM: {0}")]
    Rpc(String),

    #[error("error de contrato o decodificación ABI: {0}")]
    Contract(String),
}

/// Puerto de solo lectura agnóstico de cadena consumido por el **AHB** y el servidor Cambalache.
///
/// Garantiza cero custodia (`CAMB-PRIN-001`, `CONT-ADAPT-001`): jamás firma ni envía transacciones.
#[async_trait]
pub trait HtlcReader: Send + Sync {
    /// Identifica la cadena subyacente de este lector.
    fn chain_kind(&self) -> ChainKind;

    /// Consulta el estado actual de un bloqueo por su `lock_id` de 32 bytes.
    async fn get_lock(&self, lock_id: [u8; 32]) -> Result<OnChainLock, HtlcError>;

    /// Obtiene la marca de tiempo Unix (segundos) del bloque más reciente confirmado.
    async fn current_block_timestamp(&self) -> Result<u64, HtlcError>;
}

/// Implementación de solo lectura sobre EVM usando `alloy` (`CONT-ADAPT-001`).
#[derive(Clone)]
pub struct EvmHtlcAdapter {
    provider: RootProvider,
    contract_address: Address,
    chain_id: u64,
}

impl EvmHtlcAdapter {
    /// Crea un adaptador HTTP de solo lectura con `chain_id` conocido sin efectuar llamadas de red.
    pub fn new(rpc_url: &str, contract_address: Address, chain_id: u64) -> Result<Self, HtlcError> {
        let parsed = Url::parse(rpc_url).map_err(|e| HtlcError::InvalidRpcUrl(e.to_string()))?;
        let provider = ProviderBuilder::default().connect_http(parsed);
        Ok(Self {
            provider,
            contract_address,
            chain_id,
        })
    }

    /// Crea un adaptador HTTP consultando `eth_chainId` y verificando que exista bytecode en `contract_address`.
    pub async fn connect(rpc_url: &str, contract_address: Address) -> Result<Self, HtlcError> {
        let parsed = Url::parse(rpc_url).map_err(|e| HtlcError::InvalidRpcUrl(e.to_string()))?;
        let provider = ProviderBuilder::default().connect_http(parsed);

        let chain_id = provider
            .get_chain_id()
            .await
            .map_err(|e| HtlcError::Rpc(e.to_string()))?;

        let adapter = Self {
            provider,
            contract_address,
            chain_id,
        };

        if !adapter.verify_contract_deployed().await? {
            return Err(HtlcError::ContractNotDeployed(
                contract_address.to_checksum(None),
            ));
        }

        Ok(adapter)
    }

    /// Dirección del contrato `CambalacheHTLC` objetivo.
    pub fn contract_address(&self) -> Address {
        self.contract_address
    }

    /// Verifica por `eth_getCode` que el contrato tiene bytecode desplegado en la cadena.
    pub async fn verify_contract_deployed(&self) -> Result<bool, HtlcError> {
        let code = self
            .provider
            .get_code_at(self.contract_address)
            .await
            .map_err(|e| HtlcError::Rpc(e.to_string()))?;
        Ok(!code.is_empty())
    }
}

#[async_trait]
impl HtlcReader for EvmHtlcAdapter {
    fn chain_kind(&self) -> ChainKind {
        ChainKind::Evm {
            chain_id: self.chain_id,
        }
    }

    async fn get_lock(&self, lock_id: [u8; 32]) -> Result<OnChainLock, HtlcError> {
        let contract = ICambalacheHTLC::new(self.contract_address, &self.provider);
        let raw = contract
            .getLock(FixedBytes::from(lock_id))
            .call()
            .await
            .map_err(|e| HtlcError::Contract(e.to_string()))?;

        let status = OnChainLockStatus::try_from(raw.status)?;
        let token = if raw.token == Address::ZERO {
            None
        } else {
            Some(raw.token.to_checksum(None))
        };

        Ok(OnChainLock {
            lock_id,
            sender: raw.sender.to_checksum(None),
            recipient: raw.recipient.to_checksum(None),
            token,
            amount_wei: raw.amount.to_string(),
            hashlock: raw.hashlock.0,
            timelock_unix: raw.timelock,
            status,
        })
    }

    async fn current_block_timestamp(&self) -> Result<u64, HtlcError> {
        let block = self
            .provider
            .get_block_by_number(BlockNumberOrTag::Latest)
            .await
            .map_err(|e| HtlcError::Rpc(e.to_string()))?
            .ok_or(HtlcError::LatestBlockUnavailable)?;

        Ok(block.header.timestamp)
    }
}

/// Parámetros de un bloqueo en `CambalacheHTLC.sol` para derivación determinista de `lockId`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvmLockIdParams {
    pub chain_id: u64,
    pub contract: Address,
    pub sender: Address,
    pub recipient: Address,
    pub token: Address,
    pub amount: U256,
    pub hashlock: [u8; 32],
    pub timelock: u64,
    pub salt: [u8; 32],
}

/// Calcula el `lockId` determinista idéntico a `CambalacheHTLC.computeLockId` (`CONT-HTLC-002`):
/// `sha256(abi.encode(chainId, contract, sender, recipient, token, amount, hashlock, timelock, salt))`.
pub fn compute_evm_lock_id(params: &EvmLockIdParams) -> [u8; 32] {
    let encoded = (
        U256::from(params.chain_id),
        params.contract,
        params.sender,
        params.recipient,
        params.token,
        params.amount,
        FixedBytes::<32>::from(params.hashlock),
        params.timelock,
        FixedBytes::<32>::from(params.salt),
    )
        .abi_encode_params();

    let digest = Sha256::digest(&encoded);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// Calcula `sha256(preimage)` de 32 bytes exactamente igual que `sha256(abi.encodePacked(preimage))` en EVM.
pub fn sha256_preimage(preimage: &[u8; 32]) -> [u8; 32] {
    let digest = Sha256::digest(preimage);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// Parsea una dirección EVM hexadecimal (`0x...`).
pub fn parse_evm_address(input: &str) -> Result<Address, HtlcError> {
    input
        .parse::<Address>()
        .map_err(|e| HtlcError::InvalidAddress(format!("{input}: {e}")))
}

/// Parsea un valor `bytes32` hexadecimal (con o sin prefijo `0x`).
pub fn parse_bytes32_hex(input: &str) -> Result<[u8; 32], HtlcError> {
    let trimmed = input.strip_prefix("0x").or_else(|| input.strip_prefix("0X")).unwrap_or(input);
    let decoded = hex::decode(trimmed).map_err(|e| HtlcError::InvalidBytes32(e.to_string()))?;
    if decoded.len() != 32 {
        return Err(HtlcError::InvalidBytes32(format!(
            "se esperaban 32 bytes, se recibieron {}",
            decoded.len()
        )));
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&decoded);
    Ok(out)
}

/// Formatea un arreglo de 32 bytes como cadena hexadecimal con prefijo `0x`.
pub fn format_bytes32_hex(bytes: &[u8; 32]) -> String {
    format!("0x{}", hex::encode(bytes))
}

mod hex_bytes32 {
    use super::{format_bytes32_hex, parse_bytes32_hex};
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8; 32], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&format_bytes32_hex(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[u8; 32], D::Error> {
        let s = String::deserialize(deserializer)?;
        parse_bytes32_hex(&s).map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy::sol_types::SolCall;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn parses_and_formats_bytes32_roundtrip() {
        let hex_str = "0x0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20";
        let bytes = parse_bytes32_hex(hex_str).expect("bytes32 válido");
        assert_eq!(bytes[0], 0x01);
        assert_eq!(bytes[31], 0x20);
        assert_eq!(format_bytes32_hex(&bytes), hex_str);
    }

    #[test]
    fn rejects_invalid_bytes32_lengths_and_chars() {
        assert!(matches!(
            parse_bytes32_hex("0x1234"),
            Err(HtlcError::InvalidBytes32(_))
        ));
        assert!(matches!(
            parse_bytes32_hex("0xzzzz"),
            Err(HtlcError::InvalidBytes32(_))
        ));
    }

    #[test]
    fn lock_status_conversion_covers_all_variants() {
        assert_eq!(OnChainLockStatus::try_from(0).unwrap(), OnChainLockStatus::None);
        assert_eq!(OnChainLockStatus::try_from(1).unwrap(), OnChainLockStatus::Locked);
        assert_eq!(OnChainLockStatus::try_from(2).unwrap(), OnChainLockStatus::Claimed);
        assert_eq!(OnChainLockStatus::try_from(3).unwrap(), OnChainLockStatus::Refunded);
        assert!(matches!(
            OnChainLockStatus::try_from(4),
            Err(HtlcError::UnknownLockStatus(4))
        ));
    }

    #[test]
    fn compute_evm_lock_id_matches_solidity_abi_encode_sha256() {
        let preimage =
            parse_bytes32_hex("0x0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20")
                .unwrap();
        let hashlock = sha256_preimage(&preimage);
        let salt =
            parse_bytes32_hex("0xaabbccddeeff00112233445566778899aabbccddeeff00112233445566778899")
                .unwrap();

        let params = EvmLockIdParams {
            chain_id: 31337,
            contract: parse_evm_address("0x1111111111111111111111111111111111111111").unwrap(),
            sender: parse_evm_address("0x2222222222222222222222222222222222222222").unwrap(),
            recipient: parse_evm_address("0x3333333333333333333333333333333333333333").unwrap(),
            token: Address::ZERO,
            amount: U256::from(1_000_000_000_000_000_000u128),
            hashlock,
            timelock: 1_750_000_300,
            salt,
        };

        let id1 = compute_evm_lock_id(&params);
        let id2 = compute_evm_lock_id(&params);
        assert_eq!(id1, id2);

        // Cambiar el salt cambia el lockId
        let mut params_other_salt = params;
        params_other_salt.salt[31] ^= 0x01;
        assert_ne!(id1, compute_evm_lock_id(&params_other_salt));

        // Verificar estructura ABI exacta: 9 palabras de 32 bytes = 288 bytes
        let encoded = (
            U256::from(params.chain_id),
            params.contract,
            params.sender,
            params.recipient,
            params.token,
            params.amount,
            FixedBytes::<32>::from(params.hashlock),
            params.timelock,
            FixedBytes::<32>::from(params.salt),
        )
            .abi_encode_params();
        assert_eq!(encoded.len(), 9 * 32);

        // Paridad bit a bit contra vectores reales ejecutados en CambalacheHTLC.sol sobre Anvil (chainId 31337)
        let preimage_anvil = [0x11u8; 32];
        let hashlock_anvil = sha256_preimage(&preimage_anvil);
        assert_eq!(
            format_bytes32_hex(&hashlock_anvil),
            "0x02d449a31fbb267c8f352e9968a79e3e5fc95c1bbeaa502fd6454ebde5a4bedc"
        );
        let native_lock_id = compute_evm_lock_id(&EvmLockIdParams {
            chain_id: 31337,
            contract: parse_evm_address("0x5FbDB2315678afecb367f032d93F642f64180aa3").unwrap(),
            sender: parse_evm_address("0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266").unwrap(),
            recipient: parse_evm_address("0x70997970C51812dc3A010C7d01b50e0d17dc79C8").unwrap(),
            token: Address::ZERO,
            amount: U256::from(1_000_000_000_000_000_000u128),
            hashlock: hashlock_anvil,
            timelock: 1_796_857_128,
            salt: parse_bytes32_hex(
                "0x0000000000000000000000000000000000000000000000000000000000000001",
            )
            .unwrap(),
        });
        assert_eq!(
            format_bytes32_hex(&native_lock_id),
            "0x839bb218cbca4527d3405a812613949f57ed25a4dc63b3ae9b5d1f539e33270c"
        );

        let erc20_lock_id = compute_evm_lock_id(&EvmLockIdParams {
            chain_id: 31337,
            contract: parse_evm_address("0x5FbDB2315678afecb367f032d93F642f64180aa3").unwrap(),
            sender: parse_evm_address("0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266").unwrap(),
            recipient: parse_evm_address("0x70997970C51812dc3A010C7d01b50e0d17dc79C8").unwrap(),
            token: parse_evm_address("0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512").unwrap(),
            amount: U256::from(250_000_000u64),
            hashlock: sha256_preimage(&[0x22u8; 32]),
            timelock: 1_796_857_128,
            salt: parse_bytes32_hex(
                "0x0000000000000000000000000000000000000000000000000000000000000002",
            )
            .unwrap(),
        });
        assert_eq!(
            format_bytes32_hex(&erc20_lock_id),
            "0xb98ca28c966b084ae20757b953ff7e62fd8728e262782730be34d42ceb5dc0fb"
        );
    }

    #[test]
    fn on_chain_lock_json_contains_no_private_business_fields() {
        let lock = OnChainLock {
            lock_id: [0x11u8; 32],
            sender: "0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266".to_string(),
            recipient: "0x70997970C51812dc3A010C7d01b50e0d17dc79C8".to_string(),
            token: None,
            amount_wei: "1000000000000000000".to_string(),
            hashlock: [0x22u8; 32],
            timelock_unix: 1_750_000_300,
            status: OnChainLockStatus::Locked,
        };

        let json = serde_json::to_string(&lock).unwrap();
        let roundtrip: OnChainLock = serde_json::from_str(&json).unwrap();
        assert_eq!(roundtrip, lock);

        // Privacidad (CAMB-PRIN-004, CONT-HTLC-004)
        assert!(!json.contains("deal"));
        assert!(!json.contains("verifier"));
        assert!(!json.contains("verificador"));
    }

    #[test]
    fn rejects_invalid_evm_address() {
        assert!(matches!(
            parse_evm_address("0xnot-an-address"),
            Err(HtlcError::InvalidAddress(_))
        ));
    }

    #[test]
    fn rejects_invalid_rpc_url() {
        let addr = parse_evm_address("0x1111111111111111111111111111111111111111").unwrap();
        assert!(matches!(
            EvmHtlcAdapter::new("not a url", addr, 31337),
            Err(HtlcError::InvalidRpcUrl(_))
        ));
    }

    async fn spawn_mock_rpc(lock: ICambalacheHTLC::Lock, deployed: bool, block_ts: u64) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let encoded_lock = format!("0x{}", hex::encode(ICambalacheHTLC::getLockCall::abi_encode_returns(&lock)));
        let code_hex = if deployed { "0x60806040" } else { "0x" }.to_string();

        tokio::spawn(async move {
            loop {
                let Ok((mut stream, _)) = listener.accept().await else {
                    break;
                };
                let encoded_lock = encoded_lock.clone();
                let code_hex = code_hex.clone();

                tokio::spawn(async move {
                    let mut buf = vec![0u8; 8192];
                    let Ok(n) = stream.read(&mut buf).await else {
                        return;
                    };
                    if n == 0 {
                        return;
                    }
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let body = req.split("\r\n\r\n").nth(1).unwrap_or("");
                    let json: serde_json::Value =
                        serde_json::from_str(body).unwrap_or(serde_json::Value::Null);

                    let id = json.get("id").cloned().unwrap_or(serde_json::json!(1));
                    let method = json.get("method").and_then(|m| m.as_str()).unwrap_or("");

                    let resp_body = match method {
                        "eth_chainId" => serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": "0x7a69"
                        }),
                        "eth_getCode" => serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": code_hex
                        }),
                        "eth_call" => serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": encoded_lock
                        }),
                        "eth_getBlockByNumber" => serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": {
                                "number": "0x1",
                                "hash": "0x0000000000000000000000000000000000000000000000000000000000000001",
                                "parentHash": "0x0000000000000000000000000000000000000000000000000000000000000000",
                                "nonce": "0x0000000000000000",
                                "sha3Uncles": "0x1dcc4de8dec75d7aab85b567b6ccd41ad312451b948a7413f0a142fd40d49347",
                                "logsBloom": format!("0x{}", "00".repeat(256)),
                                "transactionsRoot": "0x56e81f171bcc55a6ff8345e692c0f86e5b48e01b996cadc001622fb5e363b421",
                                "stateRoot": "0x56e81f171bcc55a6ff8345e692c0f86e5b48e01b996cadc001622fb5e363b421",
                                "receiptsRoot": "0x56e81f171bcc55a6ff8345e692c0f86e5b48e01b996cadc001622fb5e363b421",
                                "miner": "0x0000000000000000000000000000000000000000",
                                "mixHash": "0x0000000000000000000000000000000000000000000000000000000000000000",
                                "difficulty": "0x0",
                                "extraData": "0x",
                                "gasLimit": "0x1c9c380",
                                "gasUsed": "0x0",
                                "timestamp": format!("0x{block_ts:x}"),
                                "transactions": [],
                                "uncles": []
                            }
                        }),
                        _ => serde_json::json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": { "code": -32601, "message": "method not found" }
                        }),
                    };

                    let payload = resp_body.to_string();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        payload.len(),
                        payload
                    );
                    let _ = stream.write_all(response.as_bytes()).await;
                });
            }
        });

        format!("http://{addr}")
    }

    #[tokio::test]
    async fn adapter_reads_native_lock_and_timestamp_from_rpc() {
        let sender = parse_evm_address("0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266").unwrap();
        let recipient = parse_evm_address("0x70997970C51812dc3A010C7d01b50e0d17dc79C8").unwrap();
        let hashlock = [0x42u8; 32];
        let lock_id = [0x99u8; 32];

        let mock_lock = ICambalacheHTLC::Lock {
            sender,
            recipient,
            token: Address::ZERO,
            amount: U256::from(1_500_000_000_000_000_000u128),
            hashlock: FixedBytes::from(hashlock),
            timelock: 1_750_000_500,
            status: ICambalacheHTLC::LockStatus::LOCKED,
        };

        let rpc_url = spawn_mock_rpc(mock_lock, true, 1_750_000_123).await;
        let contract = parse_evm_address("0x5FbDB2315678afecb367f032d93F642f64180aa3").unwrap();

        let adapter = EvmHtlcAdapter::connect(&rpc_url, contract).await.unwrap();
        assert_eq!(adapter.chain_kind(), ChainKind::Evm { chain_id: 31337 });

        let lock = adapter.get_lock(lock_id).await.unwrap();
        assert_eq!(lock.lock_id, lock_id);
        assert_eq!(lock.sender, sender.to_checksum(None));
        assert_eq!(lock.recipient, recipient.to_checksum(None));
        assert_eq!(lock.token, None);
        assert_eq!(lock.amount_wei, "1500000000000000000");
        assert_eq!(lock.hashlock, hashlock);
        assert_eq!(lock.timelock_unix, 1_750_000_500);
        assert_eq!(lock.status, OnChainLockStatus::Locked);

        let ts = adapter.current_block_timestamp().await.unwrap();
        assert_eq!(ts, 1_750_000_123);
    }

    #[tokio::test]
    async fn adapter_reads_erc20_lock_and_rejects_undeployed_contract() {
        let sender = parse_evm_address("0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266").unwrap();
        let recipient = parse_evm_address("0x70997970C51812dc3A010C7d01b50e0d17dc79C8").unwrap();
        let token = parse_evm_address("0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512").unwrap();
        let lock_id = [0x11u8; 32];

        let mock_lock = ICambalacheHTLC::Lock {
            sender,
            recipient,
            token,
            amount: U256::from(250_000_000u64),
            hashlock: FixedBytes::from([0x77u8; 32]),
            timelock: 1_750_001_000,
            status: ICambalacheHTLC::LockStatus::CLAIMED,
        };

        // 1. Contrato no desplegado -> error explícito
        let rpc_empty = spawn_mock_rpc(mock_lock.clone(), false, 1_750_000_000).await;
        let contract = parse_evm_address("0x5FbDB2315678afecb367f032d93F642f64180aa3").unwrap();
        let err = EvmHtlcAdapter::connect(&rpc_empty, contract).await;
        assert!(matches!(err, Err(HtlcError::ContractNotDeployed(_))));

        // 2. Contrato desplegado con ERC-20 -> token = Some(checksum)
        let rpc_ok = spawn_mock_rpc(mock_lock, true, 1_750_000_000).await;
        let adapter = EvmHtlcAdapter::connect(&rpc_ok, contract).await.unwrap();
        let lock = adapter.get_lock(lock_id).await.unwrap();
        assert_eq!(lock.token, Some(token.to_checksum(None)));
        assert_eq!(lock.status, OnChainLockStatus::Claimed);
        assert_eq!(lock.amount_wei, "250000000");
    }
}
