use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use alloy::network::EthereumWallet;
use alloy::primitives::{Address, FixedBytes, U256};
use alloy::providers::{Provider, ProviderBuilder};
use alloy::signers::local::PrivateKeySigner;
use alloy::sol;
use cambalache_ahb_orchestrator::{
    canonical_release_auth_message, canonical_share_auth_message, compute_deal_commitment,
    decode_hex_fixed, encode_hex_0x, encrypt_share_for_node, sign_eip191_sync, sign_verdict_sync,
    AhbClusterHandle, AhbClusterSpec, AhbRuntimeDriver, DealLeg, DockerAhbConfig, DockerAhbDriver,
    NodeInfoResponse, NodeState, ProcessAhbDriver, RegisterHtlcsRequest, ReleaseResponse,
    SettlementMode, SubmitShareRequest,
};
use cambalache_htlc::{
    compute_evm_lock_id, format_bytes32_hex, parse_evm_address, EvmHtlcAdapter, EvmLockIdParams,
    HtlcReader, OnChainLockStatus,
};
use cambalache_mpc::{reconstruct_xss, split_xss, Preimage, XssShare};
use clap::{Parser, ValueEnum};
use rand_core::OsRng;

sol! {
    #[sol(rpc)]
    interface ICambalacheHTLCWrite {
        function lockNative(
            address recipient,
            bytes32 hashlock,
            uint64 timelock,
            bytes32 salt
        ) external payable returns (bytes32 lockId);

        function claim(bytes32 lockId, bytes32 preimage) external;
        function refund(bytes32 lockId) external;
    }
}

/// Cuentas deterministas públicas de desarrollo de Anvil (exclusivas para pruebas locales efímeras).
const ANVIL_DEV_KEYS: [&str; 3] = [
    // Cuenta #0 (Parte A / Comprador) — clave pública estándar de desarrollo local de Foundry/Anvil
    "0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80",
    // Cuenta #1 (Parte B / Vendedor)
    "0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d",
    // Cuenta #2 (Verificador)
    "0x5de4111afa1a4b94908f83103eb1f1706367c2e68ca870fc3fb9a804cdab365a",
];

#[derive(Debug, Clone, Copy, ValueEnum)]
enum DriverArg {
    Process,
    Docker,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ScenarioArg {
    Approve,
    Reject,
}

#[derive(Debug, Parser)]
#[command(
    name = "ahb-demo",
    about = "Demostración reproducible de extremo a extremo del clúster efímero AHB contra Anvil"
)]
struct Cli {
    /// Runtime para los 3 nodos efímeros AHB: `process` o `docker`.
    #[arg(long, value_enum, default_value_t = DriverArg::Process)]
    driver: DriverArg,

    /// Escenario del Verificador: `approve` (liberación + claim + delete(self)) o `reject` (delete(self) inmediato + refund).
    #[arg(long, value_enum, default_value_t = ScenarioArg::Approve)]
    scenario: ScenarioArg,

    /// URL RPC EVM accesible desde el host (p. ej. http://127.0.0.1:8545).
    #[arg(long, default_value = "http://127.0.0.1:8545")]
    rpc_url: String,

    /// URL RPC EVM accesible desde dentro de los contenedores Docker (opcional; por defecto usa --rpc-url).
    #[arg(long)]
    docker_rpc_url: Option<String>,

    /// Red Docker auxiliar opcional para que los contenedores alcancen el servicio Anvil.
    #[arg(long)]
    docker_network: Option<String>,

    /// Imagen Docker del nodo efímero AHB.
    #[arg(long, default_value = "cambalache-ahb-node:lab")]
    image: String,

    /// Dirección del contrato `CambalacheHTLC` ya desplegado en Anvil.
    #[arg(long)]
    htlc_contract: String,

    /// Identificador único del trato (opcional; si se omite se genera uno con timestamp).
    #[arg(long)]
    deal_id: Option<String>,

    /// Margen de seguridad en segundos (`SAFETY_MARGIN_SECS`).
    #[arg(long, default_value_t = 60)]
    safety_margin_secs: u64,

    /// Duración del timelock en segundos respecto al bloque actual.
    #[arg(long, default_value_t = 300)]
    timelock_duration_secs: u64,
}

fn print_docker_evidence(title: &str, deal_id: &str, include_stopped: bool) {
    println!("\n--- {title} ---");
    let filter = format!("label=cambalache.deal_id={deal_id}");

    let mut ps_args = vec!["ps"];
    if include_stopped {
        ps_args.push("-a");
    }
    ps_args.extend([
        "--filter",
        &filter,
        "--format",
        "table {{.Names}}\t{{.Status}}\t{{.Image}}\t{{.Ports}}",
    ]);

    if let Ok(out) = Command::new("docker").args(&ps_args).output() {
        let cmd_str = format!("docker {}", ps_args.join(" "));
        println!("$ {cmd_str}");
        print!("{}", String::from_utf8_lossy(&out.stdout));
    }

    if let Ok(out) = Command::new("docker")
        .args([
            "network",
            "ls",
            "--filter",
            &filter,
            "--format",
            "table {{.Name}}\t{{.Driver}}",
        ])
        .output()
    {
        println!("$ docker network ls --filter {filter}");
        print!("{}", String::from_utf8_lossy(&out.stdout));
    }
}

async fn poll_all_nodes_state(
    http: &reqwest::Client,
    handle: &AhbClusterHandle,
    target: NodeState,
    timeout: Duration,
) -> Result<Vec<NodeInfoResponse>, String> {
    let deadline = tokio::time::Instant::now() + timeout;
    loop {
        let mut infos = Vec::with_capacity(handle.nodes.len());
        let mut all_match = true;
        for node in &handle.nodes {
            let url = format!("{}/node/info", node.host_url);
            match http.get(&url).send().await {
                Ok(resp) if resp.status().is_success() => {
                    let info: NodeInfoResponse =
                        resp.json().await.map_err(|e| format!("JSON /node/info: {e}"))?;
                    if info.state != target {
                        all_match = false;
                    }
                    infos.push(info);
                }
                _ => {
                    all_match = false;
                }
            }
        }
        if all_match && infos.len() == handle.nodes.len() {
            return Ok(infos);
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(format!(
                "tiempo agotado esperando estado {target:?} en los 3 nodos (último: {:?})",
                infos.iter().map(|i| (i.party_id, i.state)).collect::<Vec<_>>()
            ));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    let htlc_contract = parse_evm_address(&cli.htlc_contract)?;
    let reader = EvmHtlcAdapter::connect(&cli.rpc_url, htlc_contract).await?;
    let chain_id = match reader.chain_kind() {
        cambalache_htlc::ChainKind::Evm { chain_id } => chain_id,
    };
    let now_ts = reader.current_block_timestamp().await?;
    let timelock_a = now_ts + cli.timelock_duration_secs;
    let timelock_b = now_ts + cli.timelock_duration_secs;

    let signer_a: PrivateKeySigner = ANVIL_DEV_KEYS[0].parse()?;
    let signer_b: PrivateKeySigner = ANVIL_DEV_KEYS[1].parse()?;
    let signer_v: PrivateKeySigner = ANVIL_DEV_KEYS[2].parse()?;

    let party_a = signer_a.address();
    let party_b = signer_b.address();
    let verifier = signer_v.address();

    let amount_a = U256::from(1_000_000_000_000_000_000u128); // 1 ETH
    let amount_b = U256::from(500_000_000_000_000_000u128); // 0.5 ETH

    let deal_id = cli.deal_id.clone().unwrap_or_else(|| {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let scen = match cli.scenario {
            ScenarioArg::Approve => "approve",
            ScenarioArg::Reject => "reject",
        };
        format!("deal-lab-{scen}-{secs}")
    });

    println!("=== Cambalache AHB Demo ({:?} / {:?}) ===", cli.driver, cli.scenario);
    println!("deal_id       : {deal_id}");
    println!("chain_id      : {chain_id}");
    println!("htlc_contract : {}", htlc_contract.to_checksum(None));
    println!("party_a       : {}", party_a.to_checksum(None));
    println!("party_b       : {}", party_b.to_checksum(None));
    println!("verifier      : {}", verifier.to_checksum(None));
    println!("block_ts      : {now_ts} | timelock_a={timelock_a} | timelock_b={timelock_b}");

    let spec = AhbClusterSpec {
        deal_id: deal_id.clone(),
        chain_id,
        rpc_url: cli.rpc_url.clone(),
        htlc_contract,
        party_a,
        party_b,
        verifier,
        settlement_mode: SettlementMode::Intercambio,
        expected_token_a: None,
        expected_amount_a: amount_a.to_string(),
        expected_token_b: None,
        expected_amount_b: amount_b.to_string(),
        timelock_a,
        timelock_b,
        safety_margin_secs: cli.safety_margin_secs,
        callback_event_url: None,
        callback_hmac_secret: "cambalache-demo-hmac-secret".to_string(),
        watcher_poll_ms: 400,
        ack_grace_ms: 400,
    };

    let driver: Arc<dyn AhbRuntimeDriver> = match cli.driver {
        DriverArg::Process => Arc::new(ProcessAhbDriver::discover()?),
        DriverArg::Docker => {
            let cfg = DockerAhbConfig {
                image: cli.image.clone(),
                extra_network: cli.docker_network.clone(),
                container_rpc_url: cli.docker_rpc_url.clone(),
                container_callback_url: None,
                ..Default::default()
            };
            Arc::new(DockerAhbDriver::connect(cfg).await?)
        }
    };

    // 1. Levantar clúster efímero AHB (3 nodos)
    println!("\n[1/7] Levantando clúster efímero AHB de 3 nodos...");
    let handle = driver.spawn_cluster(&spec).await?;
    for n in &handle.nodes {
        println!(
            "  nodo {}: {} -> host={} peer={} x25519={}..",
            n.party_id,
            n.name,
            n.host_url,
            n.peer_url,
            &n.x25519_pubkey[..18]
        );
    }

    if matches!(cli.driver, DriverArg::Docker) {
        print_docker_evidence("EVIDENCIA DOCKER DURANTE EL TRATO (3 contenedores activos)", &deal_id, false);
    }

    let result = run_deal_flow(
        &cli,
        &handle,
        &reader,
        htlc_contract,
        chain_id,
        &signer_a,
        &signer_b,
        &signer_v,
        amount_a,
        amount_b,
        timelock_a,
        timelock_b,
    )
    .await;

    // Siempre limpiar contenedores / procesos incluso si algo falla
    let destroy_report = match &result {
        Ok(()) => {
            println!("\n[7/7] Esperando delete(self) y eliminando infraestructura temporal...");
            driver
                .wait_and_cleanup(&handle, None, Duration::from_secs(10))
                .await?
        }
        Err(_) => driver.force_destroy(&handle, None).await?,
    };

    println!(
        "AHB_CLUSTER_DESTROYED: driver={} clean_exit={} forced_kill={} nodes={} network={:?}",
        destroy_report.driver_kind,
        destroy_report.clean_exit_count,
        destroy_report.forced_kill_count,
        destroy_report.destroyed_nodes.len(),
        destroy_report.removed_network
    );

    if matches!(cli.driver, DriverArg::Docker) {
        print_docker_evidence(
            "EVIDENCIA DOCKER TRAS delete(self) (0 contenedores y 0 redes residuales)",
            &deal_id,
            true,
        );
    }

    result?;
    println!("\nDEMO COMPLETADA CON EXITO.");
    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn run_deal_flow(
    cli: &Cli,
    handle: &AhbClusterHandle,
    reader: &EvmHtlcAdapter,
    htlc_contract: Address,
    chain_id: u64,
    signer_a: &PrivateKeySigner,
    signer_b: &PrivateKeySigner,
    signer_v: &PrivateKeySigner,
    amount_a: U256,
    amount_b: U256,
    timelock_a: u64,
    timelock_b: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let http = reqwest::Client::builder()
        .tcp_nodelay(true)
        .timeout(Duration::from_secs(15))
        .build()?;

    let party_a = signer_a.address();
    let party_b = signer_b.address();
    let verifier = signer_v.address();

    // 2. Generar Preimages en cliente, dividir por XSS (3-de-3) y entregar cifrados E2EE
    println!("\n[2/7] Generando Preimages localmente ({:?}), dividiendo por XSS (3-de-3) y cifrando E2EE...", Preimage::new([0u8; 32]));
    let preimage_a = Preimage::random(&mut OsRng);
    let preimage_b = Preimage::random(&mut OsRng);
    let hashlock_a = preimage_a.sha256();
    let hashlock_b = preimage_b.sha256();
    let shares_a = split_xss(&preimage_a, 3, &mut OsRng)?;
    let shares_b = split_xss(&preimage_b, 3, &mut OsRng)?;

    println!("  H_A = {}", format_bytes32_hex(&hashlock_a));
    println!("  H_B = {}", format_bytes32_hex(&hashlock_b));

    for node in &handle.nodes {
        let idx = node.party_id as usize;
        let node_x25519 = decode_hex_fixed::<32>(&node.x25519_pubkey, "x25519_pubkey")?;

        // Pierna A enviada por Parte A
        let env_a = encrypt_share_for_node(&shares_a[idx], &node_x25519, &handle.deal_id)?;
        let msg_a = canonical_share_auth_message(
            &handle.deal_id,
            node.party_id,
            DealLeg::A,
            &hashlock_a,
            &env_a.ephemeral_pubkey,
            &env_a.nonce,
            &env_a.ciphertext,
        );
        let sig_a = sign_eip191_sync(signer_a, &msg_a)?;
        let req_a = SubmitShareRequest {
            leg: DealLeg::A,
            hashlock_hex: format_bytes32_hex(&hashlock_a),
            sender_address: party_a.to_checksum(None),
            sender_signature_eip191: sig_a,
            e2ee_ephemeral_pubkey: encode_hex_0x(&env_a.ephemeral_pubkey),
            nonce: encode_hex_0x(&env_a.nonce),
            ciphertext: encode_hex_0x(&env_a.ciphertext),
        };
        let resp = http
            .post(format!("{}/node/shares", node.host_url))
            .json(&req_a)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(format!("falló envío share A al nodo {}: {}", node.party_id, resp.text().await?).into());
        }

        // Pierna B enviada por Parte B
        let env_b = encrypt_share_for_node(&shares_b[idx], &node_x25519, &handle.deal_id)?;
        let msg_b = canonical_share_auth_message(
            &handle.deal_id,
            node.party_id,
            DealLeg::B,
            &hashlock_b,
            &env_b.ephemeral_pubkey,
            &env_b.nonce,
            &env_b.ciphertext,
        );
        let sig_b = sign_eip191_sync(signer_b, &msg_b)?;
        let req_b = SubmitShareRequest {
            leg: DealLeg::B,
            hashlock_hex: format_bytes32_hex(&hashlock_b),
            sender_address: party_b.to_checksum(None),
            sender_signature_eip191: sig_b,
            e2ee_ephemeral_pubkey: encode_hex_0x(&env_b.ephemeral_pubkey),
            nonce: encode_hex_0x(&env_b.nonce),
            ciphertext: encode_hex_0x(&env_b.ciphertext),
        };
        let resp = http
            .post(format!("{}/node/shares", node.host_url))
            .json(&req_b)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(format!("falló envío share B al nodo {}: {}", node.party_id, resp.text().await?).into());
        }
    }

    // 3. Esperar MPC de SHA-256 real entre los 3 nodos
    println!("\n[3/7] Ejecutando MPC de SHA-256 real sobre HTTP firmado Ed25519 (2 x 1 607 rondas)...");
    let mpc_start = std::time::Instant::now();
    let infos = poll_all_nodes_state(&http, handle, NodeState::MpcVerified, Duration::from_secs(60))
        .await
        .map_err(|e| format!("MPC falló: {e}"))?;
    println!(
        "  MPC_VERIFIED=true en los 3 nodos en {:.2}s (certificados Ed25519 emitidos: {})",
        mpc_start.elapsed().as_secs_f64(),
        infos.iter().filter(|i| i.mpc_certificate.is_some()).count()
    );

    // 4. Bloquear ambos HTLCs on-chain en Anvil y registrarlos en los 3 nodos AHB
    println!("\n[4/7] Bloqueando HTLC_A (1 ETH) y HTLC_B (0.5 ETH) en CambalacheHTLC.sol...");
    let rpc_url_parsed = cli.rpc_url.parse()?;
    let provider_a = ProviderBuilder::new()
        .wallet(EthereumWallet::from(signer_a.clone()))
        .connect_http(rpc_url_parsed);
    let provider_b = ProviderBuilder::new()
        .wallet(EthereumWallet::from(signer_b.clone()))
        .connect_http(cli.rpc_url.parse()?);

    let contract_a = ICambalacheHTLCWrite::new(htlc_contract, &provider_a);
    let contract_b = ICambalacheHTLCWrite::new(htlc_contract, &provider_b);

    let salt_a = cambalache_htlc::sha256_preimage(&hashlock_a);
    let salt_b = cambalache_htlc::sha256_preimage(&hashlock_b);

    let tx_a = contract_a
        .lockNative(
            party_b,
            FixedBytes::from(hashlock_a),
            timelock_a,
            FixedBytes::from(salt_a),
        )
        .value(amount_a)
        .send()
        .await?
        .get_receipt()
        .await?;
    let tx_b = contract_b
        .lockNative(
            party_a,
            FixedBytes::from(hashlock_b),
            timelock_b,
            FixedBytes::from(salt_b),
        )
        .value(amount_b)
        .send()
        .await?
        .get_receipt()
        .await?;

    let lock_id_a = compute_evm_lock_id(&EvmLockIdParams {
        chain_id,
        contract: htlc_contract,
        sender: party_a,
        recipient: party_b,
        token: Address::ZERO,
        amount: amount_a,
        hashlock: hashlock_a,
        timelock: timelock_a,
        salt: salt_a,
    });
    let lock_id_b = compute_evm_lock_id(&EvmLockIdParams {
        chain_id,
        contract: htlc_contract,
        sender: party_b,
        recipient: party_a,
        token: Address::ZERO,
        amount: amount_b,
        hashlock: hashlock_b,
        timelock: timelock_b,
        salt: salt_b,
    });

    println!("  HTLC_A lockId={} tx={}", format_bytes32_hex(&lock_id_a), tx_a.transaction_hash);
    println!("  HTLC_B lockId={} tx={}", format_bytes32_hex(&lock_id_b), tx_b.transaction_hash);

    let reg_req = RegisterHtlcsRequest {
        lock_id_a: format_bytes32_hex(&lock_id_a),
        lock_id_b: format_bytes32_hex(&lock_id_b),
    };
    for node in &handle.nodes {
        let resp = http
            .post(format!("{}/node/htlcs/register", node.host_url))
            .json(&reg_req)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(format!("falló registro HTLC en nodo {}: {}", node.party_id, resp.text().await?).into());
        }
    }
    println!("  Los 3 nodos validaron independientemente ambos HTLCs on-chain -> AWAITING_VERIFIER");

    // 5. Veredicto EIP-712 binario del Verificador
    let decision_u8 = match cli.scenario {
        ScenarioArg::Approve => 1u8,
        ScenarioArg::Reject => 2u8,
    };
    let decision_label = if decision_u8 == 1 { "aprobado (1)" } else { "rechazado (2)" };
    println!("\n[5/7] Verificador firma veredicto binario EIP-712: {decision_label}...");

    let deal_commitment = compute_deal_commitment(
        &handle.deal_id,
        &hashlock_a,
        &hashlock_b,
        party_a,
        party_b,
        verifier,
    );
    let ts_now = reader.current_block_timestamp().await?;
    let verdict_req = sign_verdict_sync(
        signer_v,
        chain_id,
        htlc_contract,
        deal_commitment,
        hashlock_a,
        hashlock_b,
        decision_u8,
        ts_now,
        ts_now + 600,
    )?;

    for node in &handle.nodes {
        let resp = http
            .post(format!("{}/node/verdict", node.host_url))
            .json(&verdict_req)
            .send()
            .await?;
        if !resp.status().is_success() {
            return Err(format!("falló veredicto en nodo {}: {}", node.party_id, resp.text().await?).into());
        }
    }

    match cli.scenario {
        ScenarioArg::Approve => {
            // 6. Esperar consenso 3/3 -> RELEASED, reconstruir ambos Preimages y ejecutar claim() on-chain
            poll_all_nodes_state(&http, handle, NodeState::Released, Duration::from_secs(10))
                .await
                .map_err(|e| format!("consenso RELEASED falló: {e}"))?;
            println!("\n[6/7] Consenso 3/3 alcanzado (RELEASED). Recolectando fragmentos y reclamando HTLCs on-chain...");

            let mut rel_shares_a = Vec::with_capacity(3);
            let mut rel_shares_b = Vec::with_capacity(3);
            for node in &handle.nodes {
                let auth_msg = canonical_release_auth_message(&handle.deal_id, node.party_id);
                let sig = sign_eip191_sync(signer_a, &auth_msg)?;
                let resp = http
                    .get(format!("{}/node/release", node.host_url))
                    .header("x-cambalache-address", party_a.to_checksum(None))
                    .header("x-cambalache-signature", sig)
                    .send()
                    .await?;
                if !resp.status().is_success() {
                    return Err(format!("falló /node/release en nodo {}: {}", node.party_id, resp.text().await?).into());
                }
                let body: ReleaseResponse = resp.json().await?;
                let bytes_a = decode_hex_fixed::<32>(&body.share_a_hex, "share_a_hex")?;
                let bytes_b = decode_hex_fixed::<32>(&body.share_b_hex, "share_b_hex")?;
                rel_shares_a.push(XssShare::new(body.party_id, body.total_parties, bytes_a)?);
                rel_shares_b.push(XssShare::new(body.party_id, body.total_parties, bytes_b)?);
            }

            let recovered_a = reconstruct_xss(&rel_shares_a)?;
            let recovered_b = reconstruct_xss(&rel_shares_b)?;
            assert_eq!(recovered_a, preimage_a, "Preimage A reconstruido coincide");
            assert_eq!(recovered_b, preimage_b, "Preimage B reconstruido coincide");

            // Parte B reclama HTLC_A con X_A; Parte A reclama HTLC_B con X_B
            let claim_a = contract_b
                .claim(
                    FixedBytes::from(lock_id_a),
                    FixedBytes::from(*recovered_a.as_bytes()),
                )
                .send()
                .await?
                .get_receipt()
                .await?;
            let claim_b = contract_a
                .claim(
                    FixedBytes::from(lock_id_b),
                    FixedBytes::from(*recovered_b.as_bytes()),
                )
                .send()
                .await?
                .get_receipt()
                .await?;

            let st_a = reader.get_lock(lock_id_a).await?.status;
            let st_b = reader.get_lock(lock_id_b).await?.status;
            println!(
                "  claim HTLC_A status={st_a:?} tx={}",
                claim_a.transaction_hash
            );
            println!(
                "  claim HTLC_B status={st_b:?} tx={}",
                claim_b.transaction_hash
            );
            assert_eq!(st_a, OnChainLockStatus::Claimed);
            assert_eq!(st_b, OnChainLockStatus::Claimed);
        }
        ScenarioArg::Reject => {
            println!("\n[6/7] Veredicto RECHAZADO: verificando cero liberación de fragmentos y refund por timelock...");
            // Comprobar que ningún nodo entrega fragmentos (403 o conexión ya cerrada por delete(self) inmediato)
            for node in &handle.nodes {
                let auth_msg = canonical_release_auth_message(&handle.deal_id, node.party_id);
                let sig = sign_eip191_sync(signer_a, &auth_msg)?;
                if let Ok(resp) = http
                    .get(format!("{}/node/release", node.host_url))
                    .header("x-cambalache-address", party_a.to_checksum(None))
                    .header("x-cambalache-signature", sig)
                    .send()
                    .await
                {
                    assert!(
                        !resp.status().is_success(),
                        "un nodo rechazado jamás debe liberar fragmentos"
                    );
                }
            }

            // Avanzar reloj en Anvil y ejecutar refund de ambos HTLCs (CAMB-PRIN-003)
            let raw_provider = ProviderBuilder::new().connect_http(cli.rpc_url.parse()?);
            let _: serde_json::Value = raw_provider
                .raw_request("evm_increaseTime".into(), (cli.timelock_duration_secs + 10,))
                .await?;
            let _: serde_json::Value = raw_provider.raw_request("evm_mine".into(), ()).await?;

            let ref_a = contract_a
                .refund(FixedBytes::from(lock_id_a))
                .send()
                .await?
                .get_receipt()
                .await?;
            let ref_b = contract_b
                .refund(FixedBytes::from(lock_id_b))
                .send()
                .await?
                .get_receipt()
                .await?;

            let st_a = reader.get_lock(lock_id_a).await?.status;
            let st_b = reader.get_lock(lock_id_b).await?.status;
            println!(
                "  refund HTLC_A status={st_a:?} tx={}",
                ref_a.transaction_hash
            );
            println!(
                "  refund HTLC_B status={st_b:?} tx={}",
                ref_b.transaction_hash
            );
            assert_eq!(st_a, OnChainLockStatus::Refunded);
            assert_eq!(st_b, OnChainLockStatus::Refunded);
        }
    }

    Ok(())
}
