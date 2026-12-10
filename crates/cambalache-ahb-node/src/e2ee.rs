use core::fmt;

use cambalache_mpc::{XssShare, PREIMAGE_LEN};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use hkdf::Hkdf;
use rand_core::{CryptoRngCore, OsRng, RngCore};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::AhbError;

/// Longitud exacta del nonce de `ChaCha20-Poly1305` (RFC 8439: 12 bytes / 96 bits).
pub const E2EE_NONCE_LEN: usize = 12;

/// Longitud esperada del `ciphertext` para un fragmento **XSS** de 32 bytes (32 + 16 bytes de tag Poly1305).
pub const E2EE_SHARE_CIPHERTEXT_LEN: usize = PREIMAGE_LEN + 16;

/// Prefijo del parámetro `info` en `HKDF-SHA256` (`AHB-LIFE-002`).
pub const E2EE_HKDF_INFO_PREFIX: &str = "cambalache-ahb-share-v1";

/// Par efímero `X25519` de un nodo **AHB** almacenado únicamente en RAM (`AHB-LIFE-001`).
///
/// Implementa `Zeroize` + `ZeroizeOnDrop` y redacta siempre la clave privada en `Debug`/`Display`.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct NodeX25519Keypair {
    secret: StaticSecret,
    #[zeroize(skip)]
    public: PublicKey,
}

impl NodeX25519Keypair {
    /// Genera un par efímero `X25519` usando CSPRNG del sistema (`OsRng`).
    pub fn generate() -> Self {
        Self::generate_with_rng(&mut OsRng)
    }

    /// Genera un par `X25519` usando un CSPRNG explícito (útil para pruebas deterministas).
    pub fn generate_with_rng(rng: &mut impl CryptoRngCore) -> Self {
        let secret = StaticSecret::random_from_rng(rng);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    /// Construye un par `X25519` a partir de 32 bytes de clave secreta (para vectores deterministas).
    pub fn from_secret_bytes(bytes: [u8; 32]) -> Self {
        let secret = StaticSecret::from(bytes);
        let public = PublicKey::from(&secret);
        Self { secret, public }
    }

    /// Clave pública `X25519` de 32 bytes anunciada en `GET /node/info`.
    pub fn public_key_bytes(&self) -> [u8; 32] {
        *self.public.as_bytes()
    }

    /// Referencia a la clave secreta para descifrado interno.
    pub fn secret(&self) -> &StaticSecret {
        &self.secret
    }
}

impl fmt::Debug for NodeX25519Keypair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NodeX25519Keypair")
            .field("public", &format!("0x{}", hex::encode(self.public.as_bytes())))
            .field("secret", &"[REDACTED]")
            .finish()
    }
}

/// Sobre cifrado E2EE de un fragmento **XSS** para un nodo **AHB** (`AHB-LIFE-002`).
#[derive(Clone, PartialEq, Eq)]
pub struct E2eeEnvelope {
    pub ephemeral_pubkey: [u8; 32],
    pub nonce: [u8; E2EE_NONCE_LEN],
    pub ciphertext: Vec<u8>,
}

impl fmt::Debug for E2eeEnvelope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("E2eeEnvelope")
            .field(
                "ephemeral_pubkey",
                &format!("0x{}", hex::encode(self.ephemeral_pubkey)),
            )
            .field("nonce", &format!("0x{}", hex::encode(self.nonce)))
            .field("ciphertext_len", &self.ciphertext.len())
            .finish()
    }
}

/// Construye el contexto exacto `info` de `HKDF-SHA256`:
/// `"cambalache-ahb-share-v1|" || deal_id || "|" || party_id`.
pub fn e2ee_hkdf_info(deal_id: &str, party_id: u8) -> String {
    format!("{E2EE_HKDF_INFO_PREFIX}|{deal_id}|{party_id}")
}

fn derive_aead_key(
    shared_secret: &[u8; 32],
    deal_id: &str,
    party_id: u8,
) -> Result<[u8; 32], AhbError> {
    // Salt vacío (`None` == `&[]` en RFC 5869, interoperable con `@noble/hashes/hkdf` salt=undefined/new Uint8Array(0))
    let hk = Hkdf::<Sha256>::new(None, shared_secret);
    let info = e2ee_hkdf_info(deal_id, party_id);
    let mut key = [0u8; 32];
    hk.expand(info.as_bytes(), &mut key)
        .map_err(|_| AhbError::E2ee("falló la expansión HKDF-SHA256".to_string()))?;
    Ok(key)
}

/// Cifra un fragmento **XSS** para un nodo **AHB** con claves efímeras y nonce generados por `OsRng`.
///
/// Primitivas interoperables con TypeScript (`@noble/curves` + `@noble/hashes` + `@noble/ciphers`):
/// 1. `X25519(ephemeral_secret, node_pubkey)` -> `shared_secret` (32 bytes)
/// 2. `HKDF-SHA256(ikm = shared_secret, salt = "", info = "cambalache-ahb-share-v1|" || deal_id || "|" || party_id)` -> `key` (32 bytes)
/// 3. `ChaCha20-Poly1305(key, nonce_12B, aad = "", plaintext = share_32B)` -> `ciphertext` (48 bytes)
pub fn encrypt_share_for_node(
    share: &XssShare,
    node_x25519_pubkey: &[u8; 32],
    deal_id: &str,
) -> Result<E2eeEnvelope, AhbError> {
    let mut eph_secret_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut eph_secret_bytes);
    let mut nonce = [0u8; E2EE_NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);

    let res = encrypt_share_for_node_deterministic(
        share,
        node_x25519_pubkey,
        deal_id,
        eph_secret_bytes,
        nonce,
    );
    eph_secret_bytes.zeroize();
    res
}

/// Variante determinista de `encrypt_share_for_node` (acepta clave efímera y nonce explícitos)
/// para verificación de vectores reproducibles e interoperabilidad con `ui` (`@noble/*`).
pub fn encrypt_share_for_node_deterministic(
    share: &XssShare,
    node_x25519_pubkey: &[u8; 32],
    deal_id: &str,
    ephemeral_secret_bytes: [u8; 32],
    nonce: [u8; E2EE_NONCE_LEN],
) -> Result<E2eeEnvelope, AhbError> {
    if deal_id.is_empty() {
        return Err(AhbError::E2ee("deal_id no puede estar vacío".to_string()));
    }

    let mut eph_secret = StaticSecret::from(ephemeral_secret_bytes);
    let eph_pubkey = PublicKey::from(&eph_secret);
    let recipient_pub = PublicKey::from(*node_x25519_pubkey);

    let shared = eph_secret.diffie_hellman(&recipient_pub);
    if !shared.was_contributory() {
        eph_secret.zeroize();
        return Err(AhbError::E2ee(
            "clave pública X25519 del nodo no contributoria (orden pequeño)".to_string(),
        ));
    }

    let mut shared_bytes = *shared.as_bytes();
    let mut aead_key = derive_aead_key(&shared_bytes, deal_id, share.party_id())?;
    shared_bytes.zeroize();
    eph_secret.zeroize();

    let cipher = ChaCha20Poly1305::new(Key::from_slice(&aead_key));
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), share.as_bytes().as_slice())
        .map_err(|_| AhbError::E2ee("falló el cifrado ChaCha20-Poly1305".to_string()))?;
    aead_key.zeroize();

    Ok(E2eeEnvelope {
        ephemeral_pubkey: *eph_pubkey.as_bytes(),
        nonce,
        ciphertext,
    })
}

/// Descifra un sobre E2EE en el nodo **AHB** destino, verificando longitud exacta y autenticidad AEAD.
pub fn decrypt_share_for_node(
    node_keypair: &NodeX25519Keypair,
    envelope: &E2eeEnvelope,
    deal_id: &str,
    party_id: u8,
    total_parties: u8,
) -> Result<XssShare, AhbError> {
    if envelope.ciphertext.len() != E2EE_SHARE_CIPHERTEXT_LEN {
        return Err(AhbError::E2ee(format!(
            "longitud de ciphertext inválida: se esperaban {E2EE_SHARE_CIPHERTEXT_LEN} bytes, se recibieron {}",
            envelope.ciphertext.len()
        )));
    }

    let sender_pub = PublicKey::from(envelope.ephemeral_pubkey);
    let shared = node_keypair.secret().diffie_hellman(&sender_pub);
    if !shared.was_contributory() {
        return Err(AhbError::E2ee(
            "clave pública efímera X25519 no contributoria".to_string(),
        ));
    }

    let mut shared_bytes = *shared.as_bytes();
    let mut aead_key = derive_aead_key(&shared_bytes, deal_id, party_id)?;
    shared_bytes.zeroize();

    let cipher = ChaCha20Poly1305::new(Key::from_slice(&aead_key));
    aead_key.zeroize();

    let mut plaintext = cipher
        .decrypt(
            Nonce::from_slice(&envelope.nonce),
            envelope.ciphertext.as_slice(),
        )
        .map_err(|_| {
            AhbError::E2ee(
                "falló la autenticación ChaCha20-Poly1305 (clave, deal_id, party_id o ciphertext inválido)"
                    .to_string(),
            )
        })?;

    if plaintext.len() != PREIMAGE_LEN {
        plaintext.zeroize();
        return Err(AhbError::E2ee(format!(
            "longitud de fragmento descifrado inválida: {}",
            plaintext.len()
        )));
    }

    let mut share_bytes = [0u8; PREIMAGE_LEN];
    share_bytes.copy_from_slice(&plaintext);
    plaintext.zeroize();

    let share = XssShare::new(party_id, total_parties, share_bytes)?;
    share_bytes.zeroize();
    Ok(share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn e2ee_roundtrip_and_deterministic_interop_vector() {
        // Vector determinista verificable en TypeScript con @noble/curves + @noble/hashes + @noble/ciphers
        let node_sk = [0x11u8; 32];
        let eph_sk = [0x22u8; 32];
        let nonce = [0x33u8; 12];
        let share_bytes = [0x44u8; 32];
        let deal_id = "deal-interop-001";
        let party_id = 1u8;

        let node_kp = NodeX25519Keypair::from_secret_bytes(node_sk);
        let share = XssShare::new(party_id, 3, share_bytes).unwrap();

        let env1 = encrypt_share_for_node_deterministic(
            &share,
            &node_kp.public_key_bytes(),
            deal_id,
            eph_sk,
            nonce,
        )
        .unwrap();
        let env2 = encrypt_share_for_node_deterministic(
            &share,
            &node_kp.public_key_bytes(),
            deal_id,
            eph_sk,
            nonce,
        )
        .unwrap();

        assert_eq!(env1, env2);
        assert_eq!(env1.ciphertext.len(), E2EE_SHARE_CIPHERTEXT_LEN);
        assert_ne!(&env1.ciphertext[..32], &share_bytes[..]);

        // Paridad bit a bit contra Node.js OpenSSL (RFC 7748 + RFC 5869 + RFC 8439) para interop con `ui`
        assert_eq!(
            format!("0x{}", hex::encode(node_kp.public_key_bytes())),
            "0x7b4e909bbe7ffe44c465a220037d608ee35897d31ef972f07f74892cb0f73f13"
        );
        assert_eq!(
            format!("0x{}", hex::encode(env1.ephemeral_pubkey)),
            "0x0faa684ed28867b97f4a6a2dee5df8ce974e76b7018e3f22a1c4cf2678570f20"
        );
        assert_eq!(
            format!("0x{}", hex::encode(&env1.ciphertext)),
            "0xd16e15b4f18038a502adbbdac6cfabe4e755300759e6e28acf67a7b13dd00fa99b6853435bbdaad44d446dd6ba0b0c12"
        );

        let recovered = decrypt_share_for_node(&node_kp, &env1, deal_id, party_id, 3).unwrap();
        assert_eq!(recovered, share);

        // Separación de dominio: distinto deal_id o distinto party_id falla la autenticación AEAD
        assert!(decrypt_share_for_node(&node_kp, &env1, "otro-deal", party_id, 3).is_err());
        assert!(decrypt_share_for_node(&node_kp, &env1, deal_id, 2, 3).is_err());

        // Cualquier alteración de 1 bit en el ciphertext falla Poly1305
        let mut tampered = env1.clone();
        tampered.ciphertext[0] ^= 0x01;
        assert!(decrypt_share_for_node(&node_kp, &tampered, deal_id, party_id, 3).is_err());

        // Debug redacta secretos
        let dbg = format!("{node_kp:?}");
        assert!(dbg.contains("[REDACTED]"));
        assert!(!dbg.contains("11111111"));
    }

    #[test]
    fn e2ee_rejects_non_contributory_zero_pubkey() {
        let share = XssShare::new(0, 3, [0x55u8; 32]).unwrap();
        let res = encrypt_share_for_node(&share, &[0u8; 32], "deal-zero");
        assert!(matches!(res, Err(AhbError::E2ee(_))));
    }
}
