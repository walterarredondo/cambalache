use core::fmt;

use rand_core::CryptoRngCore;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::MpcError;
use crate::sha256::SHA256_REQUIRED_TRIPLES;

/// Triple de Beaver vectorizado de 32 bits sobre $\mathbb{F}_2^{32}$.
///
/// Para un conjunto de $n$ nodos, los fragmentos $(a_i, b_i, c_i)$ satisfacen:
/// $\bigoplus_i c_i = (\bigoplus_i a_i) \land (\bigoplus_i b_i)$.
///
/// Implementa `Zeroize` + `ZeroizeOnDrop` (`MPC-SHA256-002`) y redacta siempre
/// su contenido en `Debug` y `Display` (`MPC-SEC-001`).
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct BeaverTriple32 {
    pub a: u32,
    pub b: u32,
    pub c: u32,
}

impl BeaverTriple32 {
    /// Crea un nuevo triple de Beaver de 32 bits.
    pub fn new(a: u32, b: u32, c: u32) -> Self {
        Self { a, b, c }
    }
}

impl fmt::Debug for BeaverTriple32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BeaverTriple32([REDACTED])")
    }
}

impl fmt::Display for BeaverTriple32 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("BeaverTriple32([REDACTED])")
    }
}

/// Abstracción del proveedor de triples de Beaver (`MPC-API-001`).
///
/// Desacopla el circuito booleano de **MPC de SHA-256** del mecanismo offline
/// de generación de triples (dealer offline en v1; OT post-cuántico en v2).
pub trait TripleProvider: Send {
    /// Consume y devuelve el siguiente triple de Beaver de 32 bits.
    fn next_triple32(&mut self) -> Result<BeaverTriple32, MpcError>;

    /// Consume y devuelve un lote de `count` triples de Beaver de 32 bits.
    fn next_batch(&mut self, count: usize) -> Result<Vec<BeaverTriple32>, MpcError> {
        let mut batch = Vec::with_capacity(count);
        for _ in 0..count {
            batch.push(self.next_triple32()?);
        }
        Ok(batch)
    }
}

/// Proveedor offline de triples de Beaver para v1 (`MPC-API-001`, `MPC-SEC-002`).
///
/// Pregenera de forma aislada el lote exacto de triples para los $n$ nodos
/// antes de la fase online de **MPC de SHA-256**. Al descartarse aplica
/// `ZeroizeOnDrop` sobre cualquier triple restante.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct OfflineDealerTripleProvider {
    party_id: u8,
    total_parties: u8,
    /// Almacenados en orden inverso para consumir en $O(1)$ vía `Vec::pop`.
    triples: Vec<BeaverTriple32>,
    consumed: usize,
}

impl OfflineDealerTripleProvider {
    /// Genera el número exacto de triples requeridos para una evaluación completa
    /// de **MPC de SHA-256** (`SHA256_REQUIRED_TRIPLES = 6_128` por nodo).
    pub fn generate_for_sha256(
        total_parties: u8,
        rng: &mut impl CryptoRngCore,
    ) -> Result<Vec<Self>, MpcError> {
        Self::generate(total_parties, SHA256_REQUIRED_TRIPLES, rng)
    }

    /// Genera `count` triples de Beaver correlacionados para `total_parties` nodos ($n \ge 2$).
    pub fn generate(
        total_parties: u8,
        count: usize,
        rng: &mut impl CryptoRngCore,
    ) -> Result<Vec<Self>, MpcError> {
        if total_parties < 2 {
            return Err(MpcError::InvalidPartyCount(total_parties));
        }

        let n = total_parties as usize;
        let mut per_party: Vec<Vec<BeaverTriple32>> =
            (0..n).map(|_| Vec::with_capacity(count)).collect();

        let mut a_shares = vec![0u32; n];
        let mut b_shares = vec![0u32; n];
        let mut c_shares = vec![0u32; n];

        for _ in 0..count {
            let mut a_full = 0u32;
            let mut b_full = 0u32;

            for i in 0..n {
                let a_i = rng.next_u32();
                let b_i = rng.next_u32();
                a_shares[i] = a_i;
                b_shares[i] = b_i;
                a_full ^= a_i;
                b_full ^= b_i;
            }

            let mut c_full = a_full & b_full;
            let mut c_acc = c_full;
            for c_slot in c_shares.iter_mut().take(n - 1) {
                let c_i = rng.next_u32();
                *c_slot = c_i;
                c_acc ^= c_i;
            }
            c_shares[n - 1] = c_acc;

            for i in 0..n {
                per_party[i].push(BeaverTriple32::new(a_shares[i], b_shares[i], c_shares[i]));
            }

            a_full.zeroize();
            b_full.zeroize();
            c_full.zeroize();
            c_acc.zeroize();
            a_shares.as_mut_slice().zeroize();
            b_shares.as_mut_slice().zeroize();
            c_shares.as_mut_slice().zeroize();
        }

        a_shares.zeroize();
        b_shares.zeroize();
        c_shares.zeroize();

        let mut providers = Vec::with_capacity(n);
        for (idx, mut triples) in per_party.into_iter().enumerate() {
            triples.reverse();
            providers.push(Self {
                party_id: idx as u8,
                total_parties,
                triples,
                consumed: 0,
            });
        }

        Ok(providers)
    }

    /// Identificador del nodo dueño de este proveedor.
    pub fn party_id(&self) -> u8 {
        self.party_id
    }

    /// Total de nodos del clúster.
    pub fn total_parties(&self) -> u8 {
        self.total_parties
    }

    /// Triples disponibles aún no consumidos.
    pub fn remaining(&self) -> usize {
        self.triples.len()
    }

    /// Triples ya consumidos durante la fase online.
    pub fn consumed(&self) -> usize {
        self.consumed
    }
}

impl TripleProvider for OfflineDealerTripleProvider {
    fn next_triple32(&mut self) -> Result<BeaverTriple32, MpcError> {
        match self.triples.pop() {
            Some(triple) => {
                self.consumed += 1;
                Ok(triple)
            }
            None => Err(MpcError::InsufficientTriples {
                requested: 1,
                available: 0,
            }),
        }
    }

    fn next_batch(&mut self, count: usize) -> Result<Vec<BeaverTriple32>, MpcError> {
        if self.triples.len() < count {
            return Err(MpcError::InsufficientTriples {
                requested: count,
                available: self.triples.len(),
            });
        }
        let mut batch = Vec::with_capacity(count);
        for _ in 0..count {
            if let Some(triple) = self.triples.pop() {
                batch.push(triple);
            }
        }
        self.consumed += count;
        Ok(batch)
    }
}

impl fmt::Debug for OfflineDealerTripleProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OfflineDealerTripleProvider")
            .field("party_id", &self.party_id)
            .field("total_parties", &self.total_parties)
            .field("remaining", &self.triples.len())
            .field("consumed", &self.consumed)
            .field("triples", &"[REDACTED]")
            .finish()
    }
}

impl fmt::Display for OfflineDealerTripleProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "OfflineDealerTripleProvider(party_id={}, remaining={}, consumed={}, triples=[REDACTED])",
            self.party_id,
            self.triples.len(),
            self.consumed
        )
    }
}
