use core::fmt;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use cambalache_mpc::{
    BeaverTriple32, MpcError, MpcTransport, OfflineDealerTripleProvider, TripleProvider,
    SHA256_REQUIRED_TRIPLES,
};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand_core::OsRng;
use tokio::sync::{watch, Mutex};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::AhbError;
use crate::types::{
    decode_hex_bytes, decode_hex_fixed, encode_hex_0x, MpcRoundMessage, MpcVerifiedCert, NodeVote,
    VoteAction,
};

const MPC_ROUND_DOMAIN: &[u8] = b"cambalache-mpc-round-v1";
const VOTE_DOMAIN: &[u8] = b"cambalache-ahb-vote-v1";
const MPC_CERT_DOMAIN: &[u8] = b"cambalache-ahb-mpc-cert-v1";

/// Proveedor de triples de Beaver almacenado estrictamente en RAM (`AHB-LIFE-001`, `AHB-DEL-002`).
///
/// Recibe los triples pregenerados por `cambalache_mpc::OfflineDealerTripleProvider`,
/// los entrega en $O(1)$ al circuito **MPC de SHA-256** y los borra de forma segura
/// con `Zeroize` + `ZeroizeOnDrop`.
#[derive(Zeroize, ZeroizeOnDrop)]
pub struct StoredTripleProvider {
    /// Almacenados en orden inverso para consumir en $O(1)$ con `Vec::pop`.
    triples: Vec<BeaverTriple32>,
    consumed: usize,
}

impl StoredTripleProvider {
    /// Construye un proveedor desde una secuencia de triples (en orden de consumo).
    pub fn from_triples(mut triples: Vec<BeaverTriple32>) -> Self {
        triples.reverse();
        Self {
            triples,
            consumed: 0,
        }
    }

    /// Serializa un lote de triples a representación binaria compacta (12 bytes LE por triple) en hex.
    pub fn encode_batch_hex(triples: &[BeaverTriple32]) -> String {
        let mut raw = Vec::with_capacity(triples.len() * 12);
        for t in triples {
            raw.extend_from_slice(&t.a.to_le_bytes());
            raw.extend_from_slice(&t.b.to_le_bytes());
            raw.extend_from_slice(&t.c.to_le_bytes());
        }
        let encoded = hex::encode(&raw);
        raw.zeroize();
        encoded
    }

    /// Decodifica triples serializados desde hex (validando longitud exacta de `SHA256_REQUIRED_TRIPLES`).
    pub fn decode_sha256_batch_hex(encoded_hex: &str) -> Result<Self, AhbError> {
        let mut raw = decode_hex_bytes(encoded_hex)?;
        let expected_bytes = SHA256_REQUIRED_TRIPLES * 12;
        if raw.len() != expected_bytes {
            raw.zeroize();
            return Err(AhbError::BadRequest(format!(
                "lote de triples inválido: se esperaban {expected_bytes} bytes ({SHA256_REQUIRED_TRIPLES} triples), se recibieron {}",
                raw.len()
            )));
        }

        let mut triples = Vec::with_capacity(SHA256_REQUIRED_TRIPLES);
        for chunk in raw.as_chunks::<12>().0 {
            let a = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let b = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
            let c = u32::from_le_bytes([chunk[8], chunk[9], chunk[10], chunk[11]]);
            triples.push(BeaverTriple32::new(a, b, c));
        }
        raw.zeroize();

        Ok(Self::from_triples(triples))
    }

    pub fn remaining(&self) -> usize {
        self.triples.len()
    }

    pub fn consumed(&self) -> usize {
        self.consumed
    }
}

impl TripleProvider for StoredTripleProvider {
    fn next_triple32(&mut self) -> Result<BeaverTriple32, MpcError> {
        match self.triples.pop() {
            Some(t) => {
                self.consumed += 1;
                Ok(t)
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
            if let Some(t) = self.triples.pop() {
                batch.push(t);
            }
        }
        self.consumed += count;
        Ok(batch)
    }
}

impl fmt::Debug for StoredTripleProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredTripleProvider")
            .field("remaining", &self.triples.len())
            .field("consumed", &self.consumed)
            .field("triples", &"[REDACTED]")
            .finish()
    }
}

/// Genera en fase offline los lotes de triples de Beaver para ambas piernas (`X_A` y `X_B`)
/// reutilizando directamente `cambalache_mpc::OfflineDealerTripleProvider::generate_for_sha256`.
///
/// Devuelve `(lotes_pierna_a, lotes_pierna_b)` indexados por `party_id` `0..total_parties-1`.
pub fn generate_offline_deal_triples_hex(
    total_parties: u8,
) -> Result<(Vec<String>, Vec<String>), AhbError> {
    let mut providers_a = OfflineDealerTripleProvider::generate_for_sha256(total_parties, &mut OsRng)?;
    let mut providers_b = OfflineDealerTripleProvider::generate_for_sha256(total_parties, &mut OsRng)?;

    let mut hex_a = Vec::with_capacity(total_parties as usize);
    let mut hex_b = Vec::with_capacity(total_parties as usize);

    for prov in &mut providers_a {
        let mut batch = prov.next_batch(SHA256_REQUIRED_TRIPLES)?;
        hex_a.push(StoredTripleProvider::encode_batch_hex(&batch));
        batch.zeroize();
    }
    for prov in &mut providers_b {
        let mut batch = prov.next_batch(SHA256_REQUIRED_TRIPLES)?;
        hex_b.push(StoredTripleProvider::encode_batch_hex(&batch));
        batch.zeroize();
    }

    providers_a.zeroize();
    providers_b.zeroize();

    Ok((hex_a, hex_b))
}

/// Calcula los bytes canónicos firmados por `Ed25519` para una ronda MPC.
fn mpc_round_signing_bytes(
    deal_id: &str,
    session_id: &str,
    round_id: u32,
    sender_party_id: u8,
    payload: &[u8],
) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + deal_id.len() + session_id.len() + payload.len());
    out.extend_from_slice(MPC_ROUND_DOMAIN);
    out.push(b'|');
    out.extend_from_slice(&(deal_id.len() as u32).to_be_bytes());
    out.extend_from_slice(deal_id.as_bytes());
    out.extend_from_slice(&(session_id.len() as u32).to_be_bytes());
    out.extend_from_slice(session_id.as_bytes());
    out.extend_from_slice(&round_id.to_be_bytes());
    out.push(sender_party_id);
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(payload);
    out
}

/// Firma un mensaje de ronda MPC con la clave efímera `Ed25519` del nodo emisor.
pub fn sign_mpc_round_message(
    signing_key: &SigningKey,
    deal_id: &str,
    session_id: &str,
    round_id: u32,
    sender_party_id: u8,
    payload: &[u8],
) -> MpcRoundMessage {
    let msg = mpc_round_signing_bytes(deal_id, session_id, round_id, sender_party_id, payload);
    let sig = signing_key.sign(&msg);
    MpcRoundMessage {
        deal_id: deal_id.to_string(),
        session_id: session_id.to_string(),
        round_id,
        sender_party_id,
        payload_hex: encode_hex_0x(payload),
        signature_hex: encode_hex_0x(&sig.to_bytes()),
    }
}

/// Verifica la firma `Ed25519` de un mensaje de ronda MPC y devuelve el payload decodificado.
pub fn verify_mpc_round_message(
    msg: &MpcRoundMessage,
    verifying_key: &VerifyingKey,
) -> Result<Vec<u8>, AhbError> {
    let payload = decode_hex_bytes(&msg.payload_hex)?;
    let sig_bytes = decode_hex_fixed::<64>(&msg.signature_hex, "signature_hex")?;
    let sig = Signature::from_bytes(&sig_bytes);
    let canonical = mpc_round_signing_bytes(
        &msg.deal_id,
        &msg.session_id,
        msg.round_id,
        msg.sender_party_id,
        &payload,
    );
    verifying_key.verify(&canonical, &sig).map_err(|_| {
        AhbError::PeerAuth(format!(
            "firma Ed25519 inválida del nodo {} en ronda MPC {}",
            msg.sender_party_id, msg.round_id
        ))
    })?;
    Ok(payload)
}

fn vote_signing_bytes(deal_id: &str, party_id: u8, verdict_hash: &str, action: VoteAction) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + deal_id.len() + verdict_hash.len());
    out.extend_from_slice(VOTE_DOMAIN);
    out.push(b'|');
    out.extend_from_slice(deal_id.as_bytes());
    out.push(b'|');
    out.push(party_id);
    out.push(b'|');
    out.extend_from_slice(verdict_hash.as_bytes());
    out.push(b'|');
    out.extend_from_slice(action.as_str().as_bytes());
    out
}

/// Firma un voto de consenso `NodeVote` con la clave efímera `Ed25519` del nodo (`AHB-LIFE-003`).
pub fn sign_node_vote(
    signing_key: &SigningKey,
    deal_id: &str,
    party_id: u8,
    verdict_hash: &str,
    action: VoteAction,
) -> NodeVote {
    let bytes = vote_signing_bytes(deal_id, party_id, verdict_hash, action);
    let sig = signing_key.sign(&bytes);
    NodeVote {
        deal_id: deal_id.to_string(),
        party_id,
        verdict_hash: verdict_hash.to_string(),
        action,
        signature_hex: encode_hex_0x(&sig.to_bytes()),
    }
}

/// Verifica la firma `Ed25519` de un `NodeVote` entrante.
pub fn verify_node_vote(vote: &NodeVote, verifying_key: &VerifyingKey) -> Result<(), AhbError> {
    let sig_bytes = decode_hex_fixed::<64>(&vote.signature_hex, "signature_hex")?;
    let sig = Signature::from_bytes(&sig_bytes);
    let bytes = vote_signing_bytes(&vote.deal_id, vote.party_id, &vote.verdict_hash, vote.action);
    verifying_key.verify(&bytes, &sig).map_err(|_| {
        AhbError::PeerAuth(format!(
            "firma Ed25519 inválida en NodeVote del nodo {}",
            vote.party_id
        ))
    })
}

fn mpc_cert_signing_bytes(
    deal_id: &str,
    party_id: u8,
    hashlock_a: &str,
    hashlock_b: &str,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + deal_id.len() + hashlock_a.len() + hashlock_b.len());
    out.extend_from_slice(MPC_CERT_DOMAIN);
    out.push(b'|');
    out.extend_from_slice(deal_id.as_bytes());
    out.push(b'|');
    out.push(party_id);
    out.push(b'|');
    out.extend_from_slice(hashlock_a.as_bytes());
    out.push(b'|');
    out.extend_from_slice(hashlock_b.as_bytes());
    out
}

/// Firma un certificado efímero `MpcVerifiedCert` tras confirmar `H_A` y `H_B` por **MPC de SHA-256**.
pub fn sign_mpc_verified_cert(
    signing_key: &SigningKey,
    deal_id: &str,
    party_id: u8,
    hashlock_a: &[u8; 32],
    hashlock_b: &[u8; 32],
) -> MpcVerifiedCert {
    let ha = encode_hex_0x(hashlock_a);
    let hb = encode_hex_0x(hashlock_b);
    let bytes = mpc_cert_signing_bytes(deal_id, party_id, &ha, &hb);
    let sig = signing_key.sign(&bytes);
    MpcVerifiedCert {
        deal_id: deal_id.to_string(),
        party_id,
        hashlock_a: ha,
        hashlock_b: hb,
        signature_hex: encode_hex_0x(&sig.to_bytes()),
    }
}

/// Verifica la firma `Ed25519` de un `MpcVerifiedCert`.
pub fn verify_mpc_verified_cert(
    cert: &MpcVerifiedCert,
    verifying_key: &VerifyingKey,
) -> Result<(), AhbError> {
    let sig_bytes = decode_hex_fixed::<64>(&cert.signature_hex, "signature_hex")?;
    let sig = Signature::from_bytes(&sig_bytes);
    let bytes = mpc_cert_signing_bytes(&cert.deal_id, cert.party_id, &cert.hashlock_a, &cert.hashlock_b);
    verifying_key
        .verify(&bytes, &sig)
        .map_err(|_| AhbError::PeerAuth("firma Ed25519 inválida en MpcVerifiedCert".to_string()))
}

struct RoundBucket {
    payloads: Vec<Option<Vec<u8>>>,
    arrived: usize,
    tx: watch::Sender<bool>,
    rx: watch::Receiver<bool>,
}

impl RoundBucket {
    fn new(total_parties: usize) -> Self {
        let (tx, rx) = watch::channel(false);
        Self {
            payloads: vec![None; total_parties],
            arrived: 0,
            tx,
            rx,
        }
    }

    fn zeroize_all(&mut self) {
        for slot in &mut self.payloads {
            if let Some(bytes) = slot.as_mut() {
                bytes.zeroize();
            }
        }
        self.payloads.clear();
    }
}

/// Buzón en memoria para sincronizar rondas de **MPC de SHA-256** por `(session_id, round_id)`.
///
/// Poda y aplica `zeroize` inmediatamente al entregar cada ronda completa (`MPC-SHA256-002`).
pub struct MpcRoundInbox {
    total_parties: u8,
    sessions: Mutex<HashMap<String, BTreeMap<u32, RoundBucket>>>,
}

impl MpcRoundInbox {
    pub fn new(total_parties: u8) -> Self {
        Self {
            total_parties,
            sessions: Mutex::new(HashMap::new()),
        }
    }

    /// Inserta el payload verificado de `sender_party_id` para `(session_id, round_id)`.
    pub async fn deliver(
        &self,
        session_id: &str,
        round_id: u32,
        sender_party_id: u8,
        payload: Vec<u8>,
    ) -> Result<(), AhbError> {
        if sender_party_id >= self.total_parties {
            return Err(AhbError::BadRequest(format!(
                "sender_party_id {sender_party_id} fuera de rango (n = {})",
                self.total_parties
            )));
        }

        let n = self.total_parties as usize;
        let idx = sender_party_id as usize;

        let mut sessions = self.sessions.lock().await;
        let rounds = sessions.entry(session_id.to_string()).or_default();
        let bucket = rounds.entry(round_id).or_insert_with(|| RoundBucket::new(n));

        if bucket.payloads[idx].is_some() {
            // Reenvío idempotente o duplicado: rechazamos si difiere
            if bucket.payloads[idx].as_deref() == Some(payload.as_slice()) {
                return Ok(());
            }
            return Err(AhbError::Conflict(format!(
                "payload duplicado y distinto del nodo {sender_party_id} en sesión {session_id} ronda {round_id}"
            )));
        }

        bucket.payloads[idx] = Some(payload);
        bucket.arrived += 1;
        if bucket.arrived == n {
            let _ = bucket.tx.send(true);
        }
        Ok(())
    }

    /// Espera a que estén presentes los `n` payloads de `(session_id, round_id)`,
    /// los extrae en orden `[0..n-1]` y poda el bucket de la RAM.
    pub async fn take_completed_round(
        &self,
        session_id: &str,
        round_id: u32,
        timeout: Duration,
    ) -> Result<Vec<Vec<u8>>, MpcError> {
        let n = self.total_parties as usize;
        let wait_rx = {
            let mut sessions = self.sessions.lock().await;
            let rounds = sessions.entry(session_id.to_string()).or_default();
            let bucket = rounds.entry(round_id).or_insert_with(|| RoundBucket::new(n));
            if bucket.arrived == n {
                None
            } else {
                Some(bucket.rx.clone())
            }
        };

        if let Some(mut rx) = wait_rx {
            tokio::time::timeout(timeout, rx.wait_for(|&done| done))
                .await
                .map_err(|_| MpcError::TransportClosed { round_id })?
                .map_err(|_| MpcError::TransportClosed { round_id })?;
        }

        let mut sessions = self.sessions.lock().await;
        let rounds = sessions
            .get_mut(session_id)
            .ok_or(MpcError::TransportClosed { round_id })?;
        let mut bucket = rounds
            .remove(&round_id)
            .ok_or(MpcError::TransportClosed { round_id })?;
        if rounds.is_empty() {
            sessions.remove(session_id);
        }

        let mut out = Vec::with_capacity(n);
        for slot in &mut bucket.payloads {
            out.push(slot.take().unwrap_or_default());
        }
        bucket.zeroize_all();
        Ok(out)
    }

    /// Borra y aplica `zeroize` a cualquier ronda pendiente en RAM (`AHB-DEL-002`).
    pub async fn zeroize_all(&self) {
        let mut sessions = self.sessions.lock().await;
        for rounds in sessions.values_mut() {
            for bucket in rounds.values_mut() {
                bucket.zeroize_all();
            }
            rounds.clear();
        }
        sessions.clear();
    }
}

/// Transporte **MPC de SHA-256** sobre HTTP autenticado con firmas `Ed25519` (`POST /node/mpc/round`).
///
/// Implementa `cambalache_mpc::MpcTransport` para ejecutar el circuito booleano real de
/// `cambalache-mpc` entre 3 procesos o 3 contenedores Docker aislados.
pub struct HttpSignedMpcTransport {
    deal_id: String,
    session_id: String,
    party_id: u8,
    total_parties: u8,
    peer_urls: Vec<String>,
    signing_key: SigningKey,
    http: reqwest::Client,
    inbox: Arc<MpcRoundInbox>,
    round_timeout: Duration,
}

impl HttpSignedMpcTransport {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        deal_id: String,
        session_id: String,
        party_id: u8,
        total_parties: u8,
        peer_urls: Vec<String>,
        signing_key: SigningKey,
        http: reqwest::Client,
        inbox: Arc<MpcRoundInbox>,
        round_timeout: Duration,
    ) -> Self {
        Self {
            deal_id,
            session_id,
            party_id,
            total_parties,
            peer_urls,
            signing_key,
            http,
            inbox,
            round_timeout,
        }
    }

}

async fn send_round_to_peer(
    http: &reqwest::Client,
    deal_id: &str,
    party_id: u8,
    endpoint: &str,
    msg: &MpcRoundMessage,
) -> Result<(), MpcError> {
    let mut last_err = String::new();

    for attempt in 0..25 {
        match http.post(endpoint).json(msg).send().await {
            Ok(resp) if resp.status().is_success() => return Ok(()),
            Ok(resp) => {
                let status = resp.status();
                let text = resp.text().await.unwrap_or_default();
                last_err = format!("HTTP {status}: {text}");
                // 403/400 son errores definitivos; 5xx/409 transitorios pueden reintentarse brevemente
                if status.as_u16() == 403 || status.as_u16() == 400 {
                    break;
                }
            }
            Err(e) => {
                last_err = e.to_string();
            }
        }
        if attempt < 24 {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    }

    tracing::warn!(
        deal_id = %deal_id,
        party_id = party_id,
        round_id = msg.round_id,
        peer = %endpoint,
        error = %last_err,
        "falló envío de ronda MPC al nodo par"
    );
    Err(MpcError::TransportClosed {
        round_id: msg.round_id,
    })
}

#[async_trait]
impl MpcTransport for HttpSignedMpcTransport {
    fn party_id(&self) -> u8 {
        self.party_id
    }

    fn total_parties(&self) -> u8 {
        self.total_parties
    }

    async fn broadcast_round(
        &mut self,
        round_id: u32,
        mut payload: Vec<u8>,
    ) -> Result<Vec<Vec<u8>>, MpcError> {
        let msg = sign_mpc_round_message(
            &self.signing_key,
            &self.deal_id,
            &self.session_id,
            round_id,
            self.party_id,
            &payload,
        );

        // 1. Entregar nuestro propio payload en el buzón local
        self.inbox
            .deliver(&self.session_id, round_id, self.party_id, payload.clone())
            .await
            .map_err(|_| MpcError::DuplicateRoundSubmission {
                round_id,
                party_id: self.party_id,
            })?;
        payload.zeroize();

        // 2. Difundir el mensaje firmado Ed25519 a todos los demás nodos en paralelo
        let mut join_set = tokio::task::JoinSet::new();
        for (idx, url) in self.peer_urls.iter().enumerate() {
            if idx as u8 != self.party_id {
                let endpoint = format!("{}/node/mpc/round", url.trim_end_matches('/'));
                let http = self.http.clone();
                let deal_id = self.deal_id.clone();
                let party_id = self.party_id;
                let msg_clone = msg.clone();
                join_set.spawn(async move {
                    send_round_to_peer(&http, &deal_id, party_id, &endpoint, &msg_clone).await
                });
            }
        }

        while let Some(res) = join_set.join_next().await {
            res.map_err(|_| MpcError::TransportClosed { round_id })??;
        }

        // 3. Esperar a recibir los n payloads verificados y podar la ronda
        self.inbox
            .take_completed_round(&self.session_id, round_id, self.round_timeout)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ed25519_signs_and_verifies_mpc_round_vote_and_cert() {
        let sk = SigningKey::generate(&mut OsRng);
        let vk = sk.verifying_key();
        let other_vk = SigningKey::generate(&mut OsRng).verifying_key();

        let msg = sign_mpc_round_message(&sk, "deal-1", "A", 42, 0, &[1, 2, 3, 4]);
        assert_eq!(verify_mpc_round_message(&msg, &vk).unwrap(), vec![1, 2, 3, 4]);
        assert!(verify_mpc_round_message(&msg, &other_vk).is_err());

        let vote = sign_node_vote(&sk, "deal-1", 0, "0xabcd", VoteAction::Release);
        assert!(verify_node_vote(&vote, &vk).is_ok());
        assert!(verify_node_vote(&vote, &other_vk).is_err());

        let cert = sign_mpc_verified_cert(&sk, "deal-1", 0, &[0x11; 32], &[0x22; 32]);
        assert!(verify_mpc_verified_cert(&cert, &vk).is_ok());
        assert!(verify_mpc_verified_cert(&cert, &other_vk).is_err());
    }

    #[test]
    fn offline_dealer_triples_roundtrip_hex_and_preserve_beaver_relation() {
        let (hex_a, _hex_b) = generate_offline_deal_triples_hex(3).unwrap();
        assert_eq!(hex_a.len(), 3);
        let mut p0 = StoredTripleProvider::decode_sha256_batch_hex(&hex_a[0]).unwrap();
        let mut p1 = StoredTripleProvider::decode_sha256_batch_hex(&hex_a[1]).unwrap();
        let mut p2 = StoredTripleProvider::decode_sha256_batch_hex(&hex_a[2]).unwrap();
        assert_eq!(p0.remaining(), SHA256_REQUIRED_TRIPLES);

        for _ in 0..10 {
            let t0 = p0.next_triple32().unwrap();
            let t1 = p1.next_triple32().unwrap();
            let t2 = p2.next_triple32().unwrap();
            assert_eq!((t0.a ^ t1.a ^ t2.a) & (t0.b ^ t1.b ^ t2.b), t0.c ^ t1.c ^ t2.c);
        }
    }
}
