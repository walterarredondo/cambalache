use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tokio::sync::watch;
use zeroize::Zeroize;

use crate::error::MpcError;

/// Abstracción del canal de comunicación entre nodos **AHB** para rondas MPC (`MPC-API-001`).
#[async_trait]
pub trait MpcTransport: Send + Sync {
    /// Identificador del nodo local (`0..total_parties - 1`).
    fn party_id(&self) -> u8;

    /// Número total $n$ de nodos participantes.
    fn total_parties(&self) -> u8;

    /// Difunde `payload` de este nodo al resto y devuelve el vector ordenado `[0..n-1]`.
    async fn broadcast_round(
        &mut self,
        round_id: u32,
        payload: Vec<u8>,
    ) -> Result<Vec<Vec<u8>>, MpcError>;
}

/// Captura de una ronda completa intercambiada por la red (solo para auditoría/pruebas de privacidad).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptRound {
    pub round_id: u32,
    pub payloads: Vec<Vec<u8>>,
}

/// Métricas de red recolectadas por `InMemoryMeshTransport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeshMetrics {
    pub total_parties: u8,
    pub rounds_completed: u32,
    /// Suma de bytes enviados por todos los nodos en sus mensajes de difusión.
    pub total_broadcast_bytes: u64,
    /// Volumen total en malla punto-a-punto (`total_broadcast_bytes * (n - 1)`).
    pub total_p2p_bytes: u64,
    /// Bytes difundidos por cada nodo `[0..n-1]`.
    pub bytes_per_party: Vec<u64>,
    /// Máximo de rondas activas simultáneamente en el coordinador en memoria.
    pub peak_active_rounds: usize,
    /// Rondas retenidas actualmente en memoria (0 al concluir normalmente).
    pub active_rounds_now: usize,
}

struct RoundSlot {
    payloads: Vec<Option<Vec<u8>>>,
    arrived: usize,
    taken: usize,
    completed: bool,
    tx: watch::Sender<bool>,
    rx: watch::Receiver<bool>,
}

impl RoundSlot {
    fn new(total_parties: usize) -> Self {
        let (tx, rx) = watch::channel(false);
        Self {
            payloads: vec![None; total_parties],
            arrived: 0,
            taken: 0,
            completed: false,
            tx,
            rx,
        }
    }

    fn zeroize_payloads(&mut self) {
        for slot in &mut self.payloads {
            if let Some(bytes) = slot.as_mut() {
                bytes.zeroize();
            }
        }
        self.payloads.clear();
    }
}

struct MeshState {
    total_parties: u8,
    rounds: BTreeMap<u32, RoundSlot>,
    rounds_completed: u32,
    total_broadcast_bytes: u64,
    bytes_per_party: Vec<u64>,
    peak_active_rounds: usize,
    record_transcript: bool,
    transcript: Vec<TranscriptRound>,
}

/// Observador de métricas y registro opcional de mensajes del transporte en memoria.
#[derive(Clone)]
pub struct MeshObserver {
    state: Arc<Mutex<MeshState>>,
}

impl MeshObserver {
    /// Obtiene una instantánea de las métricas acumuladas de rondas y bytes transferidos.
    pub fn metrics(&self) -> MeshMetrics {
        let guard = self.state.lock().expect("mutex de MeshState envenenado");
        let fanout = u64::from(guard.total_parties.saturating_sub(1));
        MeshMetrics {
            total_parties: guard.total_parties,
            rounds_completed: guard.rounds_completed,
            total_broadcast_bytes: guard.total_broadcast_bytes,
            total_p2p_bytes: guard.total_broadcast_bytes.saturating_mul(fanout),
            bytes_per_party: guard.bytes_per_party.clone(),
            peak_active_rounds: guard.peak_active_rounds,
            active_rounds_now: guard.rounds.len(),
        }
    }

    /// Devuelve el registro de rondas capturadas (vacío si la grabación no fue habilitada).
    pub fn transcript(&self) -> Vec<TranscriptRound> {
        let guard = self.state.lock().expect("mutex de MeshState envenenado");
        guard.transcript.clone()
    }
}

/// Transporte MPC en memoria en topología malla completa (`MPC-API-001`).
///
/// Sincroniza $n$ tareas independientes mediante rondas indexadas por `round_id`,
/// contabiliza rondas y bytes transferidos, poda y zeroiza cada ronda al entregarla
/// a los $n$ nodos y soporta grabación opcional de tráfico para pruebas de privacidad.
pub struct InMemoryMeshTransport {
    party_id: u8,
    total_parties: u8,
    state: Arc<Mutex<MeshState>>,
}

impl InMemoryMeshTransport {
    /// Crea una malla de `total_parties` transportes en memoria sin registro de transcript (uso $O(1)$).
    pub fn new_mesh(total_parties: u8) -> Result<(Vec<Self>, MeshObserver), MpcError> {
        Self::build_mesh(total_parties, false)
    }

    /// Crea una malla de `total_parties` transportes en memoria registrando cada ronda para pruebas de privacidad.
    pub fn new_mesh_with_transcript(
        total_parties: u8,
    ) -> Result<(Vec<Self>, MeshObserver), MpcError> {
        Self::build_mesh(total_parties, true)
    }

    fn build_mesh(
        total_parties: u8,
        record_transcript: bool,
    ) -> Result<(Vec<Self>, MeshObserver), MpcError> {
        if total_parties < 2 {
            return Err(MpcError::InvalidPartyCount(total_parties));
        }

        let shared = Arc::new(Mutex::new(MeshState {
            total_parties,
            rounds: BTreeMap::new(),
            rounds_completed: 0,
            total_broadcast_bytes: 0,
            bytes_per_party: vec![0u64; total_parties as usize],
            peak_active_rounds: 0,
            record_transcript,
            transcript: Vec::new(),
        }));

        let transports = (0..total_parties)
            .map(|party_id| Self {
                party_id,
                total_parties,
                state: Arc::clone(&shared),
            })
            .collect();

        let observer = MeshObserver { state: shared };
        Ok((transports, observer))
    }
}

#[async_trait]
impl MpcTransport for InMemoryMeshTransport {
    fn party_id(&self) -> u8 {
        self.party_id
    }

    fn total_parties(&self) -> u8 {
        self.total_parties
    }

    async fn broadcast_round(
        &mut self,
        round_id: u32,
        payload: Vec<u8>,
    ) -> Result<Vec<Vec<u8>>, MpcError> {
        let n = self.total_parties as usize;
        let pid = self.party_id as usize;

        let wait_rx = {
            let mut guard = self.state.lock().expect("mutex de MeshState envenenado");

            let payload_len = payload.len() as u64;
            guard.total_broadcast_bytes = guard.total_broadcast_bytes.saturating_add(payload_len);
            guard.bytes_per_party[pid] = guard.bytes_per_party[pid].saturating_add(payload_len);

            let record_transcript = guard.record_transcript;
            let mut completed_now = false;
            let mut transcript_entry: Option<TranscriptRound> = None;

            let rx_to_wait = {
                let slot = guard
                    .rounds
                    .entry(round_id)
                    .or_insert_with(|| RoundSlot::new(n));

                if slot.payloads[pid].is_some() {
                    return Err(MpcError::DuplicateRoundSubmission {
                        round_id,
                        party_id: self.party_id,
                    });
                }

                slot.payloads[pid] = Some(payload);
                slot.arrived += 1;

                if slot.arrived == n {
                    slot.completed = true;
                    completed_now = true;
                    if record_transcript {
                        let payloads = slot
                            .payloads
                            .iter()
                            .map(|opt| opt.clone().unwrap_or_default())
                            .collect();
                        transcript_entry = Some(TranscriptRound { round_id, payloads });
                    }
                    let _ = slot.tx.send(true);
                    None
                } else {
                    Some(slot.rx.clone())
                }
            };

            let active = guard.rounds.len();
            if active > guard.peak_active_rounds {
                guard.peak_active_rounds = active;
            }
            if completed_now {
                guard.rounds_completed += 1;
            }
            if let Some(entry) = transcript_entry {
                guard.transcript.push(entry);
            }

            rx_to_wait
        };

        if let Some(mut rx) = wait_rx {
            rx.wait_for(|&done| done)
                .await
                .map_err(|_| MpcError::TransportClosed { round_id })?;
        }

        let mut guard = self.state.lock().expect("mutex de MeshState envenenado");
        let (result, should_prune) = {
            let slot = guard
                .rounds
                .get_mut(&round_id)
                .ok_or(MpcError::TransportClosed { round_id })?;

            slot.taken += 1;
            let is_last_reader = slot.taken == n;

            let payloads: Vec<Vec<u8>> = if is_last_reader {
                slot.payloads
                    .iter_mut()
                    .map(|opt| opt.take().unwrap_or_default())
                    .collect()
            } else {
                slot.payloads
                    .iter()
                    .map(|opt| opt.clone().unwrap_or_default())
                    .collect()
            };

            (payloads, is_last_reader)
        };

        if should_prune {
            if let Some(mut removed) = guard.rounds.remove(&round_id) {
                removed.zeroize_payloads();
            }
        }

        Ok(result)
    }
}
