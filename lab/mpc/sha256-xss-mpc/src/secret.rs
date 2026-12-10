use core::fmt;

use rand_core::CryptoRngCore;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::MpcError;

/// Longitud fija en bytes de todo `Preimage` y cada fragmento `XssShare` (`MPC-XSS-001`).
pub const PREIMAGE_LEN: usize = 32;

/// Secreto `Preimage` de exactamente 32 bytes (256 bits) (`MPC-XSS-001`).
///
/// Implementa `Zeroize` + `ZeroizeOnDrop` (`MPC-SHA256-002`) y redacta siempre
/// su contenido en `Debug` y `Display` (`MPC-SEC-001`).
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Preimage([u8; PREIMAGE_LEN]);

impl Preimage {
    /// Crea un `Preimage` a partir de 32 bytes.
    pub fn new(bytes: [u8; PREIMAGE_LEN]) -> Self {
        Self(bytes)
    }

    /// Genera un `Preimage` uniforme de 32 bytes mediante CSPRNG.
    pub fn random(rng: &mut impl CryptoRngCore) -> Self {
        let mut buf = [0u8; PREIMAGE_LEN];
        rng.fill_bytes(&mut buf);
        let preimage = Self(buf);
        buf.zeroize();
        preimage
    }

    /// Acceso controlado a los bytes internos del `Preimage`.
    pub fn as_bytes(&self) -> &[u8; PREIMAGE_LEN] {
        &self.0
    }

    /// Calcula el compromiso público `hashlock = SHA-256(preimage)` de 32 bytes.
    pub fn sha256(&self) -> [u8; 32] {
        let digest = Sha256::digest(self.0);
        let mut out = [0u8; 32];
        out.copy_from_slice(&digest);
        out
    }
}

impl PartialEq for Preimage {
    fn eq(&self, other: &Self) -> bool {
        bool::from(self.0.ct_eq(&other.0))
    }
}

impl Eq for Preimage {}

impl fmt::Debug for Preimage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Preimage([REDACTED])")
    }
}

impl fmt::Display for Preimage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Preimage([REDACTED])")
    }
}

/// Fragmento individual del esquema **XSS** $n$-de-$n$ (`MPC-XSS-001`).
///
/// Implementa `Zeroize` + `ZeroizeOnDrop` (`MPC-SHA256-002`) y redacta siempre
/// los bytes del fragmento en `Debug` y `Display` (`MPC-SEC-001`).
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct XssShare {
    party_id: u8,
    total_parties: u8,
    bytes: [u8; PREIMAGE_LEN],
}

impl XssShare {
    /// Construye un fragmento XSS validando `total_parties >= 2` y `party_id < total_parties`.
    pub fn new(
        party_id: u8,
        total_parties: u8,
        bytes: [u8; PREIMAGE_LEN],
    ) -> Result<Self, MpcError> {
        if total_parties < 2 {
            return Err(MpcError::InvalidPartyCount(total_parties));
        }
        if party_id >= total_parties {
            return Err(MpcError::InvalidPartyId {
                party_id,
                total_parties,
            });
        }
        Ok(Self {
            party_id,
            total_parties,
            bytes,
        })
    }

    /// Identificador del nodo propietario del fragmento (`0..total_parties - 1`).
    pub fn party_id(&self) -> u8 {
        self.party_id
    }

    /// Número total $n$ de nodos participantes.
    pub fn total_parties(&self) -> u8 {
        self.total_parties
    }

    /// Acceso controlado a los 32 bytes del fragmento XSS.
    pub fn as_bytes(&self) -> &[u8; PREIMAGE_LEN] {
        &self.bytes
    }

    /// Invierte exactamente un bit del fragmento (útil en pruebas de detección de corrupción).
    pub fn flip_bit(&mut self, bit_index: usize) -> Result<(), MpcError> {
        if bit_index >= PREIMAGE_LEN * 8 {
            return Err(MpcError::BitIndexOutOfRange { bit_index });
        }
        self.bytes[bit_index / 8] ^= 1u8 << (bit_index % 8);
        Ok(())
    }
}

impl PartialEq for XssShare {
    fn eq(&self, other: &Self) -> bool {
        self.party_id == other.party_id
            && self.total_parties == other.total_parties
            && bool::from(self.bytes.ct_eq(&other.bytes))
    }
}

impl Eq for XssShare {}

impl fmt::Debug for XssShare {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("XssShare")
            .field("party_id", &self.party_id)
            .field("total_parties", &self.total_parties)
            .field("bytes", &"[REDACTED]")
            .finish()
    }
}

impl fmt::Display for XssShare {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "XssShare(party_id={}, total_parties={}, bytes=[REDACTED])",
            self.party_id, self.total_parties
        )
    }
}

/// Divide un `Preimage` de 32 bytes en $n \ge 2$ fragmentos **XSS** ($n$-de-$n$) (`MPC-XSS-001`).
///
/// Genera $n - 1$ fragmentos uniformes con CSPRNG y calcula el último como
/// $X_{n-1} = X \oplus X_0 \oplus \dots \oplus X_{n-2}$.
pub fn split_xss(
    secret: &Preimage,
    n: u8,
    rng: &mut impl CryptoRngCore,
) -> Result<Vec<XssShare>, MpcError> {
    if n < 2 {
        return Err(MpcError::InvalidPartyCount(n));
    }

    let mut acc = *secret.as_bytes();
    let mut shares = Vec::with_capacity(n as usize);
    let mut buf = [0u8; PREIMAGE_LEN];

    for party_id in 0..(n - 1) {
        rng.fill_bytes(&mut buf);
        for (a, b) in acc.iter_mut().zip(buf.iter()) {
            *a ^= *b;
        }
        shares.push(XssShare {
            party_id,
            total_parties: n,
            bytes: buf,
        });
        buf.zeroize();
    }

    shares.push(XssShare {
        party_id: n - 1,
        total_parties: n,
        bytes: acc,
    });
    acc.zeroize();

    Ok(shares)
}

/// Reconstruye un `Preimage` a partir de exactamente los $n$ fragmentos **XSS** (`0..n-1`) sin duplicados (`MPC-XSS-001`).
pub fn reconstruct_xss(shares: &[XssShare]) -> Result<Preimage, MpcError> {
    if shares.is_empty() {
        return Err(MpcError::EmptyShares);
    }

    let expected_n = shares[0].total_parties;
    if expected_n < 2 {
        return Err(MpcError::InvalidPartyCount(expected_n));
    }

    let mut seen = vec![false; expected_n as usize];
    let mut acc = [0u8; PREIMAGE_LEN];

    for share in shares {
        if share.total_parties != expected_n {
            acc.zeroize();
            return Err(MpcError::InconsistentPartyCount {
                expected: expected_n,
                got: share.total_parties,
            });
        }
        if share.party_id >= expected_n {
            acc.zeroize();
            return Err(MpcError::InvalidPartyId {
                party_id: share.party_id,
                total_parties: expected_n,
            });
        }
        let idx = share.party_id as usize;
        if seen[idx] {
            acc.zeroize();
            return Err(MpcError::DuplicatePartyId(share.party_id));
        }
        seen[idx] = true;
        for (a, b) in acc.iter_mut().zip(share.bytes.iter()) {
            *a ^= *b;
        }
    }

    if shares.len() != expected_n as usize || seen.iter().any(|&present| !present) {
        acc.zeroize();
        return Err(MpcError::InsufficientShares {
            expected: expected_n,
            received: shares.len(),
        });
    }

    let preimage = Preimage::new(acc);
    acc.zeroize();
    Ok(preimage)
}
