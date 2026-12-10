use std::str::FromStr;

use alloy::primitives::{eip191_hash_message, Address, Signature};
use cambalache_htlc::parse_evm_address;
use chrono::{DateTime, Utc};

use crate::error::ServerError;

/// Declaración humana oficial del flujo SIWE (`SRV-AUTH-001`, `CAMB-PRIN-007`).
pub const SIWE_HUMAN_STATEMENT: &str =
    "Inicia sesión en Cambalache. Esta firma solo comprueba tu identidad y no mueve dinero ni tiene costo.";

const SIWE_SUFFIX_EN: &str = " wants you to sign in with your Ethereum account:";
const SIWE_SUFFIX_ES: &str = " te solicita iniciar sesión con tu cuenta:";

/// Mensaje SIWE (EIP-4361) parseado y listo para verificación de dominio, nonce y firma EIP-191.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSiweMessage {
    pub domain: String,
    pub address: Address,
    pub statement: Option<String>,
    pub uri: String,
    pub version: String,
    pub chain_id: u64,
    pub nonce: String,
    pub issued_at: DateTime<Utc>,
    pub expiration_time: Option<DateTime<Utc>>,
    pub not_before: Option<DateTime<Utc>>,
}

/// Parsea un mensaje SIWE (EIP-4361) aceptando tanto el encabezado estándar en inglés como
/// el encabezado humano en español utilizado por `lab/ui/web-app/`.
pub fn parse_siwe_message(raw: &str) -> Result<ParsedSiweMessage, ServerError> {
    let normalized = raw.replace("\r\n", "\n");
    let lines: Vec<&str> = normalized.split('\n').collect();
    if lines.len() < 6 {
        return Err(ServerError::BadRequest(
            "mensaje SIWE incompleto o malformado".to_string(),
        ));
    }

    let header = lines[0].trim();
    let domain = header
        .strip_suffix(SIWE_SUFFIX_EN)
        .or_else(|| header.strip_suffix(SIWE_SUFFIX_ES))
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .ok_or_else(|| {
            ServerError::BadRequest("encabezado EIP-4361 (SIWE) inválido".to_string())
        })?
        .to_string();

    let address = parse_evm_address(lines[1].trim())
        .map_err(|_| ServerError::BadRequest("dirección EVM inválida en mensaje SIWE".to_string()))?;

    let mut idx = 2usize;
    if idx < lines.len() && lines[idx].trim().is_empty() {
        idx += 1;
    }

    let mut statement_lines: Vec<&str> = Vec::new();
    while idx < lines.len() && !lines[idx].starts_with("URI: ") {
        if !lines[idx].trim().is_empty() {
            statement_lines.push(lines[idx]);
        }
        idx += 1;
    }
    let statement = if statement_lines.is_empty() {
        None
    } else {
        Some(statement_lines.join("\n"))
    };

    let mut uri: Option<String> = None;
    let mut version: Option<String> = None;
    let mut chain_id: Option<u64> = None;
    let mut nonce: Option<String> = None;
    let mut issued_at: Option<DateTime<Utc>> = None;
    let mut expiration_time: Option<DateTime<Utc>> = None;
    let mut not_before: Option<DateTime<Utc>> = None;

    for line in &lines[idx..] {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(v) = trimmed.strip_prefix("URI: ") {
            uri = Some(v.trim().to_string());
        } else if let Some(v) = trimmed.strip_prefix("Version: ") {
            version = Some(v.trim().to_string());
        } else if let Some(v) = trimmed.strip_prefix("Chain ID: ") {
            let parsed = v
                .trim()
                .parse::<u64>()
                .map_err(|_| ServerError::BadRequest("Chain ID inválido en mensaje SIWE".to_string()))?;
            chain_id = Some(parsed);
        } else if let Some(v) = trimmed.strip_prefix("Nonce: ") {
            nonce = Some(v.trim().to_string());
        } else if let Some(v) = trimmed.strip_prefix("Issued At: ") {
            let dt = DateTime::parse_from_rfc3339(v.trim())
                .map_err(|_| ServerError::BadRequest("Issued At inválido en mensaje SIWE".to_string()))?
                .with_timezone(&Utc);
            issued_at = Some(dt);
        } else if let Some(v) = trimmed.strip_prefix("Expiration Time: ") {
            let dt = DateTime::parse_from_rfc3339(v.trim())
                .map_err(|_| {
                    ServerError::BadRequest("Expiration Time inválido en mensaje SIWE".to_string())
                })?
                .with_timezone(&Utc);
            expiration_time = Some(dt);
        } else if let Some(v) = trimmed.strip_prefix("Not Before: ") {
            let dt = DateTime::parse_from_rfc3339(v.trim())
                .map_err(|_| {
                    ServerError::BadRequest("Not Before inválido en mensaje SIWE".to_string())
                })?
                .with_timezone(&Utc);
            not_before = Some(dt);
        }
    }

    let uri = uri
        .filter(|s| !s.is_empty())
        .ok_or_else(|| ServerError::BadRequest("falta campo URI en mensaje SIWE".to_string()))?;
    let version = version.ok_or_else(|| {
        ServerError::BadRequest("falta campo Version en mensaje SIWE".to_string())
    })?;
    if version != "1" {
        return Err(ServerError::BadRequest(format!(
            "versión SIWE no soportada: {version}"
        )));
    }
    let chain_id = chain_id.ok_or_else(|| {
        ServerError::BadRequest("falta campo Chain ID en mensaje SIWE".to_string())
    })?;
    let nonce = nonce
        .filter(|s| s.len() >= 16)
        .ok_or_else(|| ServerError::BadRequest("falta campo Nonce válido en mensaje SIWE".to_string()))?;
    let issued_at = issued_at.ok_or_else(|| {
        ServerError::BadRequest("falta campo Issued At en mensaje SIWE".to_string())
    })?;

    Ok(ParsedSiweMessage {
        domain,
        address,
        statement,
        uri,
        version,
        chain_id,
        nonce,
        issued_at,
        expiration_time,
        not_before,
    })
}

/// Verifica la firma EIP-191 (`personal_sign`) del mensaje SIWE y comprueba que el firmante coincide.
pub fn verify_siwe_signature(
    raw_message: &str,
    signature_hex: &str,
    expected_address: Address,
) -> Result<(), ServerError> {
    let sig = Signature::from_str(signature_hex.trim())
        .map_err(|_| ServerError::Unauthorized("firma SIWE malformada".to_string()))?;
    let digest = eip191_hash_message(raw_message.as_bytes());
    let recovered = sig
        .recover_address_from_prehash(&digest)
        .map_err(|_| ServerError::Unauthorized("no se pudo recuperar dirección de la firma SIWE".to_string()))?;

    if recovered != expected_address {
        return Err(ServerError::Unauthorized(
            "la firma SIWE no corresponde con la billetera declarada".to_string(),
        ));
    }

    Ok(())
}

/// Construye un mensaje EIP-4361 (SIWE) estándar listo para firmar con `personal_sign`.
#[allow(clippy::too_many_arguments)]
pub fn build_siwe_message(
    domain: &str,
    address: Address,
    statement: &str,
    uri: &str,
    chain_id: u64,
    nonce: &str,
    issued_at: DateTime<Utc>,
    expiration_time: DateTime<Utc>,
) -> String {
    format!(
        "{domain}{SIWE_SUFFIX_EN}\n{}\n\n{statement}\n\nURI: {uri}\nVersion: 1\nChain ID: {chain_id}\nNonce: {nonce}\nIssued At: {}\nExpiration Time: {}",
        address.to_checksum(None),
        issued_at.to_rfc3339(),
        expiration_time.to_rfc3339()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy::primitives::FixedBytes;
    use alloy::signers::local::PrivateKeySigner;
    use alloy::signers::SignerSync;
    use chrono::Duration;

    fn test_signer(seed: u8) -> PrivateKeySigner {
        let mut key = [0u8; 32];
        key[31] = seed;
        PrivateKeySigner::from_bytes(&FixedBytes::from(key)).unwrap()
    }

    #[test]
    fn parses_standard_and_spanish_siwe_headers_and_verifies_signature() {
        let signer = test_signer(1);
        let now = Utc::now();
        let exp = now + Duration::minutes(5);
        let nonce = "0123456789abcdef0123456789abcdef";

        let msg_en = build_siwe_message(
            "localhost",
            signer.address(),
            SIWE_HUMAN_STATEMENT,
            "http://localhost:8080",
            31337,
            nonce,
            now,
            exp,
        );
        let parsed = parse_siwe_message(&msg_en).unwrap();
        assert_eq!(parsed.domain, "localhost");
        assert_eq!(parsed.address, signer.address());
        assert_eq!(parsed.chain_id, 31337);
        assert_eq!(parsed.nonce, nonce);

        let sig = signer.sign_message_sync(msg_en.as_bytes()).unwrap();
        let sig_hex = format!("0x{}", hex::encode(sig.as_bytes()));
        verify_siwe_signature(&msg_en, &sig_hex, signer.address()).unwrap();

        // Encabezado humano en español usado por `lab/ui/web-app/`
        let msg_es = msg_en.replace(SIWE_SUFFIX_EN, SIWE_SUFFIX_ES);
        let parsed_es = parse_siwe_message(&msg_es).unwrap();
        assert_eq!(parsed_es.domain, "localhost");
        assert_eq!(parsed_es.address, signer.address());

        // Otra cuenta no puede verificar la firma
        let other = test_signer(2);
        assert!(verify_siwe_signature(&msg_en, &sig_hex, other.address()).is_err());
    }
}
