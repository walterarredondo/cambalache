use core::mem;

use rand_core::CryptoRngCore;
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::beaver::{OfflineDealerTripleProvider, TripleProvider};
use crate::error::MpcError;
use crate::secret::XssShare;
use crate::transport::{InMemoryMeshTransport, MeshMetrics, MpcTransport, TranscriptRound};

/// Vector de inicialización estándar FIPS 180-4 para SHA-256 (`H0..H7`).
pub const SHA256_IV: [u32; 8] = [
    0x6a09_e667,
    0xbb67_ae85,
    0x3c6e_f372,
    0xa54f_f53a,
    0x510e_527f,
    0x9b05_688c,
    0x1f83_d9ab,
    0x5be0_cd19,
];

/// Constantes de ronda estándar FIPS 180-4 para SHA-256 (`K[0..64]`).
pub const SHA256_K: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// Número exacto de triples `BeaverTriple32` requeridos por nodo para evaluar
/// un bloque SHA-256 (preimage de 32 bytes) con `Ch`, `Maj` y sumador paralelo
/// de prefijos Kogge-Stone (`add32`):
///
/// - 64 puertas `Ch` (1 triple c/u) = 64
/// - 64 puertas `Maj` (1 triple c/u) = 64
/// - 144 sumas `add32` en `W[16..64]` (48 * 3 * 10) = 1_440
/// - 448 sumas `add32` en las 64 rondas de compresión (64 * 7 * 10) = 4_480
/// - 8 sumas `add32` en la adición final con IV (8 * 10) = 80
/// - Total = 6_128 triples por nodo.
pub const SHA256_REQUIRED_TRIPLES: usize = 6_128;

/// Número exacto de rondas de red por evaluación completa de **MPC de SHA-256**:
///
/// - 64 rondas de compresión * (1 ronda `Ch`+`Maj` + 4 etapas de `add32` * 6 rondas) = 1_600
/// - 1 etapa final de adición con IV (8 `add32` en paralelo * 6 rondas) = 6
/// - 1 ronda de apertura exclusiva del digest final de 256 bits = 1
/// - Total = 1_607 rondas.
pub const SHA256_REQUIRED_ROUNDS: u32 = 1_607;

/// Puertas lineales locales sobre fragmentos XSS en $\mathbb{F}_2^{32}$ (0 rondas de red).
pub mod gates {
    /// Codifica una constante pública `k` como fragmento XSS (`party_id == 0` recibe `k`; resto `0`).
    #[inline]
    pub const fn public_const(k: u32, party_id: u8) -> u32 {
        if party_id == 0 {
            k
        } else {
            0
        }
    }

    /// XOR local entre dos palabras compartidas.
    #[inline]
    pub const fn xor(a: u32, b: u32) -> u32 {
        a ^ b
    }

    /// XOR local entre una palabra compartida y una constante pública.
    #[inline]
    pub const fn xor_const(a: u32, k: u32, party_id: u8) -> u32 {
        if party_id == 0 {
            a ^ k
        } else {
            a
        }
    }

    /// Negación bit a bit local (`NOT`) sobre una palabra compartida.
    #[inline]
    pub const fn not(a: u32, party_id: u8) -> u32 {
        if party_id == 0 {
            !a
        } else {
            a
        }
    }

    /// Rotación a la derecha local (`ROTR`).
    #[inline]
    pub const fn rotr(a: u32, r: u32) -> u32 {
        a.rotate_right(r)
    }

    /// Desplazamiento lógico a la derecha local (`SHR`).
    #[inline]
    pub const fn shr(a: u32, r: u32) -> u32 {
        a >> r
    }

    /// $\Sigma_0(a) = \text{ROTR}^2(a) \oplus \text{ROTR}^{13}(a) \oplus \text{ROTR}^{22}(a)$ (100% local).
    #[inline]
    pub const fn cap_sigma0(a: u32) -> u32 {
        rotr(a, 2) ^ rotr(a, 13) ^ rotr(a, 22)
    }

    /// $\Sigma_1(e) = \text{ROTR}^6(e) \oplus \text{ROTR}^{11}(e) \oplus \text{ROTR}^{25}(e)$ (100% local).
    #[inline]
    pub const fn cap_sigma1(e: u32) -> u32 {
        rotr(e, 6) ^ rotr(e, 11) ^ rotr(e, 25)
    }

    /// $\sigma_0(w) = \text{ROTR}^7(w) \oplus \text{ROTR}^{18}(w) \oplus \text{SHR}^3(w)$ (100% local).
    #[inline]
    pub const fn sigma0(w: u32) -> u32 {
        rotr(w, 7) ^ rotr(w, 18) ^ shr(w, 3)
    }

    /// $\sigma_1(w) = \text{ROTR}^{17}(w) \oplus \text{ROTR}^{19}(w) \oplus \text{SHR}^{10}(w)$ (100% local).
    #[inline]
    pub const fn sigma1(w: u32) -> u32 {
        rotr(w, 17) ^ rotr(w, 19) ^ shr(w, 10)
    }
}

/// Estado de trabajo acotado $O(1)$ en RAM del motor **MPC de SHA-256** (`MPC-SHA256-002`).
///
/// Retiene únicamente los 8 registros de compresión y la ventana deslizante de 16 palabras
/// del message schedule (96 bytes fijos), sin historial de rondas previas.
#[derive(Zeroize, ZeroizeOnDrop)]
struct Sha256WorkingState {
    regs: [u32; 8],
    window: [u32; 16],
}

impl Sha256WorkingState {
    /// Inicializa el estado SHA-256 con el padding determinista de 1 bloque (512 bits)
    /// para un `Preimage` de 32 bytes (`W[0..8]` secretos, `W[8]=0x8000_0000`,
    /// `W[9..15]=0`, `W[15]=0x0000_0100`).
    fn from_share(share: &XssShare) -> Self {
        let party_id = share.party_id();
        let bytes = share.as_bytes();

        let regs = core::array::from_fn(|i| gates::public_const(SHA256_IV[i], party_id));

        let mut window = [0u32; 16];
        for (i, &chunk) in bytes.as_chunks::<4>().0.iter().enumerate() {
            window[i] = u32::from_be_bytes(chunk);
        }
        window[8] = gates::public_const(0x8000_0000, party_id);
        // window[9..15] permanecen en 0x0000_0000.
        window[15] = gates::public_const(0x0000_0100, party_id);

        Self { regs, window }
    }
}

/// Estadísticas de ejecución y prueba de poda de estados acotados $O(1)$ (`MPC-SHA256-002`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpcEvalStats {
    pub rounds_executed: u32,
    pub triples_consumed: usize,
    pub triples_zeroized: usize,
    pub masked_values_zeroized: usize,
    /// Tamaño fijo en bytes del estado de trabajo en RAM (`size_of::<Sha256WorkingState>()` = 96 B).
    pub working_state_bytes: usize,
    /// Tamaño máximo de lote de triples vivo simultáneamente en una sola ronda multiplicativa.
    pub max_live_batch_triples: usize,
    /// Cantidad de estados de rondas previas retenidos al terminar (siempre `0` por poda inmediata).
    pub retained_round_history: usize,
}

/// Resultado de evaluar **MPC de SHA-256** en un nodo individual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpcEvalResult {
    /// Digest público SHA-256 de 256 bits (único valor abierto al finalizar).
    pub digest: [u8; 32],
    /// Métricas de consumo, poda y zeroization del motor.
    pub stats: MpcEvalStats,
}

/// Motor booleano de **MPC de SHA-256** parametrizado por transporte y proveedor de triples (`MPC-API-001`).
pub struct MpcSha256Engine<'a, T: MpcTransport, P: TripleProvider> {
    transport: &'a mut T,
    triples: &'a mut P,
    next_round_id: u32,
    stats: MpcEvalStats,
}

impl<'a, T: MpcTransport, P: TripleProvider> MpcSha256Engine<'a, T, P> {
    /// Crea un nuevo motor MPC de SHA-256 sobre el transporte y proveedor dados.
    pub fn new(transport: &'a mut T, triples: &'a mut P) -> Self {
        Self {
            transport,
            triples,
            next_round_id: 0,
            stats: MpcEvalStats {
                rounds_executed: 0,
                triples_consumed: 0,
                triples_zeroized: 0,
                masked_values_zeroized: 0,
                working_state_bytes: mem::size_of::<Sha256WorkingState>(),
                max_live_batch_triples: 0,
                retained_round_history: 0,
            },
        }
    }

    /// Evalúa en paralelo un lote de puertas AND de 32 bits mediante triples de Beaver
    /// en una única ronda de red, podando y zeroizando inmediatamente los triples y valores
    /// enmascarados `(d, e)` al concluir (`MPC-SHA256-001`, `MPC-SHA256-002`).
    pub async fn and32_batch(&mut self, pairs: &[(u32, u32)]) -> Result<Vec<u32>, MpcError> {
        let count = pairs.len();
        if count == 0 {
            return Ok(Vec::new());
        }

        if count > self.stats.max_live_batch_triples {
            self.stats.max_live_batch_triples = count;
        }

        let mut triples = self.triples.next_batch(count)?;
        self.stats.triples_consumed += count;

        let expected_payload_len = count * 8;
        let mut payload = Vec::with_capacity(expected_payload_len);

        for (idx, &(x_i, y_i)) in pairs.iter().enumerate() {
            let mut d_i = x_i ^ triples[idx].a;
            let mut e_i = y_i ^ triples[idx].b;
            payload.extend_from_slice(&d_i.to_le_bytes());
            payload.extend_from_slice(&e_i.to_le_bytes());
            d_i.zeroize();
            e_i.zeroize();
        }

        let round_id = self.next_round_id;
        self.next_round_id += 1;

        let mut all_payloads = self.transport.broadcast_round(round_id, payload).await?;
        self.stats.rounds_executed += 1;

        let expected_parties = self.transport.total_parties() as usize;
        if all_payloads.len() != expected_parties {
            triples.zeroize();
            for p in &mut all_payloads {
                p.zeroize();
            }
            return Err(MpcError::InvalidRoundPayloadCount {
                round_id,
                expected: expected_parties,
                received: all_payloads.len(),
            });
        }

        if let Some((party_idx, received)) = all_payloads
            .iter()
            .enumerate()
            .find_map(|(idx, p)| (p.len() != expected_payload_len).then_some((idx, p.len())))
        {
            triples.zeroize();
            for buf in &mut all_payloads {
                buf.zeroize();
            }
            return Err(MpcError::InvalidPayloadLength {
                round_id,
                party_id: party_idx,
                expected: expected_payload_len,
                received,
            });
        }

        let is_party_zero = self.transport.party_id() == 0;
        let mut results = Vec::with_capacity(count);

        for (idx, triple) in triples.iter().enumerate() {
            let off = idx * 8;
            let mut d = 0u32;
            let mut e = 0u32;

            for p in &all_payloads {
                d ^= u32::from_le_bytes([p[off], p[off + 1], p[off + 2], p[off + 3]]);
                e ^= u32::from_le_bytes([p[off + 4], p[off + 5], p[off + 6], p[off + 7]]);
            }

            let mut z_i = triple.c ^ (d & triple.b) ^ (e & triple.a);
            if is_party_zero {
                z_i ^= d & e;
            }
            results.push(z_i);

            d.zeroize();
            e.zeroize();
            self.stats.masked_values_zeroized += 1;
        }

        // Poda inmediata y borrado seguro en memoria de triples y mensajes enmascarados.
        triples.zeroize();
        self.stats.triples_zeroized += count;
        for p in &mut all_payloads {
            p.zeroize();
        }
        drop(triples);
        drop(all_payloads);

        Ok(results)
    }

    /// Evalúa una puerta AND de 32 bits mediante un triple de Beaver (1 ronda).
    pub async fn and32(&mut self, x: u32, y: u32) -> Result<u32, MpcError> {
        let mut out = self.and32_batch(&[(x, y)]).await?;
        Ok(out.pop().unwrap_or(0))
    }

    /// Evalúa `Ch(e, f, g) = g ^ (e & (f ^ g))` (1 ronda, 1 triple).
    pub async fn ch(&mut self, e: u32, f: u32, g: u32) -> Result<u32, MpcError> {
        let and_term = self.and32(e, f ^ g).await?;
        Ok(g ^ and_term)
    }

    /// Evalúa `Maj(a, b, c) = a ^ ((a ^ b) & (a ^ c))` (1 ronda, 1 triple).
    pub async fn maj(&mut self, a: u32, b: u32, c: u32) -> Result<u32, MpcError> {
        let and_term = self.and32(a ^ b, a ^ c).await?;
        Ok(a ^ and_term)
    }

    /// Evalúa `Ch(e, f, g)` y `Maj(a, b, c)` en paralelo dentro de una única ronda de red (2 triples).
    pub async fn ch_and_maj(
        &mut self,
        e: u32,
        f: u32,
        g: u32,
        a: u32,
        b: u32,
        c: u32,
    ) -> Result<(u32, u32), MpcError> {
        let mut out = self.and32_batch(&[(e, f ^ g), (a ^ b, a ^ c)]).await?;
        let ch_val = g ^ out[0];
        let maj_val = a ^ out[1];
        out.zeroize();
        Ok((ch_val, maj_val))
    }

    /// Evalúa un lote de sumas modulares de 32 bits ($\bmod 2^{32}$) en paralelo usando
    /// el sumador paralelo de prefijos **Kogge-Stone** sobre $\mathbb{F}_2$ (`MPC-SHA256-001`):
    ///
    /// - Profundidad fija = 6 rondas multiplicativas (vectorizando `g_next` y `p_next` por nivel).
    /// - Consumo exacto = 10 triples `BeaverTriple32` por cada suma.
    pub async fn add32_batch(&mut self, pairs: &[(u32, u32)]) -> Result<Vec<u32>, MpcError> {
        let count = pairs.len();
        if count == 0 {
            return Ok(Vec::new());
        }

        let mut p0: Vec<u32> = pairs.iter().map(|&(x, y)| x ^ y).collect();
        let mut p = p0.clone();

        // Ronda 1: generate inicial g = x & y (1 triple por suma).
        let mut g = self.and32_batch(pairs).await?;

        // Rondas 2..5: niveles shift in {1, 2, 4, 8} vectorizando g_next y p_next (2 triples/suma/nivel).
        let mut and_inputs = Vec::with_capacity(count * 2);
        for shift in [1u32, 2, 4, 8] {
            and_inputs.clear();
            for i in 0..count {
                and_inputs.push((p[i], g[i] << shift));
                and_inputs.push((p[i], p[i] << shift));
            }
            let mut and_out = self.and32_batch(&and_inputs).await?;
            for i in 0..count {
                g[i] ^= and_out[2 * i];
                p[i] = and_out[2 * i + 1];
            }
            and_out.zeroize();
            for (lhs, rhs) in &mut and_inputs {
                lhs.zeroize();
                rhs.zeroize();
            }
        }

        // Ronda 6: nivel final shift = 16 (solo g_next es necesario -> 1 triple/suma).
        and_inputs.clear();
        for i in 0..count {
            and_inputs.push((p[i], g[i] << 16));
        }
        let mut and_out = self.and32_batch(&and_inputs).await?;
        for i in 0..count {
            g[i] ^= and_out[i];
        }
        and_out.zeroize();
        for (lhs, rhs) in &mut and_inputs {
            lhs.zeroize();
            rhs.zeroize();
        }

        // Suma final local: sum = p0 ^ (g << 1).
        let sums: Vec<u32> = (0..count).map(|i| p0[i] ^ (g[i] << 1)).collect();

        p0.zeroize();
        p.zeroize();
        g.zeroize();

        Ok(sums)
    }

    /// Evalúa una suma modular de 32 bits mediante Kogge-Stone (6 rondas, 10 triples).
    pub async fn add32(&mut self, x: u32, y: u32) -> Result<u32, MpcError> {
        let mut out = self.add32_batch(&[(x, y)]).await?;
        Ok(out.pop().unwrap_or(0))
    }

    /// Evalúa el circuito booleano FIPS 180-4 completo de **MPC de SHA-256** sobre `share`,
    /// abriendo al finalizar exclusivamente el digest de 256 bits (`MPC-SHA256-001`).
    pub async fn eval_sha256(mut self, share: &XssShare) -> Result<MpcEvalResult, MpcError> {
        if share.party_id() != self.transport.party_id() {
            return Err(MpcError::PartyMismatch {
                share_party: share.party_id(),
                transport_party: self.transport.party_id(),
            });
        }
        if share.total_parties() != self.transport.total_parties() {
            return Err(MpcError::TotalPartiesMismatch {
                share_parties: share.total_parties(),
                transport_parties: self.transport.total_parties(),
            });
        }

        let party_id = share.party_id();
        let mut state = Sha256WorkingState::from_share(share);

        for (t, &k_const) in SHA256_K.iter().enumerate() {
            let [a, b, c, d, e, f, g, h] = state.regs;
            let mut s0 = gates::cap_sigma0(a);
            let mut s1 = gates::cap_sigma1(e);
            let k_t = gates::public_const(k_const, party_id);

            let (mut ch, mut maj) = self.ch_and_maj(e, f, g, a, b, c).await?;

            let (mut new_e, mut new_a) = if t < 16 {
                let mut w_t = state.window[t];
                let mut batch2 = self.add32_batch(&[(h, s1), (ch, k_t), (s0, maj)]).await?;
                let mut u3 = self.add32(batch2[0], batch2[1]).await?;
                let mut t1 = self.add32(u3, w_t).await?;
                let mut batch5 = self.add32_batch(&[(d, t1), (t1, batch2[2])]).await?;

                let res = (batch5[0], batch5[1]);
                w_t.zeroize();
                batch2.zeroize();
                u3.zeroize();
                t1.zeroize();
                batch5.zeroize();
                res
            } else {
                let mut sig1 = gates::sigma1(state.window[(t - 2) % 16]);
                let mut w_m7 = state.window[(t - 7) % 16];
                let mut sig0 = gates::sigma0(state.window[(t - 15) % 16]);
                let mut w_m16 = state.window[(t - 16) % 16];

                let mut batch2 = self
                    .add32_batch(&[(sig1, w_m7), (sig0, w_m16), (h, s1), (ch, k_t), (s0, maj)])
                    .await?;
                let mut batch3 = self
                    .add32_batch(&[(batch2[0], batch2[1]), (batch2[2], batch2[3])])
                    .await?;

                let mut w_t = batch3[0];
                state.window[t % 16].zeroize();
                state.window[t % 16] = w_t;

                let mut t1 = self.add32(batch3[1], w_t).await?;
                let mut batch5 = self.add32_batch(&[(d, t1), (t1, batch2[4])]).await?;

                let res = (batch5[0], batch5[1]);
                sig1.zeroize();
                w_m7.zeroize();
                sig0.zeroize();
                w_m16.zeroize();
                w_t.zeroize();
                batch2.zeroize();
                batch3.zeroize();
                t1.zeroize();
                batch5.zeroize();
                res
            };

            state.regs = [new_a, a, b, c, new_e, e, f, g];
            new_e.zeroize();
            new_a.zeroize();
            ch.zeroize();
            maj.zeroize();
            s0.zeroize();
            s1.zeroize();
        }

        // Adición final de los 8 registros con el vector inicial IV en una sola etapa vectorizada.
        let mut iv_pairs: [(u32, u32); 8] =
            core::array::from_fn(|i| (state.regs[i], gates::public_const(SHA256_IV[i], party_id)));
        let mut digest_words = self.add32_batch(&iv_pairs).await?;
        for (lhs, rhs) in &mut iv_pairs {
            lhs.zeroize();
            rhs.zeroize();
        }

        // Apertura exclusiva del digest final de 256 bits (`[u32; 8]` en big-endian).
        let mut open_payload = Vec::with_capacity(32);
        for word in &digest_words {
            open_payload.extend_from_slice(&word.to_be_bytes());
        }
        digest_words.zeroize();

        let open_round = self.next_round_id;
        self.next_round_id += 1;

        let mut all_digests = self
            .transport
            .broadcast_round(open_round, open_payload)
            .await?;
        self.stats.rounds_executed += 1;

        let expected_parties = self.transport.total_parties() as usize;
        if all_digests.len() != expected_parties {
            for p in &mut all_digests {
                p.zeroize();
            }
            return Err(MpcError::InvalidRoundPayloadCount {
                round_id: open_round,
                expected: expected_parties,
                received: all_digests.len(),
            });
        }

        if let Some((party_idx, received)) = all_digests
            .iter()
            .enumerate()
            .find_map(|(idx, p)| (p.len() != 32).then_some((idx, p.len())))
        {
            for buf in &mut all_digests {
                buf.zeroize();
            }
            return Err(MpcError::InvalidPayloadLength {
                round_id: open_round,
                party_id: party_idx,
                expected: 32,
                received,
            });
        }

        let mut digest = [0u8; 32];
        for p in &all_digests {
            for (dst, src) in digest.iter_mut().zip(p.iter()) {
                *dst ^= *src;
            }
        }

        for p in &mut all_digests {
            p.zeroize();
        }
        drop(all_digests);
        drop(state);

        Ok(MpcEvalResult {
            digest,
            stats: self.stats,
        })
    }
}

/// Evalúa **MPC de SHA-256** para un nodo individual devolviendo el digest abierto y sus métricas.
pub async fn eval_sha256_mpc<T: MpcTransport, P: TripleProvider>(
    share: &XssShare,
    transport: &mut T,
    triples: &mut P,
) -> Result<MpcEvalResult, MpcError> {
    MpcSha256Engine::new(transport, triples)
        .eval_sha256(share)
        .await
}

/// Evalúa **MPC de SHA-256** sobre el fragmento XSS y verifica en tiempo constante
/// si el digest abierto coincide con `expected_hashlock`, sin reconstruir jamás el `Preimage`.
pub async fn verify_preimage_hash<T: MpcTransport, P: TripleProvider>(
    share: &XssShare,
    expected_hashlock: &[u8; 32],
    transport: &mut T,
    triples: &mut P,
) -> Result<bool, MpcError> {
    let result = eval_sha256_mpc(share, transport, triples).await?;
    Ok(bool::from(result.digest.ct_eq(expected_hashlock)))
}

/// Reporte completo de una ejecución multi-nodo aislada en memoria.
#[derive(Debug, Clone)]
pub struct LocalVerificationReport {
    pub verified: bool,
    pub per_party_verified: Vec<bool>,
    pub computed_digest: [u8; 32],
    pub per_party_stats: Vec<MpcEvalStats>,
    pub per_party_remaining_triples: Vec<usize>,
    pub mesh_metrics: MeshMetrics,
    pub transcript: Vec<TranscriptRound>,
}

/// Ejecuta **MPC de SHA-256** de forma concurrente con $n$ tareas aisladas (una por nodo),
/// cada una recibiendo únicamente su propio `XssShare`, su transporte y su `OfflineDealerTripleProvider`.
pub async fn run_local_mpc_verification(
    shares: Vec<XssShare>,
    expected_hashlock: [u8; 32],
    rng: &mut impl CryptoRngCore,
    record_transcript: bool,
) -> Result<LocalVerificationReport, MpcError> {
    if shares.is_empty() {
        return Err(MpcError::EmptyShares);
    }

    let n = shares[0].total_parties();
    if n < 2 {
        return Err(MpcError::InvalidPartyCount(n));
    }
    if shares.len() != n as usize {
        return Err(MpcError::InsufficientShares {
            expected: n,
            received: shares.len(),
        });
    }

    // Valida correspondencia exacta de party_id 0..n-1 ordenando por party_id.
    let mut ordered_shares: Vec<Option<XssShare>> = (0..n).map(|_| None).collect();
    for share in shares {
        if share.total_parties() != n {
            return Err(MpcError::InconsistentPartyCount {
                expected: n,
                got: share.total_parties(),
            });
        }
        let pid = share.party_id();
        if pid >= n {
            return Err(MpcError::InvalidPartyId {
                party_id: pid,
                total_parties: n,
            });
        }
        if ordered_shares[pid as usize].is_some() {
            return Err(MpcError::DuplicatePartyId(pid));
        }
        ordered_shares[pid as usize] = Some(share);
    }

    let (transports, observer) = if record_transcript {
        InMemoryMeshTransport::new_mesh_with_transcript(n)?
    } else {
        InMemoryMeshTransport::new_mesh(n)?
    };

    let providers = OfflineDealerTripleProvider::generate_for_sha256(n, rng)?;

    let mut handles = Vec::with_capacity(n as usize);
    for ((share_opt, mut transport), mut provider) in
        ordered_shares.into_iter().zip(transports).zip(providers)
    {
        let share = share_opt.ok_or(MpcError::InsufficientShares {
            expected: n,
            received: 0,
        })?;
        let handle = tokio::spawn(async move {
            let eval = eval_sha256_mpc(&share, &mut transport, &mut provider).await?;
            let remaining = provider.remaining();
            let verified = bool::from(eval.digest.ct_eq(&expected_hashlock));
            Ok::<(MpcEvalResult, bool, usize), MpcError>((eval, verified, remaining))
        });
        handles.push(handle);
    }

    let mut per_party_verified = Vec::with_capacity(n as usize);
    let mut per_party_stats = Vec::with_capacity(n as usize);
    let mut per_party_remaining_triples = Vec::with_capacity(n as usize);
    let mut computed_digest = [0u8; 32];

    for (idx, handle) in handles.into_iter().enumerate() {
        let (eval, verified, remaining) = handle
            .await
            .map_err(|err| MpcError::TaskJoin(err.to_string()))??;
        if idx == 0 {
            computed_digest = eval.digest;
        }
        per_party_verified.push(verified);
        per_party_stats.push(eval.stats);
        per_party_remaining_triples.push(remaining);
    }

    let verified = per_party_verified.iter().all(|&ok| ok);
    let mesh_metrics = observer.metrics();
    let transcript = if record_transcript {
        observer.transcript()
    } else {
        Vec::new()
    };

    Ok(LocalVerificationReport {
        verified,
        per_party_verified,
        computed_digest,
        per_party_stats,
        per_party_remaining_triples,
        mesh_metrics,
        transcript,
    })
}
