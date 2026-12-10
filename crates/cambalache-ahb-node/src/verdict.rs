use std::str::FromStr;

use alloy::primitives::{eip191_hash_message, Address, FixedBytes, Signature, B256};
use alloy::signers::SignerSync;
use alloy::sol;
use alloy::sol_types::{eip712_domain, Eip712Domain, SolStruct};
use cambalache_htlc::{parse_bytes32_hex, parse_evm_address};
use sha2::{Digest, Sha256};

use crate::error::AhbError;
use crate::types::SubmitVerdictRequest;

/// Nombre exacto del dominio EIP-712 (`AHB-VERIF-001`).
pub const VERDICT_DOMAIN_NAME: &str = "CambalacheAHB";

/// Versión exacta del dominio EIP-712 (`AHB-VERIF-001`).
pub const VERDICT_DOMAIN_VERSION: &str = "1";

/// Prefijo exacto de `dealCommitment` (`AHB-VERIF-002`).
pub const DEAL_COMMITMENT_PREFIX: &[u8] = b"cambalache-verdict-v1";

sol! {
    /// Estructura EIP-712 primaria `Verdict` (`AHB-VERIF-001`, `AHB-VERIF-002`),
    /// idéntica bit a bit a `lab/wallet/tangem-connector/src/lib/eip712.ts`.
    #[derive(Debug, PartialEq, Eq)]
    struct Verdict {
        bytes32 dealCommitment;
        bytes32 hashlockA;
        bytes32 hashlockB;
        uint8 decision;
        uint64 issuedAt;
        uint64 expiresAt;
    }
}

/// Decisión estrictamente binaria del **Verificador** (`CAMB-PRIN-005`, `AHB-VERIF-001`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum VerdictDecision {
    Aprobado = 1,
    Rechazado = 2,
}

impl VerdictDecision {
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

impl TryFrom<u8> for VerdictDecision {
    type Error = AhbError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Aprobado),
            2 => Ok(Self::Rechazado),
            other => Err(AhbError::InvalidVerdictDecision(other)),
        }
    }
}

/// Veredicto validado criptográficamente y congelado de forma inmutable en el nodo **AHB**.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedVerdict {
    pub decision: VerdictDecision,
    pub deal_commitment: [u8; 32],
    pub hashlock_a: [u8; 32],
    pub hashlock_b: [u8; 32],
    pub issued_at: u64,
    pub expires_at: u64,
    pub signer: Address,
    pub signing_hash: B256,
    pub signature_hex: String,
}

/// Verifica que `party_a`, `party_b` y `verifier` sean tres direcciones EVM distintas y no nulas (`AHB-VERIF-002`).
pub fn validate_distinct_roles(
    party_a: Address,
    party_b: Address,
    verifier: Address,
) -> Result<(), AhbError> {
    if party_a == Address::ZERO || party_b == Address::ZERO || verifier == Address::ZERO {
        return Err(AhbError::BadRequest(
            "party_a, party_b y verifier no pueden ser la dirección cero".to_string(),
        ));
    }
    if party_a == party_b || party_a == verifier || party_b == verifier {
        return Err(AhbError::BadRequest(
            "party_a, party_b y verifier deben ser tres direcciones distintas (AHB-VERIF-002)"
                .to_string(),
        ));
    }
    Ok(())
}

/// Calcula `dealCommitment = sha256("cambalache-verdict-v1" || deal_id || hashlock_a || hashlock_b || party_a || party_b || verifier)` (`AHB-VERIF-002`).
pub fn compute_deal_commitment(
    deal_id: &str,
    hashlock_a: &[u8; 32],
    hashlock_b: &[u8; 32],
    party_a: Address,
    party_b: Address,
    verifier: Address,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(DEAL_COMMITMENT_PREFIX);
    hasher.update(deal_id.as_bytes());
    hasher.update(hashlock_a);
    hasher.update(hashlock_b);
    hasher.update(party_a.as_slice());
    hasher.update(party_b.as_slice());
    hasher.update(verifier.as_slice());

    let digest = hasher.finalize();
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

/// Construye el dominio EIP-712 exacto de Cambalache (`AHB-VERIF-001`).
pub fn verdict_eip712_domain(chain_id: u64, verifying_contract: Address) -> Eip712Domain {
    eip712_domain! {
        name: VERDICT_DOMAIN_NAME,
        version: VERDICT_DOMAIN_VERSION,
        chain_id: chain_id,
        verifying_contract: verifying_contract,
    }
}

/// Calcula el hash de firma EIP-712 (`\x19\x01 || domainSeparator || structHash`) de un `Verdict`.
pub fn verdict_signing_hash(
    chain_id: u64,
    verifying_contract: Address,
    verdict: &Verdict,
) -> B256 {
    let domain = verdict_eip712_domain(chain_id, verifying_contract);
    verdict.eip712_signing_hash(&domain)
}

/// Parámetros esperados por el nodo **AHB** para validar un veredicto entrante (`AHB-VERIF-001`, `AHB-VERIF-002`).
#[derive(Debug, Clone, Copy)]
pub struct VerdictExpectation<'a> {
    pub deal_id: &'a str,
    pub chain_id: u64,
    pub verifying_contract: Address,
    pub party_a: Address,
    pub party_b: Address,
    pub verifier: Address,
    pub hashlock_a: [u8; 32],
    pub hashlock_b: [u8; 32],
}

/// Valida completamente el payload EIP-712 y recupera la dirección firmante vía `ecrecover`.
///
/// - Si `decision` no es `1` ni `2` -> `Err(AhbError::InvalidVerdictDecision)` (HTTP `400`).
/// - Si el compromiso, hashlocks o ventana `issuedAt < expiresAt` no coinciden -> `Err(AhbError::BadRequest)` (HTTP `400`).
/// - Si `ecrecover != expected.verifier` -> `Err(AhbError::UnauthorizedVerifier)` (HTTP `403`).
pub fn verify_verdict_request(
    req: &SubmitVerdictRequest,
    expected: &VerdictExpectation<'_>,
) -> Result<VerifiedVerdict, AhbError> {
    // 1. Validación estrictamente binaria (AHB-VERIF-001)
    let decision = VerdictDecision::try_from(req.decision)?;

    // 2. Separación estricta de roles (AHB-VERIF-002)
    validate_distinct_roles(expected.party_a, expected.party_b, expected.verifier)?;

    if req.expires_at <= req.issued_at {
        return Err(AhbError::BadRequest(
            "expires_at debe ser estrictamente mayor que issued_at".to_string(),
        ));
    }

    let deal_commitment = parse_bytes32_hex(&req.deal_commitment)
        .map_err(|e| AhbError::BadRequest(format!("deal_commitment inválido: {e}")))?;
    let hashlock_a = parse_bytes32_hex(&req.hashlock_a)
        .map_err(|e| AhbError::BadRequest(format!("hashlock_a inválido: {e}")))?;
    let hashlock_b = parse_bytes32_hex(&req.hashlock_b)
        .map_err(|e| AhbError::BadRequest(format!("hashlock_b inválido: {e}")))?;

    if hashlock_a != expected.hashlock_a || hashlock_b != expected.hashlock_b {
        return Err(AhbError::BadRequest(
            "hashlock_a o hashlock_b del veredicto no coinciden con los compromisos verificados por MPC"
                .to_string(),
        ));
    }

    let expected_commitment = compute_deal_commitment(
        expected.deal_id,
        &expected.hashlock_a,
        &expected.hashlock_b,
        expected.party_a,
        expected.party_b,
        expected.verifier,
    );
    if deal_commitment != expected_commitment {
        return Err(AhbError::BadRequest(
            "deal_commitment del veredicto no coincide con el trato (protección anti-replay AHB-VERIF-002)"
                .to_string(),
        ));
    }

    let sol_verdict = Verdict {
        dealCommitment: FixedBytes::from(deal_commitment),
        hashlockA: FixedBytes::from(hashlock_a),
        hashlockB: FixedBytes::from(hashlock_b),
        decision: decision.as_u8(),
        issuedAt: req.issued_at,
        expiresAt: req.expires_at,
    };

    let signing_hash =
        verdict_signing_hash(expected.chain_id, expected.verifying_contract, &sol_verdict);

    let sig = Signature::from_str(&req.signature)
        .map_err(|e| AhbError::BadRequest(format!("firma EIP-712 malformada: {e}")))?;

    let recovered = sig
        .recover_address_from_prehash(&signing_hash)
        .map_err(|e| AhbError::Forbidden(format!("falló ecrecover sobre el veredicto: {e}")))?;

    if recovered != expected.verifier {
        return Err(AhbError::UnauthorizedVerifier {
            recovered: recovered.to_checksum(None),
            expected: expected.verifier.to_checksum(None),
        });
    }

    Ok(VerifiedVerdict {
        decision,
        deal_commitment,
        hashlock_a,
        hashlock_b,
        issued_at: req.issued_at,
        expires_at: req.expires_at,
        signer: recovered,
        signing_hash,
        signature_hex: format!("0x{}", hex::encode(sig.as_bytes())),
    })
}

/// Firma un `SubmitVerdictRequest` EIP-712 usando un `SignerSync` de `alloy` (útil en `ahb-demo` y tests).
#[allow(clippy::too_many_arguments)]
pub fn sign_verdict_sync<S: SignerSync>(
    signer: &S,
    chain_id: u64,
    verifying_contract: Address,
    deal_commitment: [u8; 32],
    hashlock_a: [u8; 32],
    hashlock_b: [u8; 32],
    decision: u8,
    issued_at: u64,
    expires_at: u64,
) -> Result<SubmitVerdictRequest, AhbError> {
    let sol_verdict = Verdict {
        dealCommitment: FixedBytes::from(deal_commitment),
        hashlockA: FixedBytes::from(hashlock_a),
        hashlockB: FixedBytes::from(hashlock_b),
        decision,
        issuedAt: issued_at,
        expiresAt: expires_at,
    };
    let hash = verdict_signing_hash(chain_id, verifying_contract, &sol_verdict);
    let sig = signer
        .sign_hash_sync(&hash)
        .map_err(|e| AhbError::Internal(format!("no se pudo firmar veredicto EIP-712: {e}")))?;

    Ok(SubmitVerdictRequest {
        deal_commitment: format!("0x{}", hex::encode(deal_commitment)),
        hashlock_a: format!("0x{}", hex::encode(hashlock_a)),
        hashlock_b: format!("0x{}", hex::encode(hashlock_b)),
        decision,
        issued_at,
        expires_at,
        signature: format!("0x{}", hex::encode(sig.as_bytes())),
    })
}

/// Firma un mensaje UTF-8 con prefijo estándar EIP-191 (`personal_sign`).
pub fn sign_eip191_sync<S: SignerSync>(signer: &S, message: &str) -> Result<String, AhbError> {
    let sig = signer
        .sign_message_sync(message.as_bytes())
        .map_err(|e| AhbError::Internal(format!("no se pudo firmar mensaje EIP-191: {e}")))?;
    Ok(format!("0x{}", hex::encode(sig.as_bytes())))
}

/// Verifica una firma EIP-191 (`personal_sign`) y comprueba que coincide con `expected_address`.
pub fn verify_eip191_signature(
    message: &str,
    signature_hex: &str,
    expected_address: Address,
) -> Result<(), AhbError> {
    let sig = Signature::from_str(signature_hex)
        .map_err(|e| AhbError::BadRequest(format!("firma EIP-191 malformada: {e}")))?;
    let hash = eip191_hash_message(message.as_bytes());
    let recovered = sig
        .recover_address_from_prehash(&hash)
        .map_err(|e| AhbError::Forbidden(format!("falló ecrecover EIP-191: {e}")))?;
    if recovered != expected_address {
        return Err(AhbError::Forbidden(format!(
            "firma EIP-191 inválida: recuperado {}, esperado {}",
            recovered.to_checksum(None),
            expected_address.to_checksum(None)
        )));
    }
    Ok(())
}

/// Helper para parsear una dirección y validar que coincide con alguna de las permitidas.
pub fn parse_and_verify_eip191_party(
    sender_address_str: &str,
    signature_hex: &str,
    message: &str,
    allowed: &[Address],
) -> Result<Address, AhbError> {
    let addr = parse_evm_address(sender_address_str)
        .map_err(|e| AhbError::BadRequest(format!("dirección inválida: {e}")))?;
    if !allowed.contains(&addr) {
        return Err(AhbError::Forbidden(format!(
            "dirección {} no autorizada para esta operación",
            addr.to_checksum(None)
        )));
    }
    verify_eip191_signature(message, signature_hex, addr)?;
    Ok(addr)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy::signers::local::PrivateKeySigner;
    use cambalache_htlc::sha256_preimage;

    fn test_signer(seed_byte: u8) -> PrivateKeySigner {
        let mut key = [0u8; 32];
        key[31] = seed_byte;
        PrivateKeySigner::from_bytes(&FixedBytes::from(key)).unwrap()
    }

    #[test]
    fn deal_commitment_matches_wallet_ts_concat_sha256_specification() {
        // Mismo vector que `lab/wallet/tangem-connector/src/__tests__/eip712-and-htlc.test.ts`
        let hashlock_a = sha256_preimage(&[0xaa; 32]);
        let hashlock_b = sha256_preimage(&[0xbb; 32]);
        let party_a = parse_evm_address("0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266").unwrap();
        let party_b = parse_evm_address("0x70997970C51812dc3A010C7d01b50e0d17dc79C8").unwrap();
        let verifier = parse_evm_address("0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC").unwrap();

        let commitment = compute_deal_commitment(
            "deal-001",
            &hashlock_a,
            &hashlock_b,
            party_a,
            party_b,
            verifier,
        );

        // Verificar que coincide con concatenación exacta sin separadores extras
        let mut raw = Vec::new();
        raw.extend_from_slice(b"cambalache-verdict-v1");
        raw.extend_from_slice(b"deal-001");
        raw.extend_from_slice(&hashlock_a);
        raw.extend_from_slice(&hashlock_b);
        raw.extend_from_slice(party_a.as_slice());
        raw.extend_from_slice(party_b.as_slice());
        raw.extend_from_slice(verifier.as_slice());
        let expected: [u8; 32] = Sha256::digest(&raw).into();
        assert_eq!(commitment, expected);
        assert_eq!(
            format!("0x{}", hex::encode(commitment)),
            "0x1e7c4f6db97829f05e1b6c8e3d8a2825a8f2d2e5aa2bbd892a1ab1e46c4897a3"
        );

        // Paridad exacta de hash EIP-712 contra `viem` (`lab/wallet/tangem-connector/src/lib/eip712.ts`)
        let contract = parse_evm_address("0x1111111111111111111111111111111111111111").unwrap();
        let sol_v = Verdict {
            dealCommitment: FixedBytes::from(commitment),
            hashlockA: FixedBytes::from(hashlock_a),
            hashlockB: FixedBytes::from(hashlock_b),
            decision: 1,
            issuedAt: 1_760_000_000,
            expiresAt: 1_760_003_600,
        };
        let digest = verdict_signing_hash(31337, contract, &sol_v);
        assert_eq!(
            format!("0x{}", hex::encode(digest.as_slice())),
            "0x680a8591d824992418e785cdb82f54f062a4b5fb63de2d455849a6c4f6720a2f"
        );
    }

    #[test]
    fn verifies_binary_eip712_verdict_and_rejects_invalid_decision_or_signer() {
        let party_a_signer = test_signer(1);
        let party_b_signer = test_signer(2);
        let verifier_signer = test_signer(3);
        let attacker_signer = test_signer(4);

        let contract = parse_evm_address("0x1111111111111111111111111111111111111111").unwrap();
        let hashlock_a = sha256_preimage(&[0x10; 32]);
        let hashlock_b = sha256_preimage(&[0x20; 32]);
        let commitment = compute_deal_commitment(
            "deal-eip712",
            &hashlock_a,
            &hashlock_b,
            party_a_signer.address(),
            party_b_signer.address(),
            verifier_signer.address(),
        );

        let expectation = VerdictExpectation {
            deal_id: "deal-eip712",
            chain_id: 31337,
            verifying_contract: contract,
            party_a: party_a_signer.address(),
            party_b: party_b_signer.address(),
            verifier: verifier_signer.address(),
            hashlock_a,
            hashlock_b,
        };

        // 1. Aprobado válido
        let ok_approve = sign_verdict_sync(
            &verifier_signer,
            31337,
            contract,
            commitment,
            hashlock_a,
            hashlock_b,
            1,
            1_750_000_000,
            1_750_003_600,
        )
        .unwrap();
        let verified = verify_verdict_request(&ok_approve, &expectation).unwrap();
        assert_eq!(verified.decision, VerdictDecision::Aprobado);
        assert_eq!(verified.signer, verifier_signer.address());

        // 2. Rechazado válido
        let ok_reject = sign_verdict_sync(
            &verifier_signer,
            31337,
            contract,
            commitment,
            hashlock_a,
            hashlock_b,
            2,
            1_750_000_000,
            1_750_003_600,
        )
        .unwrap();
        let verified_rej = verify_verdict_request(&ok_reject, &expectation).unwrap();
        assert_eq!(verified_rej.decision, VerdictDecision::Rechazado);

        // 3. Decisión no binaria (3) -> 400 Bad Request
        let bad_decision = sign_verdict_sync(
            &verifier_signer,
            31337,
            contract,
            commitment,
            hashlock_a,
            hashlock_b,
            3,
            1_750_000_000,
            1_750_003_600,
        )
        .unwrap();
        let err = verify_verdict_request(&bad_decision, &expectation).unwrap_err();
        assert!(matches!(err, AhbError::InvalidVerdictDecision(3)));
        assert_eq!(err.status_code(), axum::http::StatusCode::BAD_REQUEST);

        // 4. Firma de atacante (no Verificador) -> 403 Forbidden
        let bad_signer = sign_verdict_sync(
            &attacker_signer,
            31337,
            contract,
            commitment,
            hashlock_a,
            hashlock_b,
            1,
            1_750_000_000,
            1_750_003_600,
        )
        .unwrap();
        let err = verify_verdict_request(&bad_signer, &expectation).unwrap_err();
        assert!(matches!(err, AhbError::UnauthorizedVerifier { .. }));
        assert_eq!(err.status_code(), axum::http::StatusCode::FORBIDDEN);

        // 5. Roles duplicados rechazados
        assert!(validate_distinct_roles(
            party_a_signer.address(),
            party_a_signer.address(),
            verifier_signer.address()
        )
        .is_err());
        assert!(validate_distinct_roles(
            party_a_signer.address(),
            party_b_signer.address(),
            party_b_signer.address()
        )
        .is_err());
    }
}
