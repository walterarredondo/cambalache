#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use alloy::primitives::{Address, FixedBytes, U256};
use alloy::signers::local::PrivateKeySigner;
use alloy::signers::SignerSync;
use alloy::sol_types::SolCall;
use cambalache_ahb::{
    canonical_share_auth_message, compute_deal_commitment, decode_hex_fixed, encode_hex_0x,
    encrypt_share_for_node, sign_eip191_sync, sign_verdict_sync, DealLeg as AhbDealLeg,
    ProcessAhbDriver,
};
use cambalache_htlc::{
    compute_evm_lock_id, format_bytes32_hex, parse_bytes32_hex, parse_evm_address, sha256_preimage,
    EvmHtlcAdapter, EvmLockIdParams, ICambalacheHTLC,
};
use cambalache_mpc::{reconstruct_xss, split_xss, Preimage, XssShare};
use cambalache_server::{
    build_router, build_siwe_message, discover_ahb_node_binary, AhbDriverKind, AppState,
    AuthNonceResponse, AuthenticatedUser, Database, DealRecord, DealReleaseResponse, DealState,
    HealthResponse, RetentionMode, ServerConfig, ServerPublicConfig, SupportedTokenConfig,
    ANVIL_CHAIN_ID,
};
use chrono::{Duration as ChronoDuration, Utc};
use clap::Parser;
use rand_core::OsRng;
use rusqlite::Connection;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, RwLock};
use zeroize::Zeroize;

#[derive(Debug, Parser)]
#[command(
    name = "server-demo",
    about = "Demostración manual reproducible de cambalache-server + clúster AHB de 3 procesos + purga SQLite"
)]
struct Cli {
    /// Política de retención al destruirse el AHB (`ephemeral` | `minimal`).
    #[arg(long, default_value = "ephemeral")]
    retention_mode: String,
}

struct MockChainState {
    chain_id: u64,
    block_timestamp: u64,
    locks: HashMap<[u8; 32], ICambalacheHTLC::Lock>,
}

async fn spawn_mock_evm_rpc(initial_ts: u64) -> (String, Arc<RwLock<MockChainState>>) {
    let state = Arc::new(RwLock::new(MockChainState {
        chain_id: ANVIL_CHAIN_ID,
        block_timestamp: initial_ts,
        locks: HashMap::new(),
    }));
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock rpc");
    let addr = listener.local_addr().expect("local addr");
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
                let val: serde_json::Value =
                    serde_json::from_str(body).unwrap_or(serde_json::Value::Null);
                let id = val.get("id").cloned().unwrap_or(json!(1));
                let method = val.get("method").and_then(|m| m.as_str()).unwrap_or("");

                let resp_body = {
                    let guard = st.read().await;
                    match method {
                        "eth_chainId" => json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": format!("0x{:x}", guard.chain_id)
                        }),
                        "eth_getCode" => json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "result": "0x60806040"
                        }),
                        "eth_call" => {
                            let data_hex = val
                                .get("params")
                                .and_then(|p| p.get(0))
                                .and_then(|obj| obj.get("data").or_else(|| obj.get("input")))
                                .and_then(|d| d.as_str())
                                .unwrap_or("");
                            let raw =
                                hex::decode(data_hex.trim_start_matches("0x")).unwrap_or_default();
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
                            json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "result": encoded
                            })
                        }
                        "eth_getBlockByNumber" => json!({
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
                        _ => json!({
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

fn demo_signer(seed: u8) -> PrivateKeySigner {
    let mut key = [0u8; 32];
    key[31] = seed;
    PrivateKeySigner::from_bytes(&FixedBytes::from(key)).expect("signer válido")
}

fn build_cookie_client() -> reqwest::Client {
    reqwest::Client::builder()
        .cookie_store(true)
        .timeout(Duration::from_secs(20))
        .build()
        .expect("reqwest client")
}

async fn login_siwe(
    client: &reqwest::Client,
    base_url: &str,
    signer: &PrivateKeySigner,
    alias: &str,
) -> Result<AuthenticatedUser, String> {
    let nonce_resp: AuthNonceResponse = client
        .post(format!("{base_url}/api/v1/auth/nonce"))
        .json(&json!({}))
        .send()
        .await
        .map_err(|e| format!("nonce error: {e}"))?
        .error_for_status()
        .map_err(|e| format!("nonce status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("nonce json: {e}"))?;

    let now = Utc::now();
    let siwe_msg = build_siwe_message(
        &nonce_resp.domain,
        signer.address(),
        &nonce_resp.statement,
        &nonce_resp.uri,
        nonce_resp.chain_id,
        &nonce_resp.nonce,
        now,
        now + ChronoDuration::minutes(5),
    );
    let sig = signer
        .sign_message_sync(siwe_msg.as_bytes())
        .map_err(|e| format!("sign siwe: {e}"))?;
    let sig_hex = format!("0x{}", hex::encode(sig.as_bytes()));

    let verify_resp = client
        .post(format!("{base_url}/api/v1/auth/verify"))
        .json(&json!({ "message": siwe_msg, "signature": sig_hex }))
        .send()
        .await
        .map_err(|e| format!("verify error: {e}"))?;
    if !verify_resp.status().is_success() {
        return Err(format!("verify falló con HTTP {}", verify_resp.status()));
    }

    let updated: AuthenticatedUser = client
        .patch(format!("{base_url}/api/v1/auth/profile"))
        .json(&json!({ "displayName": alias }))
        .send()
        .await
        .map_err(|e| format!("profile error: {e}"))?
        .error_for_status()
        .map_err(|e| format!("profile status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("profile json: {e}"))?;

    Ok(updated)
}

#[allow(clippy::too_many_arguments)]
async fn submit_leg_shares(
    client: &reqwest::Client,
    base_url: &str,
    deal: &DealRecord,
    leg: AhbDealLeg,
    sender_signer: &PrivateKeySigner,
    preimage: &Preimage,
    hashlock: &[u8; 32],
    tracked_secrets_hex: &mut Vec<String>,
) -> Result<DealRecord, String> {
    let shares = split_xss(preimage, 3, &mut OsRng).map_err(|e| format!("split_xss: {e}"))?;
    let mut latest = deal.clone();

    for (party_id, share) in shares.iter().enumerate() {
        // Registrar hex de fragmentos únicamente en RAM local del demo para auditar 0 coincidencias en SQLite
        tracked_secrets_hex.push(hex::encode(share.as_bytes()));

        let node = deal
            .nodes
            .iter()
            .find(|n| n.party_id as usize == party_id)
            .ok_or_else(|| format!("falta nodo AHB {party_id}"))?;
        let node_pk = decode_hex_fixed::<32>(&node.x25519_pubkey, "x25519_pubkey")
            .map_err(|e| format!("x25519 pk: {e}"))?;
        let env = encrypt_share_for_node(share, &node_pk, &deal.id)
            .map_err(|e| format!("encrypt E2EE: {e}"))?;
        tracked_secrets_hex.push(hex::encode(&env.ciphertext));

        let auth_msg = canonical_share_auth_message(
            &deal.id,
            party_id as u8,
            leg,
            hashlock,
            &env.ephemeral_pubkey,
            &env.nonce,
            &env.ciphertext,
        );
        let sig = sign_eip191_sync(sender_signer, &auth_msg).map_err(|e| format!("eip191: {e}"))?;

        let resp = client
            .post(format!(
                "{base_url}/api/v1/deals/{}/ahb/node/{party_id}/shares",
                deal.id
            ))
            .json(&json!({
                "leg": leg.as_str(),
                "hashlockHex": format_bytes32_hex(hashlock),
                "senderAddress": sender_signer.address().to_checksum(None),
                "senderSignatureEip191": sig,
                "e2eeEphemeralPubkey": encode_hex_0x(&env.ephemeral_pubkey),
                "nonce": encode_hex_0x(&env.nonce),
                "ciphertext": encode_hex_0x(&env.ciphertext),
            }))
            .send()
            .await
            .map_err(|e| format!("proxy share error: {e}"))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            return Err(format!("proxy share rechazado ({status}): {text}"));
        }
        latest = resp.json().await.map_err(|e| format!("share json: {e}"))?;
    }

    Ok(latest)
}

async fn wait_for_state(
    client: &reqwest::Client,
    base_url: &str,
    deal_id: &str,
    target: DealState,
    timeout: Duration,
) -> Result<DealRecord, String> {
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        let resp = client
            .get(format!("{base_url}/api/v1/deals/{deal_id}"))
            .send()
            .await
            .map_err(|e| format!("get deal error: {e}"))?;
        if resp.status().is_success() {
            let deal: DealRecord = resp.json().await.map_err(|e| format!("deal json: {e}"))?;
            if deal.state == target {
                return Ok(deal);
            }
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    Err(format!(
        "tiempo agotado esperando estado {:?} para {deal_id}",
        target
    ))
}

fn spawn_sse_recorder(
    client: reqwest::Client,
    url: String,
) -> (Arc<Mutex<Vec<String>>>, tokio::task::JoinHandle<()>) {
    let events = Arc::new(Mutex::new(Vec::<String>::new()));
    let events_bg = Arc::clone(&events);

    let handle = tokio::spawn(async move {
        let Ok(mut resp) = client.get(&url).send().await else {
            return;
        };
        let mut buffer = String::new();
        while let Ok(Some(chunk)) = resp.chunk().await {
            buffer.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buffer.find('\n') {
                let line = buffer[..pos].trim_end_matches('\r').to_string();
                buffer.drain(..=pos);
                if let Some(ev_name) = line.strip_prefix("event:") {
                    let name = ev_name.trim().to_string();
                    if !name.is_empty() {
                        events_bg.lock().await.push(name);
                    }
                }
            }
        }
    });

    (events, handle)
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let retention_mode = match RetentionMode::parse(&cli.retention_mode) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("argumento inválido: {e}");
            return ExitCode::from(2);
        }
    };

    let Some(node_bin) = discover_ahb_node_binary() else {
        eprintln!(
            "No se encontró el binario cambalache-ahb-node. Compila primero el workspace (cargo build -p cambalache-ahb-node) o define CAMBALACHE_AHB_NODE_BIN."
        );
        return ExitCode::from(2);
    };

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(1_760_000_000);
    let (rpc_url, chain_state) = spawn_mock_evm_rpc(now_ts).await;

    let htlc_contract =
        parse_evm_address("0x5FbDB2315678afecb367f032d93F642f64180aa3").expect("htlc addr");

    let db_filename = format!("cambalache-demo-{}.db", std::process::id());
    let db_path = std::env::temp_dir().join(&db_filename);
    let db_path_str = db_path.to_string_lossy().to_string();

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind server");
    let server_addr = listener.local_addr().expect("server addr");
    let base_url = format!("http://{server_addr}");

    let config = ServerConfig {
        app_name: "Cambalache Demo Local".to_string(),
        app_origin: base_url.clone(),
        siwe_domain: "localhost".to_string(),
        bind_addr: server_addr.to_string(),
        database_path: db_path_str.clone(),
        retention_mode,
        session_ttl_secs: 3600,
        nonce_ttl_secs: 300,
        allowed_wallets: Vec::new(),
        chain_id: ANVIL_CHAIN_ID,
        chain_name: "Anvil Local".to_string(),
        rpc_url: rpc_url.clone(),
        rpc_public_url: rpc_url.clone(),
        htlc_contract_address: htlc_contract,
        supported_tokens: vec![SupportedTokenConfig::native_eth()],
        wallet_connect_project_id: None,
        explorer_url: None,
        ahb_driver: AhbDriverKind::Process,
        ahb_node_image: "cambalache-ahb-node:lab".to_string(),
        ahb_docker_extra_network: None,
        ahb_docker_rpc_url: None,
        ahb_docker_callback_url: None,
        ahb_docker_reach_by_network: false,
        ahb_callback_base_url: Some(base_url.clone()),
        min_timelock_secs: 120,
        safety_margin_secs: 30,
        guarantee_extra_secs: 120,
        watcher_poll_ms: 120,
        ack_grace_ms: 150,
        dev_wallets_requested: true,
        static_ui_dir: None,
        version: env!("CARGO_PKG_VERSION").to_string(),
    };

    let db = Database::open(&db_path_str).expect("open sqlite");
    let adapter = EvmHtlcAdapter::new(&rpc_url, htlc_contract, ANVIL_CHAIN_ID).expect("htlc adapter");
    let driver = Arc::new(ProcessAhbDriver::new(node_bin).expect("process driver"));
    let state =
        AppState::with_components(config, db, adapter, driver, true).expect("app state");

    let app = build_router(state);
    let server_task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    println!("=== Cambalache Server Demo (LAB-SERVER-SELFHOST-API) ===");
    println!("RETENTION_MODE = {}", retention_mode.as_str());

    let result = run_demo_scenarios(&base_url, &db_path, htlc_contract, chain_state).await;

    server_task.abort();
    let _ = std::fs::remove_file(&db_path);
    let _ = std::fs::remove_file(format!("{db_path_str}-wal"));
    let _ = std::fs::remove_file(format!("{db_path_str}-shm"));

    match result {
        Ok(()) => {
            println!("=== DEMO COMPLETADA EN VERDE ===");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("ERROR en server-demo: {err}");
            ExitCode::from(1)
        }
    }
}

async fn run_demo_scenarios(
    base_url: &str,
    db_path: &std::path::Path,
    htlc_contract: Address,
    chain_state: Arc<RwLock<MockChainState>>,
) -> Result<(), String> {
    let public_client = build_cookie_client();
    let ana_client = build_cookie_client();
    let beto_client = build_cookie_client();
    let carlos_client = build_cookie_client();
    let intruso_client = build_cookie_client();

    let ana_signer = demo_signer(1);
    let beto_signer = demo_signer(2);
    let carlos_signer = demo_signer(3);
    let intruso_signer = demo_signer(4);

    // 1. Verificar /api/v1/health y /api/v1/config
    let health: HealthResponse = public_client
        .get(format!("{base_url}/api/v1/health"))
        .send()
        .await
        .map_err(|e| format!("health: {e}"))?
        .error_for_status()
        .map_err(|e| format!("health status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("health json: {e}"))?;
    println!(
        "[1/6] GET /api/v1/health -> status={} sqlite_ok={} rpc_connected={} contract_verified={} ahb_driver={}",
        health.status, health.sqlite_ok, health.rpc_connected, health.contract_verified, health.ahb_driver
    );

    let cfg: ServerPublicConfig = public_client
        .get(format!("{base_url}/api/v1/config"))
        .send()
        .await
        .map_err(|e| format!("config: {e}"))?
        .error_for_status()
        .map_err(|e| format!("config status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("config json: {e}"))?;
    println!(
        "[2/6] GET /api/v1/config -> appName='{}' chainId={} devWalletsEnabled={} retentionMode={:?}",
        cfg.app_name, cfg.chain_id, cfg.dev_wallets_enabled, cfg.retention_mode
    );

    // 2. Autenticación SIWE para 3 partes + 1 cuarto usuario (RBAC)
    let ana = login_siwe(&ana_client, base_url, &ana_signer, "Ana Compradora").await?;
    let beto = login_siwe(&beto_client, base_url, &beto_signer, "Beto Vendedor").await?;
    let carlos = login_siwe(&carlos_client, base_url, &carlos_signer, "Taller Carlos").await?;
    let _intruso = login_siwe(&intruso_client, base_url, &intruso_signer, "Tercero").await?;
    println!(
        "[3/6] SIWE autenticado: Ana ({}), Beto ({}), Carlos ({})",
        ana.address, beto.address, carlos.address
    );

    let mut tracked_secrets_hex: Vec<String> = Vec::new();

    // 3. Escenario 1: Trato de tipo `bien` (`pago_con_garantia`) -> Aprobado -> Claimed -> delete(self) -> Purga SQLite
    println!("[4/6] Escenario 1: Trato 'bien' (pago_con_garantia) — flujo completo aprobado + purga");
    let deal_bien: DealRecord = ana_client
        .post(format!("{base_url}/api/v1/deals"))
        .json(&json!({
            "kind": "bien",
            "settlementMode": "pago_con_garantia",
            "title": "Bicicleta de ruta revisada por taller",
            "description": "Entrega presencial de bicicleta carbono talla M con factura original",
            "verificationCondition": "El mecánico del taller revisó cuadro, frenos y transmisión y se entregó la bicicleta",
            "partyBAddress": beto.address,
            "verifierAddress": carlos.address,
            "legA": { "token": Address::ZERO.to_checksum(None), "amountWei": "1000000000000000000" },
            "legB": { "token": Address::ZERO.to_checksum(None), "amountWei": "200000000000000000" },
            "timelockDurationSecs": 300,
            "guaranteeExtraSecs": 120
        }))
        .send()
        .await
        .map_err(|e| format!("create bien: {e}"))?
        .error_for_status()
        .map_err(|e| format!("create bien status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("create bien json: {e}"))?;

    // Verificar RBAC 404 para cuarto usuario
    let rbac_status = intruso_client
        .get(format!("{base_url}/api/v1/deals/{}", deal_bien.id))
        .send()
        .await
        .map_err(|e| format!("rbac check: {e}"))?
        .status();
    if rbac_status != reqwest::StatusCode::NOT_FOUND {
        return Err(format!("RBAC falló: esperaba 404, obtuvo {rbac_status}"));
    }

    let (sse_bien, sse_bien_handle) = spawn_sse_recorder(
        beto_client.clone(),
        format!("{base_url}/api/v1/deals/{}/events", deal_bien.id),
    );
    tokio::time::sleep(Duration::from_millis(80)).await;

    let deal_bien: DealRecord = beto_client
        .post(format!("{base_url}/api/v1/deals/{}/accept", deal_bien.id))
        .json(&json!({}))
        .send()
        .await
        .map_err(|e| format!("accept bien: {e}"))?
        .error_for_status()
        .map_err(|e| format!("accept bien status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("accept bien json: {e}"))?;
    println!(
        "  -> Trato {} aceptado: estado={:?}, nodos AHB activos={}",
        deal_bien.id,
        deal_bien.state,
        deal_bien.nodes.len()
    );

    let preimage_a = Preimage::random(&mut OsRng);
    let preimage_b = Preimage::random(&mut OsRng);
    let hashlock_a = sha256_preimage(preimage_a.as_bytes());
    let hashlock_b = sha256_preimage(preimage_b.as_bytes());
    tracked_secrets_hex.push(hex::encode(preimage_a.as_bytes()));
    tracked_secrets_hex.push(hex::encode(preimage_b.as_bytes()));

    let _ = submit_leg_shares(
        &ana_client,
        base_url,
        &deal_bien,
        AhbDealLeg::A,
        &ana_signer,
        &preimage_a,
        &hashlock_a,
        &mut tracked_secrets_hex,
    )
    .await?;
    let _ = submit_leg_shares(
        &ana_client,
        base_url,
        &deal_bien,
        AhbDealLeg::B,
        &ana_signer,
        &preimage_b,
        &hashlock_b,
        &mut tracked_secrets_hex,
    )
    .await?;

    let deal_bien = wait_for_state(
        &ana_client,
        base_url,
        &deal_bien.id,
        DealState::FundingPending,
        Duration::from_secs(20),
    )
    .await?;
    println!(
        "  -> MPC de SHA-256 verificado por los 3 nodos AHB: mpcVerified={} estado={:?}",
        deal_bien.mpc_verified, deal_bien.state
    );

    // Fondear ambos HTLCs en el RPC EVM simulado
    let lock_id_a = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: ANVIL_CHAIN_ID,
        contract: htlc_contract,
        sender: ana_signer.address(),
        recipient: beto_signer.address(),
        token: Address::ZERO,
        amount: U256::from(1_000_000_000_000_000_000u128),
        hashlock: hashlock_a,
        timelock: deal_bien.leg_a.timelock_unix,
        salt: [0x11; 32],
    });
    let lock_id_b = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: ANVIL_CHAIN_ID,
        contract: htlc_contract,
        sender: beto_signer.address(),
        recipient: beto_signer.address(),
        token: Address::ZERO,
        amount: U256::from(200_000_000_000_000_000u128),
        hashlock: hashlock_b,
        timelock: deal_bien.leg_b.timelock_unix,
        salt: [0x22; 32],
    });
    {
        let mut st = chain_state.write().await;
        st.locks.insert(
            lock_id_a,
            ICambalacheHTLC::Lock {
                sender: ana_signer.address(),
                recipient: beto_signer.address(),
                token: Address::ZERO,
                amount: U256::from(1_000_000_000_000_000_000u128),
                hashlock: FixedBytes::from(hashlock_a),
                timelock: deal_bien.leg_a.timelock_unix,
                status: ICambalacheHTLC::LockStatus::LOCKED,
            },
        );
        st.locks.insert(
            lock_id_b,
            ICambalacheHTLC::Lock {
                sender: beto_signer.address(),
                recipient: beto_signer.address(),
                token: Address::ZERO,
                amount: U256::from(200_000_000_000_000_000u128),
                hashlock: FixedBytes::from(hashlock_b),
                timelock: deal_bien.leg_b.timelock_unix,
                status: ICambalacheHTLC::LockStatus::LOCKED,
            },
        );
    }

    ana_client
        .post(format!("{base_url}/api/v1/deals/{}/htlcs", deal_bien.id))
        .json(&json!({
            "leg": "A",
            "lockId": format_bytes32_hex(&lock_id_a),
            "txHash": format_bytes32_hex(&[0xaa; 32]),
        }))
        .send()
        .await
        .map_err(|e| format!("htlc A: {e}"))?
        .error_for_status()
        .map_err(|e| format!("htlc A status: {e}"))?;

    let deal_bien: DealRecord = beto_client
        .post(format!("{base_url}/api/v1/deals/{}/htlcs", deal_bien.id))
        .json(&json!({
            "leg": "B",
            "lockId": format_bytes32_hex(&lock_id_b),
            "txHash": format_bytes32_hex(&[0xbb; 32]),
        }))
        .send()
        .await
        .map_err(|e| format!("htlc B: {e}"))?
        .error_for_status()
        .map_err(|e| format!("htlc B status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("htlc B json: {e}"))?;
    println!(
        "  -> Ambos HTLCs validados on-chain por los 3 nodos AHB: estado={:?}",
        deal_bien.state
    );

    // Verificador firma EIP-712 `aprobado` (decision = 1)
    let block_ts = chain_state.read().await.block_timestamp;
    let commitment = compute_deal_commitment(
        &deal_bien.id,
        &hashlock_a,
        &hashlock_b,
        ana_signer.address(),
        beto_signer.address(),
        carlos_signer.address(),
    );
    let signed_verdict = sign_verdict_sync(
        &carlos_signer,
        ANVIL_CHAIN_ID,
        htlc_contract,
        commitment,
        hashlock_a,
        hashlock_b,
        1,
        block_ts,
        block_ts + 600,
    )
    .map_err(|e| format!("sign verdict: {e}"))?;

    let deal_bien: DealRecord = carlos_client
        .post(format!("{base_url}/api/v1/deals/{}/verdict", deal_bien.id))
        .json(&json!({
            "decision": 1,
            "issuedAt": signed_verdict.issued_at,
            "expiresAt": signed_verdict.expires_at,
            "signature": signed_verdict.signature,
        }))
        .send()
        .await
        .map_err(|e| format!("verdict bien: {e}"))?
        .error_for_status()
        .map_err(|e| format!("verdict bien status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("verdict bien json: {e}"))?;
    println!(
        "  -> Veredicto aprobado (EIP-712) con unanimidad 3/3: estado={:?}",
        deal_bien.state
    );

    // Beto obtiene fragmentos en tránsito, reconstruye ambos preimages localmente y reclama
    let release: DealReleaseResponse = beto_client
        .get(format!("{base_url}/api/v1/deals/{}/release", deal_bien.id))
        .send()
        .await
        .map_err(|e| format!("release bien: {e}"))?
        .error_for_status()
        .map_err(|e| format!("release bien status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("release bien json: {e}"))?;

    let shares_a: Vec<XssShare> = release
        .leg_a_shares
        .as_ref()
        .ok_or("faltan legAShares")?
        .iter()
        .map(|item| {
            let bytes = parse_bytes32_hex(&item.share_hex).expect("share hex");
            XssShare::new(item.party_id, item.total_parties, bytes).expect("xss share A")
        })
        .collect();
    let shares_b: Vec<XssShare> = release
        .leg_b_shares
        .as_ref()
        .ok_or("faltan legBShares")?
        .iter()
        .map(|item| {
            let bytes = parse_bytes32_hex(&item.share_hex).expect("share hex");
            XssShare::new(item.party_id, item.total_parties, bytes).expect("xss share B")
        })
        .collect();

    let mut rec_a = reconstruct_xss(&shares_a).map_err(|e| format!("reconstruct A: {e}"))?;
    let mut rec_b = reconstruct_xss(&shares_b).map_err(|e| format!("reconstruct B: {e}"))?;
    if sha256_preimage(rec_a.as_bytes()) != hashlock_a
        || sha256_preimage(rec_b.as_bytes()) != hashlock_b
    {
        return Err("reconstrucción XSS no coincidió con hashlocks".to_string());
    }
    rec_a.zeroize();
    rec_b.zeroize();
    println!("  -> Liberación atómica verificada localmente (SHA-256 == hashlock A y B; cero secretos logueados)");

    {
        let mut st = chain_state.write().await;
        if let Some(l) = st.locks.get_mut(&lock_id_a) {
            l.status = ICambalacheHTLC::LockStatus::CLAIMED;
        }
        if let Some(l) = st.locks.get_mut(&lock_id_b) {
            l.status = ICambalacheHTLC::LockStatus::CLAIMED;
        }
    }

    let deal_bien = wait_for_state(
        &ana_client,
        base_url,
        &deal_bien.id,
        DealState::Destroyed,
        Duration::from_secs(12),
    )
    .await?;
    sse_bien_handle.abort();
    println!(
        "  -> delete(self) completado: estado={:?} destroyedAt={:?} eventos SSE={:?}",
        deal_bien.state,
        deal_bien.destroyed_at,
        sse_bien.lock().await
    );

    // 4. Escenario 2: Trato de tipo `servicio` (`garantia_mutua`) -> Rechazado -> SSE + delete(self) inmediato
    println!("[5/6] Escenario 2: Trato 'servicio' (garantia_mutua) — rechazo + SSE + delete(self)");
    let deal_srv: DealRecord = ana_client
        .post(format!("{base_url}/api/v1/deals"))
        .json(&json!({
            "kind": "servicio",
            "settlementMode": "garantia_mutua",
            "title": "Mantenimiento eléctrico residencial",
            "description": "Revisión completa de tablero principal con dictamen técnico",
            "verificationCondition": "Inspector certificó continuidad y protecciones operativas",
            "partyBAddress": beto.address,
            "verifierAddress": carlos.address,
            "legA": { "token": Address::ZERO.to_checksum(None), "amountWei": "300000000000000000" },
            "legB": { "token": Address::ZERO.to_checksum(None), "amountWei": "300000000000000000" },
            "timelockDurationSecs": 300
        }))
        .send()
        .await
        .map_err(|e| format!("create servicio: {e}"))?
        .error_for_status()
        .map_err(|e| format!("create servicio status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("create servicio json: {e}"))?;

    let (sse_srv, sse_srv_handle) = spawn_sse_recorder(
        ana_client.clone(),
        format!("{base_url}/api/v1/deals/{}/events", deal_srv.id),
    );
    tokio::time::sleep(Duration::from_millis(80)).await;

    let deal_srv: DealRecord = beto_client
        .post(format!("{base_url}/api/v1/deals/{}/accept", deal_srv.id))
        .json(&json!({}))
        .send()
        .await
        .map_err(|e| format!("accept servicio: {e}"))?
        .error_for_status()
        .map_err(|e| format!("accept servicio status: {e}"))?
        .json()
        .await
        .map_err(|e| format!("accept servicio json: {e}"))?;

    // En garantia_mutua: Parte B envía pierna A; Parte A envía pierna B (tabla 4.1)
    let pre_s_a = Preimage::random(&mut OsRng);
    let pre_s_b = Preimage::random(&mut OsRng);
    let hl_s_a = sha256_preimage(pre_s_a.as_bytes());
    let hl_s_b = sha256_preimage(pre_s_b.as_bytes());
    tracked_secrets_hex.push(hex::encode(pre_s_a.as_bytes()));
    tracked_secrets_hex.push(hex::encode(pre_s_b.as_bytes()));

    let _ = submit_leg_shares(
        &beto_client,
        base_url,
        &deal_srv,
        AhbDealLeg::A,
        &beto_signer,
        &pre_s_a,
        &hl_s_a,
        &mut tracked_secrets_hex,
    )
    .await?;
    let _ = submit_leg_shares(
        &ana_client,
        base_url,
        &deal_srv,
        AhbDealLeg::B,
        &ana_signer,
        &pre_s_b,
        &hl_s_b,
        &mut tracked_secrets_hex,
    )
    .await?;

    let deal_srv = wait_for_state(
        &ana_client,
        base_url,
        &deal_srv.id,
        DealState::FundingPending,
        Duration::from_secs(20),
    )
    .await?;

    let srv_lock_a = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: ANVIL_CHAIN_ID,
        contract: htlc_contract,
        sender: ana_signer.address(),
        recipient: ana_signer.address(),
        token: Address::ZERO,
        amount: U256::from(300_000_000_000_000_000u128),
        hashlock: hl_s_a,
        timelock: deal_srv.leg_a.timelock_unix,
        salt: [0x33; 32],
    });
    let srv_lock_b = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: ANVIL_CHAIN_ID,
        contract: htlc_contract,
        sender: beto_signer.address(),
        recipient: beto_signer.address(),
        token: Address::ZERO,
        amount: U256::from(300_000_000_000_000_000u128),
        hashlock: hl_s_b,
        timelock: deal_srv.leg_b.timelock_unix,
        salt: [0x44; 32],
    });
    {
        let mut st = chain_state.write().await;
        st.locks.insert(
            srv_lock_a,
            ICambalacheHTLC::Lock {
                sender: ana_signer.address(),
                recipient: ana_signer.address(),
                token: Address::ZERO,
                amount: U256::from(300_000_000_000_000_000u128),
                hashlock: FixedBytes::from(hl_s_a),
                timelock: deal_srv.leg_a.timelock_unix,
                status: ICambalacheHTLC::LockStatus::LOCKED,
            },
        );
        st.locks.insert(
            srv_lock_b,
            ICambalacheHTLC::Lock {
                sender: beto_signer.address(),
                recipient: beto_signer.address(),
                token: Address::ZERO,
                amount: U256::from(300_000_000_000_000_000u128),
                hashlock: FixedBytes::from(hl_s_b),
                timelock: deal_srv.leg_b.timelock_unix,
                status: ICambalacheHTLC::LockStatus::LOCKED,
            },
        );
    }

    ana_client
        .post(format!("{base_url}/api/v1/deals/{}/htlcs", deal_srv.id))
        .json(&json!({
            "leg": "A",
            "lockId": format_bytes32_hex(&srv_lock_a),
            "txHash": format_bytes32_hex(&[0xcc; 32]),
        }))
        .send()
        .await
        .map_err(|e| format!("srv htlc A: {e}"))?
        .error_for_status()
        .map_err(|e| format!("srv htlc A status: {e}"))?;
    beto_client
        .post(format!("{base_url}/api/v1/deals/{}/htlcs", deal_srv.id))
        .json(&json!({
            "leg": "B",
            "lockId": format_bytes32_hex(&srv_lock_b),
            "txHash": format_bytes32_hex(&[0xdd; 32]),
        }))
        .send()
        .await
        .map_err(|e| format!("srv htlc B: {e}"))?
        .error_for_status()
        .map_err(|e| format!("srv htlc B status: {e}"))?;

    let srv_commitment = compute_deal_commitment(
        &deal_srv.id,
        &hl_s_a,
        &hl_s_b,
        ana_signer.address(),
        beto_signer.address(),
        carlos_signer.address(),
    );
    let reject_verdict = sign_verdict_sync(
        &carlos_signer,
        ANVIL_CHAIN_ID,
        htlc_contract,
        srv_commitment,
        hl_s_a,
        hl_s_b,
        2,
        block_ts,
        block_ts + 600,
    )
    .map_err(|e| format!("sign reject: {e}"))?;

    carlos_client
        .post(format!("{base_url}/api/v1/deals/{}/verdict", deal_srv.id))
        .json(&json!({
            "decision": 2,
            "issuedAt": reject_verdict.issued_at,
            "expiresAt": reject_verdict.expires_at,
            "signature": reject_verdict.signature,
        }))
        .send()
        .await
        .map_err(|e| format!("reject verdict: {e}"))?
        .error_for_status()
        .map_err(|e| format!("reject verdict status: {e}"))?;

    let deal_srv = wait_for_state(
        &ana_client,
        base_url,
        &deal_srv.id,
        DealState::Destroyed,
        Duration::from_secs(12),
    )
    .await?;
    tokio::time::sleep(Duration::from_millis(120)).await;
    sse_srv_handle.abort();
    println!(
        "  -> Trato {} rechazado y autodestruido: estado={:?} eventos SSE={:?}",
        deal_srv.id,
        deal_srv.state,
        sse_srv.lock().await
    );

    // 5. Auditoría directa de SQLite post-cierre (`SRV-DEAL-002`, `SRV-DEAL-003`)
    println!("[6/6] Auditoría SQLite directa (purga post-cierre y cero secretos):");
    let conn = Connection::open(db_path).map_err(|e| format!("open audit db: {e}"))?;
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");

    let mut stmt = conn
        .prepare(
            "SELECT id, kind, settlement_mode, state, description, verification_condition,
                    verifier, hashlock_a, hashlock_b, ahb_cluster_ref, destroyed_at
             FROM deals ORDER BY created_at ASC",
        )
        .map_err(|e| format!("prepare audit: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<String>>(7)?,
                r.get::<_, Option<String>>(8)?,
                r.get::<_, Option<String>>(9)?,
                r.get::<_, Option<String>>(10)?,
            ))
        })
        .map_err(|e| format!("query audit: {e}"))?;

    for row_res in rows {
        let (id, kind, mode, st, desc, cond, ver, ha, hb, cref, dest) =
            row_res.map_err(|e| format!("row audit: {e}"))?;
        println!(
            "  -> id={id} kind={kind} mode={mode} state={st} description={desc:?} verification_condition={cond:?} verifier={ver:?} hashlock_a={ha:?} hashlock_b={hb:?} ahb_cluster_ref={cref:?} destroyed_at={dest:?}"
        );
    }

    // Escaneo crudo de bytes de la base SQLite buscando cualquier preimage, share o ciphertext
    let raw_db_bytes = std::fs::read(db_path).map_err(|e| format!("read db bytes: {e}"))?;
    let raw_db_lower = String::from_utf8_lossy(&raw_db_bytes).to_ascii_lowercase();
    let mut secret_leaks = 0usize;
    for secret_hex in &tracked_secrets_hex {
        let lower = secret_hex.to_ascii_lowercase();
        if raw_db_lower.contains(&lower) {
            secret_leaks += 1;
        }
        if let Ok(raw_secret) = hex::decode(&lower) {
            if raw_db_bytes
                .windows(raw_secret.len())
                .any(|w| w == raw_secret.as_slice())
            {
                secret_leaks += 1;
            }
        }
    }
    println!(
        "  -> Escaneo binario SQLite ({} bytes, {} artefactos secretos comprobados): fugas detectadas = {secret_leaks}",
        raw_db_bytes.len(),
        tracked_secrets_hex.len()
    );
    if secret_leaks > 0 {
        return Err(format!("se detectaron {secret_leaks} fugas en SQLite"));
    }

    Ok(())
}
