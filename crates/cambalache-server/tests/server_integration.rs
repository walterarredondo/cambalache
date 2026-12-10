#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use alloy::primitives::{Address, FixedBytes, U256};
use alloy::signers::local::PrivateKeySigner;
use alloy::signers::SignerSync;
use alloy::sol_types::SolCall;
use cambalache_ahb::{
    canonical_ack_auth_message, canonical_share_auth_message, compute_deal_commitment,
    decode_hex_fixed, encode_hex_0x, encrypt_share_for_node, sign_eip191_sync, sign_verdict_sync,
    DealLeg as AhbDealLeg, ProcessAhbDriver,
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
    ANVIL_CHAIN_ID, SIWE_HUMAN_STATEMENT,
};
use chrono::{Duration as ChronoDuration, Utc};
use rand_core::OsRng;
use rusqlite::Connection;
use serde_json::json;
use tempfile::TempDir;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::{Mutex, RwLock};
use zeroize::Zeroize;

fn test_signer(seed: u8) -> PrivateKeySigner {
    let mut key = [0u8; 32];
    key[31] = seed;
    PrivateKeySigner::from_bytes(&FixedBytes::from(key)).unwrap()
}

struct MockChainState {
    chain_id: u64,
    block_timestamp: u64,
    contract_deployed: bool,
    locks: HashMap<[u8; 32], ICambalacheHTLC::Lock>,
}

async fn spawn_mock_evm_rpc(
    chain_id: u64,
    initial_ts: u64,
) -> (String, Arc<RwLock<MockChainState>>) {
    let state = Arc::new(RwLock::new(MockChainState {
        chain_id,
        block_timestamp: initial_ts,
        contract_deployed: true,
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
                            "result": if guard.contract_deployed { "0x60806040" } else { "0x" }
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

struct TestHarness {
    base_url: String,
    db_path: std::path::PathBuf,
    htlc_contract: Address,
    chain_state: Arc<RwLock<MockChainState>>,
    _tmp_dir: TempDir,
    server_task: tokio::task::JoinHandle<()>,
}

impl Drop for TestHarness {
    fn drop(&mut self) {
        self.server_task.abort();
    }
}

struct HarnessOptions {
    chain_id: u64,
    retention_mode: RetentionMode,
    allowed_wallets: Vec<Address>,
    dev_wallets_requested: bool,
    wallet_connect_project_id: Option<String>,
    app_origin_override: Option<String>,
    static_ui_dir: Option<std::path::PathBuf>,
}

impl Default for HarnessOptions {
    fn default() -> Self {
        Self {
            chain_id: ANVIL_CHAIN_ID,
            retention_mode: RetentionMode::Ephemeral,
            allowed_wallets: Vec::new(),
            dev_wallets_requested: false,
            wallet_connect_project_id: None,
            app_origin_override: None,
            static_ui_dir: None,
        }
    }
}

async fn spawn_test_server(opts: HarnessOptions) -> TestHarness {
    let tmp_dir = TempDir::new().unwrap();
    let db_path = tmp_dir.path().join("cambalache-test.db");
    let db_path_str = db_path.to_string_lossy().to_string();

    let now_ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let (rpc_url, chain_state) = spawn_mock_evm_rpc(opts.chain_id, now_ts).await;
    let htlc_contract =
        parse_evm_address("0x5FbDB2315678afecb367f032d93F642f64180aa3").unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let base_url = format!("http://{addr}");
    let app_origin = opts.app_origin_override.unwrap_or_else(|| base_url.clone());

    let node_bin = discover_ahb_node_binary().expect(
        "binario cambalache-ahb-node no encontrado; compila primero cargo build -p cambalache-ahb-node",
    );

    let config = ServerConfig {
        app_name: "Cambalache Test".to_string(),
        app_origin,
        siwe_domain: "localhost".to_string(),
        bind_addr: addr.to_string(),
        database_path: db_path_str.clone(),
        retention_mode: opts.retention_mode,
        session_ttl_secs: 3600,
        nonce_ttl_secs: 300,
        allowed_wallets: opts.allowed_wallets,
        chain_id: opts.chain_id,
        chain_name: if opts.chain_id == ANVIL_CHAIN_ID {
            "Anvil Local".to_string()
        } else {
            "Base Mainnet".to_string()
        },
        rpc_url: rpc_url.clone(),
        rpc_public_url: rpc_url.clone(),
        htlc_contract_address: htlc_contract,
        supported_tokens: vec![SupportedTokenConfig::native_eth()],
        wallet_connect_project_id: opts.wallet_connect_project_id,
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
        watcher_poll_ms: 100,
        ack_grace_ms: 150,
        dev_wallets_requested: opts.dev_wallets_requested,
        static_ui_dir: opts.static_ui_dir,
        version: env!("CARGO_PKG_VERSION").to_string(),
    };

    let db = Database::open(&db_path_str).unwrap();
    let adapter = EvmHtlcAdapter::new(&rpc_url, htlc_contract, opts.chain_id).unwrap();
    let driver = Arc::new(ProcessAhbDriver::new(node_bin).unwrap());
    let state = AppState::with_components(config, db, adapter, driver, true).unwrap();

    let app = build_router(state);
    let server_task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    TestHarness {
        base_url,
        db_path,
        htlc_contract,
        chain_state,
        _tmp_dir: tmp_dir,
        server_task,
    }
}

fn cookie_client() -> reqwest::Client {
    reqwest::Client::builder()
        .cookie_store(true)
        .timeout(Duration::from_secs(20))
        .build()
        .unwrap()
}

async fn request_nonce(client: &reqwest::Client, base_url: &str) -> AuthNonceResponse {
    client
        .post(format!("{base_url}/api/v1/auth/nonce"))
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap()
}

async fn siwe_login(
    client: &reqwest::Client,
    base_url: &str,
    signer: &PrivateKeySigner,
) -> (reqwest::Response, String, String) {
    let nonce_info = request_nonce(client, base_url).await;
    let now = Utc::now();
    let msg = build_siwe_message(
        &nonce_info.domain,
        signer.address(),
        &nonce_info.statement,
        &nonce_info.uri,
        nonce_info.chain_id,
        &nonce_info.nonce,
        now,
        now + ChronoDuration::minutes(5),
    );
    let sig = signer.sign_message_sync(msg.as_bytes()).unwrap();
    let sig_hex = format!("0x{}", hex::encode(sig.as_bytes()));

    let resp = client
        .post(format!("{base_url}/api/v1/auth/verify"))
        .json(&json!({ "message": msg, "signature": sig_hex }))
        .send()
        .await
        .unwrap();

    (resp, msg, sig_hex)
}

async fn login_ok(
    client: &reqwest::Client,
    base_url: &str,
    signer: &PrivateKeySigner,
) -> AuthenticatedUser {
    let (resp, _, _) = siwe_login(client, base_url, signer).await;
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    resp.json().await.unwrap()
}

#[allow(clippy::too_many_arguments)]
async fn submit_all_3_shares(
    client: &reqwest::Client,
    base_url: &str,
    deal: &DealRecord,
    leg: AhbDealLeg,
    signer: &PrivateKeySigner,
    preimage: &Preimage,
    hashlock: &[u8; 32],
    tracked_secrets_hex: &mut Vec<String>,
) -> DealRecord {
    let shares = split_xss(preimage, 3, &mut OsRng).unwrap();
    let mut latest = deal.clone();

    for (party_id, share) in shares.iter().enumerate() {
        tracked_secrets_hex.push(hex::encode(share.as_bytes()));
        let node = deal
            .nodes
            .iter()
            .find(|n| n.party_id as usize == party_id)
            .unwrap();
        let node_pk = decode_hex_fixed::<32>(&node.x25519_pubkey, "x25519_pubkey").unwrap();
        let env = encrypt_share_for_node(share, &node_pk, &deal.id).unwrap();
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
        let sig = sign_eip191_sync(signer, &auth_msg).unwrap();

        let resp = client
            .post(format!(
                "{base_url}/api/v1/deals/{}/ahb/node/{party_id}/shares",
                deal.id
            ))
            .json(&json!({
                "leg": leg.as_str(),
                "hashlockHex": format_bytes32_hex(hashlock),
                "senderAddress": signer.address().to_checksum(None),
                "senderSignatureEip191": sig,
                "e2eeEphemeralPubkey": encode_hex_0x(&env.ephemeral_pubkey),
                "nonce": encode_hex_0x(&env.nonce),
                "ciphertext": encode_hex_0x(&env.ciphertext),
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), reqwest::StatusCode::OK);
        latest = resp.json().await.unwrap();
    }
    latest
}

async fn wait_deal_state(
    client: &reqwest::Client,
    base_url: &str,
    deal_id: &str,
    expected: DealState,
    timeout: Duration,
) -> DealRecord {
    let deadline = tokio::time::Instant::now() + timeout;
    while tokio::time::Instant::now() < deadline {
        let resp = client
            .get(format!("{base_url}/api/v1/deals/{deal_id}"))
            .send()
            .await
            .unwrap();
        if resp.status().is_success() {
            let deal: DealRecord = resp.json().await.unwrap();
            if deal.state == expected {
                return deal;
            }
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    panic!("tiempo agotado esperando estado {expected:?} en {deal_id}");
}

#[tokio::test]
async fn siwe_full_flow_nonce_replay_invalid_sig_cookie_profile_and_logout() {
    let harness = spawn_test_server(HarnessOptions::default()).await;
    let client = cookie_client();
    let signer = test_signer(1);
    let wrong_signer = test_signer(9);

    // 1. Sin sesión -> /auth/me devuelve 401
    let me_unauth = client
        .get(format!("{}/api/v1/auth/me", harness.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(me_unauth.status(), reqwest::StatusCode::UNAUTHORIZED);

    // 2. Nonce CSPRNG de 16 bytes hex y statement humano
    let nonce_info = request_nonce(&client, &harness.base_url).await;
    assert_eq!(nonce_info.nonce.len(), 32);
    assert!(hex::decode(&nonce_info.nonce).is_ok());
    assert_eq!(nonce_info.statement, SIWE_HUMAN_STATEMENT);

    // 3. Firma inválida (firmada por otra cuenta) rechazada con 401 sin consumir el nonce
    let now = Utc::now();
    let siwe_msg = build_siwe_message(
        &nonce_info.domain,
        signer.address(),
        &nonce_info.statement,
        &nonce_info.uri,
        nonce_info.chain_id,
        &nonce_info.nonce,
        now,
        now + ChronoDuration::minutes(5),
    );
    let bad_sig = wrong_signer.sign_message_sync(siwe_msg.as_bytes()).unwrap();
    let bad_resp = client
        .post(format!("{}/api/v1/auth/verify", harness.base_url))
        .json(&json!({
            "message": siwe_msg,
            "signature": format!("0x{}", hex::encode(bad_sig.as_bytes()))
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_resp.status(), reqwest::StatusCode::UNAUTHORIZED);

    // 4. Firma válida -> 200 OK + cookie HttpOnly; SameSite=Strict
    let good_sig = signer.sign_message_sync(siwe_msg.as_bytes()).unwrap();
    let good_sig_hex = format!("0x{}", hex::encode(good_sig.as_bytes()));
    let verify_resp = client
        .post(format!("{}/api/v1/auth/verify", harness.base_url))
        .json(&json!({ "message": siwe_msg, "signature": good_sig_hex }))
        .send()
        .await
        .unwrap();
    assert_eq!(verify_resp.status(), reqwest::StatusCode::OK);
    let set_cookie = verify_resp
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(set_cookie.contains("cambalache_session="));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Strict"));
    assert!(set_cookie.contains("Path=/"));

    let user: AuthenticatedUser = verify_resp.json().await.unwrap();
    assert_eq!(user.address, signer.address().to_checksum(None));

    // 5. Replay exacto del mismo nonce -> rechazado con 401 (consumo atómico único)
    let replay_resp = client
        .post(format!("{}/api/v1/auth/verify", harness.base_url))
        .json(&json!({ "message": siwe_msg, "signature": good_sig_hex }))
        .send()
        .await
        .unwrap();
    assert_eq!(replay_resp.status(), reqwest::StatusCode::UNAUTHORIZED);

    // 6. GET /auth/me autenticado
    let me: AuthenticatedUser = client
        .get(format!("{}/api/v1/auth/me", harness.base_url))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(me.address, signer.address().to_checksum(None));

    // 7. PATCH /auth/profile valida longitud y actualiza alias humano
    let too_long = "A".repeat(41);
    let bad_alias = client
        .patch(format!("{}/api/v1/auth/profile", harness.base_url))
        .json(&json!({ "displayName": too_long }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_alias.status(), reqwest::StatusCode::BAD_REQUEST);

    let updated: AuthenticatedUser = client
        .patch(format!("{}/api/v1/auth/profile", harness.base_url))
        .json(&json!({ "displayName": "Taller Mecánico Carlos" }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(updated.display_name, "Taller Mecánico Carlos");

    // 8. POST /auth/logout revoca sesión en SQLite y /auth/me vuelve a 401
    let logout_resp = client
        .post(format!("{}/api/v1/auth/logout", harness.base_url))
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(logout_resp.status(), reqwest::StatusCode::NO_CONTENT);

    let after_logout = client
        .get(format!("{}/api/v1/auth/me", harness.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(after_logout.status(), reqwest::StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn https_origin_sets_secure_cookie_flag() {
    let harness = spawn_test_server(HarnessOptions {
        app_origin_override: Some("https://cambalache.example".to_string()),
        ..HarnessOptions::default()
    })
    .await;
    let client = cookie_client();
    let signer = test_signer(11);

    let (resp, _, _) = siwe_login(&client, &harness.base_url, &signer).await;
    assert_eq!(resp.status(), reqwest::StatusCode::OK);
    let set_cookie = resp
        .headers()
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(set_cookie.contains("Secure"));
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Strict"));
}

#[tokio::test]
async fn allowed_wallets_rejects_unauthorized_with_403_and_allows_member() {
    let allowed_signer = test_signer(1);
    let outsider_signer = test_signer(2);

    let harness = spawn_test_server(HarnessOptions {
        allowed_wallets: vec![allowed_signer.address()],
        ..HarnessOptions::default()
    })
    .await;

    let outsider_client = cookie_client();
    let (outsider_resp, _, _) = siwe_login(&outsider_client, &harness.base_url, &outsider_signer).await;
    assert_eq!(outsider_resp.status(), reqwest::StatusCode::FORBIDDEN);

    let allowed_client = cookie_client();
    let user = login_ok(&allowed_client, &harness.base_url, &allowed_signer).await;
    assert_eq!(user.address, allowed_signer.address().to_checksum(None));
}

#[tokio::test]
async fn dev_wallets_blocked_outside_31337_and_health_checks_all_subsystems() {
    // chainId = 8453 (Base) con CAMBALACHE_DEV_WALLETS=true -> FORZADO a false (`SRV-AUTH-002`)
    let harness_prod = spawn_test_server(HarnessOptions {
        chain_id: 8453,
        dev_wallets_requested: true,
        wallet_connect_project_id: Some("wc-project-demo-id".to_string()),
        ..HarnessOptions::default()
    })
    .await;

    let client = cookie_client();
    let cfg: ServerPublicConfig = client
        .get(format!("{}/api/v1/config", harness_prod.base_url))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(cfg.chain_id, 8453);
    assert!(!cfg.dev_wallets_enabled);
    assert!(cfg.tangem_enabled);
    assert_eq!(
        cfg.wallet_connect_project_id.as_deref(),
        Some("wc-project-demo-id")
    );
    assert_eq!(cfg.retention_mode, RetentionMode::Ephemeral);

    let health_resp = client
        .get(format!("{}/api/v1/health", harness_prod.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(health_resp.status(), reqwest::StatusCode::OK);
    let health: HealthResponse = health_resp.json().await.unwrap();
    assert_eq!(health.status, "ok");
    assert!(health.sqlite_ok);
    assert!(health.rpc_connected);
    assert!(health.contract_verified);
    assert_eq!(health.ahb_driver, "process");
    assert!(health.ahb_driver_ready);

    // Si el contrato no tiene bytecode desplegado -> health devuelve 503 degraded
    harness_prod.chain_state.write().await.contract_deployed = false;
    let degraded_resp = client
        .get(format!("{}/api/v1/health", harness_prod.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(degraded_resp.status(), reqwest::StatusCode::SERVICE_UNAVAILABLE);
    let degraded: HealthResponse = degraded_resp.json().await.unwrap();
    assert_eq!(degraded.status, "degraded");
    assert!(!degraded.contract_verified);

    // En chainId = 31337 con CAMBALACHE_DEV_WALLETS=true -> permitido (`true`)
    let harness_local = spawn_test_server(HarnessOptions {
        chain_id: ANVIL_CHAIN_ID,
        dev_wallets_requested: true,
        ..HarnessOptions::default()
    })
    .await;
    let cfg_local: ServerPublicConfig = client
        .get(format!("{}/api/v1/config", harness_local.base_url))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(cfg_local.dev_wallets_enabled);
}

#[tokio::test]
async fn rejects_duplicate_roles_and_enforces_strict_rbac_404_for_fourth_user() {
    let harness = spawn_test_server(HarnessOptions::default()).await;
    let ana_signer = test_signer(1);
    let beto_signer = test_signer(2);
    let carlos_signer = test_signer(3);
    let intruso_signer = test_signer(4);

    let ana = cookie_client();
    let beto = cookie_client();
    let carlos = cookie_client();
    let intruso = cookie_client();

    let u_a = login_ok(&ana, &harness.base_url, &ana_signer).await;
    let u_b = login_ok(&beto, &harness.base_url, &beto_signer).await;
    let u_v = login_ok(&carlos, &harness.base_url, &carlos_signer).await;
    let _u_i = login_ok(&intruso, &harness.base_url, &intruso_signer).await;

    // 1. party_a == party_b -> 400
    let dup1 = ana
        .post(format!("{}/api/v1/deals", harness.base_url))
        .json(&json!({
            "kind": "bien",
            "settlementMode": "pago_con_garantia",
            "title": "Inválido 1",
            "description": "Desc",
            "verificationCondition": "Cond",
            "partyBAddress": u_a.address,
            "verifierAddress": u_v.address,
            "legA": { "token": Address::ZERO.to_checksum(None), "amountWei": "1000" },
            "legB": { "token": Address::ZERO.to_checksum(None), "amountWei": "1000" },
            "timelockDurationSecs": 200
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(dup1.status(), reqwest::StatusCode::BAD_REQUEST);

    // 2. party_b == verifier -> 400
    let dup2 = ana
        .post(format!("{}/api/v1/deals", harness.base_url))
        .json(&json!({
            "kind": "activo_por_activo",
            "settlementMode": "intercambio",
            "title": "Inválido 2",
            "description": "Desc",
            "verificationCondition": "Cond",
            "partyBAddress": u_b.address,
            "verifierAddress": u_b.address,
            "legA": { "token": Address::ZERO.to_checksum(None), "amountWei": "1000" },
            "legB": { "token": Address::ZERO.to_checksum(None), "amountWei": "1000" },
            "timelockDurationSecs": 200
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(dup2.status(), reqwest::StatusCode::BAD_REQUEST);

    // 3. Trato válido con 3 direcciones distintas
    let created: DealRecord = ana
        .post(format!("{}/api/v1/deals", harness.base_url))
        .json(&json!({
            "kind": "bien",
            "settlementMode": "pago_con_garantia",
            "title": "Cámara fotográfica",
            "description": "Cuerpo + lente 35mm",
            "verificationCondition": "Probada por fotógrafo",
            "partyBAddress": u_b.address,
            "verifierAddress": u_v.address,
            "legA": { "token": Address::ZERO.to_checksum(None), "amountWei": "500000000000000000" },
            "legB": { "token": Address::ZERO.to_checksum(None), "amountWei": "100000000000000000" },
            "timelockDurationSecs": 240
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();

    // 4. Un 4.º usuario autenticado recibe 404 Not Found en TODOS los endpoints del trato (`SRV-DEAL-001`)
    assert_eq!(
        intruso
            .get(format!("{}/api/v1/deals/{}", harness.base_url, created.id))
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::NOT_FOUND
    );
    assert_eq!(
        intruso
            .get(format!(
                "{}/api/v1/deals/{}/events",
                harness.base_url, created.id
            ))
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::NOT_FOUND
    );
    assert_eq!(
        intruso
            .post(format!(
                "{}/api/v1/deals/{}/accept",
                harness.base_url, created.id
            ))
            .json(&json!({}))
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::NOT_FOUND
    );
    assert_eq!(
        intruso
            .post(format!(
                "{}/api/v1/deals/{}/verdict",
                harness.base_url, created.id
            ))
            .json(&json!({
                "decision": 1,
                "issuedAt": 1,
                "expiresAt": 2,
                "signature": "0x00"
            }))
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::NOT_FOUND
    );
    assert_eq!(
        intruso
            .get(format!(
                "{}/api/v1/deals/{}/release",
                harness.base_url, created.id
            ))
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::NOT_FOUND
    );

    // 5. GET /api/v1/deals para el 4.º usuario no filtra la existencia del trato
    let intruso_list: Vec<DealRecord> = intruso
        .get(format!("{}/api/v1/deals", harness.base_url))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(intruso_list.is_empty());

    // 6. Webhook interno sin HMAC válido rechazado con 403
    let bad_hook = intruso
        .post(format!("{}/api/v1/internal/ahb-events", harness.base_url))
        .header("x-cambalache-hmac", "0x0000000000000000000000000000000000000000000000000000000000000000")
        .json(&json!({
            "event": "AHB_CLUSTER_DESTROYED",
            "deal_id": created.id,
            "state": "DESTROYED",
            "reason": "forged",
            "zeroized": true,
            "timestamp_unix": 1
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_hook.status(), reqwest::StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn static_ui_dir_serves_spa_fallback_without_shadowing_api_404() {
    let ui_dir = TempDir::new().unwrap();
    std::fs::write(
        ui_dir.path().join("index.html"),
        "<!doctype html><html><body>Cambalache UI SPA</body></html>",
    )
    .unwrap();
    std::fs::write(ui_dir.path().join("bundle.js"), "console.log('ok');").unwrap();

    let harness = spawn_test_server(HarnessOptions {
        static_ui_dir: Some(ui_dir.path().to_path_buf()),
        ..HarnessOptions::default()
    })
    .await;

    let client = cookie_client();

    let spa_root = client
        .get(format!("{}/", harness.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(spa_root.status(), reqwest::StatusCode::OK);
    assert!(spa_root.text().await.unwrap().contains("Cambalache UI SPA"));

    let spa_route = client
        .get(format!("{}/tratos/deal-xyz", harness.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(spa_route.status(), reqwest::StatusCode::OK);
    assert!(spa_route.text().await.unwrap().contains("Cambalache UI SPA"));

    let api_missing = client
        .get(format!("{}/api/v1/no-existe", harness.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(api_missing.status(), reqwest::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn e2e_bien_pago_con_garantia_approved_real_ahb_3_processes_and_sqlite_ephemeral_purge() {
    let harness = spawn_test_server(HarnessOptions {
        retention_mode: RetentionMode::Ephemeral,
        ..HarnessOptions::default()
    })
    .await;

    let ana_signer = test_signer(1);
    let beto_signer = test_signer(2);
    let carlos_signer = test_signer(3);
    let intruso_signer = test_signer(4);

    let ana = cookie_client();
    let beto = cookie_client();
    let carlos = cookie_client();
    let intruso = cookie_client();

    let u_a = login_ok(&ana, &harness.base_url, &ana_signer).await;
    let u_b = login_ok(&beto, &harness.base_url, &beto_signer).await;
    let u_v = login_ok(&carlos, &harness.base_url, &carlos_signer).await;
    let _ = login_ok(&intruso, &harness.base_url, &intruso_signer).await;

    let secret_desc = "Descripción privada confidencial del vehículo 2024";
    let secret_cond = "Condición privada verificada presencialmente por taller";

    let deal: DealRecord = ana
        .post(format!("{}/api/v1/deals", harness.base_url))
        .json(&json!({
            "kind": "bien",
            "settlementMode": "pago_con_garantia",
            "title": "Auto usado revisado",
            "description": secret_desc,
            "verificationCondition": secret_cond,
            "partyBAddress": u_b.address,
            "verifierAddress": u_v.address,
            "legA": { "token": Address::ZERO.to_checksum(None), "amountWei": "1000000000000000000" },
            "legB": { "token": Address::ZERO.to_checksum(None), "amountWei": "200000000000000000" },
            "timelockDurationSecs": 300,
            "guaranteeExtraSecs": 120
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(deal.state, DealState::Draft);

    // Solo party_b puede aceptar (party_a recibe 403)
    let ana_accept = ana
        .post(format!("{}/api/v1/deals/{}/accept", harness.base_url, deal.id))
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(ana_accept.status(), reqwest::StatusCode::FORBIDDEN);

    // Beto acepta -> levanta 3 procesos reales cambalache-ahb-node
    let deal: DealRecord = beto
        .post(format!("{}/api/v1/deals/{}/accept", harness.base_url, deal.id))
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(deal.state, DealState::AhbReady);
    assert_eq!(deal.nodes.len(), 3);
    for node in &deal.nodes {
        assert!(!node.x25519_pubkey.is_empty());
        assert!(!node.ed25519_pubkey.is_empty());
    }

    // Ana envía 6 sobres E2EE (pierna A + pierna B en pago_con_garantia) vía proxy opaco
    let mut tracked_secrets_hex: Vec<String> = Vec::new();
    let preimage_a = Preimage::random(&mut OsRng);
    let preimage_b = Preimage::random(&mut OsRng);
    let hashlock_a = sha256_preimage(preimage_a.as_bytes());
    let hashlock_b = sha256_preimage(preimage_b.as_bytes());
    tracked_secrets_hex.push(hex::encode(preimage_a.as_bytes()));
    tracked_secrets_hex.push(hex::encode(preimage_b.as_bytes()));

    let _ = submit_all_3_shares(
        &ana,
        &harness.base_url,
        &deal,
        AhbDealLeg::A,
        &ana_signer,
        &preimage_a,
        &hashlock_a,
        &mut tracked_secrets_hex,
    )
    .await;
    let _ = submit_all_3_shares(
        &ana,
        &harness.base_url,
        &deal,
        AhbDealLeg::B,
        &ana_signer,
        &preimage_b,
        &hashlock_b,
        &mut tracked_secrets_hex,
    )
    .await;

    // Esperar MPC de SHA-256 real distribuido entre los 3 procesos -> FUNDING_PENDING
    let deal = wait_deal_state(
        &ana,
        &harness.base_url,
        &deal.id,
        DealState::FundingPending,
        Duration::from_secs(20),
    )
    .await;
    assert!(deal.mpc_verified);

    // Bloquear ambos HTLCs en el RPC simulado y registrarlos
    let lock_id_a = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: ANVIL_CHAIN_ID,
        contract: harness.htlc_contract,
        sender: ana_signer.address(),
        recipient: beto_signer.address(),
        token: Address::ZERO,
        amount: U256::from(1_000_000_000_000_000_000u128),
        hashlock: hashlock_a,
        timelock: deal.leg_a.timelock_unix,
        salt: [0x11; 32],
    });
    let lock_id_b = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: ANVIL_CHAIN_ID,
        contract: harness.htlc_contract,
        sender: beto_signer.address(),
        recipient: beto_signer.address(),
        token: Address::ZERO,
        amount: U256::from(200_000_000_000_000_000u128),
        hashlock: hashlock_b,
        timelock: deal.leg_b.timelock_unix,
        salt: [0x22; 32],
    });
    {
        let mut st = harness.chain_state.write().await;
        st.locks.insert(
            lock_id_a,
            ICambalacheHTLC::Lock {
                sender: ana_signer.address(),
                recipient: beto_signer.address(),
                token: Address::ZERO,
                amount: U256::from(1_000_000_000_000_000_000u128),
                hashlock: FixedBytes::from(hashlock_a),
                timelock: deal.leg_a.timelock_unix,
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
                timelock: deal.leg_b.timelock_unix,
                status: ICambalacheHTLC::LockStatus::LOCKED,
            },
        );
    }

    ana.post(format!("{}/api/v1/deals/{}/htlcs", harness.base_url, deal.id))
        .json(&json!({
            "leg": "A",
            "lockId": format_bytes32_hex(&lock_id_a),
            "txHash": format_bytes32_hex(&[0xaa; 32]),
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();

    let deal: DealRecord = beto
        .post(format!("{}/api/v1/deals/{}/htlcs", harness.base_url, deal.id))
        .json(&json!({
            "leg": "B",
            "lockId": format_bytes32_hex(&lock_id_b),
            "txHash": format_bytes32_hex(&[0xbb; 32]),
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(deal.state, DealState::AwaitingVerifier);

    // Veredicto no binario (3) rechazado con 400 (`CAMB-PRIN-005`)
    let block_ts = harness.chain_state.read().await.block_timestamp;
    let commitment = compute_deal_commitment(
        &deal.id,
        &hashlock_a,
        &hashlock_b,
        ana_signer.address(),
        beto_signer.address(),
        carlos_signer.address(),
    );
    let non_binary = sign_verdict_sync(
        &carlos_signer,
        ANVIL_CHAIN_ID,
        harness.htlc_contract,
        commitment,
        hashlock_a,
        hashlock_b,
        3,
        block_ts,
        block_ts + 600,
    )
    .unwrap();
    let bad_verdict = carlos
        .post(format!(
            "{}/api/v1/deals/{}/verdict",
            harness.base_url, deal.id
        ))
        .json(&json!({
            "decision": 3,
            "issuedAt": non_binary.issued_at,
            "expiresAt": non_binary.expires_at,
            "signature": non_binary.signature,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(bad_verdict.status(), reqwest::StatusCode::BAD_REQUEST);

    // Veredicto binario EIP-712 `aprobado` (decision = 1)
    let ok_verdict = sign_verdict_sync(
        &carlos_signer,
        ANVIL_CHAIN_ID,
        harness.htlc_contract,
        commitment,
        hashlock_a,
        hashlock_b,
        1,
        block_ts,
        block_ts + 600,
    )
    .unwrap();
    let deal: DealRecord = carlos
        .post(format!(
            "{}/api/v1/deals/{}/verdict",
            harness.base_url, deal.id
        ))
        .json(&json!({
            "decision": 1,
            "issuedAt": ok_verdict.issued_at,
            "expiresAt": ok_verdict.expires_at,
            "signature": ok_verdict.signature,
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(deal.state, DealState::Released);

    // Verifier no puede consultar /release (403); intruso recibe 404
    assert_eq!(
        carlos
            .get(format!(
                "{}/api/v1/deals/{}/release",
                harness.base_url, deal.id
            ))
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::FORBIDDEN
    );
    assert_eq!(
        intruso
            .get(format!(
                "{}/api/v1/deals/{}/release",
                harness.base_url, deal.id
            ))
            .send()
            .await
            .unwrap()
            .status(),
        reqwest::StatusCode::NOT_FOUND
    );

    // Beto solicita /release en tránsito y reconstruye ambos preimages localmente
    let release: DealReleaseResponse = beto
        .get(format!(
            "{}/api/v1/deals/{}/release",
            harness.base_url, deal.id
        ))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();

    let shares_a: Vec<XssShare> = release
        .leg_a_shares
        .unwrap()
        .into_iter()
        .map(|s| {
            XssShare::new(
                s.party_id,
                s.total_parties,
                parse_bytes32_hex(&s.share_hex).unwrap(),
            )
            .unwrap()
        })
        .collect();
    let shares_b: Vec<XssShare> = release
        .leg_b_shares
        .unwrap()
        .into_iter()
        .map(|s| {
            XssShare::new(
                s.party_id,
                s.total_parties,
                parse_bytes32_hex(&s.share_hex).unwrap(),
            )
            .unwrap()
        })
        .collect();
    let mut rec_a = reconstruct_xss(&shares_a).unwrap();
    let mut rec_b = reconstruct_xss(&shares_b).unwrap();
    assert_eq!(sha256_preimage(rec_a.as_bytes()), hashlock_a);
    assert_eq!(sha256_preimage(rec_b.as_bytes()), hashlock_b);
    rec_a.zeroize();
    rec_b.zeroize();

    // Reenviar ACK firmado EIP-191 por nodo hacia `/node/ack-received` en los 3 nodos AHB
    let mut ack_sigs = Vec::new();
    for party_id in 0u8..3 {
        let msg = canonical_ack_auth_message(&deal.id, party_id);
        let sig = sign_eip191_sync(&beto_signer, &msg).unwrap();
        ack_sigs.push(json!({ "partyId": party_id, "signature": sig }));
    }
    let acked: DealRecord = beto
        .post(format!(
            "{}/api/v1/deals/{}/ack-release",
            harness.base_url, deal.id
        ))
        .json(&json!({
            "leg": "A",
            "txHash": format_bytes32_hex(&[0xee; 32]),
            "nodeSignatures": ack_sigs,
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert!(acked.leg_a.claimed);

    // Confirmar Claimed on-chain en ambas piernas -> dispara delete(self) automático en los 3 nodos
    {
        let mut st = harness.chain_state.write().await;
        st.locks.get_mut(&lock_id_a).unwrap().status = ICambalacheHTLC::LockStatus::CLAIMED;
        st.locks.get_mut(&lock_id_b).unwrap().status = ICambalacheHTLC::LockStatus::CLAIMED;
    }

    // Esperar delete(self) automático + webhook AHB_CLUSTER_DESTROYED -> DESTROYED
    let destroyed = wait_deal_state(
        &ana,
        &harness.base_url,
        &deal.id,
        DealState::Destroyed,
        Duration::from_secs(12),
    )
    .await;
    assert!(destroyed.destroyed_at.is_some());
    assert_eq!(u_a.address, destroyed.party_a);

    // Inspección directa de SQLite confirmando purga `ephemeral` y 0 bytes de secretos (`SRV-DEAL-002`, `SRV-DEAL-003`)
    let conn = Connection::open(&harness.db_path).unwrap();
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");

    struct PurgedDealAuditRow {
        state: String,
        description: Option<String>,
        verification_condition: Option<String>,
        verifier: Option<String>,
        hashlock_a: Option<String>,
        hashlock_b: Option<String>,
        ahb_cluster_ref: Option<String>,
        destroyed_at: Option<String>,
    }

    let audit: PurgedDealAuditRow = conn
        .query_row(
            "SELECT state, description, verification_condition, verifier,
                    hashlock_a, hashlock_b, ahb_cluster_ref, destroyed_at
             FROM deals WHERE id = ?1",
            [&deal.id],
            |r| {
                Ok(PurgedDealAuditRow {
                    state: r.get(0)?,
                    description: r.get(1)?,
                    verification_condition: r.get(2)?,
                    verifier: r.get(3)?,
                    hashlock_a: r.get(4)?,
                    hashlock_b: r.get(5)?,
                    ahb_cluster_ref: r.get(6)?,
                    destroyed_at: r.get(7)?,
                })
            },
        )
        .unwrap();

    assert_eq!(audit.state, "DESTROYED");
    assert!(audit.description.is_none(), "description debe purgarse en ephemeral");
    assert!(audit.verification_condition.is_none(), "verification_condition debe purgarse");
    assert!(audit.verifier.is_none(), "verifier debe purgarse");
    assert!(audit.hashlock_a.is_none(), "hashlock_a debe purgarse");
    assert!(audit.hashlock_b.is_none(), "hashlock_b debe purgarse");
    assert!(audit.ahb_cluster_ref.is_none(), "ahb_cluster_ref debe purgarse");
    assert!(audit.destroyed_at.is_some());

    // Verificar en bytes crudos del archivo SQLite que no quedó ningún preimage, share, ciphertext ni texto purgado
    let raw_bytes = std::fs::read(&harness.db_path).unwrap();
    let raw_lossy = String::from_utf8_lossy(&raw_bytes).to_ascii_lowercase();
    assert!(!raw_lossy.contains(&secret_desc.to_ascii_lowercase()));
    assert!(!raw_lossy.contains(&secret_cond.to_ascii_lowercase()));
    for secret_hex in &tracked_secrets_hex {
        let lower = secret_hex.to_ascii_lowercase();
        assert!(!raw_lossy.contains(&lower), "secreto hex encontrado en SQLite");
        let raw_secret = hex::decode(&lower).unwrap();
        assert!(
            !raw_bytes.windows(raw_secret.len()).any(|w| w == raw_secret.as_slice()),
            "secreto binario encontrado en SQLite"
        );
    }
}

#[tokio::test]
async fn e2e_servicio_garantia_mutua_rejected_with_live_sse_and_cancel_minimal_mode() {
    // Parte 1: servicio + garantia_mutua + veredicto rechazado + eventos SSE en vivo
    let harness = spawn_test_server(HarnessOptions {
        retention_mode: RetentionMode::Ephemeral,
        ..HarnessOptions::default()
    })
    .await;

    let ana_signer = test_signer(1);
    let beto_signer = test_signer(2);
    let carlos_signer = test_signer(3);

    let ana = cookie_client();
    let beto = cookie_client();
    let carlos = cookie_client();

    let _ = login_ok(&ana, &harness.base_url, &ana_signer).await;
    let u_b = login_ok(&beto, &harness.base_url, &beto_signer).await;
    let u_v = login_ok(&carlos, &harness.base_url, &carlos_signer).await;

    let deal: DealRecord = ana
        .post(format!("{}/api/v1/deals", harness.base_url))
        .json(&json!({
            "kind": "servicio",
            "settlementMode": "garantia_mutua",
            "title": "Diseño e instalación solar",
            "description": "Instalación de 4 paneles con pruebas de carga",
            "verificationCondition": "Ingeniero certifica generación nominal",
            "partyBAddress": u_b.address,
            "verifierAddress": u_v.address,
            "legA": { "token": Address::ZERO.to_checksum(None), "amountWei": "300000000000000000" },
            "legB": { "token": Address::ZERO.to_checksum(None), "amountWei": "300000000000000000" },
            "timelockDurationSecs": 300
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();

    // Abrir suscripción SSE en vivo antes de accept
    let sse_events = Arc::new(Mutex::new(Vec::<String>::new()));
    let sse_events_bg = Arc::clone(&sse_events);
    let sse_client = ana.clone();
    let sse_url = format!("{}/api/v1/deals/{}/events", harness.base_url, deal.id);
    let sse_task = tokio::spawn(async move {
        let mut resp = sse_client.get(&sse_url).send().await.unwrap();
        assert_eq!(resp.status(), reqwest::StatusCode::OK);
        let mut buf = String::new();
        while let Ok(Some(chunk)) = resp.chunk().await {
            buf.push_str(&String::from_utf8_lossy(&chunk));
            while let Some(pos) = buf.find('\n') {
                let line = buf[..pos].trim_end_matches('\r').to_string();
                buf.drain(..=pos);
                if let Some(ev) = line.strip_prefix("event:") {
                    let name = ev.trim().to_string();
                    if !name.is_empty() {
                        sse_events_bg.lock().await.push(name);
                    }
                }
            }
        }
    });
    tokio::time::sleep(Duration::from_millis(80)).await;

    let deal: DealRecord = beto
        .post(format!("{}/api/v1/deals/{}/accept", harness.base_url, deal.id))
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();

    // En garantia_mutua: Beto envía pierna A, Ana envía pierna B
    let mut tracked = Vec::new();
    let pre_a = Preimage::random(&mut OsRng);
    let pre_b = Preimage::random(&mut OsRng);
    let hl_a = sha256_preimage(pre_a.as_bytes());
    let hl_b = sha256_preimage(pre_b.as_bytes());
    let _ = submit_all_3_shares(
        &beto,
        &harness.base_url,
        &deal,
        AhbDealLeg::A,
        &beto_signer,
        &pre_a,
        &hl_a,
        &mut tracked,
    )
    .await;
    let _ = submit_all_3_shares(
        &ana,
        &harness.base_url,
        &deal,
        AhbDealLeg::B,
        &ana_signer,
        &pre_b,
        &hl_b,
        &mut tracked,
    )
    .await;

    let deal = wait_deal_state(
        &ana,
        &harness.base_url,
        &deal.id,
        DealState::FundingPending,
        Duration::from_secs(20),
    )
    .await;

    let lock_a = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: ANVIL_CHAIN_ID,
        contract: harness.htlc_contract,
        sender: ana_signer.address(),
        recipient: ana_signer.address(),
        token: Address::ZERO,
        amount: U256::from(300_000_000_000_000_000u128),
        hashlock: hl_a,
        timelock: deal.leg_a.timelock_unix,
        salt: [0x51; 32],
    });
    let lock_b = compute_evm_lock_id(&EvmLockIdParams {
        chain_id: ANVIL_CHAIN_ID,
        contract: harness.htlc_contract,
        sender: beto_signer.address(),
        recipient: beto_signer.address(),
        token: Address::ZERO,
        amount: U256::from(300_000_000_000_000_000u128),
        hashlock: hl_b,
        timelock: deal.leg_b.timelock_unix,
        salt: [0x52; 32],
    });
    {
        let mut st = harness.chain_state.write().await;
        st.locks.insert(
            lock_a,
            ICambalacheHTLC::Lock {
                sender: ana_signer.address(),
                recipient: ana_signer.address(),
                token: Address::ZERO,
                amount: U256::from(300_000_000_000_000_000u128),
                hashlock: FixedBytes::from(hl_a),
                timelock: deal.leg_a.timelock_unix,
                status: ICambalacheHTLC::LockStatus::LOCKED,
            },
        );
        st.locks.insert(
            lock_b,
            ICambalacheHTLC::Lock {
                sender: beto_signer.address(),
                recipient: beto_signer.address(),
                token: Address::ZERO,
                amount: U256::from(300_000_000_000_000_000u128),
                hashlock: FixedBytes::from(hl_b),
                timelock: deal.leg_b.timelock_unix,
                status: ICambalacheHTLC::LockStatus::LOCKED,
            },
        );
    }

    ana.post(format!("{}/api/v1/deals/{}/htlcs", harness.base_url, deal.id))
        .json(&json!({
            "leg": "A",
            "lockId": format_bytes32_hex(&lock_a),
            "txHash": format_bytes32_hex(&[0x61; 32]),
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();
    beto.post(format!("{}/api/v1/deals/{}/htlcs", harness.base_url, deal.id))
        .json(&json!({
            "leg": "B",
            "lockId": format_bytes32_hex(&lock_b),
            "txHash": format_bytes32_hex(&[0x62; 32]),
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();

    // Verificador firma `rechazado` (decision = 2) -> delete(self) inmediato sin liberar fragmentos
    let block_ts = harness.chain_state.read().await.block_timestamp;
    let commitment = compute_deal_commitment(
        &deal.id,
        &hl_a,
        &hl_b,
        ana_signer.address(),
        beto_signer.address(),
        carlos_signer.address(),
    );
    let reject_v = sign_verdict_sync(
        &carlos_signer,
        ANVIL_CHAIN_ID,
        harness.htlc_contract,
        commitment,
        hl_a,
        hl_b,
        2,
        block_ts,
        block_ts + 600,
    )
    .unwrap();
    carlos
        .post(format!(
            "{}/api/v1/deals/{}/verdict",
            harness.base_url, deal.id
        ))
        .json(&json!({
            "decision": 2,
            "issuedAt": reject_v.issued_at,
            "expiresAt": reject_v.expires_at,
            "signature": reject_v.signature,
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();

    // Jamás se liberan fragmentos en rechazo
    let release_attempt = ana
        .get(format!(
            "{}/api/v1/deals/{}/release",
            harness.base_url, deal.id
        ))
        .send()
        .await
        .unwrap();
    assert!(!release_attempt.status().is_success());

    let destroyed = wait_deal_state(
        &ana,
        &harness.base_url,
        &deal.id,
        DealState::Destroyed,
        Duration::from_secs(12),
    )
    .await;
    assert_eq!(destroyed.verdict_decision, Some(2));

    // Dar breve margen para drenar el evento final SSE
    tokio::time::sleep(Duration::from_millis(150)).await;
    sse_task.abort();

    let captured = sse_events.lock().await.clone();
    assert!(captured.iter().any(|e| e == "DEAL_UPDATED"), "SSE: {captured:?}");
    assert!(captured.iter().any(|e| e == "MPC_VERIFIED"), "SSE: {captured:?}");
    assert!(captured.iter().any(|e| e == "HTLCS_LOCKED"), "SSE: {captured:?}");
    assert!(captured.iter().any(|e| e == "REJECTED"), "SSE: {captured:?}");
    assert!(
        captured.iter().any(|e| e == "AHB_NODE_SELF_DESTRUCTING"),
        "SSE: {captured:?}"
    );
    assert!(
        captured.iter().any(|e| e == "AHB_CLUSTER_DESTROYED"),
        "SSE: {captured:?}"
    );

    // Parte 2: cancelación con AHB activo en modo `RETENTION_MODE=minimal`
    let harness_min = spawn_test_server(HarnessOptions {
        retention_mode: RetentionMode::Minimal,
        ..HarnessOptions::default()
    })
    .await;
    let ana_m = cookie_client();
    let beto_m = cookie_client();
    let _ = login_ok(&ana_m, &harness_min.base_url, &ana_signer).await;
    let u_bm = login_ok(&beto_m, &harness_min.base_url, &beto_signer).await;

    let cancel_deal: DealRecord = ana_m
        .post(format!("{}/api/v1/deals", harness_min.base_url))
        .json(&json!({
            "kind": "activo_por_activo",
            "settlementMode": "intercambio",
            "title": "Cancelación temprana",
            "description": "Resumen histórico conservado en modo minimal",
            "verificationCondition": "Confirmación mutua",
            "partyBAddress": u_bm.address,
            "verifierAddress": carlos_signer.address().to_checksum(None),
            "legA": { "token": Address::ZERO.to_checksum(None), "amountWei": "100000000000000000" },
            "legB": { "token": Address::ZERO.to_checksum(None), "amountWei": "100000000000000000" },
            "timelockDurationSecs": 240
        }))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();

    beto_m
        .post(format!(
            "{}/api/v1/deals/{}/accept",
            harness_min.base_url, cancel_deal.id
        ))
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap();

    let cancelled: DealRecord = ana_m
        .post(format!(
            "{}/api/v1/deals/{}/cancel",
            harness_min.base_url, cancel_deal.id
        ))
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(cancelled.state, DealState::Destroyed);
    assert_eq!(
        cancelled.description,
        "Resumen histórico conservado en modo minimal"
    );
}
