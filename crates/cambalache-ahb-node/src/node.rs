use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use alloy::primitives::{Address, U256};
use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::serve::ListenerExt;
use axum::{Json, Router};
use cambalache_htlc::{
    format_bytes32_hex, parse_bytes32_hex, parse_evm_address, EvmHtlcAdapter, HtlcReader,
    OnChainLock, OnChainLockStatus,
};
use cambalache_mpc::{eval_sha256_mpc, XssShare};
use ed25519_dalek::{SigningKey, VerifyingKey};
use rand_core::OsRng;
use subtle::ConstantTimeEq;
use tokio::sync::{Notify, RwLock};
use zeroize::Zeroize;

use crate::e2ee::{decrypt_share_for_node, E2eeEnvelope, NodeX25519Keypair, E2EE_NONCE_LEN};
use crate::error::AhbError;
use crate::peer_transport::{
    sign_mpc_verified_cert, sign_node_vote, verify_mpc_round_message, verify_node_vote,
    HttpSignedMpcTransport, MpcRoundInbox, StoredTripleProvider,
};
use crate::types::{
    canonical_ack_auth_message, canonical_release_auth_message, canonical_share_auth_message,
    compute_hmac_hex, decode_hex_bytes, decode_hex_fixed, encode_hex_0x, verify_hmac_hex,
    AckReceivedRequest, AckReceivedResponse, AhbWebhookEvent, BootstrapNodeRequest, DealLeg,
    DeleteSelfRequest, DeleteSelfResponse, MpcRoundMessage, MpcVerifiedCert, NodeConfig,
    NodeInfoResponse, NodeState, NodeVote, RegisterHtlcsRequest, RegisterHtlcsResponse,
    ReleaseResponse, SubmitShareRequest, SubmitShareResponse, SubmitVerdictRequest,
    SubmitVerdictResponse, VoteAction, WebhookEventKind,
};
use crate::verdict::{
    parse_and_verify_eip191_party, verify_eip191_signature, verify_verdict_request,
    VerdictDecision, VerdictExpectation, VerifiedVerdict,
};

struct NodeInner {
    state: NodeState,
    peer_urls: Vec<String>,
    peer_ed25519_keys: HashMap<u8, VerifyingKey>,
    x25519: Option<NodeX25519Keypair>,
    ed25519: Option<SigningKey>,
    x25519_pubkey_bytes: [u8; 32],
    ed25519_pubkey_bytes: [u8; 32],
    triples_a: Option<StoredTripleProvider>,
    triples_b: Option<StoredTripleProvider>,
    share_a: Option<XssShare>,
    share_b: Option<XssShare>,
    hashlock_a: Option<[u8; 32]>,
    hashlock_b: Option<[u8; 32]>,
    mpc_verified: bool,
    mpc_certificate: Option<MpcVerifiedCert>,
    mpc_started: bool,
    lock_id_a: Option<[u8; 32]>,
    lock_id_b: Option<[u8; 32]>,
    frozen_verdict: Option<VerifiedVerdict>,
    release_votes: HashMap<u8, NodeVote>,
    ack_a: bool,
    ack_b: bool,
    both_acked_at: Option<Instant>,
    watcher_spawned: bool,
    delete_started: bool,
}

/// Estado compartido en RAM de un nodo efímero **AHB** (`AHB-LIFE-001`).
pub struct AhbNodeRuntime {
    pub config: NodeConfig,
    reader: Arc<dyn HtlcReader>,
    http: reqwest::Client,
    inbox: Arc<MpcRoundInbox>,
    inner: RwLock<NodeInner>,
    shutdown_notify: Arc<Notify>,
}

impl AhbNodeRuntime {
    /// Crea un nodo efímero **AHB** conectado a un RPC EVM real mediante `cambalache_htlc::EvmHtlcAdapter`.
    pub fn new_evm(config: NodeConfig) -> Result<Arc<Self>, AhbError> {
        let adapter = EvmHtlcAdapter::new(&config.rpc_url, config.htlc_contract, config.chain_id)?;
        Self::with_reader(config, Arc::new(adapter))
    }

    /// Crea un nodo efímero **AHB** con un `HtlcReader` inyectado (útil en pruebas unitarias).
    pub fn with_reader(
        config: NodeConfig,
        reader: Arc<dyn HtlcReader>,
    ) -> Result<Arc<Self>, AhbError> {
        crate::verdict::validate_distinct_roles(config.party_a, config.party_b, config.verifier)?;

        let x25519 = NodeX25519Keypair::generate();
        let x25519_pubkey_bytes = x25519.public_key_bytes();

        let ed25519 = SigningKey::generate(&mut OsRng);
        let ed25519_pubkey_bytes = ed25519.verifying_key().to_bytes();

        let mut peer_ed25519_keys = HashMap::new();
        peer_ed25519_keys.insert(config.party_id, ed25519.verifying_key());

        let http = reqwest::Client::builder()
            .tcp_nodelay(true)
            .pool_max_idle_per_host(8)
            .timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| AhbError::Http(format!("no se pudo crear cliente HTTP: {e}")))?;

        let inbox = Arc::new(MpcRoundInbox::new(config.total_parties));
        let peer_urls = config.peer_urls.clone();

        Ok(Arc::new(Self {
            config,
            reader,
            http,
            inbox,
            inner: RwLock::new(NodeInner {
                state: NodeState::Init,
                peer_urls,
                peer_ed25519_keys,
                x25519: Some(x25519),
                ed25519: Some(ed25519),
                x25519_pubkey_bytes,
                ed25519_pubkey_bytes,
                triples_a: None,
                triples_b: None,
                share_a: None,
                share_b: None,
                hashlock_a: None,
                hashlock_b: None,
                mpc_verified: false,
                mpc_certificate: None,
                mpc_started: false,
                lock_id_a: None,
                lock_id_b: None,
                frozen_verdict: None,
                release_votes: HashMap::new(),
                ack_a: false,
                ack_b: false,
                both_acked_at: None,
                watcher_spawned: false,
                delete_started: false,
            }),
            shutdown_notify: Arc::new(Notify::new()),
        }))
    }

    /// Señal de apagado limpio disparada al concluir `delete(self)`.
    pub fn shutdown_signal(&self) -> Arc<Notify> {
        Arc::clone(&self.shutdown_notify)
    }

    /// Construye el `Router` Axum con todos los endpoints del nodo **AHB** (sección 5.4).
    pub fn router(self: Arc<Self>) -> Router {
        Router::new()
            .route("/node/info", get(handle_info))
            .route("/node/internal/bootstrap", post(handle_bootstrap))
            .route("/node/shares", post(handle_submit_share))
            .route("/node/mpc/round", post(handle_mpc_round))
            .route("/node/vote", post(handle_vote))
            .route("/node/htlcs/register", post(handle_register_htlcs))
            .route("/node/verdict", post(handle_verdict))
            .route("/node/release", get(handle_release))
            .route("/node/ack-received", post(handle_ack_received))
            .route("/node/delete-self", post(handle_delete_self))
            .with_state(self)
    }

    /// Ejecuta el servidor HTTP Axum sobre `listener` hasta que `delete(self)` (o SIGTERM/SIGINT) cierre el nodo.
    pub async fn serve_on_listener(
        self: Arc<Self>,
        listener: tokio::net::TcpListener,
    ) -> Result<(), AhbError> {
        let shutdown_notify = self.shutdown_signal();
        let router = self.router();
        let listener = listener.tap_io(|tcp_stream| {
            let _ = tcp_stream.set_nodelay(true);
        });

        axum::serve(listener, router)
            .with_graceful_shutdown(async move {
                tokio::select! {
                    _ = shutdown_notify.notified() => {}
                    _ = shutdown_os_signal() => {}
                }
            })
            .await
            .map_err(|e| AhbError::Internal(format!("error del servidor HTTP del nodo AHB: {e}")))
    }

    async fn emit_webhook(&self, event: WebhookEventKind, state: NodeState, reason: &str, zeroized: bool) {
        let Some(url) = &self.config.callback_event_url else {
            return;
        };

        let payload = AhbWebhookEvent {
            event,
            deal_id: self.config.deal_id.clone(),
            party_id: Some(self.config.party_id),
            state,
            reason: reason.to_string(),
            zeroized,
            destroyed_nodes: Vec::new(),
            removed_network: None,
            timestamp_unix: now_unix_secs(),
        };

        let Ok(body) = serde_json::to_vec(&payload) else {
            return;
        };
        let Ok(hmac_hex) = compute_hmac_hex(&self.config.callback_hmac_secret, &body) else {
            return;
        };

        let res = self
            .http
            .post(url)
            .timeout(Duration::from_secs(2))
            .header("content-type", "application/json")
            .header("x-cambalache-hmac", hmac_hex)
            .body(body)
            .send()
            .await;

        if let Err(err) = res {
            tracing::warn!(
                deal_id = %self.config.deal_id,
                party_id = self.config.party_id,
                event = ?event,
                error = %err,
                "no se pudo entregar webhook al servidor (no bloqueante)"
            );
        }
    }

    /// Descubre y almacena en caché la clave pública `Ed25519` de un nodo par a través de `GET /node/info`.
    async fn resolve_peer_verifying_key(&self, peer_id: u8) -> Result<VerifyingKey, AhbError> {
        if let Some(vk) = self.inner.read().await.peer_ed25519_keys.get(&peer_id).copied() {
            return Ok(vk);
        }

        let peer_url = {
            let guard = self.inner.read().await;
            guard
                .peer_urls
                .get(peer_id as usize)
                .cloned()
                .ok_or_else(|| {
                    AhbError::Config(format!(
                        "no existe peer_url configurada para el nodo {peer_id}"
                    ))
                })?
        };

        let endpoint = format!("{}/node/info", peer_url.trim_end_matches('/'));
        let mut last_err = String::new();
        for attempt in 0..25 {
            match self.http.get(&endpoint).send().await {
                Ok(resp) if resp.status().is_success() => {
                    let info: NodeInfoResponse = resp.json().await.map_err(|e| {
                        AhbError::Http(format!("respuesta /node/info inválida del par {peer_id}: {e}"))
                    })?;
                    if info.deal_id != self.config.deal_id || info.party_id != peer_id {
                        return Err(AhbError::PeerAuth(format!(
                            "identidad inconsistente del par {peer_id}: deal_id={} party_id={}",
                            info.deal_id, info.party_id
                        )));
                    }
                    let pk_bytes = decode_hex_fixed::<32>(&info.ed25519_pubkey, "ed25519_pubkey")?;
                    let vk = VerifyingKey::from_bytes(&pk_bytes).map_err(|_| {
                        AhbError::PeerAuth(format!("clave Ed25519 inválida del par {peer_id}"))
                    })?;
                    self.inner
                        .write()
                        .await
                        .peer_ed25519_keys
                        .insert(peer_id, vk);
                    return Ok(vk);
                }
                Ok(resp) => {
                    last_err = format!("HTTP {}", resp.status());
                }
                Err(e) => {
                    last_err = e.to_string();
                }
            }
            if attempt < 24 {
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        }

        Err(AhbError::Http(format!(
            "no se pudo descubrir clave Ed25519 del par {peer_id} ({endpoint}): {last_err}"
        )))
    }

    /// Ejecuta el borrado seguro de memoria, emite `AHB_NODE_SELF_DESTRUCTING` y cierra el nodo (`AHB-DEL-002`).
    pub async fn execute_delete_self(self: Arc<Self>, reason: String) {
        let should_run = {
            let mut guard = self.inner.write().await;
            if guard.delete_started {
                false
            } else {
                guard.delete_started = true;
                guard.state = NodeState::DeletingSelf;

                // Zeroize explícito de fragmentos XSS, triples de Beaver y claves efímeras (AHB-DEL-002)
                if let Some(mut s) = guard.share_a.take() {
                    s.zeroize();
                }
                if let Some(mut s) = guard.share_b.take() {
                    s.zeroize();
                }
                if let Some(mut t) = guard.triples_a.take() {
                    t.zeroize();
                }
                if let Some(mut t) = guard.triples_b.take() {
                    t.zeroize();
                }
                if let Some(mut kp) = guard.x25519.take() {
                    kp.zeroize();
                }
                // `SigningKey` implementa `ZeroizeOnDrop` al descartarse
                drop(guard.ed25519.take());
                guard.release_votes.clear();
                true
            }
        };

        if !should_run {
            return;
        }

        self.inbox.zeroize_all().await;

        tracing::info!(
            deal_id = %self.config.deal_id,
            party_id = self.config.party_id,
            reason = %reason,
            "delete(self): RAM zeroizada, emitiendo AHB_NODE_SELF_DESTRUCTING"
        );

        self.emit_webhook(
            WebhookEventKind::AhbNodeSelfDestructing,
            NodeState::DeletingSelf,
            &reason,
            true,
        )
        .await;

        {
            let mut guard = self.inner.write().await;
            guard.state = NodeState::Destroyed;
        }

        // Disparar apagado ordenado de Axum -> exit(0)
        self.shutdown_notify.notify_waiters();
    }

    /// Programa `delete(self)` tras una breve pausa de 50 ms para permitir que la respuesta HTTP salga íntegra.
    fn schedule_delete_self(self: Arc<Self>, reason: impl Into<String>) {
        let reason = reason.into();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            self.execute_delete_self(reason).await;
        });
    }

    /// Intenta promover de `APPROVED_RELEASING` -> `RELEASED` cuando existe unanimidad 3/3 (`AHB-LIFE-003`).
    async fn maybe_finalize_release_consensus(self: &Arc<Self>) -> bool {
        let transitioned = {
            let mut guard = self.inner.write().await;
            if guard.state != NodeState::ApprovedReleasing {
                return guard.state == NodeState::Released;
            }
            let Some(verdict) = &guard.frozen_verdict else {
                return false;
            };
            let target_hash = format!("0x{}", hex::encode(verdict.signing_hash.as_slice()));
            let valid_votes = guard
                .release_votes
                .values()
                .filter(|v| v.action == VoteAction::Release && v.verdict_hash == target_hash)
                .count();

            if valid_votes >= self.config.total_parties as usize {
                guard.state = NodeState::Released;
                true
            } else {
                false
            }
        };

        if transitioned {
            tracing::info!(
                deal_id = %self.config.deal_id,
                party_id = self.config.party_id,
                "consenso 3/3 alcanzado: transición atómica a RELEASED"
            );
            self.emit_webhook(
                WebhookEventKind::Released,
                NodeState::Released,
                "unanimous_release_consensus",
                false,
            )
            .await;
            self.ensure_rpc_watcher_started().await;
        }

        transitioned
    }

    /// Lanza el vigilante de RPC en segundo plano (`AWAITING_VERIFIER` expiración y `RELEASED` `AHB-DEL-001`).
    async fn ensure_rpc_watcher_started(self: &Arc<Self>) {
        let should_spawn = {
            let mut guard = self.inner.write().await;
            if guard.watcher_spawned {
                false
            } else {
                guard.watcher_spawned = true;
                true
            }
        };
        if !should_spawn {
            return;
        }

        let runtime = Arc::clone(self);
        tokio::spawn(async move {
            let poll_interval = Duration::from_millis(runtime.config.watcher_poll_ms.max(50));
            let ack_grace = Duration::from_millis(runtime.config.ack_grace_ms);
            let min_timelock = runtime.config.timelock_a.min(runtime.config.timelock_b);
            let max_timelock = runtime.config.timelock_a.max(runtime.config.timelock_b);

            loop {
                tokio::time::sleep(poll_interval).await;

                let (state, lock_id_a, lock_id_b, ack_a, ack_b, both_acked_at) = {
                    let guard = runtime.inner.read().await;
                    (
                        guard.state,
                        guard.lock_id_a,
                        guard.lock_id_b,
                        guard.ack_a,
                        guard.ack_b,
                        guard.both_acked_at,
                    )
                };

                if state.is_terminal_or_destroying() {
                    break;
                }

                let (Some(id_a), Some(id_b)) = (lock_id_a, lock_id_b) else {
                    continue;
                };

                match state {
                    NodeState::AwaitingVerifier => {
                        if let Ok(now) = runtime.reader.current_block_timestamp().await {
                            if min_timelock < now.saturating_add(runtime.config.safety_margin_secs) {
                                let expired_now = {
                                    let mut guard = runtime.inner.write().await;
                                    if guard.state == NodeState::AwaitingVerifier {
                                        guard.state = NodeState::Expired;
                                        true
                                    } else {
                                        false
                                    }
                                };
                                if expired_now {
                                    runtime
                                        .emit_webhook(
                                            WebhookEventKind::Expired,
                                            NodeState::Expired,
                                            "safety_margin_elapsed_without_verdict",
                                            false,
                                        )
                                        .await;
                                    runtime
                                        .execute_delete_self(
                                            "safety_margin_elapsed_without_verdict".to_string(),
                                        )
                                        .await;
                                    break;
                                }
                            }
                        }
                    }
                    NodeState::Released => {
                        // AHB-DEL-001: Condición 2 — ambos ACK firmados tras ventana corta de gracia
                        if ack_a && ack_b {
                            if let Some(ts) = both_acked_at {
                                if ts.elapsed() >= ack_grace {
                                    runtime
                                        .execute_delete_self("both_parties_acked".to_string())
                                        .await;
                                    break;
                                }
                            }
                        }

                        // AHB-DEL-001: Condición 1 — ambos HTLCs CLAIMED on-chain
                        let lock_a_res = runtime.reader.get_lock(id_a).await;
                        let lock_b_res = runtime.reader.get_lock(id_b).await;
                        if let (Ok(la), Ok(lb)) = (lock_a_res, lock_b_res) {
                            if la.status == OnChainLockStatus::Claimed
                                && lb.status == OnChainLockStatus::Claimed
                            {
                                runtime
                                    .execute_delete_self("both_htlcs_claimed".to_string())
                                    .await;
                                break;
                            }
                        }

                        // AHB-DEL-001: Condición 3 — vencimiento de max(T_A, T_B)
                        if let Ok(now) = runtime.reader.current_block_timestamp().await {
                            if now >= max_timelock {
                                runtime
                                    .execute_delete_self("timelocks_expired_after_release".to_string())
                                    .await;
                                break;
                            }
                        }
                    }
                    _ => {}
                }
            }
        });
    }
}

async fn shutdown_os_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn require_hmac(headers: &HeaderMap, secret: &str, body: &[u8]) -> Result<(), AhbError> {
    let sig = headers
        .get("x-cambalache-hmac")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AhbError::Forbidden("falta cabecera X-Cambalache-Hmac".to_string()))?;
    if !verify_hmac_hex(secret, body, sig)? {
        return Err(AhbError::Forbidden("firma HMAC-SHA256 inválida".to_string()));
    }
    Ok(())
}

async fn handle_info(State(rt): State<Arc<AhbNodeRuntime>>) -> Json<NodeInfoResponse> {
    let guard = rt.inner.read().await;
    Json(NodeInfoResponse {
        party_id: rt.config.party_id,
        total_parties: rt.config.total_parties,
        deal_id: rt.config.deal_id.clone(),
        state: guard.state,
        x25519_pubkey: encode_hex_0x(&guard.x25519_pubkey_bytes),
        ed25519_pubkey: encode_hex_0x(&guard.ed25519_pubkey_bytes),
        hashlock_a: guard.hashlock_a.as_ref().map(format_bytes32_hex),
        hashlock_b: guard.hashlock_b.as_ref().map(format_bytes32_hex),
        mpc_verified: guard.mpc_verified,
        mpc_certificate: guard.mpc_certificate.clone(),
        triples_loaded: guard.triples_a.is_some() && guard.triples_b.is_some(),
        htlcs_locked: matches!(
            guard.state,
            NodeState::HtlcsLocked
                | NodeState::AwaitingVerifier
                | NodeState::ApprovedReleasing
                | NodeState::Released
        ),
        lock_id_a: guard.lock_id_a.as_ref().map(format_bytes32_hex),
        lock_id_b: guard.lock_id_b.as_ref().map(format_bytes32_hex),
        verdict_decision: guard.frozen_verdict.as_ref().map(|v| v.decision.as_u8()),
        votes_received: guard.release_votes.len(),
        ack_a: guard.ack_a,
        ack_b: guard.ack_b,
    })
}

async fn handle_bootstrap(
    State(rt): State<Arc<AhbNodeRuntime>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>, AhbError> {
    require_hmac(&headers, &rt.config.callback_hmac_secret, &body)?;

    let req: BootstrapNodeRequest = serde_json::from_slice(&body)
        .map_err(|e| AhbError::BadRequest(format!("JSON bootstrap inválido: {e}")))?;

    let triples_a = StoredTripleProvider::decode_sha256_batch_hex(&req.triples_a_hex)?;
    let triples_b = StoredTripleProvider::decode_sha256_batch_hex(&req.triples_b_hex)?;

    let mut guard = rt.inner.write().await;
    if guard.state != NodeState::Init {
        return Err(AhbError::Conflict(format!(
            "bootstrap solo permitido en estado INIT (actual: {:?})",
            guard.state
        )));
    }
    if guard.triples_a.is_some() || guard.triples_b.is_some() {
        return Err(AhbError::Conflict(
            "los triples offline de este nodo ya fueron cargados".to_string(),
        ));
    }

    if let Some(urls) = req.peer_urls {
        if urls.len() != rt.config.total_parties as usize {
            return Err(AhbError::BadRequest(format!(
                "peer_urls debe contener exactamente {} entradas",
                rt.config.total_parties
            )));
        }
        guard.peer_urls = urls
            .into_iter()
            .map(|u| u.trim().trim_end_matches('/').to_string())
            .collect();
    } else if guard.peer_urls.len() != rt.config.total_parties as usize {
        return Err(AhbError::Config(
            "PEER_URLS no fue configurado ni entregado en bootstrap".to_string(),
        ));
    }

    guard.triples_a = Some(triples_a);
    guard.triples_b = Some(triples_b);

    Ok(Json(serde_json::json!({
        "party_id": rt.config.party_id,
        "triples_loaded": true,
        "peers": guard.peer_urls.len()
    })))
}

async fn handle_submit_share(
    State(rt): State<Arc<AhbNodeRuntime>>,
    Json(req): Json<SubmitShareRequest>,
) -> Result<Json<SubmitShareResponse>, AhbError> {
    let hashlock = parse_bytes32_hex(&req.hashlock_hex)
        .map_err(|e| AhbError::BadRequest(format!("hashlock_hex inválido: {e}")))?;
    if hashlock == [0u8; 32] {
        return Err(AhbError::BadRequest(
            "hashlock no puede ser cero".to_string(),
        ));
    }

    let sender = parse_evm_address(&req.sender_address)
        .map_err(|e| AhbError::BadRequest(format!("sender_address inválido: {e}")))?;

    let expected_sender = rt.config.settlement_mode.authorized_share_sender(
        req.leg,
        rt.config.party_a,
        rt.config.party_b,
    );
    if sender != expected_sender {
        return Err(AhbError::Forbidden(format!(
            "remitente {} no autorizado para la pierna {} en modalidad {} (esperado {})",
            sender.to_checksum(None),
            req.leg,
            rt.config.settlement_mode.as_str(),
            expected_sender.to_checksum(None)
        )));
    }

    let ephemeral_pubkey =
        decode_hex_fixed::<32>(&req.e2ee_ephemeral_pubkey, "e2ee_ephemeral_pubkey")?;
    let nonce = decode_hex_fixed::<E2EE_NONCE_LEN>(&req.nonce, "nonce")?;
    let ciphertext = decode_hex_bytes(&req.ciphertext)?;

    let auth_msg = canonical_share_auth_message(
        &rt.config.deal_id,
        rt.config.party_id,
        req.leg,
        &hashlock,
        &ephemeral_pubkey,
        &nonce,
        &ciphertext,
    );
    verify_eip191_signature(&auth_msg, &req.sender_signature_eip191, expected_sender)?;

    let envelope = E2eeEnvelope {
        ephemeral_pubkey,
        nonce,
        ciphertext,
    };

    let (state_after, trigger_mpc) = {
        let mut guard = rt.inner.write().await;
        if guard.state != NodeState::Init {
            return Err(AhbError::Conflict(format!(
                "no se aceptan fragmentos en estado {:?}",
                guard.state
            )));
        }
        if guard.triples_a.is_none() || guard.triples_b.is_none() {
            return Err(AhbError::Conflict(
                "triples offline aún no inicializados en el nodo".to_string(),
            ));
        }
        let kp = guard
            .x25519
            .as_ref()
            .ok_or_else(|| AhbError::Conflict("claves efímeras ya destruidas".to_string()))?;

        let share = decrypt_share_for_node(
            kp,
            &envelope,
            &rt.config.deal_id,
            rt.config.party_id,
            rt.config.total_parties,
        )?;

        match req.leg {
            DealLeg::A => {
                if guard.share_a.is_some() {
                    return Err(AhbError::Conflict(
                        "el fragmento de la pierna A ya fue recibido".to_string(),
                    ));
                }
                guard.share_a = Some(share);
                guard.hashlock_a = Some(hashlock);
            }
            DealLeg::B => {
                if guard.share_b.is_some() {
                    return Err(AhbError::Conflict(
                        "el fragmento de la pierna B ya fue recibido".to_string(),
                    ));
                }
                guard.share_b = Some(share);
                guard.hashlock_b = Some(hashlock);
            }
        }

        let both_ready = guard.share_a.is_some() && guard.share_b.is_some();
        let trigger = if both_ready && !guard.mpc_started {
            guard.state = NodeState::SharesReceived;
            guard.mpc_started = true;
            true
        } else {
            false
        };

        (guard.state, trigger)
    };

    if trigger_mpc {
        let runtime = Arc::clone(&rt);
        tokio::spawn(async move {
            run_mpc_verification_task(runtime).await;
        });
    }

    Ok(Json(SubmitShareResponse {
        party_id: rt.config.party_id,
        leg: req.leg,
        state: state_after,
        mpc_triggered: trigger_mpc,
    }))
}

async fn run_mpc_verification_task(rt: Arc<AhbNodeRuntime>) {
    // 1. Descubrir claves públicas Ed25519 de todos los pares antes de iniciar rondas MPC
    for peer_id in 0..rt.config.total_parties {
        if peer_id != rt.config.party_id {
            if let Err(err) = rt.resolve_peer_verifying_key(peer_id).await {
                tracing::error!(
                    deal_id = %rt.config.deal_id,
                    party_id = rt.config.party_id,
                    peer_id,
                    error = %err,
                    "falló descubrimiento de pares antes de MPC de SHA-256 -> ABORTED"
                );
                abort_from_mpc(rt, "peer_discovery_failed").await;
                return;
            }
        }
    }

    // 2. Extraer shares, triples y clave de firma Ed25519 de RAM sin sostener lock durante red
    let (share_a, share_b, expected_ha, expected_hb, mut triples_a, mut triples_b, peer_urls, sk) = {
        let mut guard = rt.inner.write().await;
        let (
            Some(sa),
            Some(sb),
            Some(ha),
            Some(hb),
            Some(ta),
            Some(tb),
            Some(sk),
        ) = (
            guard.share_a.clone(),
            guard.share_b.clone(),
            guard.hashlock_a,
            guard.hashlock_b,
            guard.triples_a.take(),
            guard.triples_b.take(),
            guard.ed25519.clone(),
        )
        else {
            return;
        };
        (sa, sb, ha, hb, ta, tb, guard.peer_urls.clone(), sk)
    };

    // 3. Evaluar MPC de SHA-256 sobre pierna A (1 607 rondas firmadas Ed25519)
    let mut transport_a = HttpSignedMpcTransport::new(
        rt.config.deal_id.clone(),
        "A".to_string(),
        rt.config.party_id,
        rt.config.total_parties,
        peer_urls.clone(),
        sk.clone(),
        rt.http.clone(),
        Arc::clone(&rt.inbox),
        Duration::from_secs(30),
    );

    let eval_a = eval_sha256_mpc(&share_a, &mut transport_a, &mut triples_a).await;
    triples_a.zeroize();
    let ok_a = match eval_a {
        Ok(res) => bool::from(res.digest.ct_eq(&expected_ha)),
        Err(err) => {
            tracing::warn!(
                deal_id = %rt.config.deal_id,
                party_id = rt.config.party_id,
                error = %err,
                "error ejecutando MPC de SHA-256 en pierna A"
            );
            false
        }
    };

    if !ok_a {
        triples_b.zeroize();
        drop(share_a);
        drop(share_b);
        abort_from_mpc(rt, "mpc_sha256_mismatch_leg_a").await;
        return;
    }

    // 4. Evaluar MPC de SHA-256 sobre pierna B (1 607 rondas firmadas Ed25519)
    let mut transport_b = HttpSignedMpcTransport::new(
        rt.config.deal_id.clone(),
        "B".to_string(),
        rt.config.party_id,
        rt.config.total_parties,
        peer_urls,
        sk.clone(),
        rt.http.clone(),
        Arc::clone(&rt.inbox),
        Duration::from_secs(30),
    );

    let eval_b = eval_sha256_mpc(&share_b, &mut transport_b, &mut triples_b).await;
    triples_b.zeroize();
    drop(share_a);
    drop(share_b);

    let ok_b = match eval_b {
        Ok(res) => bool::from(res.digest.ct_eq(&expected_hb)),
        Err(err) => {
            tracing::warn!(
                deal_id = %rt.config.deal_id,
                party_id = rt.config.party_id,
                error = %err,
                "error ejecutando MPC de SHA-256 en pierna B"
            );
            false
        }
    };

    if !ok_b {
        abort_from_mpc(rt, "mpc_sha256_mismatch_leg_b").await;
        return;
    }

    // 5. Ambas piernas verificadas sin reconstruir ningún Preimage (AHB-LIFE-002)
    let cert = sign_mpc_verified_cert(
        &sk,
        &rt.config.deal_id,
        rt.config.party_id,
        &expected_ha,
        &expected_hb,
    );

    let updated = {
        let mut guard = rt.inner.write().await;
        if guard.state == NodeState::SharesReceived {
            guard.state = NodeState::MpcVerified;
            guard.mpc_verified = true;
            guard.mpc_certificate = Some(cert);
            true
        } else {
            false
        }
    };

    if updated {
        tracing::info!(
            deal_id = %rt.config.deal_id,
            party_id = rt.config.party_id,
            "MPC de SHA-256 verificado para H_A y H_B -> MPC_VERIFIED"
        );
        rt.emit_webhook(
            WebhookEventKind::MpcVerified,
            NodeState::MpcVerified,
            "mpc_sha256_verified_both_legs",
            false,
        )
        .await;
    }
}

async fn abort_from_mpc(rt: Arc<AhbNodeRuntime>, reason: &str) {
    {
        let mut guard = rt.inner.write().await;
        if !guard.delete_started {
            guard.state = NodeState::Aborted;
        }
    }
    tracing::warn!(
        deal_id = %rt.config.deal_id,
        party_id = rt.config.party_id,
        reason,
        "MPC de SHA-256 falló -> ABORTED -> delete(self) inmediato"
    );
    rt.emit_webhook(WebhookEventKind::Aborted, NodeState::Aborted, reason, false)
        .await;
    rt.execute_delete_self(reason.to_string()).await;
}

async fn handle_mpc_round(
    State(rt): State<Arc<AhbNodeRuntime>>,
    Json(msg): Json<MpcRoundMessage>,
) -> Result<Json<serde_json::Value>, AhbError> {
    if msg.deal_id != rt.config.deal_id {
        return Err(AhbError::Forbidden("deal_id no coincide".to_string()));
    }
    if msg.sender_party_id >= rt.config.total_parties || msg.sender_party_id == rt.config.party_id {
        return Err(AhbError::Forbidden("sender_party_id inválido".to_string()));
    }

    let vk = rt.resolve_peer_verifying_key(msg.sender_party_id).await?;
    let payload = verify_mpc_round_message(&msg, &vk)?;

    rt.inbox
        .deliver(&msg.session_id, msg.round_id, msg.sender_party_id, payload)
        .await?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

async fn handle_vote(
    State(rt): State<Arc<AhbNodeRuntime>>,
    Json(vote): Json<NodeVote>,
) -> Result<Json<serde_json::Value>, AhbError> {
    if vote.deal_id != rt.config.deal_id {
        return Err(AhbError::Forbidden("deal_id no coincide".to_string()));
    }
    if vote.party_id >= rt.config.total_parties {
        return Err(AhbError::Forbidden("party_id inválido en NodeVote".to_string()));
    }

    let vk = rt.resolve_peer_verifying_key(vote.party_id).await?;
    verify_node_vote(&vote, &vk)?;

    if vote.action == VoteAction::Release {
        let mut guard = rt.inner.write().await;
        if let Some(existing) = guard.release_votes.get(&vote.party_id) {
            if existing.verdict_hash != vote.verdict_hash {
                return Err(AhbError::Conflict(
                    "voto contradictorio del mismo nodo par".to_string(),
                ));
            }
        } else {
            guard.release_votes.insert(vote.party_id, vote);
        }
    }

    rt.maybe_finalize_release_consensus().await;

    let guard = rt.inner.read().await;
    Ok(Json(serde_json::json!({
        "ok": true,
        "state": guard.state,
        "votes_received": guard.release_votes.len()
    })))
}

#[allow(clippy::too_many_arguments)]
fn validate_single_htlc(
    leg: DealLeg,
    lock: &OnChainLock,
    expected_sender: Address,
    expected_recipient: Address,
    expected_token: Option<Address>,
    expected_amount: &str,
    expected_hashlock: [u8; 32],
    expected_timelock: u64,
) -> Result<(), AhbError> {
    if lock.status != OnChainLockStatus::Locked {
        return Err(AhbError::HtlcValidation(format!(
            "HTLC_{leg} no está en estado LOCKED (actual: {:?})",
            lock.status
        )));
    }

    let actual_sender = parse_evm_address(&lock.sender)?;
    if actual_sender != expected_sender {
        return Err(AhbError::HtlcValidation(format!(
            "HTLC_{leg} sender={} != esperado {}",
            actual_sender.to_checksum(None),
            expected_sender.to_checksum(None)
        )));
    }

    let actual_recipient = parse_evm_address(&lock.recipient)?;
    if actual_recipient != expected_recipient {
        return Err(AhbError::HtlcValidation(format!(
            "HTLC_{leg} recipient={} != esperado {}",
            actual_recipient.to_checksum(None),
            expected_recipient.to_checksum(None)
        )));
    }

    let actual_token = match &lock.token {
        None => None,
        Some(t) => {
            let parsed = parse_evm_address(t)?;
            if parsed == Address::ZERO {
                None
            } else {
                Some(parsed)
            }
        }
    };
    if actual_token != expected_token {
        return Err(AhbError::HtlcValidation(format!(
            "HTLC_{leg} token={actual_token:?} != esperado {expected_token:?}"
        )));
    }

    let actual_amount = U256::from_str_radix(&lock.amount_wei, 10)
        .map_err(|e| AhbError::HtlcValidation(format!("HTLC_{leg} amount inválido: {e}")))?;
    let exp_amount = U256::from_str_radix(expected_amount, 10)
        .map_err(|e| AhbError::Config(format!("EXPECTED_AMOUNT_{leg} inválido: {e}")))?;
    if actual_amount != exp_amount {
        return Err(AhbError::HtlcValidation(format!(
            "HTLC_{leg} amount={actual_amount} != esperado {exp_amount}"
        )));
    }

    if lock.hashlock != expected_hashlock {
        return Err(AhbError::HtlcValidation(format!(
            "HTLC_{leg} hashlock on-chain no coincide con el verificado por MPC de SHA-256"
        )));
    }

    if lock.timelock_unix != expected_timelock {
        return Err(AhbError::HtlcValidation(format!(
            "HTLC_{leg} timelock={} != esperado {expected_timelock}",
            lock.timelock_unix
        )));
    }

    Ok(())
}

fn validate_both_htlcs_onchain(
    config: &NodeConfig,
    hashlock_a: [u8; 32],
    hashlock_b: [u8; 32],
    lock_a: &OnChainLock,
    lock_b: &OnChainLock,
) -> Result<(), AhbError> {
    let (exp_sender_a, exp_recipient_a) = config.settlement_mode.expected_htlc_parties(
        DealLeg::A,
        config.party_a,
        config.party_b,
    );
    let (exp_sender_b, exp_recipient_b) = config.settlement_mode.expected_htlc_parties(
        DealLeg::B,
        config.party_a,
        config.party_b,
    );

    validate_single_htlc(
        DealLeg::A,
        lock_a,
        exp_sender_a,
        exp_recipient_a,
        config.expected_token_a,
        &config.expected_amount_a,
        hashlock_a,
        config.timelock_a,
    )?;
    validate_single_htlc(
        DealLeg::B,
        lock_b,
        exp_sender_b,
        exp_recipient_b,
        config.expected_token_b,
        &config.expected_amount_b,
        hashlock_b,
        config.timelock_b,
    )?;
    Ok(())
}

async fn handle_register_htlcs(
    State(rt): State<Arc<AhbNodeRuntime>>,
    Json(req): Json<RegisterHtlcsRequest>,
) -> Result<Json<RegisterHtlcsResponse>, AhbError> {
    let lock_id_a = parse_bytes32_hex(&req.lock_id_a)
        .map_err(|e| AhbError::BadRequest(format!("lock_id_a inválido: {e}")))?;
    let lock_id_b = parse_bytes32_hex(&req.lock_id_b)
        .map_err(|e| AhbError::BadRequest(format!("lock_id_b inválido: {e}")))?;

    let (hashlock_a, hashlock_b) = {
        let guard = rt.inner.read().await;
        if guard.state != NodeState::MpcVerified {
            return Err(AhbError::Conflict(format!(
                "solo se pueden registrar HTLCs tras MPC_VERIFIED (actual: {:?})",
                guard.state
            )));
        }
        let (Some(ha), Some(hb)) = (guard.hashlock_a, guard.hashlock_b) else {
            return Err(AhbError::Conflict("hashlocks no inicializados".to_string()));
        };
        (ha, hb)
    };

    // Validación independiente por RPC (AHB-LIFE-003)
    let lock_a = rt.reader.get_lock(lock_id_a).await?;
    let lock_b = rt.reader.get_lock(lock_id_b).await?;
    let now = rt.reader.current_block_timestamp().await?;

    validate_both_htlcs_onchain(&rt.config, hashlock_a, hashlock_b, &lock_a, &lock_b)?;

    let min_timelock = rt.config.timelock_a.min(rt.config.timelock_b);
    let remaining_margin = min_timelock.saturating_sub(now);
    if min_timelock < now.saturating_add(rt.config.safety_margin_secs) {
        return Err(AhbError::HtlcValidation(format!(
            "margen de seguridad insuficiente: min(T_A, T_B) - now = {remaining_margin}s < SAFETY_MARGIN_SECS ({}s)",
            rt.config.safety_margin_secs
        )));
    }

    {
        let mut guard = rt.inner.write().await;
        if guard.state != NodeState::MpcVerified {
            return Err(AhbError::Conflict(format!(
                "estado cambió concurrentemente a {:?}",
                guard.state
            )));
        }
        guard.lock_id_a = Some(lock_id_a);
        guard.lock_id_b = Some(lock_id_b);
        guard.state = NodeState::HtlcsLocked;
    }

    rt.emit_webhook(
        WebhookEventKind::HtlcsLocked,
        NodeState::HtlcsLocked,
        "both_htlcs_verified_onchain",
        false,
    )
    .await;

    {
        let mut guard = rt.inner.write().await;
        if guard.state == NodeState::HtlcsLocked {
            guard.state = NodeState::AwaitingVerifier;
        }
    }

    rt.ensure_rpc_watcher_started().await;

    Ok(Json(RegisterHtlcsResponse {
        party_id: rt.config.party_id,
        state: NodeState::AwaitingVerifier,
        lock_id_a: format_bytes32_hex(&lock_id_a),
        lock_id_b: format_bytes32_hex(&lock_id_b),
        block_timestamp: now,
        remaining_margin_secs: remaining_margin,
    }))
}

async fn handle_verdict(
    State(rt): State<Arc<AhbNodeRuntime>>,
    Json(req): Json<SubmitVerdictRequest>,
) -> Result<Json<SubmitVerdictResponse>, AhbError> {
    // 1. Validar decisión estrictamente binaria primero (AHB-VERIF-001 -> HTTP 400)
    let _ = VerdictDecision::try_from(req.decision)?;

    // 2. Verificar inmutabilidad de la primera firma válida y estado actual
    let (hashlock_a, hashlock_b, lock_id_a, lock_id_b) = {
        let guard = rt.inner.read().await;
        if let Some(frozen) = &guard.frozen_verdict {
            if frozen.decision.as_u8() == req.decision
                && frozen.signature_hex.eq_ignore_ascii_case(&req.signature)
            {
                return Ok(Json(SubmitVerdictResponse {
                    party_id: rt.config.party_id,
                    state: guard.state,
                    decision: frozen.decision.as_u8(),
                    verdict_hash: format!("0x{}", hex::encode(frozen.signing_hash.as_slice())),
                    votes_received: guard.release_votes.len(),
                    deleting_self: guard.delete_started,
                }));
            }
            return Err(AhbError::Conflict(
                "el veredicto ya fue congelado de forma inmutable (AHB-VERIF-001)".to_string(),
            ));
        }

        if guard.state != NodeState::AwaitingVerifier {
            return Err(AhbError::Conflict(format!(
                "el nodo no está esperando veredicto (estado actual: {:?})",
                guard.state
            )));
        }

        let (Some(ha), Some(hb), Some(la), Some(lb)) = (
            guard.hashlock_a,
            guard.hashlock_b,
            guard.lock_id_a,
            guard.lock_id_b,
        ) else {
            return Err(AhbError::Conflict(
                "compromisos o HTLCs incompletos".to_string(),
            ));
        };
        (ha, hb, la, lb)
    };

    // 3. Verificar EIP-712, dealCommitment, separación de roles y ecrecover == VERIFIER_ADDR (AHB-VERIF-002)
    let expectation = VerdictExpectation {
        deal_id: &rt.config.deal_id,
        chain_id: rt.config.chain_id,
        verifying_contract: rt.config.htlc_contract,
        party_a: rt.config.party_a,
        party_b: rt.config.party_b,
        verifier: rt.config.verifier,
        hashlock_a,
        hashlock_b,
    };
    let verified = verify_verdict_request(&req, &expectation)?;
    let verdict_hash = format!("0x{}", hex::encode(verified.signing_hash.as_slice()));

    // 4. Comprobar vigencia temporal y estado on-chain vía RPC
    let now = rt.reader.current_block_timestamp().await?;
    if now > verified.expires_at {
        {
            let mut guard = rt.inner.write().await;
            if guard.state == NodeState::AwaitingVerifier {
                guard.state = NodeState::Expired;
            }
        }
        rt.emit_webhook(
            WebhookEventKind::Expired,
            NodeState::Expired,
            "verdict_signature_expired",
            false,
        )
        .await;
        Arc::clone(&rt).schedule_delete_self("verdict_signature_expired");
        return Err(AhbError::Expired(format!(
            "firma del Verificador expirada (block_timestamp={now} > expires_at={})",
            verified.expires_at
        )));
    }

    match verified.decision {
        VerdictDecision::Rechazado => {
            // Rechazado: jamás liberar fragmentos; delete(self) inmediato (AHB-DEL-001)
            {
                let mut guard = rt.inner.write().await;
                if guard.frozen_verdict.is_some() {
                    return Err(AhbError::Conflict(
                        "el veredicto ya fue congelado concurrentemente".to_string(),
                    ));
                }
                guard.frozen_verdict = Some(verified);
                guard.state = NodeState::Rejected;
            }

            rt.emit_webhook(
                WebhookEventKind::Rejected,
                NodeState::Rejected,
                "verifier_rejected",
                false,
            )
            .await;
            Arc::clone(&rt).schedule_delete_self("verifier_rejected");

            Ok(Json(SubmitVerdictResponse {
                party_id: rt.config.party_id,
                state: NodeState::Rejected,
                decision: 2,
                verdict_hash,
                votes_received: 0,
                deleting_self: true,
            }))
        }
        VerdictDecision::Aprobado => {
            // Comprobar margen de seguridad (AHB-LIFE-003): min(T_A, T_B) - now >= SAFETY_MARGIN_SECS
            let min_timelock = rt.config.timelock_a.min(rt.config.timelock_b);
            if min_timelock < now.saturating_add(rt.config.safety_margin_secs) {
                let remaining = min_timelock.saturating_sub(now);
                {
                    let mut guard = rt.inner.write().await;
                    if guard.state == NodeState::AwaitingVerifier {
                        guard.state = NodeState::Expired;
                    }
                }
                rt.emit_webhook(
                    WebhookEventKind::Expired,
                    NodeState::Expired,
                    "verdict_arrived_inside_safety_margin",
                    false,
                )
                .await;
                Arc::clone(&rt).schedule_delete_self("verdict_arrived_inside_safety_margin");
                return Err(AhbError::Expired(format!(
                    "veredicto tardío dentro de ventana prohibida: restan {remaining}s < SAFETY_MARGIN_SECS ({}s)",
                    rt.config.safety_margin_secs
                )));
            }

            // Re-verificar on-chain que ambos HTLCs siguen LOCKED con los 7 campos exactos
            let lock_a = rt.reader.get_lock(lock_id_a).await?;
            let lock_b = rt.reader.get_lock(lock_id_b).await?;
            if let Err(err) =
                validate_both_htlcs_onchain(&rt.config, hashlock_a, hashlock_b, &lock_a, &lock_b)
            {
                {
                    let mut guard = rt.inner.write().await;
                    guard.state = NodeState::Aborted;
                }
                rt.emit_webhook(
                    WebhookEventKind::Aborted,
                    NodeState::Aborted,
                    "htlc_state_changed_before_release",
                    false,
                )
                .await;
                Arc::clone(&rt).schedule_delete_self("htlc_state_changed_before_release");
                return Err(AhbError::Conflict(format!(
                    "los HTLCs ya no cumplen las condiciones para liberar: {err}"
                )));
            }

            // Congelar veredicto, firmar NodeVote Ed25519 y difundir a los otros nodos (AHB-LIFE-003)
            let (vote, peer_urls) = {
                let mut guard = rt.inner.write().await;
                if guard.frozen_verdict.is_some() {
                    return Err(AhbError::Conflict(
                        "el veredicto ya fue congelado concurrentemente".to_string(),
                    ));
                }
                let sk = guard
                    .ed25519
                    .as_ref()
                    .ok_or_else(|| AhbError::Conflict("claves ya destruidas".to_string()))?;
                let vote = sign_node_vote(
                    sk,
                    &rt.config.deal_id,
                    rt.config.party_id,
                    &verdict_hash,
                    VoteAction::Release,
                );
                guard.frozen_verdict = Some(verified);
                guard.state = NodeState::ApprovedReleasing;
                guard.release_votes.insert(rt.config.party_id, vote.clone());
                (vote, guard.peer_urls.clone())
            };

            // Difundir nuestro NodeVote a los demás pares en segundo plano con reintento breve
            let broadcast_rt = Arc::clone(&rt);
            let broadcast_vote = vote.clone();
            tokio::spawn(async move {
                for (idx, peer_url) in peer_urls.iter().enumerate() {
                    if idx as u8 == broadcast_rt.config.party_id {
                        continue;
                    }
                    let endpoint = format!("{}/node/vote", peer_url.trim_end_matches('/'));
                    for attempt in 0..10 {
                        match broadcast_rt
                            .http
                            .post(&endpoint)
                            .json(&broadcast_vote)
                            .send()
                            .await
                        {
                            Ok(resp) if resp.status().is_success() => break,
                            _ if attempt < 9 => {
                                tokio::time::sleep(Duration::from_millis(40)).await;
                            }
                            _ => break,
                        }
                    }
                }
            });

            rt.maybe_finalize_release_consensus().await;

            let guard = rt.inner.read().await;
            Ok(Json(SubmitVerdictResponse {
                party_id: rt.config.party_id,
                state: guard.state,
                decision: 1,
                verdict_hash,
                votes_received: guard.release_votes.len(),
                deleting_self: guard.delete_started,
            }))
        }
    }
}

async fn handle_release(
    State(rt): State<Arc<AhbNodeRuntime>>,
    headers: HeaderMap,
) -> Result<Json<ReleaseResponse>, AhbError> {
    // Autenticar que quien solicita liberación es Parte A o Parte B (por EIP-191 o proxy HMAC autenticado)
    let caller_addr_str = headers
        .get("x-cambalache-address")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            AhbError::Forbidden("falta cabecera X-Cambalache-Address para /node/release".to_string())
        })?;

    if let Some(sig_hex) = headers
        .get("x-cambalache-signature")
        .and_then(|v| v.to_str().ok())
    {
        let msg = canonical_release_auth_message(&rt.config.deal_id, rt.config.party_id);
        parse_and_verify_eip191_party(
            caller_addr_str,
            sig_hex,
            &msg,
            &[rt.config.party_a, rt.config.party_b],
        )?;
    } else if let Some(hmac_hex) = headers
        .get("x-cambalache-hmac")
        .and_then(|v| v.to_str().ok())
    {
        let caller = parse_evm_address(caller_addr_str)
            .map_err(|e| AhbError::BadRequest(format!("dirección inválida: {e}")))?;
        if caller != rt.config.party_a && caller != rt.config.party_b {
            return Err(AhbError::Forbidden(
                "solo Parte A o Parte B pueden consultar /node/release".to_string(),
            ));
        }
        let msg = format!(
            "release|{}|{}|{}",
            rt.config.deal_id,
            rt.config.party_id,
            caller.to_checksum(None)
        );
        if !verify_hmac_hex(&rt.config.callback_hmac_secret, msg.as_bytes(), hmac_hex)? {
            return Err(AhbError::Forbidden("HMAC inválido en /node/release".to_string()));
        }
    } else {
        return Err(AhbError::Forbidden(
            "se requiere firma EIP-191 (X-Cambalache-Signature) o HMAC autenticado".to_string(),
        ));
    }

    let guard = rt.inner.read().await;
    if guard.state != NodeState::Released {
        return Err(AhbError::Forbidden(format!(
            "los fragmentos no están liberados (estado actual: {:?})",
            guard.state
        )));
    }

    let (Some(sa), Some(sb), Some(ha), Some(hb)) = (
        guard.share_a.as_ref(),
        guard.share_b.as_ref(),
        guard.hashlock_a.as_ref(),
        guard.hashlock_b.as_ref(),
    ) else {
        return Err(AhbError::Forbidden(
            "los fragmentos ya fueron borrados de RAM".to_string(),
        ));
    };

    // Liberación simultánea de los fragmentos de X_A y X_B de este nodo (AHB-LIFE-003, CAMB-PRIN-002)
    Ok(Json(ReleaseResponse {
        deal_id: rt.config.deal_id.clone(),
        party_id: rt.config.party_id,
        total_parties: rt.config.total_parties,
        state: guard.state,
        share_a_hex: encode_hex_0x(sa.as_bytes()),
        share_b_hex: encode_hex_0x(sb.as_bytes()),
        hashlock_a: format_bytes32_hex(ha),
        hashlock_b: format_bytes32_hex(hb),
    }))
}

async fn handle_ack_received(
    State(rt): State<Arc<AhbNodeRuntime>>,
    Json(req): Json<AckReceivedRequest>,
) -> Result<Json<AckReceivedResponse>, AhbError> {
    let msg = canonical_ack_auth_message(&rt.config.deal_id, rt.config.party_id);
    let signer = parse_and_verify_eip191_party(
        &req.sender_address,
        &req.signature_eip191,
        &msg,
        &[rt.config.party_a, rt.config.party_b],
    )?;

    let mut guard = rt.inner.write().await;
    if guard.state != NodeState::Released {
        return Err(AhbError::Conflict(format!(
            "ack-received solo aplica en estado RELEASED (actual: {:?})",
            guard.state
        )));
    }

    if signer == rt.config.party_a {
        guard.ack_a = true;
    } else if signer == rt.config.party_b {
        guard.ack_b = true;
    }

    if guard.ack_a && guard.ack_b && guard.both_acked_at.is_none() {
        guard.both_acked_at = Some(Instant::now());
    }

    Ok(Json(AckReceivedResponse {
        party_id: rt.config.party_id,
        state: guard.state,
        ack_a: guard.ack_a,
        ack_b: guard.ack_b,
    }))
}

async fn handle_delete_self(
    State(rt): State<Arc<AhbNodeRuntime>>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<DeleteSelfResponse>, AhbError> {
    require_hmac(&headers, &rt.config.callback_hmac_secret, &body)?;

    let req: DeleteSelfRequest = if body.is_empty() {
        DeleteSelfRequest::default()
    } else {
        serde_json::from_slice(&body)
            .map_err(|e| AhbError::BadRequest(format!("JSON delete-self inválido: {e}")))?
    };

    let reason = req
        .reason
        .unwrap_or_else(|| "manual_delete_self_requested".to_string());

    // En estado RELEASED, respetar estrictamente AHB-DEL-001 antes de permitir delete(self)
    let state_now = rt.inner.read().await.state;
    if state_now == NodeState::Released {
        let (lock_id_a, lock_id_b, ack_a, ack_b, both_acked_at) = {
            let g = rt.inner.read().await;
            (g.lock_id_a, g.lock_id_b, g.ack_a, g.ack_b, g.both_acked_at)
        };
        let mut safe = false;
        if ack_a && ack_b {
            if let Some(ts) = both_acked_at {
                if ts.elapsed() >= Duration::from_millis(rt.config.ack_grace_ms) {
                    safe = true;
                }
            }
        }
        if !safe {
            if let (Some(id_a), Some(id_b)) = (lock_id_a, lock_id_b) {
                if let (Ok(la), Ok(lb)) = (
                    rt.reader.get_lock(id_a).await,
                    rt.reader.get_lock(id_b).await,
                ) {
                    if la.status == OnChainLockStatus::Claimed
                        && lb.status == OnChainLockStatus::Claimed
                    {
                        safe = true;
                    }
                }
                if !safe {
                    if let Ok(now) = rt.reader.current_block_timestamp().await {
                        if now >= rt.config.timelock_a.max(rt.config.timelock_b) {
                            safe = true;
                        }
                    }
                }
            }
        }
        if !safe {
            return Err(AhbError::Conflict(
                "delete(self) bloqueado en RELEASED: aún no se cumple ninguna condición segura de AHB-DEL-001"
                    .to_string(),
            ));
        }
    }

    Arc::clone(&rt).schedule_delete_self(reason.clone());

    Ok(Json(DeleteSelfResponse {
        party_id: rt.config.party_id,
        state: NodeState::DeletingSelf,
        reason,
    }))
}
