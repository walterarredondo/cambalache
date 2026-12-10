use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use alloy::primitives::{Address, FixedBytes, U256};
use alloy::signers::local::PrivateKeySigner;
use alloy::sol_types::SolCall;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::Router;
use cambalache_ahb_orchestrator::{
    canonical_ack_auth_message, canonical_release_auth_message, canonical_share_auth_message,
    compute_deal_commitment, compute_hmac_hex, decode_hex_fixed, encode_hex_0x,
    encrypt_share_for_node, sign_eip191_sync, sign_verdict_sync, verify_hmac_hex,
    AckReceivedRequest, AhbClusterHandle, AhbClusterSpec, AhbRuntimeDriver, AhbWebhookEvent,
    DealLeg, DeleteSelfRequest, NodeInfoResponse, NodeState, ProcessAhbDriver,
    RegisterHtlcsRequest, ReleaseResponse, SettlementMode, SubmitShareRequest, WebhookEventKind,
};
use cambalache_htlc::{
    compute_evm_lock_id, format_bytes32_hex, EvmLockIdParams, ICambalacheHTLC,
};
use cambalache_mpc::{reconstruct_xss, split_xss, Preimage, XssShare};
use rand_core::OsRng;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, RwLock};

fn test_signer(seed: u8) -> PrivateKeySigner {
    let mut key = [0u8; 32];
    key[31] = seed;
    PrivateKeySigner::from_bytes(&FixedBytes::from(key)).unwrap()
}

fn node_bin_driver() -> ProcessAhbDriver {
    // El binario vive en otro paquete del workspace (`cambalache-ahb-node`); `cargo test --workspace`
    // lo compila en `target/<perfil>/` junto a `target/<perfil>/deps/` de esta prueba.
    let driver = ProcessAhbDriver::discover().unwrap();
    assert!(
        driver.node_binary_path().is_file(),
        "binario cambalache-ahb-node no encontrado; ejecuta `cargo build -p cambalache-ahb-node` primero"
    );
    driver
}

struct MockChainState {
    chain_id: u64,
    block_timestamp: u64,
    locks: HashMap<[u8; 32], ICambalacheHTLC::Lock>,
}

async fn spawn_mock_evm_rpc(initial_ts: u64) -> (String, Arc<RwLock<MockChainState>>) {
    let state = Arc::new(RwLock::new(MockChainState {
        chain_id: 31337,
        block_timestamp: initial_ts,
        locks: HashMap::new(),
    }));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state_clone = Arc::clone(&state);

    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let st = Arc::clone(&state_clone);
            tokio::spawn(async move {
                let mut buf = vec![0u8; 16384];
                let Ok(n) = stream.read(&mut buf).await else {
                    return;
                };
                if n == 0 {
                    return;
                }
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let body = req.split("\r\n\r\n").nth(1).unwrap_or("");
                    let json: serde_json::Value =
                        serde_json::from_str(body).unwrap_or(serde_json::Value::Null);
                    let id = json.get("id").cloned().unwrap_or(serde_json::json!(1));
                    let method = json.get("method").and_then(|m| m.as_str()).unwrap_or("");

                    let resp_body = {
                        let guard = st.read().await;
                        match method {
                            "eth_chainId" => serde_json::json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": format!("0x{:x}", guard.chain_id)
                            }),
                            "eth_getCode" => serde_json::json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": "0x60806040"
                            }),
                            "eth_call" => {
                                let data_hex = json
                                    .get("params")
                                    .and_then(|p| p.get(0))
                                    .and_then(|obj| obj.get("data").or_else(|| obj.get("input")))
                                    .and_then(|d| d.as_str())
                                    .unwrap_or("");
                                let raw = hex::decode(data_hex.trim_start_matches("0x"))
                                    .unwrap_or_default();
                                let mut lock_id = [0u8; 32];
                                if raw.len() >= 36 {
                                    lock_id.copy_from_slice(&raw[4..36]);
                                }
                                let lock = guard.locks.get(&lock_id).cloned().unwrap_or(
                                    ICambalacheHTLC::Lock {
                                        sender: Address::ZERO,
                                        recipient: Address::ZERO,
                                        token: Address::ZERO,
                                        amount: U256::ZERO,
                                        hashlock: FixedBytes::ZERO,
                                        timelock: 0,
                                        status: ICambalacheHTLC::LockStatus::NONE,
                                    },
                                );
                                let encoded = format!(
                                    "0x{}",
                                    hex::encode(ICambalacheHTLC::getLockCall::abi_encode_returns(&lock))
                                );
                                serde_json::json!({
                                    "jsonrpc": "2.0",
                                    "id": id,
                                    "result": encoded
                                })
                            }
                            "eth_getBlockByNumber" => serde_json::json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": {
                                    "number": "0x1",
                                    "hash": "0x0000000000000000000000000000000000000000000000000000000000000001",
                                    "parentHash": "0x0000000000000000000000000000000000000000000000000000000000000000",
                                    "nonce": "0x0000000000000000",
                                    "sha3Uncles": "0x1dcc4de8dec75d7aab85b567b6ccd41ad312451b948a7413f0a142fd40d49347",
                                    "logsBloom": format!("0x{}", "00".repeat(256)),
                                    "transactionsRoot": "0x56e81f171bcc55a6ff8345e692c0f86e5b48e01b996cadc001622fb5e363b421",
                                    "stateRoot": "0x56e81f171bcc55a6ff8345e692c0f86e5b48e01b996cadc001622fb5e363b421",
                                    "receiptsRoot": "0x56e81f171bcc55a6ff8345e692c0f86e5b48e01b996cadc001622fb5e363b421",
                                    "miner": "0x0000000000000000000000000000000000000000",
                                    "mixHash": "0x0000000000000000000000000000000000000000000000000000000000000000",
                                    "difficulty": "0x0",
                                    "extraData": "0x",
                                    "gasLimit": "0x1c9c380",
                                    "gasUsed": "0x0",
                                    "timestamp": format!("0x{:x}", guard.block_timestamp),
                                    "transactions": [],
                                    "uncles": []
                                }
                            }),
                            _ => serde_json::json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "error": { "code": -32601, "message": "method not found" }
                            }),
                        }
                    };

                    let payload = resp_body.to_string();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        payload.len(),
                        payload
                    );
                let _ = stream.write_all(response.as_bytes()).await;
            });
        }
    });

    (format!("http://{addr}"), state)
}

#[derive(Clone)]
struct WebhookCollector {
    secret: String,
    events: Arc<Mutex<Vec<AhbWebhookEvent>>>,
    invalid_hmac_count: Arc<Mutex<usize>>,
}

async fn spawn_webhook_collector(secret: &str) -> (String, WebhookCollector) {
    let collector = WebhookCollector {
        secret: secret.to_string(),
        events: Arc::new(Mutex::new(Vec::new())),
        invalid_hmac_count: Arc::new(Mutex::new(0)),
    };

    let app = Router::new()
        .route("/events", post(handle_webhook_event))
        .with_state(collector.clone());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    (format!("http://{addr}/events"), collector)
}

async fn handle_webhook_event(
    State(collector): State<WebhookCollector>,
    headers: HeaderMap,
    body: Bytes,
) -> StatusCode {
    let sig = headers
        .get("x-cambalache-hmac")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let ok = verify_hmac_hex(&collector.secret, &body, sig).unwrap_or(false);
    if !ok {
        *collector.invalid_hmac_count.lock().await += 1;
        return StatusCode::FORBIDDEN;
    }
    if let Ok(event) = serde_json::from_slice::<AhbWebhookEvent>(&body) {
        collector.events.lock().await.push(event);
    }
    StatusCode::OK
}

struct TestDealSetup {
    deal_id: String,
    htlc_contract: Address,
    signer_a: PrivateKeySigner,
    signer_b: PrivateKeySigner,
    signer_v: PrivateKeySigner,
    preimage_a: Preimage,
    preimage_b: Preimage,
    hashlock_a: [u8; 32],
    hashlock_b: [u8; 32],
    lock_id_a: [u8; 32],
    lock_id_b: [u8; 32],
    timelock_a: u64,
    timelock_b: u64,
    hmac_secret: String,
    webhook_url: String,
    collector: WebhookCollector,
    chain: Arc<RwLock<MockChainState>>,
    driver: ProcessAhbDriver,
    handle: AhbClusterHandle,
    http: reqwest::Client,
}

async fn bootstrap_deal_to_awaiting_verifier(
    deal_id: &str,
    watcher_poll_ms: u64,
    ack_grace_ms: u64,
) -> TestDealSetup {
    let initial_ts = 1_760_000_000u64;
    let timelock_a = initial_ts + 300;
    let timelock_b = initial_ts + 360;
    let safety_margin_secs = 60u64;
    let hmac_secret = format!("hmac-secret-{deal_id}");

    let (rpc_url, chain) = spawn_mock_evm_rpc(initial_ts).await;
    let (webhook_url, collector) = spawn_webhook_collector(&hmac_secret).await;

    let signer_a = test_signer(11);
    let signer_b = test_signer(22);
    let signer_v = test_signer(33);
    let htlc_contract: Address = "0x5FbDB2315678afecb367f032d93F642f64180aa3"
        .parse()
        .unwrap();

    let amount_a = U256::from(1_000_000_000_000_000_000u128);
    let amount_b = U256::from(500_000_000_000_000_000u128);

    let spec = AhbClusterSpec {
        deal_id: deal_id.to_string(),
        chain_id: 31337,
        rpc_url,
        htlc_contract,
        party_a: signer_a.address(),
        party_b: signer_b.address(),
        verifier: signer_v.address(),
        settlement_mode: SettlementMode::Intercambio,
        expected_token_a: None,
        expected_amount_a: amount_a.to_string(),
        expected_token_b: None,
        expected_amount_b: amount_b.to_string(),
        timelock_a,
        timelock_b,
        safety_margin_secs,
        callback_event_url: Some(webhook_url.clone()),
        callback_hmac_secret: hmac_secret.clone(),
        watcher_poll_ms,
        ack_grace_ms,
    };

    let driver = node_bin_driver();
    let handle = driver.spawn_cluster(&spec).await.unwrap();
    let http = reqwest::Client::builder()
        .tcp_nodelay(true)
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap();

    let preimage_a = Preimage::random(&mut OsRng);
    let preimage_b = Preimage::random(&mut OsRng);
    let hashlock_a = preimage_a.sha256();
    let hashlock_b = preimage_b.sha256();
    let shares_a = split_xss(&preimage_a, 3, &mut OsRng).unwrap();
    let shares_b = split_xss(&preimage_b, 3, &mut OsRng).unwrap();

    // Enviar fragmentos cifrados E2EE a los 3 nodos
    for node in &handle.nodes {
        let idx = node.party_id as usize;
        let pk = decode_hex_fixed::<32>(&node.x25519_pubkey, "x25519_pubkey").unwrap();

        let env_a = encrypt_share_for_node(&shares_a[idx], &pk, deal_id).unwrap();
        let msg_a = canonical_share_auth_message(
            deal_id,
            node.party_id,
            DealLeg::A,
            &hashlock_a,
            &env_a.ephemeral_pubkey,
            &env_a.nonce,
            &env_a.ciphertext,
        );
        let req_a = SubmitShareRequest {
            leg: DealLeg::A,
            hashlock_hex: format_bytes32_hex(&hashlock_a),
            sender_address: signer_a.address().to_checksum(None),
            sender_signature_eip191: sign_eip191_sync(&signer_a, &msg_a).unwrap(),
            e2ee_ephemeral_pubkey: encode_hex_0x(&env_a.ephemeral_pubkey),
            nonce: encode_hex_0x(&env_a.nonce),
            ciphertext: encode_hex_0x(&env_a.ciphertext),
        };
        let resp = http
            .post(format!("{}/node/shares", node.host_url))
            .json(&req_a)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let env_b = encrypt_share_for_node(&shares_b[idx], &pk, deal_id).unwrap();
        let msg_b = canonical_share_auth_message(
            deal_id,
            node.party_id,
            DealLeg::B,
            &hashlock_b,
            &env_b.ephemeral_pubkey,
            &env_b.nonce,
            &env_b.ciphertext,
        );
        let req_b = SubmitShareRequest {
            leg: DealLeg::B,
            hashlock_hex: format_bytes32_hex(&hashlock_b),
            sender_address: signer_b.address().to_checksum(None),
            sender_signature_eip191: sign_eip191_sync(&signer_b, &msg_b).unwrap(),
            e2ee_ephemeral_pubkey: encode_hex_0x(&env_b.ephemeral_pubkey),
            nonce: encode_hex_0x(&env_b.nonce),
            ciphertext: encode_hex_0x(&env_b.ciphertext),
        };
        let resp = http
            .post(format!("{}/node/shares", node.host_url))
            .json(&req_b)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    // Esperar MPC de SHA-256 real -> MPC_VERIFIED en los 3 nodos
    wait_all_state(&http, &handle, NodeState::MpcVerified, Duration::from_secs(120)).await;

    // Registrar ambos HTLCs en la cadena simulada
    let lock_id_a = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: 31337,
        contract: htlc_contract,
        sender: signer_a.address(),
        recipient: signer_b.address(),
        token: Address::ZERO,
        amount: amount_a,
        hashlock: hashlock_a,
        timelock: timelock_a,
        salt: [0x01; 32],
    });
    let lock_id_b = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: 31337,
        contract: htlc_contract,
        sender: signer_b.address(),
        recipient: signer_a.address(),
        token: Address::ZERO,
        amount: amount_b,
        hashlock: hashlock_b,
        timelock: timelock_b,
        salt: [0x02; 32],
    });

    {
        let mut g = chain.write().await;
        g.locks.insert(
            lock_id_a,
            ICambalacheHTLC::Lock {
                sender: signer_a.address(),
                recipient: signer_b.address(),
                token: Address::ZERO,
                amount: amount_a,
                hashlock: FixedBytes::from(hashlock_a),
                timelock: timelock_a,
                status: ICambalacheHTLC::LockStatus::LOCKED,
            },
        );
        g.locks.insert(
            lock_id_b,
            ICambalacheHTLC::Lock {
                sender: signer_b.address(),
                recipient: signer_a.address(),
                token: Address::ZERO,
                amount: amount_b,
                hashlock: FixedBytes::from(hashlock_b),
                timelock: timelock_b,
                status: ICambalacheHTLC::LockStatus::LOCKED,
            },
        );
    }

    let reg = RegisterHtlcsRequest {
        lock_id_a: format_bytes32_hex(&lock_id_a),
        lock_id_b: format_bytes32_hex(&lock_id_b),
    };
    for node in &handle.nodes {
        let resp = http
            .post(format!("{}/node/htlcs/register", node.host_url))
            .json(&reg)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    wait_all_state(
        &http,
        &handle,
        NodeState::AwaitingVerifier,
        Duration::from_secs(5),
    )
    .await;

    TestDealSetup {
        deal_id: deal_id.to_string(),
        htlc_contract,
        signer_a,
        signer_b,
        signer_v,
        preimage_a,
        preimage_b,
        hashlock_a,
        hashlock_b,
        lock_id_a,
        lock_id_b,
        timelock_a,
        timelock_b,
        hmac_secret,
        webhook_url,
        collector,
        chain,
        driver,
        handle,
        http,
    }
}

async fn wait_all_state(
    http: &reqwest::Client,
    handle: &AhbClusterHandle,
    expected: NodeState,
    timeout: Duration,
) {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let mut all_ok = true;
        let mut observed = Vec::new();
        for node in &handle.nodes {
            if let Ok(resp) = http.get(format!("{}/node/info", node.host_url)).send().await {
                if let Ok(info) = resp.json::<NodeInfoResponse>().await {
                    if info.state != expected {
                        all_ok = false;
                    }
                    observed.push((info.party_id, info.state));
                    continue;
                }
            }
            all_ok = false;
        }
        if all_ok && observed.len() == handle.nodes.len() {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "tiempo agotado esperando estado {expected:?}; observado={observed:?}"
        );
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
}

#[tokio::test]
async fn full_approve_lifecycle_mpc_consensus_release_claim_and_delete_self() {
    let ctx = bootstrap_deal_to_awaiting_verifier("test-approve-full", 120, 200).await;

    // Antes de RELEASED, /node/release debe rechazarse con 403
    let pre_msg = canonical_release_auth_message(&ctx.deal_id, 0);
    let pre_sig = sign_eip191_sync(&ctx.signer_a, &pre_msg).unwrap();
    let pre_resp = ctx
        .http
        .get(format!("{}/node/release", ctx.handle.nodes[0].host_url))
        .header("x-cambalache-address", ctx.signer_a.address().to_checksum(None))
        .header("x-cambalache-signature", pre_sig)
        .send()
        .await
        .unwrap();
    assert_eq!(pre_resp.status(), StatusCode::FORBIDDEN);

    // Verificador firma veredicto binario aprobado (1)
    let commitment = compute_deal_commitment(
        &ctx.deal_id,
        &ctx.hashlock_a,
        &ctx.hashlock_b,
        ctx.signer_a.address(),
        ctx.signer_b.address(),
        ctx.signer_v.address(),
    );
    let verdict_approve = sign_verdict_sync(
        &ctx.signer_v,
        31337,
        ctx.htlc_contract,
        commitment,
        ctx.hashlock_a,
        ctx.hashlock_b,
        1,
        1_760_000_000,
        1_760_000_250,
    )
    .unwrap();

    for node in &ctx.handle.nodes {
        let resp = ctx
            .http
            .post(format!("{}/node/verdict", node.host_url))
            .json(&verdict_approve)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    // Consenso unánime 3/3 -> RELEASED
    wait_all_state(&ctx.http, &ctx.handle, NodeState::Released, Duration::from_secs(5)).await;

    // Inmutabilidad del primer veredicto (AHB-VERIF-001): un veredicto contradictorio (decision=2) -> 409
    let verdict_conflict = sign_verdict_sync(
        &ctx.signer_v,
        31337,
        ctx.htlc_contract,
        commitment,
        ctx.hashlock_a,
        ctx.hashlock_b,
        2,
        1_760_000_000,
        1_760_000_250,
    )
    .unwrap();
    let conflict_resp = ctx
        .http
        .post(format!("{}/node/verdict", ctx.handle.nodes[0].host_url))
        .json(&verdict_conflict)
        .send()
        .await
        .unwrap();
    assert_eq!(conflict_resp.status(), StatusCode::CONFLICT);

    // El Verificador NO puede leer /node/release (solo Parte A o Parte B) -> 403
    let v_msg = canonical_release_auth_message(&ctx.deal_id, 0);
    let v_sig = sign_eip191_sync(&ctx.signer_v, &v_msg).unwrap();
    let v_resp = ctx
        .http
        .get(format!("{}/node/release", ctx.handle.nodes[0].host_url))
        .header("x-cambalache-address", ctx.signer_v.address().to_checksum(None))
        .header("x-cambalache-signature", v_sig)
        .send()
        .await
        .unwrap();
    assert_eq!(v_resp.status(), StatusCode::FORBIDDEN);

    // Liberación simultánea de ambos fragmentos X_A y X_B desde los 3 nodos
    let mut rel_a = Vec::new();
    let mut rel_b = Vec::new();
    for node in &ctx.handle.nodes {
        let msg = canonical_release_auth_message(&ctx.deal_id, node.party_id);
        let sig = sign_eip191_sync(&ctx.signer_b, &msg).unwrap();
        let resp = ctx
            .http
            .get(format!("{}/node/release", node.host_url))
            .header("x-cambalache-address", ctx.signer_b.address().to_checksum(None))
            .header("x-cambalache-signature", sig)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body: ReleaseResponse = resp.json().await.unwrap();
        assert_eq!(body.state, NodeState::Released);
        rel_a.push(
            XssShare::new(
                body.party_id,
                body.total_parties,
                decode_hex_fixed::<32>(&body.share_a_hex, "share_a_hex").unwrap(),
            )
            .unwrap(),
        );
        rel_b.push(
            XssShare::new(
                body.party_id,
                body.total_parties,
                decode_hex_fixed::<32>(&body.share_b_hex, "share_b_hex").unwrap(),
            )
            .unwrap(),
        );
    }

    let rec_a = reconstruct_xss(&rel_a).unwrap();
    let rec_b = reconstruct_xss(&rel_b).unwrap();
    assert_eq!(rec_a, ctx.preimage_a);
    assert_eq!(rec_b, ctx.preimage_b);

    // Simular claim on-chain de ambos HTLCs -> disparo automático de delete(self)
    {
        let mut g = ctx.chain.write().await;
        g.locks.get_mut(&ctx.lock_id_a).unwrap().status = ICambalacheHTLC::LockStatus::CLAIMED;
        g.locks.get_mut(&ctx.lock_id_b).unwrap().status = ICambalacheHTLC::LockStatus::CLAIMED;
    }

    let report = ctx
        .driver
        .wait_and_cleanup(&ctx.handle, Some(&ctx.webhook_url), Duration::from_secs(6))
        .await
        .unwrap();
    assert_eq!(report.clean_exit_count, 3);
    assert_eq!(report.forced_kill_count, 0);

    // Verificar webhooks firmados HMAC-SHA256
    assert_eq!(*ctx.collector.invalid_hmac_count.lock().await, 0);
    let events = ctx.collector.events.lock().await;
    assert_eq!(
        events.iter().filter(|e| e.event == WebhookEventKind::MpcVerified).count(),
        3
    );
    assert_eq!(
        events.iter().filter(|e| e.event == WebhookEventKind::Released).count(),
        3
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e.event == WebhookEventKind::AhbNodeSelfDestructing && e.zeroized)
            .count(),
        3
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e.event == WebhookEventKind::AhbClusterDestroyed)
            .count(),
        1
    );
}

#[tokio::test]
async fn reject_verdict_releases_nothing_and_deletes_self_immediately() {
    let ctx = bootstrap_deal_to_awaiting_verifier("test-reject-immediate", 200, 200).await;

    let commitment = compute_deal_commitment(
        &ctx.deal_id,
        &ctx.hashlock_a,
        &ctx.hashlock_b,
        ctx.signer_a.address(),
        ctx.signer_b.address(),
        ctx.signer_v.address(),
    );
    let verdict_reject = sign_verdict_sync(
        &ctx.signer_v,
        31337,
        ctx.htlc_contract,
        commitment,
        ctx.hashlock_a,
        ctx.hashlock_b,
        2,
        1_760_000_000,
        1_760_000_250,
    )
    .unwrap();

    for node in &ctx.handle.nodes {
        let resp = ctx
            .http
            .post(format!("{}/node/verdict", node.host_url))
            .json(&verdict_reject)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(body["state"], "REJECTED");
        assert_eq!(body["deleting_self"], true);
    }

    // Cero liberación de fragmentos (o 403 o conexión ya cerrada por delete(self))
    for node in &ctx.handle.nodes {
        let msg = canonical_release_auth_message(&ctx.deal_id, node.party_id);
        let sig = sign_eip191_sync(&ctx.signer_a, &msg).unwrap();
        if let Ok(resp) = ctx
            .http
            .get(format!("{}/node/release", node.host_url))
            .header("x-cambalache-address", ctx.signer_a.address().to_checksum(None))
            .header("x-cambalache-signature", sig)
            .send()
            .await
        {
            assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        }
    }

    let report = ctx
        .driver
        .wait_and_cleanup(&ctx.handle, Some(&ctx.webhook_url), Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(report.clean_exit_count, 3);
    assert_eq!(report.forced_kill_count, 0);

    let events = ctx.collector.events.lock().await;
    assert_eq!(
        events.iter().filter(|e| e.event == WebhookEventKind::Rejected).count(),
        3
    );
    assert_eq!(
        events.iter().filter(|e| e.event == WebhookEventKind::Released).count(),
        0
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e.event == WebhookEventKind::AhbNodeSelfDestructing && e.zeroized)
            .count(),
        3
    );
}

#[tokio::test]
async fn unauthorized_verifier_gets_403_and_non_binary_decision_gets_400() {
    let ctx = bootstrap_deal_to_awaiting_verifier("test-authz-binary", 500, 200).await;

    let attacker = test_signer(99);
    let commitment = compute_deal_commitment(
        &ctx.deal_id,
        &ctx.hashlock_a,
        &ctx.hashlock_b,
        ctx.signer_a.address(),
        ctx.signer_b.address(),
        ctx.signer_v.address(),
    );

    // 1. Wallet no autorizada como Verificador -> 403 Forbidden
    let forged = sign_verdict_sync(
        &attacker,
        31337,
        ctx.htlc_contract,
        commitment,
        ctx.hashlock_a,
        ctx.hashlock_b,
        1,
        1_760_000_000,
        1_760_000_250,
    )
    .unwrap();
    for node in &ctx.handle.nodes {
        let resp = ctx
            .http
            .post(format!("{}/node/verdict", node.host_url))
            .json(&forged)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
    }

    // 2. Decisión no binaria (decision = 3) -> 400 Bad Request (AHB-VERIF-001)
    let non_binary = sign_verdict_sync(
        &ctx.signer_v,
        31337,
        ctx.htlc_contract,
        commitment,
        ctx.hashlock_a,
        ctx.hashlock_b,
        3,
        1_760_000_000,
        1_760_000_250,
    )
    .unwrap();
    for node in &ctx.handle.nodes {
        let resp = ctx
            .http
            .post(format!("{}/node/verdict", node.host_url))
            .json(&non_binary)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
    }

    // Todos los nodos siguen intactos en AWAITING_VERIFIER
    wait_all_state(
        &ctx.http,
        &ctx.handle,
        NodeState::AwaitingVerifier,
        Duration::from_secs(2),
    )
    .await;

    // Limpiar vía POST /node/delete-self autenticado por HMAC
    let body = serde_json::to_vec(&DeleteSelfRequest {
        reason: Some("test_cleanup".to_string()),
    })
    .unwrap();
    let hmac = compute_hmac_hex(&ctx.hmac_secret, &body).unwrap();
    for node in &ctx.handle.nodes {
        let resp = ctx
            .http
            .post(format!("{}/node/delete-self", node.host_url))
            .header("content-type", "application/json")
            .header("x-cambalache-hmac", &hmac)
            .body(body.clone())
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }
    let report = ctx
        .driver
        .wait_and_cleanup(&ctx.handle, Some(&ctx.webhook_url), Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(report.clean_exit_count, 3);
}

#[tokio::test]
async fn late_verdict_inside_safety_margin_transitions_to_expired_and_deletes_self() {
    // Polling lento del watcher para validar la comprobación síncrona exacta en POST /node/verdict
    let ctx = bootstrap_deal_to_awaiting_verifier("test-late-verdict", 60_000, 200).await;

    // Avanzar block_timestamp a min(T_A, T_B) - 30s (< SAFETY_MARGIN_SECS = 60s)
    {
        let mut g = ctx.chain.write().await;
        g.block_timestamp = ctx.timelock_a.min(ctx.timelock_b) - 30;
    }

    let commitment = compute_deal_commitment(
        &ctx.deal_id,
        &ctx.hashlock_a,
        &ctx.hashlock_b,
        ctx.signer_a.address(),
        ctx.signer_b.address(),
        ctx.signer_v.address(),
    );
    let late_approve = sign_verdict_sync(
        &ctx.signer_v,
        31337,
        ctx.htlc_contract,
        commitment,
        ctx.hashlock_a,
        ctx.hashlock_b,
        1,
        1_760_000_000,
        ctx.timelock_b,
    )
    .unwrap();

    for node in &ctx.handle.nodes {
        let resp = ctx
            .http
            .post(format!("{}/node/verdict", node.host_url))
            .json(&late_approve)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CONFLICT);
        let body: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "EXPIRED");
        assert_eq!(body["state"], "EXPIRED");
    }

    let report = ctx
        .driver
        .wait_and_cleanup(&ctx.handle, Some(&ctx.webhook_url), Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(report.clean_exit_count, 3);
    assert_eq!(report.forced_kill_count, 0);

    let events = ctx.collector.events.lock().await;
    assert_eq!(
        events.iter().filter(|e| e.event == WebhookEventKind::Expired).count(),
        3
    );
    assert_eq!(
        events.iter().filter(|e| e.event == WebhookEventKind::Released).count(),
        0
    );
}

#[tokio::test]
async fn ahb_del_001_never_destroys_while_only_one_htlc_is_claimed() {
    let ctx = bootstrap_deal_to_awaiting_verifier("test-del-001-invariant", 120, 200).await;

    let commitment = compute_deal_commitment(
        &ctx.deal_id,
        &ctx.hashlock_a,
        &ctx.hashlock_b,
        ctx.signer_a.address(),
        ctx.signer_b.address(),
        ctx.signer_v.address(),
    );
    let approve = sign_verdict_sync(
        &ctx.signer_v,
        31337,
        ctx.htlc_contract,
        commitment,
        ctx.hashlock_a,
        ctx.hashlock_b,
        1,
        1_760_000_000,
        1_760_000_250,
    )
    .unwrap();

    for node in &ctx.handle.nodes {
        let resp = ctx
            .http
            .post(format!("{}/node/verdict", node.host_url))
            .json(&approve)
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }
    wait_all_state(&ctx.http, &ctx.handle, NodeState::Released, Duration::from_secs(5)).await;

    // Solo HTLC_A pasa a CLAIMED; HTLC_B sigue LOCKED
    {
        let mut g = ctx.chain.write().await;
        g.locks.get_mut(&ctx.lock_id_a).unwrap().status = ICambalacheHTLC::LockStatus::CLAIMED;
    }

    // Esperar > 5 ciclos del vigilante RPC: los nodos JAMÁS deben autodestruirse todavía (AHB-DEL-001)
    tokio::time::sleep(Duration::from_millis(750)).await;

    for node in &ctx.handle.nodes {
        let info: NodeInfoResponse = ctx
            .http
            .get(format!("{}/node/info", node.host_url))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(info.state, NodeState::Released);

        // Los fragmentos deben seguir disponibles para que la 2.ª parte pueda reclamar
        let msg = canonical_release_auth_message(&ctx.deal_id, node.party_id);
        let sig = sign_eip191_sync(&ctx.signer_a, &msg).unwrap();
        let rel = ctx
            .http
            .get(format!("{}/node/release", node.host_url))
            .header("x-cambalache-address", ctx.signer_a.address().to_checksum(None))
            .header("x-cambalache-signature", sig)
            .send()
            .await
            .unwrap();
        assert_eq!(rel.status(), StatusCode::OK);
    }

    // Incluso una petición manual /node/delete-self en RELEASED con 1 solo HTLC reclamado se bloquea (409)
    let del_body = serde_json::to_vec(&DeleteSelfRequest::default()).unwrap();
    let del_hmac = compute_hmac_hex(&ctx.hmac_secret, &del_body).unwrap();
    let blocked = ctx
        .http
        .post(format!("{}/node/delete-self", ctx.handle.nodes[0].host_url))
        .header("content-type", "application/json")
        .header("x-cambalache-hmac", del_hmac)
        .body(del_body)
        .send()
        .await
        .unwrap();
    assert_eq!(blocked.status(), StatusCode::CONFLICT);

    // Ahora el 2.º HTLC pasa a CLAIMED -> los 3 nodos se autodestruyen limpiamente
    {
        let mut g = ctx.chain.write().await;
        g.locks.get_mut(&ctx.lock_id_b).unwrap().status = ICambalacheHTLC::LockStatus::CLAIMED;
    }

    let report = ctx
        .driver
        .wait_and_cleanup(&ctx.handle, Some(&ctx.webhook_url), Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(report.clean_exit_count, 3);
    assert_eq!(report.forced_kill_count, 0);
}

#[tokio::test]
async fn corrupted_share_bit_aborts_mpc_and_deletes_self() {
    let deal_id = "test-corrupted-share-bit";
    let hmac_secret = "hmac-secret-corrupt".to_string();
    let (rpc_url, _chain) = spawn_mock_evm_rpc(1_760_000_000).await;
    let (webhook_url, collector) = spawn_webhook_collector(&hmac_secret).await;

    let signer_a = test_signer(41);
    let signer_b = test_signer(42);
    let signer_v = test_signer(43);
    let htlc_contract: Address = "0x5FbDB2315678afecb367f032d93F642f64180aa3"
        .parse()
        .unwrap();

    let spec = AhbClusterSpec {
        deal_id: deal_id.to_string(),
        chain_id: 31337,
        rpc_url,
        htlc_contract,
        party_a: signer_a.address(),
        party_b: signer_b.address(),
        verifier: signer_v.address(),
        settlement_mode: SettlementMode::Intercambio,
        expected_token_a: None,
        expected_amount_a: "1000".to_string(),
        expected_token_b: None,
        expected_amount_b: "1000".to_string(),
        timelock_a: 1_760_000_300,
        timelock_b: 1_760_000_300,
        safety_margin_secs: 60,
        callback_event_url: Some(webhook_url.clone()),
        callback_hmac_secret: hmac_secret,
        watcher_poll_ms: 200,
        ack_grace_ms: 200,
    };

    let driver = node_bin_driver();
    let handle = driver.spawn_cluster(&spec).await.unwrap();
    let http = reqwest::Client::builder()
        .tcp_nodelay(true)
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap();

    let preimage_a = Preimage::random(&mut OsRng);
    let preimage_b = Preimage::random(&mut OsRng);
    let hashlock_a = preimage_a.sha256();
    let hashlock_b = preimage_b.sha256();

    let mut shares_a = split_xss(&preimage_a, 3, &mut OsRng).unwrap();
    let shares_b = split_xss(&preimage_b, 3, &mut OsRng).unwrap();

    // Alterar exactamente 1 bit en el fragmento del nodo 1 para la pierna A
    shares_a[1].flip_bit(17).unwrap();

    for node in &handle.nodes {
        let idx = node.party_id as usize;
        let pk = decode_hex_fixed::<32>(&node.x25519_pubkey, "x25519_pubkey").unwrap();

        let env_a = encrypt_share_for_node(&shares_a[idx], &pk, deal_id).unwrap();
        let msg_a = canonical_share_auth_message(
            deal_id,
            node.party_id,
            DealLeg::A,
            &hashlock_a,
            &env_a.ephemeral_pubkey,
            &env_a.nonce,
            &env_a.ciphertext,
        );
        let req_a = SubmitShareRequest {
            leg: DealLeg::A,
            hashlock_hex: format_bytes32_hex(&hashlock_a),
            sender_address: signer_a.address().to_checksum(None),
            sender_signature_eip191: sign_eip191_sync(&signer_a, &msg_a).unwrap(),
            e2ee_ephemeral_pubkey: encode_hex_0x(&env_a.ephemeral_pubkey),
            nonce: encode_hex_0x(&env_a.nonce),
            ciphertext: encode_hex_0x(&env_a.ciphertext),
        };
        assert_eq!(
            http.post(format!("{}/node/shares", node.host_url))
                .json(&req_a)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );

        let env_b = encrypt_share_for_node(&shares_b[idx], &pk, deal_id).unwrap();
        let msg_b = canonical_share_auth_message(
            deal_id,
            node.party_id,
            DealLeg::B,
            &hashlock_b,
            &env_b.ephemeral_pubkey,
            &env_b.nonce,
            &env_b.ciphertext,
        );
        let req_b = SubmitShareRequest {
            leg: DealLeg::B,
            hashlock_hex: format_bytes32_hex(&hashlock_b),
            sender_address: signer_b.address().to_checksum(None),
            sender_signature_eip191: sign_eip191_sync(&signer_b, &msg_b).unwrap(),
            e2ee_ephemeral_pubkey: encode_hex_0x(&env_b.ephemeral_pubkey),
            nonce: encode_hex_0x(&env_b.nonce),
            ciphertext: encode_hex_0x(&env_b.ciphertext),
        };
        assert_eq!(
            http.post(format!("{}/node/shares", node.host_url))
                .json(&req_b)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
    }

    // Los 3 nodos detectan fallo en MPC de SHA-256 -> ABORTED -> delete(self) inmediato
    let report = driver
        .wait_and_cleanup(&handle, Some(&webhook_url), Duration::from_secs(30))
        .await
        .unwrap();
    assert_eq!(report.clean_exit_count, 3);
    assert_eq!(report.forced_kill_count, 0);

    let events = collector.events.lock().await;
    assert_eq!(
        events.iter().filter(|e| e.event == WebhookEventKind::Aborted).count(),
        3
    );
    assert_eq!(
        events.iter().filter(|e| e.event == WebhookEventKind::MpcVerified).count(),
        0
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e.event == WebhookEventKind::AhbNodeSelfDestructing && e.zeroized)
            .count(),
        3
    );
}

#[tokio::test]
async fn ahb_del_001_both_signed_acks_trigger_delete_self_after_grace() {
    let ctx = bootstrap_deal_to_awaiting_verifier("test-del-001-acks", 100, 200).await;

    let commitment = compute_deal_commitment(
        &ctx.deal_id,
        &ctx.hashlock_a,
        &ctx.hashlock_b,
        ctx.signer_a.address(),
        ctx.signer_b.address(),
        ctx.signer_v.address(),
    );
    let approve = sign_verdict_sync(
        &ctx.signer_v,
        31337,
        ctx.htlc_contract,
        commitment,
        ctx.hashlock_a,
        ctx.hashlock_b,
        1,
        1_760_000_000,
        1_760_000_250,
    )
    .unwrap();
    for node in &ctx.handle.nodes {
        assert_eq!(
            ctx.http
                .post(format!("{}/node/verdict", node.host_url))
                .json(&approve)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
    }
    wait_all_state(&ctx.http, &ctx.handle, NodeState::Released, Duration::from_secs(5)).await;

    // Solo ack_a -> los nodos NO deben destruirse todavía
    for node in &ctx.handle.nodes {
        let msg = canonical_ack_auth_message(&ctx.deal_id, node.party_id);
        let req = AckReceivedRequest {
            sender_address: ctx.signer_a.address().to_checksum(None),
            signature_eip191: sign_eip191_sync(&ctx.signer_a, &msg).unwrap(),
        };
        assert_eq!(
            ctx.http
                .post(format!("{}/node/ack-received", node.host_url))
                .json(&req)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
    }
    tokio::time::sleep(Duration::from_millis(450)).await;
    wait_all_state(&ctx.http, &ctx.handle, NodeState::Released, Duration::from_secs(2)).await;

    // Ahora ack_b -> tras ack_grace_ms (200 ms) se dispara delete(self) limpio en los 3 nodos
    for node in &ctx.handle.nodes {
        let msg = canonical_ack_auth_message(&ctx.deal_id, node.party_id);
        let req = AckReceivedRequest {
            sender_address: ctx.signer_b.address().to_checksum(None),
            signature_eip191: sign_eip191_sync(&ctx.signer_b, &msg).unwrap(),
        };
        assert_eq!(
            ctx.http
                .post(format!("{}/node/ack-received", node.host_url))
                .json(&req)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
    }

    let report = ctx
        .driver
        .wait_and_cleanup(&ctx.handle, Some(&ctx.webhook_url), Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(report.clean_exit_count, 3);
    assert_eq!(report.forced_kill_count, 0);
}

#[tokio::test]
async fn ahb_del_001_timelock_expiration_after_release_triggers_delete_self() {
    let ctx = bootstrap_deal_to_awaiting_verifier("test-del-001-timelock", 100, 200).await;

    let commitment = compute_deal_commitment(
        &ctx.deal_id,
        &ctx.hashlock_a,
        &ctx.hashlock_b,
        ctx.signer_a.address(),
        ctx.signer_b.address(),
        ctx.signer_v.address(),
    );
    let approve = sign_verdict_sync(
        &ctx.signer_v,
        31337,
        ctx.htlc_contract,
        commitment,
        ctx.hashlock_a,
        ctx.hashlock_b,
        1,
        1_760_000_000,
        1_760_000_250,
    )
    .unwrap();
    for node in &ctx.handle.nodes {
        assert_eq!(
            ctx.http
                .post(format!("{}/node/verdict", node.host_url))
                .json(&approve)
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
    }
    wait_all_state(&ctx.http, &ctx.handle, NodeState::Released, Duration::from_secs(5)).await;

    // Avanzar reloj on-chain hasta max(T_A, T_B) sin reclamar -> condición 3 de AHB-DEL-001
    {
        let mut g = ctx.chain.write().await;
        g.block_timestamp = ctx.timelock_a.max(ctx.timelock_b);
    }

    let report = ctx
        .driver
        .wait_and_cleanup(&ctx.handle, Some(&ctx.webhook_url), Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(report.clean_exit_count, 3);
    assert_eq!(report.forced_kill_count, 0);
}

