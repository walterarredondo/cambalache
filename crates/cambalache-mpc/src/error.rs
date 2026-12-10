use thiserror::Error;

/// Errores del módulo `mpc`.
///
/// Conforme a `MPC-SEC-001`, ninguna variante expone bytes de `Preimage`,
/// `XssShare` ni `BeaverTriple32`.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum MpcError {
    #[error("número de nodos inválido: {0} (se requiere n >= 2)")]
    InvalidPartyCount(u8),

    #[error("identificador de nodo inválido: {party_id} para n = {total_parties}")]
    InvalidPartyId { party_id: u8, total_parties: u8 },

    #[error("la lista de fragmentos XSS está vacía")]
    EmptyShares,

    #[error(
        "número total de nodos inconsistente en fragmentos XSS: se esperaba {expected}, se recibió {got}"
    )]
    InconsistentPartyCount { expected: u8, got: u8 },

    #[error("fragmento XSS duplicado para el nodo {0}")]
    DuplicatePartyId(u8),

    #[error("fragmentos XSS insuficientes: se requieren {expected}, se recibieron {received}")]
    InsufficientShares { expected: u8, received: usize },

    #[error("índice de bit fuera de rango: {bit_index} (rango válido 0..256)")]
    BitIndexOutOfRange { bit_index: usize },

    #[error("triples de Beaver insuficientes: solicitados {requested}, disponibles {available}")]
    InsufficientTriples { requested: usize, available: usize },

    #[error(
        "identificador de nodo del fragmento ({share_party}) no coincide con el transporte ({transport_party})"
    )]
    PartyMismatch {
        share_party: u8,
        transport_party: u8,
    },

    #[error(
        "total de nodos del fragmento ({share_parties}) no coincide con el transporte ({transport_parties})"
    )]
    TotalPartiesMismatch {
        share_parties: u8,
        transport_parties: u8,
    },

    #[error("envío duplicado del nodo {party_id} en la ronda {round_id}")]
    DuplicateRoundSubmission { round_id: u32, party_id: u8 },

    #[error(
        "respuesta de transporte inválida en la ronda {round_id}: se esperaban {expected} mensajes, se recibieron {received}"
    )]
    InvalidRoundPayloadCount {
        round_id: u32,
        expected: usize,
        received: usize,
    },

    #[error(
        "longitud de mensaje inválida del nodo {party_id} en la ronda {round_id}: se esperaban {expected} bytes, se recibieron {received}"
    )]
    InvalidPayloadLength {
        round_id: u32,
        party_id: usize,
        expected: usize,
        received: usize,
    },

    #[error("el canal de transporte MPC se cerró inesperadamente en la ronda {round_id}")]
    TransportClosed { round_id: u32 },

    #[error("número de iteraciones inválido: {0} (se requiere >= 1)")]
    InvalidIterations(usize),

    #[error("fallo en la ejecución concurrente de una tarea MPC: {0}")]
    TaskJoin(String),
}
