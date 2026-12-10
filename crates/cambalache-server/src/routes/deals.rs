use std::convert::Infallible;
use std::time::Duration;

use alloy::primitives::{Address, U256};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::Json;
use cambalache_ahb::{
    compute_deal_commitment, compute_hmac_hex, validate_distinct_roles, verify_hmac_hex,
    verify_verdict_request, AckReceivedRequest, AhbClusterSpec, AhbWebhookEvent,
    DealLeg as AhbDealLeg, DeleteSelfRequest, NodeInfoResponse, NodeState, RegisterHtlcsRequest,
    ReleaseResponse, SettlementMode, SubmitShareRequest as AhbSubmitShareRequest,
    SubmitShareResponse as AhbSubmitShareResponse, SubmitVerdictRequest as AhbSubmitVerdictRequest,
    VerdictDecision, VerdictExpectation, WebhookEventKind,
};
use cambalache_htlc::{format_bytes32_hex, parse_bytes32_hex, parse_evm_address};
use chrono::Utc;
use futures_util::future::join_all;
use futures_util::stream::{self, Stream, StreamExt};
use rand_core::{OsRng, RngCore};
use tokio_stream::wrappers::BroadcastStream;
use uuid::Uuid;

use crate::db::DealRow;
use crate::error::ServerError;
use crate::models::{
    AckReleaseRequest, CreateDealRequest, DealRecord, DealReleaseResponse, DealSseEvent, DealState,
    EphemeralNodeStatus, RegisterHtlcRequest, ReleasedShareItem, SubmitShareProxyRequest,
    SubmitVerdictProxyRequest,
};
use crate::routes::auth::AuthenticatedSession;
use crate::state::{is_deal_member, ActiveDealCluster, AppState};

/// `POST /api/v1/deals` — Crea una propuesta de trato exigiendo 3 direcciones distintas (`SRV-DEAL-001`).
pub async fn create_deal(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Json(req): Json<CreateDealRequest>,
) -> Result<(StatusCode, Json<DealRecord>), ServerError> {
    let title = clean_text(&req.title, "title", 120)?;
    let description = clean_text(&req.description, "description", 2000)?;
    let verification_condition =
        clean_text(&req.verification_condition, "verificationCondition", 1000)?;

    let party_a = session.address;
    let party_b = parse_evm_address(&req.party_b_address)?;
    let verifier = parse_evm_address(&req.verifier_address)?;
    validate_distinct_roles(party_a, party_b, verifier)?;

    let token_a = parse_evm_address(&req.leg_a.token)?;
    let token_b = parse_evm_address(&req.leg_b.token)?;
    let amount_a = parse_positive_u256(&req.leg_a.amount_wei, "legA.amountWei")?;
    let amount_b = parse_positive_u256(&req.leg_b.amount_wei, "legB.amountWei")?;

    if req.timelock_duration_secs < state.config.min_timelock_secs {
        return Err(ServerError::BadRequest(format!(
            "timelockDurationSecs ({}) debe ser al menos MIN_TIMELOCK_SECS ({})",
            req.timelock_duration_secs, state.config.min_timelock_secs
        )));
    }
    if req.timelock_duration_secs <= state.config.safety_margin_secs {
        return Err(ServerError::BadRequest(format!(
            "timelockDurationSecs ({}) debe ser mayor que SAFETY_MARGIN_SECS ({})",
            req.timelock_duration_secs, state.config.safety_margin_secs
        )));
    }

    let guarantee_extra_secs = match req.settlement_mode {
        SettlementMode::PagoConGarantia => req
            .guarantee_extra_secs
            .unwrap_or(state.config.guarantee_extra_secs),
        SettlementMode::GarantiaMutua | SettlementMode::Intercambio => {
            req.guarantee_extra_secs.unwrap_or(0)
        }
    };

    let base_ts = state.current_chain_or_wall_timestamp().await;
    let timelock_a = base_ts.saturating_add(req.timelock_duration_secs);
    let timelock_b = timelock_a.saturating_add(guarantee_extra_secs);

    let deal_id = format!("deal-{}", Uuid::new_v4());
    let now_iso = Utc::now().to_rfc3339();

    let row = DealRow {
        id: deal_id.clone(),
        kind: req.kind,
        settlement_mode: req.settlement_mode,
        title,
        description: Some(description),
        verification_condition: Some(verification_condition),
        party_a: party_a.to_checksum(None),
        party_b: party_b.to_checksum(None),
        verifier: Some(verifier.to_checksum(None)),
        party_b_alias_hint: sanitize_optional_alias(req.party_b_alias.as_deref()),
        verifier_alias_hint: sanitize_optional_alias(req.verifier_alias.as_deref()),
        token_a: token_a.to_checksum(None),
        amount_a: amount_a.to_string(),
        token_b: token_b.to_checksum(None),
        amount_b: amount_b.to_string(),
        timelock_duration_secs: req.timelock_duration_secs,
        guarantee_extra_secs,
        timelock_a,
        timelock_b,
        hashlock_a: None,
        hashlock_b: None,
        lock_id_a: None,
        lock_id_b: None,
        tx_hash_a: None,
        tx_hash_b: None,
        claim_tx_hash_a: None,
        claim_tx_hash_b: None,
        shares_submitted_a: false,
        shares_submitted_b: false,
        mpc_verified: false,
        state: DealState::Draft,
        ahb_cluster_ref: None,
        verdict_decision: None,
        created_at: now_iso.clone(),
        updated_at: now_iso,
        destroyed_at: None,
    };

    state.db.insert_deal(&row)?;
    let record = state.build_deal_record(&row).await?;
    Ok((StatusCode::CREATED, Json(record)))
}

/// `GET /api/v1/deals` — Lista exclusivamente los tratos del usuario autenticado (`SRV-DEAL-001`).
pub async fn list_deals(
    State(state): State<AppState>,
    session: AuthenticatedSession,
) -> Result<Json<Vec<DealRecord>>, ServerError> {
    let checksum = session.address.to_checksum(None);
    let rows = state.db.list_deals_for_address(&checksum)?;
    let mut records = Vec::with_capacity(rows.len());
    for row in &rows {
        records.push(state.build_deal_record(row).await?);
    }
    Ok(Json(records))
}

/// `GET /api/v1/deals/{id}` — Detalle del trato con RBAC estricto (`404` a terceros) (`SRV-DEAL-001`).
pub async fn get_deal(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(deal_id): Path<String>,
) -> Result<Json<DealRecord>, ServerError> {
    let row = load_deal_for_member(&state, &deal_id, session.address)?;
    let record = state.build_deal_record(&row).await?;
    Ok(Json(record))
}

/// `POST /api/v1/deals/{id}/accept` — Solo `party_b`; lanza clúster efímero **AHB** real de 3 nodos.
pub async fn accept_deal(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(deal_id): Path<String>,
) -> Result<Json<DealRecord>, ServerError> {
    let row = load_deal_for_member(&state, &deal_id, session.address)?;
    let party_b = parse_evm_address(&row.party_b)?;
    if session.address != party_b {
        return Err(ServerError::Forbidden(
            "solo la contraparte designada (party_b) puede aceptar el trato".to_string(),
        ));
    }
    if row.state != DealState::Draft {
        return Err(ServerError::Conflict(format!(
            "el trato no puede aceptarse en estado {}",
            row.state.as_str()
        )));
    }

    let party_a = parse_evm_address(&row.party_a)?;
    let verifier_str = row
        .verifier
        .as_deref()
        .ok_or_else(|| ServerError::Conflict("el verificador del trato ya fue purgado".to_string()))?;
    let verifier = parse_evm_address(verifier_str)?;

    let token_a = parse_evm_address(&row.token_a)?;
    let token_b = parse_evm_address(&row.token_b)?;

    // Anclar timelocks al timestamp de bloque actual al arrancar el AHB
    let base_ts = state.current_chain_or_wall_timestamp().await;
    let timelock_a = base_ts.saturating_add(row.timelock_duration_secs);
    let timelock_b = timelock_a.saturating_add(row.guarantee_extra_secs);

    // Secreto HMAC-SHA256 único por clúster efímero (strictly in RAM)
    let mut secret_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut secret_bytes);
    let callback_hmac_secret = hex::encode(secret_bytes);

    let callback_event_url = state.internal_webhook_url().await;

    let spec = AhbClusterSpec {
        deal_id: row.id.clone(),
        chain_id: state.config.chain_id,
        rpc_url: state.config.rpc_url.clone(),
        htlc_contract: state.config.htlc_contract_address,
        party_a,
        party_b,
        verifier,
        settlement_mode: row.settlement_mode,
        expected_token_a: (token_a != Address::ZERO).then_some(token_a),
        expected_amount_a: row.amount_a.clone(),
        expected_token_b: (token_b != Address::ZERO).then_some(token_b),
        expected_amount_b: row.amount_b.clone(),
        timelock_a,
        timelock_b,
        safety_margin_secs: state.config.safety_margin_secs,
        callback_event_url,
        callback_hmac_secret,
        watcher_poll_ms: state.config.watcher_poll_ms,
        ack_grace_ms: state.config.ack_grace_ms,
    };

    let handle = state.ahb_driver.spawn_cluster(&spec).await?;
    let cluster_ref = format!("{}:{}", handle.driver_kind, handle.deal_short);

    {
        let mut active = state.active_clusters.write().await;
        active.insert(row.id.clone(), ActiveDealCluster::from_handle(handle));
    }

    let now_iso = Utc::now().to_rfc3339();
    state
        .db
        .update_deal_accepted(&row.id, &cluster_ref, timelock_a, timelock_b, &now_iso)?;

    let updated = state
        .db
        .get_deal(&row.id)?
        .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;
    let record = state.build_deal_record(&updated).await?;
    state
        .emit_deal_event(&row.id, "DEAL_UPDATED", None, Some(record.clone()))
        .await;

    Ok(Json(record))
}

/// `POST /api/v1/deals/{id}/cancel` — Cancela antes de confirmar fondos y ejecuta `delete(self)` inmediato.
pub async fn cancel_deal(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(deal_id): Path<String>,
) -> Result<Json<DealRecord>, ServerError> {
    let row = load_deal_for_member(&state, &deal_id, session.address)?;
    require_party_a_or_b(&row, session.address)?;

    if !row.state.is_cancellable() {
        return Err(ServerError::Conflict(format!(
            "el trato no se puede cancelar en estado {}",
            row.state.as_str()
        )));
    }

    let now_iso = Utc::now().to_rfc3339();
    let cluster_to_destroy = {
        let mut guard = state.active_clusters.write().await;
        if let Some(active) = guard.get_mut(&deal_id) {
            if !active.cleanup_started {
                active.cleanup_started = true;
                active.node_statuses = [EphemeralNodeStatus::Wiping; 3];
                Some(active.handle.clone())
            } else {
                None
            }
        } else {
            None
        }
    };

    if let Some(handle) = cluster_to_destroy {
        state
            .db
            .update_deal_state(&deal_id, DealState::DeletingSelf, &now_iso)?;
        let wiping_row = state
            .db
            .get_deal(&deal_id)?
            .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;
        let wiping_record = state.build_deal_record(&wiping_row).await?;
        state
            .emit_deal_event(&deal_id, "DEAL_UPDATED", None, Some(wiping_record))
            .await;

        // Solicitar delete(self) limpio a los 3 nodos para zeroize de RAM antes de limpiar
        let req_body = serde_json::to_vec(&DeleteSelfRequest {
            reason: Some("deal_cancelled_by_party".to_string()),
        })
        .unwrap_or_default();
        if let Ok(hmac_sig) = compute_hmac_hex(&handle.callback_hmac_secret, &req_body) {
            let calls = handle.nodes.iter().map(|node| {
                let url = format!("{}/node/delete-self", node.host_url.trim_end_matches('/'));
                let http = state.http.clone();
                let sig = hmac_sig.clone();
                let body = req_body.clone();
                async move {
                    let _ = http
                        .post(url)
                        .header("content-type", "application/json")
                        .header("x-cambalache-hmac", sig)
                        .body(body)
                        .send()
                        .await;
                }
            });
            join_all(calls).await;
        }

        let callback_url = state.internal_webhook_url().await;
        let _ = state
            .ahb_driver
            .wait_and_cleanup(&handle, callback_url.as_deref(), Duration::from_secs(5))
            .await;

        if let Some(record) = state.finalize_cluster_destroyed(&deal_id).await? {
            return Ok(Json(record));
        }
    } else {
        state
            .db
            .update_deal_state(&deal_id, DealState::Aborted, &now_iso)?;
    }

    let final_row = state
        .db
        .get_deal(&deal_id)?
        .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;
    let record = state.build_deal_record(&final_row).await?;
    state
        .emit_deal_event(&deal_id, "DEAL_UPDATED", None, Some(record.clone()))
        .await;
    Ok(Json(record))
}

/// `POST /api/v1/deals/{id}/ahb/node/{party_id}/shares` — Proxy opaco E2EE (`SRV-DEAL-002`).
///
/// Reenvía el sobre cifrado directamente al nodo **AHB** sin persistir ni registrar jamás el `ciphertext`.
pub async fn proxy_submit_share(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path((deal_id, party_id)): Path<(String, u8)>,
    Json(req): Json<SubmitShareProxyRequest>,
) -> Result<Json<DealRecord>, ServerError> {
    let row = load_deal_for_member(&state, &deal_id, session.address)?;
    require_party_a_or_b(&row, session.address)?;

    if party_id >= 3 {
        return Err(ServerError::BadRequest(
            "party_id debe ser 0, 1 o 2".to_string(),
        ));
    }

    if !matches!(
        row.state,
        DealState::AhbReady | DealState::SharesPending | DealState::MpcVerifying
    ) {
        return Err(ServerError::Conflict(format!(
            "no se pueden enviar fragmentos en estado {}",
            row.state.as_str()
        )));
    }

    let sender_addr = parse_evm_address(&req.sender_address)?;
    if sender_addr != session.address {
        return Err(ServerError::Forbidden(
            "senderAddress debe coincidir con la billetera de tu sesión".to_string(),
        ));
    }

    let party_a = parse_evm_address(&row.party_a)?;
    let party_b = parse_evm_address(&row.party_b)?;
    let expected_sender = row
        .settlement_mode
        .authorized_share_sender(req.leg, party_a, party_b);
    if session.address != expected_sender {
        return Err(ServerError::Forbidden(
            "tu cuenta no está autorizada a enviar fragmentos para esta pierna del trato"
                .to_string(),
        ));
    }

    let hashlock_bytes = parse_bytes32_hex(&req.hashlock_hex)?;
    if hashlock_bytes == [0u8; 32] {
        return Err(ServerError::BadRequest(
            "hashlockHex no puede ser cero".to_string(),
        ));
    }
    let normalized_hashlock = format_bytes32_hex(&hashlock_bytes);

    let existing_hl = match req.leg {
        AhbDealLeg::A => row.hashlock_a.as_deref(),
        AhbDealLeg::B => row.hashlock_b.as_deref(),
    };
    if let Some(prev) = existing_hl {
        if !prev.eq_ignore_ascii_case(&normalized_hashlock) {
            return Err(ServerError::BadRequest(
                "hashlockHex no coincide con el compromiso ya enviado a otro nodo".to_string(),
            ));
        }
    }

    let target_url = {
        let guard = state.active_clusters.read().await;
        let active = guard.get(&deal_id).ok_or_else(|| {
            ServerError::Conflict("no hay clúster AHB activo para este trato".to_string())
        })?;
        let node = active
            .handle
            .nodes
            .iter()
            .find(|n| n.party_id == party_id)
            .ok_or_else(|| ServerError::BadRequest("nodo AHB no encontrado".to_string()))?;
        format!("{}/node/shares", node.host_url.trim_end_matches('/'))
    };

    // Reenvío opaco hacia `/node/shares`: nunca loguear ni almacenar `ciphertext`, `nonce` ni `e2ee_ephemeral_pubkey`
    let forward_payload = AhbSubmitShareRequest {
        leg: req.leg,
        hashlock_hex: normalized_hashlock.clone(),
        sender_address: sender_addr.to_checksum(None),
        sender_signature_eip191: req.sender_signature_eip191,
        e2ee_ephemeral_pubkey: req.e2ee_ephemeral_pubkey,
        nonce: req.nonce,
        ciphertext: req.ciphertext,
    };

    let resp = state
        .http
        .post(&target_url)
        .json(&forward_payload)
        .send()
        .await
        .map_err(|e| ServerError::Upstream(format!("no se pudo contactar nodo AHB {party_id}: {e}")))?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(ServerError::from_ahb_response(status, &body));
    }

    let node_resp: AhbSubmitShareResponse = resp.json().await.map_err(|e| {
        ServerError::Upstream(format!("respuesta inválida del nodo AHB {party_id}: {e}"))
    })?;

    let (leg_complete, both_complete) = {
        let mut guard = state.active_clusters.write().await;
        if let Some(active) = guard.get_mut(&deal_id) {
            let idx = party_id as usize;
            match req.leg {
                AhbDealLeg::A => active.shares_a_received[idx] = true,
                AhbDealLeg::B => active.shares_b_received[idx] = true,
            }
            let leg_done = match req.leg {
                AhbDealLeg::A => active.shares_a_received.iter().all(|&b| b),
                AhbDealLeg::B => active.shares_b_received.iter().all(|&b| b),
            };
            let all_done = active.shares_a_received.iter().all(|&b| b)
                && active.shares_b_received.iter().all(|&b| b);
            (leg_done, all_done)
        } else {
            (false, false)
        }
    };

    let next_state = if node_resp.mpc_triggered || both_complete {
        DealState::MpcVerifying
    } else {
        DealState::SharesPending
    };

    let now_iso = Utc::now().to_rfc3339();
    state.db.update_deal_share_progress(
        &deal_id,
        req.leg,
        &normalized_hashlock,
        leg_complete,
        next_state,
        &now_iso,
    )?;

    let updated = state
        .db
        .get_deal(&deal_id)?
        .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;
    let record = state.build_deal_record(&updated).await?;
    state
        .emit_deal_event(
            &deal_id,
            "DEAL_UPDATED",
            Some(party_id),
            Some(record.clone()),
        )
        .await;

    Ok(Json(record))
}

/// `POST /api/v1/deals/{id}/htlcs` — Registra `lockId`/`txHash`; al existir ambas piernas notifica a los 3 nodos **AHB**.
pub async fn register_htlc(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(deal_id): Path<String>,
    Json(req): Json<RegisterHtlcRequest>,
) -> Result<Json<DealRecord>, ServerError> {
    let row = load_deal_for_member(&state, &deal_id, session.address)?;
    require_party_a_or_b(&row, session.address)?;

    if row.state != DealState::FundingPending {
        return Err(ServerError::Conflict(format!(
            "solo se pueden registrar HTLCs tras completar MPC (estado actual: {})",
            row.state.as_str()
        )));
    }

    let party_a = parse_evm_address(&row.party_a)?;
    let party_b = parse_evm_address(&row.party_b)?;
    let (expected_sender, _) = row
        .settlement_mode
        .expected_htlc_parties(req.leg, party_a, party_b);
    if session.address != expected_sender {
        return Err(ServerError::Forbidden(
            "solo la parte que deposita esta pierna puede registrar su bloqueo".to_string(),
        ));
    }

    let lock_id_bytes = parse_bytes32_hex(&req.lock_id)?;
    let tx_hash_bytes = parse_bytes32_hex(&req.tx_hash)?;
    let lock_id_hex = format_bytes32_hex(&lock_id_bytes);
    let tx_hash_hex = format_bytes32_hex(&tx_hash_bytes);

    let now_iso = Utc::now().to_rfc3339();
    state
        .db
        .update_deal_htlc(&deal_id, req.leg, &lock_id_hex, &tx_hash_hex, &now_iso)?;

    let updated_row = state
        .db
        .get_deal(&deal_id)?
        .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;

    if let (Some(lock_id_a), Some(lock_id_b)) = (&updated_row.lock_id_a, &updated_row.lock_id_b) {
        let node_urls: Vec<String> = {
            let guard = state.active_clusters.read().await;
            let active = guard.get(&deal_id).ok_or_else(|| {
                ServerError::Conflict("no hay clúster AHB activo para validar HTLCs".to_string())
            })?;
            active
                .handle
                .nodes
                .iter()
                .map(|n| format!("{}/node/htlcs/register", n.host_url.trim_end_matches('/')))
                .collect()
        };

        let payload = RegisterHtlcsRequest {
            lock_id_a: lock_id_a.clone(),
            lock_id_b: lock_id_b.clone(),
        };

        let results = join_all(node_urls.into_iter().map(|url| {
            let http = state.http.clone();
            let body = payload.clone();
            async move {
                let resp = http.post(&url).json(&body).send().await.map_err(|e| {
                    ServerError::Upstream(format!("error notificando HTLC a nodo AHB: {e}"))
                })?;
                if !resp.status().is_success() {
                    let status = resp.status();
                    let text = resp.text().await.unwrap_or_default();
                    return Err(ServerError::from_ahb_response(status, &text));
                }
                Ok::<(), ServerError>(())
            }
        }))
        .await;

        for res in results {
            if let Err(err) = res {
                let revert_iso = Utc::now().to_rfc3339();
                let _ = state.db.clear_deal_htlc(&deal_id, req.leg, &revert_iso);
                return Err(err);
            }
        }

        let locked_iso = Utc::now().to_rfc3339();
        state
            .db
            .update_deal_state(&deal_id, DealState::AwaitingVerifier, &locked_iso)?;

        let final_row = state
            .db
            .get_deal(&deal_id)?
            .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;
        let record = state.build_deal_record(&final_row).await?;
        state
            .emit_deal_event(&deal_id, "HTLCS_LOCKED", None, Some(record.clone()))
            .await;
        return Ok(Json(record));
    }

    let record = state.build_deal_record(&updated_row).await?;
    state
        .emit_deal_event(&deal_id, "DEAL_UPDATED", None, Some(record.clone()))
        .await;
    Ok(Json(record))
}

/// `POST /api/v1/deals/{id}/verdict` — Solo `verifier`; valida EIP-712 binario y reenvía a los 3 nodos **AHB**.
pub async fn submit_verdict(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(deal_id): Path<String>,
    Json(req): Json<SubmitVerdictProxyRequest>,
) -> Result<Json<DealRecord>, ServerError> {
    let row = load_deal_for_member(&state, &deal_id, session.address)?;
    let verifier_str = row
        .verifier
        .as_deref()
        .ok_or_else(|| ServerError::Conflict("el trato ya fue cerrado y purgado".to_string()))?;
    let verifier_addr = parse_evm_address(verifier_str)?;
    if session.address != verifier_addr {
        return Err(ServerError::Forbidden(
            "solo la cuenta verificadora designada puede emitir el veredicto".to_string(),
        ));
    }

    // Validación estrictamente binaria (`CAMB-PRIN-005`)
    let decision = VerdictDecision::try_from(req.decision)?;

    if row.state != DealState::AwaitingVerifier {
        return Err(ServerError::Conflict(format!(
            "el trato no está esperando veredicto (estado actual: {})",
            row.state.as_str()
        )));
    }

    let hashlock_a_str = row
        .hashlock_a
        .as_deref()
        .ok_or_else(|| ServerError::Conflict("falta compromiso hashlock A".to_string()))?;
    let hashlock_b_str = row
        .hashlock_b
        .as_deref()
        .ok_or_else(|| ServerError::Conflict("falta compromiso hashlock B".to_string()))?;
    let hashlock_a = parse_bytes32_hex(hashlock_a_str)?;
    let hashlock_b = parse_bytes32_hex(hashlock_b_str)?;

    let party_a = parse_evm_address(&row.party_a)?;
    let party_b = parse_evm_address(&row.party_b)?;

    let computed_commitment = compute_deal_commitment(
        &row.id,
        &hashlock_a,
        &hashlock_b,
        party_a,
        party_b,
        verifier_addr,
    );

    let ahb_verdict = AhbSubmitVerdictRequest {
        deal_commitment: req
            .deal_commitment
            .unwrap_or_else(|| format_bytes32_hex(&computed_commitment)),
        hashlock_a: req
            .hashlock_a
            .unwrap_or_else(|| format_bytes32_hex(&hashlock_a)),
        hashlock_b: req
            .hashlock_b
            .unwrap_or_else(|| format_bytes32_hex(&hashlock_b)),
        decision: req.decision,
        issued_at: req.issued_at,
        expires_at: req.expires_at,
        signature: req.signature,
    };

    // Validación criptográfica local EIP-712 antes de reenviar a los nodos AHB
    let expectation = VerdictExpectation {
        deal_id: &row.id,
        chain_id: state.config.chain_id,
        verifying_contract: state.config.htlc_contract_address,
        party_a,
        party_b,
        verifier: verifier_addr,
        hashlock_a,
        hashlock_b,
    };
    verify_verdict_request(&ahb_verdict, &expectation)?;

    let node_base_urls: Vec<String> = {
        let guard = state.active_clusters.read().await;
        let active = guard.get(&deal_id).ok_or_else(|| {
            ServerError::Conflict("no hay clúster AHB activo para este trato".to_string())
        })?;
        active
            .handle
            .nodes
            .iter()
            .map(|n| n.host_url.trim_end_matches('/').to_string())
            .collect()
    };

    // Enviar veredicto en paralelo a los 3 nodos AHB para consenso 3/3 inmediato
    let results = join_all(node_base_urls.iter().map(|base| {
        let url = format!("{base}/node/verdict");
        let http = state.http.clone();
        let body = ahb_verdict.clone();
        async move {
            let resp = http.post(&url).json(&body).send().await.map_err(|e| {
                ServerError::Upstream(format!("error reenviando veredicto a nodo AHB: {e}"))
            })?;
            if !resp.status().is_success() {
                let status = resp.status();
                let text = resp.text().await.unwrap_or_default();
                return Err(ServerError::from_ahb_response(status, &text));
            }
            Ok::<(), ServerError>(())
        }
    }))
    .await;

    for res in results {
        res?;
    }

    let now_iso = Utc::now().to_rfc3339();
    match decision {
        VerdictDecision::Aprobado => {
            // Esperar brevemente a que los 3 nodos completen el intercambio de NodeVote -> RELEASED
            wait_nodes_released(&state.http, &node_base_urls, Duration::from_secs(3)).await;
            state
                .db
                .update_deal_verdict(&deal_id, 1, DealState::Released, &now_iso)?;
            let updated = state
                .db
                .get_deal(&deal_id)?
                .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;
            let record = state.build_deal_record(&updated).await?;
            state
                .emit_deal_event(&deal_id, "RELEASED", None, Some(record.clone()))
                .await;
            Ok(Json(record))
        }
        VerdictDecision::Rechazado => {
            state
                .db
                .update_deal_verdict(&deal_id, 2, DealState::Rejected, &now_iso)?;
            let updated = state
                .db
                .get_deal(&deal_id)?
                .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;
            let record = state.build_deal_record(&updated).await?;
            state
                .emit_deal_event(&deal_id, "REJECTED", None, Some(record.clone()))
                .await;
            Ok(Json(record))
        }
    }
}

/// `GET /api/v1/deals/{id}/release` — Solo `party_a` o `party_b` en `RELEASED`; recolecta en tránsito sin persistir (`SRV-DEAL-002`).
pub async fn get_release(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(deal_id): Path<String>,
) -> Result<Json<DealReleaseResponse>, ServerError> {
    let row = load_deal_for_member(&state, &deal_id, session.address)?;
    require_party_a_or_b(&row, session.address)?;

    if row.state != DealState::Released {
        return Err(ServerError::Conflict(format!(
            "los fragmentos solo están disponibles en estado RELEASED (actual: {})",
            row.state.as_str()
        )));
    }

    let (nodes, hmac_secret) = {
        let guard = state.active_clusters.read().await;
        let active = guard.get(&deal_id).ok_or_else(|| {
            ServerError::Conflict("clúster AHB no disponible o ya destruido".to_string())
        })?;
        (
            active.handle.nodes.clone(),
            active.handle.callback_hmac_secret.clone(),
        )
    };

    let caller_checksum = session.address.to_checksum(None);
    let mut leg_a_shares = Vec::with_capacity(nodes.len());
    let mut leg_b_shares = Vec::with_capacity(nodes.len());

    for node in &nodes {
        let auth_msg = format!("release|{}|{}|{}", deal_id, node.party_id, caller_checksum);
        let hmac_tag = compute_hmac_hex(&hmac_secret, auth_msg.as_bytes())?;
        let url = format!("{}/node/release", node.host_url.trim_end_matches('/'));

        let resp = state
            .http
            .get(&url)
            .header("x-cambalache-address", &caller_checksum)
            .header("x-cambalache-hmac", hmac_tag)
            .send()
            .await
            .map_err(|e| {
                ServerError::Upstream(format!(
                    "no se pudo consultar liberación en nodo AHB {}: {e}",
                    node.party_id
                ))
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(ServerError::from_ahb_response(status, &body));
        }

        let rel: ReleaseResponse = resp.json().await.map_err(|e| {
            ServerError::Upstream(format!("respuesta /node/release inválida: {e}"))
        })?;

        leg_a_shares.push(ReleasedShareItem {
            party_id: rel.party_id,
            total_parties: rel.total_parties,
            share_hex: rel.share_a_hex,
        });
        leg_b_shares.push(ReleasedShareItem {
            party_id: rel.party_id,
            total_parties: rel.total_parties,
            share_hex: rel.share_b_hex,
        });
    }

    // Retorno estrictamente en tránsito: jamás se escribe en SQLite ni en logs (`SRV-DEAL-002`).
    Ok(Json(DealReleaseResponse {
        deal_id,
        leg_a_shares: Some(leg_a_shares),
        leg_b_shares: Some(leg_b_shares),
    }))
}

/// `POST /api/v1/deals/{id}/ack-release` — Registra comprobante de cobro y/o reenvía ACK EIP-191 a los 3 nodos **AHB**.
pub async fn ack_release(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(deal_id): Path<String>,
    Json(req): Json<AckReleaseRequest>,
) -> Result<Json<DealRecord>, ServerError> {
    let row = load_deal_for_member(&state, &deal_id, session.address)?;
    require_party_a_or_b(&row, session.address)?;

    if !matches!(
        row.state,
        DealState::Released | DealState::DeletingSelf | DealState::Destroyed
    ) {
        return Err(ServerError::Conflict(format!(
            "ack-release solo aplica en estado RELEASED (actual: {})",
            row.state.as_str()
        )));
    }

    if let (Some(leg), Some(tx_hash)) = (req.leg, req.tx_hash.as_deref()) {
        let tx_bytes = parse_bytes32_hex(tx_hash)?;
        let tx_hex = format_bytes32_hex(&tx_bytes);
        let now_iso = Utc::now().to_rfc3339();
        state
            .db
            .update_deal_claim_tx(&deal_id, leg, &tx_hex, &now_iso)?;
    }

    // Si el cliente adjuntó firmas EIP-191 por nodo, reenviar a `/node/ack-received` en cada nodo AHB
    if !req.node_signatures.is_empty() {
        let nodes = {
            let guard = state.active_clusters.read().await;
            guard.get(&deal_id).map(|a| a.handle.nodes.clone())
        };
        if let Some(nodes) = nodes {
            let sender_checksum = session.address.to_checksum(None);
            for sig_item in &req.node_signatures {
                if let Some(node) = nodes.iter().find(|n| n.party_id == sig_item.party_id) {
                    let url = format!("{}/node/ack-received", node.host_url.trim_end_matches('/'));
                    let payload = AckReceivedRequest {
                        sender_address: sender_checksum.clone(),
                        signature_eip191: sig_item.signature.clone(),
                    };
                    let resp = state.http.post(&url).json(&payload).send().await.map_err(|e| {
                        ServerError::Upstream(format!(
                            "error reenviando ACK a nodo AHB {}: {e}",
                            node.party_id
                        ))
                    })?;
                    if !resp.status().is_success() {
                        let status = resp.status();
                        let body = resp.text().await.unwrap_or_default();
                        return Err(ServerError::from_ahb_response(status, &body));
                    }
                }
            }
        }
    }

    let updated = state
        .db
        .get_deal(&deal_id)?
        .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;
    let record = state.build_deal_record(&updated).await?;
    state
        .emit_deal_event(&deal_id, "DEAL_UPDATED", None, Some(record.clone()))
        .await;
    Ok(Json(record))
}

/// `GET /api/v1/deals/{id}/events` — Flujo SSE en tiempo real restringido a `party_a`, `party_b` y `verifier` (`SRV-DEAL-001`).
pub async fn deal_events_sse(
    State(state): State<AppState>,
    session: AuthenticatedSession,
    Path(deal_id): Path<String>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ServerError> {
    let row = load_deal_for_member(&state, &deal_id, session.address)?;
    let snapshot = state.build_deal_record(&row).await?;
    let rx = state.subscribe_deal_sse(&deal_id).await;

    let initial = DealSseEvent {
        event_type: "DEAL_UPDATED".to_string(),
        deal_id: deal_id.clone(),
        timestamp: Utc::now().to_rfc3339(),
        party_id: None,
        deal: Some(snapshot),
    };

    let initial_stream = stream::once(async move { Ok::<Event, Infallible>(sse_event_from(&initial)) });
    let live_stream = BroadcastStream::new(rx).filter_map(|msg| async move {
        match msg {
            Ok(ev) => Some(Ok::<Event, Infallible>(sse_event_from(&ev))),
            Err(_) => None,
        }
    });

    Ok(Sse::new(initial_stream.chain(live_stream)).keep_alive(KeepAlive::default()))
}

/// `POST /api/v1/internal/ahb-events` — Webhook interno autenticado con `X-Cambalache-Hmac` (`SRV-DEAL-003`).
pub async fn internal_ahb_events(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, ServerError> {
    let hmac_header = headers
        .get("x-cambalache-hmac")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| ServerError::Forbidden("falta cabecera X-Cambalache-Hmac".to_string()))?;

    let event: AhbWebhookEvent = serde_json::from_slice(&body)
        .map_err(|e| ServerError::BadRequest(format!("payload webhook AHB inválido: {e}")))?;

    let expected_secret = {
        let guard = state.active_clusters.read().await;
        guard
            .get(&event.deal_id)
            .map(|a| a.handle.callback_hmac_secret.clone())
    }
    .ok_or_else(|| {
        ServerError::Forbidden("trato sin clúster AHB activo o no autorizado".to_string())
    })?;

    let valid = verify_hmac_hex(&expected_secret, &body, hmac_header)?;
    if !valid {
        return Err(ServerError::Forbidden(
            "firma HMAC-SHA256 de webhook AHB inválida".to_string(),
        ));
    }

    let deal_id = event.deal_id.clone();
    let now_iso = Utc::now().to_rfc3339();

    match event.event {
        WebhookEventKind::MpcVerified => {
            let all_verified = {
                let mut guard = state.active_clusters.write().await;
                if let Some(active) = guard.get_mut(&deal_id) {
                    if let Some(pid) = event.party_id {
                        if (pid as usize) < 3 {
                            active.node_mpc_verified[pid as usize] = true;
                        }
                    }
                    active.node_mpc_verified.iter().all(|&v| v)
                } else {
                    false
                }
            };

            if all_verified {
                state.db.mark_deal_mpc_verified(&deal_id, &now_iso)?;
                if let Some(row) = state.db.get_deal(&deal_id)? {
                    let record = state.build_deal_record(&row).await?;
                    state
                        .emit_deal_event(&deal_id, "MPC_VERIFIED", event.party_id, Some(record))
                        .await;
                }
            } else if let Some(row) = state.db.get_deal(&deal_id)? {
                let record = state.build_deal_record(&row).await?;
                state
                    .emit_deal_event(&deal_id, "AHB_NODE_STATE", event.party_id, Some(record))
                    .await;
            }
        }
        WebhookEventKind::HtlcsLocked => {
            if let Some(row) = state.db.get_deal(&deal_id)? {
                if row.state == DealState::FundingPending {
                    state
                        .db
                        .update_deal_state(&deal_id, DealState::AwaitingVerifier, &now_iso)?;
                }
                if let Some(updated) = state.db.get_deal(&deal_id)? {
                    let record = state.build_deal_record(&updated).await?;
                    state
                        .emit_deal_event(&deal_id, "HTLCS_LOCKED", event.party_id, Some(record))
                        .await;
                }
            }
        }
        WebhookEventKind::Released => {
            if let Some(row) = state.db.get_deal(&deal_id)? {
                if matches!(row.state, DealState::AwaitingVerifier | DealState::Approved) {
                    state
                        .db
                        .update_deal_verdict(&deal_id, 1, DealState::Released, &now_iso)?;
                }
                if let Some(updated) = state.db.get_deal(&deal_id)? {
                    let record = state.build_deal_record(&updated).await?;
                    state
                        .emit_deal_event(&deal_id, "RELEASED", event.party_id, Some(record))
                        .await;
                }
            }
        }
        WebhookEventKind::Rejected => {
            if let Some(row) = state.db.get_deal(&deal_id)? {
                if row.state != DealState::Destroyed && row.state != DealState::DeletingSelf {
                    state
                        .db
                        .update_deal_verdict(&deal_id, 2, DealState::Rejected, &now_iso)?;
                }
                if let Some(updated) = state.db.get_deal(&deal_id)? {
                    let record = state.build_deal_record(&updated).await?;
                    state
                        .emit_deal_event(&deal_id, "REJECTED", event.party_id, Some(record))
                        .await;
                }
            }
        }
        WebhookEventKind::Expired => {
            if let Some(row) = state.db.get_deal(&deal_id)? {
                if row.state != DealState::Destroyed && row.state != DealState::DeletingSelf {
                    state
                        .db
                        .update_deal_state(&deal_id, DealState::Expired, &now_iso)?;
                }
                if let Some(updated) = state.db.get_deal(&deal_id)? {
                    let record = state.build_deal_record(&updated).await?;
                    state
                        .emit_deal_event(&deal_id, "EXPIRED", event.party_id, Some(record))
                        .await;
                }
            }
        }
        WebhookEventKind::Aborted => {
            if let Some(row) = state.db.get_deal(&deal_id)? {
                if row.state != DealState::Destroyed && row.state != DealState::DeletingSelf {
                    state
                        .db
                        .update_deal_state(&deal_id, DealState::Aborted, &now_iso)?;
                }
                if let Some(updated) = state.db.get_deal(&deal_id)? {
                    let record = state.build_deal_record(&updated).await?;
                    state
                        .emit_deal_event(&deal_id, "DEAL_UPDATED", event.party_id, Some(record))
                        .await;
                }
            }
        }
        WebhookEventKind::AhbNodeSelfDestructing => {
            let spawn_cleanup_handle = {
                let mut guard = state.active_clusters.write().await;
                if let Some(active) = guard.get_mut(&deal_id) {
                    if let Some(pid) = event.party_id {
                        if (pid as usize) < 3 {
                            active.node_statuses[pid as usize] = EphemeralNodeStatus::Wiping;
                        }
                    }
                    if !active.cleanup_started {
                        active.cleanup_started = true;
                        Some(active.handle.clone())
                    } else {
                        None
                    }
                } else {
                    None
                }
            };

            if let Some(row) = state.db.get_deal(&deal_id)? {
                if row.state != DealState::Destroyed {
                    state
                        .db
                        .update_deal_state(&deal_id, DealState::DeletingSelf, &now_iso)?;
                }
                if let Some(updated) = state.db.get_deal(&deal_id)? {
                    let record = state.build_deal_record(&updated).await?;
                    state
                        .emit_deal_event(
                            &deal_id,
                            "AHB_NODE_SELF_DESTRUCTING",
                            event.party_id,
                            Some(record),
                        )
                        .await;
                }
            }

            if let Some(handle) = spawn_cleanup_handle {
                let state_bg = state.clone();
                let deal_id_bg = deal_id.clone();
                tokio::spawn(async move {
                    let callback_url = state_bg.internal_webhook_url().await;
                    let _ = state_bg
                        .ahb_driver
                        .wait_and_cleanup(&handle, callback_url.as_deref(), Duration::from_secs(6))
                        .await;
                    let _ = state_bg.finalize_cluster_destroyed(&deal_id_bg).await;
                });
            }
        }
        WebhookEventKind::AhbClusterDestroyed => {
            state.finalize_cluster_destroyed(&deal_id).await?;
        }
    }

    Ok(StatusCode::OK)
}

async fn wait_nodes_released(http: &reqwest::Client, node_urls: &[String], timeout: Duration) {
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        let mut all_released = true;
        for base in node_urls {
            let url = format!("{base}/node/info");
            match http.get(&url).send().await {
                Ok(resp) if resp.status().is_success() => {
                    if let Ok(info) = resp.json::<NodeInfoResponse>().await {
                        if info.state != NodeState::Released {
                            all_released = false;
                        }
                    } else {
                        all_released = false;
                    }
                }
                _ => {
                    all_released = false;
                }
            }
        }
        if all_released {
            return;
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
}

fn sse_event_from(ev: &DealSseEvent) -> Event {
    Event::default()
        .event(ev.event_type.clone())
        .json_data(ev)
        .unwrap_or_else(|_| Event::default().data("{}"))
}

fn load_deal_for_member(
    state: &AppState,
    deal_id: &str,
    caller: Address,
) -> Result<DealRow, ServerError> {
    let row = state
        .db
        .get_deal(deal_id)?
        .ok_or_else(|| ServerError::NotFound("trato no encontrado".to_string()))?;
    // RBAC estricto (`SRV-DEAL-001`): cualquier 4.º usuario autenticado recibe 404 Not Found
    if !is_deal_member(&row, caller) {
        return Err(ServerError::NotFound("trato no encontrado".to_string()));
    }
    Ok(row)
}

fn require_party_a_or_b(row: &DealRow, caller: Address) -> Result<(), ServerError> {
    let checksum = caller.to_checksum(None);
    if row.party_a.eq_ignore_ascii_case(&checksum) || row.party_b.eq_ignore_ascii_case(&checksum) {
        Ok(())
    } else {
        Err(ServerError::Forbidden(
            "esta operación solo está permitida para Parte A o Parte B".to_string(),
        ))
    }
}

fn clean_text(raw: &str, field: &str, max_chars: usize) -> Result<String, ServerError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ServerError::BadRequest(format!(
            "el campo '{field}' no puede estar vacío"
        )));
    }
    if trimmed.chars().count() > max_chars {
        return Err(ServerError::BadRequest(format!(
            "el campo '{field}' excede el máximo de {max_chars} caracteres"
        )));
    }
    Ok(trimmed.to_string())
}

fn sanitize_optional_alias(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty() && s.chars().count() <= 40 && !s.chars().any(char::is_control))
        .map(ToOwned::to_owned)
}

fn parse_positive_u256(raw: &str, field: &str) -> Result<U256, ServerError> {
    let val = U256::from_str_radix(raw.trim(), 10)
        .map_err(|_| ServerError::BadRequest(format!("campo '{field}' debe ser un entero decimal")))?;
    if val.is_zero() {
        return Err(ServerError::BadRequest(format!(
            "campo '{field}' debe ser mayor que cero"
        )));
    }
    Ok(val)
}
