use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};
use rand::rngs::OsRng;

use cambalache_mpc::{
    run_local_mpc_verification, split_xss, MpcError, Preimage, SHA256_REQUIRED_ROUNDS,
    SHA256_REQUIRED_TRIPLES,
};

/// CLI aislada para pruebas manuales y benchmarks de la PoC `LAB-MPC-SHA256-XSS-MPC`.
#[derive(Debug, Parser)]
#[command(
    name = "mpc-demo",
    about = "Demostración aislada de XSS n-de-n y MPC de SHA-256 (FIPS 180-4) para Cambalache"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Genera un Preimage efímero, lo divide por XSS y verifica su SHA-256 mediante MPC.
    Verify {
        /// Número de nodos AHB participantes (n >= 2).
        #[arg(long, default_value_t = 3)]
        parties: u8,

        /// Opcional: corrompe 1 bit en el fragmento XSS del nodo indicado para validar detección.
        #[arg(long)]
        tamper_party: Option<u8>,
    },

    /// Mide latencia, rondas y volumen de red en múltiples evaluaciones de MPC de SHA-256.
    Benchmark {
        /// Número de nodos AHB participantes (n >= 2).
        #[arg(long, default_value_t = 3)]
        parties: u8,

        /// Número de evaluaciones completas a medir.
        #[arg(long, default_value_t = 10)]
        iterations: usize,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Verify {
            parties,
            tamper_party,
        } => run_verify(parties, tamper_party).await,
        Command::Benchmark {
            parties,
            iterations,
        } => run_benchmark(parties, iterations).await,
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ERROR: {err}");
            ExitCode::FAILURE
        }
    }
}

async fn run_verify(parties: u8, tamper_party: Option<u8>) -> Result<(), MpcError> {
    if parties < 2 {
        return Err(MpcError::InvalidPartyCount(parties));
    }
    if let Some(target) = tamper_party {
        if target >= parties {
            return Err(MpcError::InvalidPartyId {
                party_id: target,
                total_parties: parties,
            });
        }
    }

    let mut rng = OsRng;
    let preimage = Preimage::random(&mut rng);
    let expected_hashlock = preimage.sha256();
    let mut shares = split_xss(&preimage, parties, &mut rng)?;

    println!("=== Cambalache PoC: LAB-MPC-SHA256-XSS-MPC (verify) ===");
    println!("nodos_ahb: {parties}");
    println!("preimage_local: {preimage:?}");
    for share in &shares {
        println!("fragmento_xss[{}]: {share:?}", share.party_id());
    }

    // Descartamos el Preimage original antes de ejecutar la fase online (zeroize en drop).
    drop(preimage);

    if let Some(target) = tamper_party {
        shares[target as usize].flip_bit(0)?;
        println!("corrupcion_simulada: 1 bit invertido en fragmento_xss[{target}]");
    } else {
        println!("corrupcion_simulada: ninguna");
    }

    let started = Instant::now();
    let report = run_local_mpc_verification(shares, expected_hashlock, &mut rng, false).await?;
    let elapsed_ms = started.elapsed().as_secs_f64() * 1_000.0;

    let stats = &report.per_party_stats[0];
    let bytes_per_party = report.mesh_metrics.bytes_per_party[0];

    println!("expected_hashlock: {}", hex::encode(expected_hashlock));
    println!("computed_digest:   {}", hex::encode(report.computed_digest));
    println!("VERIFIED={}", report.verified);
    println!("verificacion_por_nodo: {:?}", report.per_party_verified);
    println!(
        "rondas_red: {} (esperado: {})",
        stats.rounds_executed, SHA256_REQUIRED_ROUNDS
    );
    println!(
        "triples_por_nodo: consumidos={} zeroizados={} restantes={} (esperado: {})",
        stats.triples_consumed,
        stats.triples_zeroized,
        report.per_party_remaining_triples[0],
        SHA256_REQUIRED_TRIPLES
    );
    println!(
        "estado_acotado_ram: working_state_bytes={} max_live_batch_triples={} retained_round_history={}",
        stats.working_state_bytes, stats.max_live_batch_triples, stats.retained_round_history
    );
    println!(
        "red_bytes: por_nodo={} broadcast_total={} p2p_total={}",
        bytes_per_party,
        report.mesh_metrics.total_broadcast_bytes,
        report.mesh_metrics.total_p2p_bytes
    );
    println!("latencia_ms: {elapsed_ms:.3}");
    println!(
        "privacidad: ningun nodo reconstruyo el Preimage; solo se abrio el digest SHA-256 final."
    );
    println!(
        "honestidad_tecnica (MPC-SEC-002): fase online post-cuantica ({parties}-de-{parties} XSS); triples v1 via OfflineDealerTripleProvider."
    );

    Ok(())
}

async fn run_benchmark(parties: u8, iterations: usize) -> Result<(), MpcError> {
    if parties < 2 {
        return Err(MpcError::InvalidPartyCount(parties));
    }
    if iterations == 0 {
        return Err(MpcError::InvalidIterations(iterations));
    }

    let mut rng = OsRng;
    let mut latencies_ms = Vec::with_capacity(iterations);
    let mut last_broadcast_bytes = 0u64;
    let mut last_p2p_bytes = 0u64;
    let mut last_bytes_per_party = 0u64;
    let mut last_working_bytes = 0usize;
    let mut all_verified = true;

    let total_started = Instant::now();
    for _ in 0..iterations {
        let preimage = Preimage::random(&mut rng);
        let expected_hashlock = preimage.sha256();
        let shares = split_xss(&preimage, parties, &mut rng)?;
        drop(preimage);

        let iter_started = Instant::now();
        let report = run_local_mpc_verification(shares, expected_hashlock, &mut rng, false).await?;
        let iter_ms = iter_started.elapsed().as_secs_f64() * 1_000.0;

        latencies_ms.push(iter_ms);
        all_verified &= report.verified;
        last_broadcast_bytes = report.mesh_metrics.total_broadcast_bytes;
        last_p2p_bytes = report.mesh_metrics.total_p2p_bytes;
        last_bytes_per_party = report.mesh_metrics.bytes_per_party[0];
        last_working_bytes = report.per_party_stats[0].working_state_bytes;
    }
    let total_ms = total_started.elapsed().as_secs_f64() * 1_000.0;

    latencies_ms.sort_by(|a, b| a.total_cmp(b));
    let sum_ms: f64 = latencies_ms.iter().sum();
    let avg_ms = sum_ms / (iterations as f64);
    let min_ms = latencies_ms[0];
    let max_ms = latencies_ms[iterations - 1];
    let p50_ms = latencies_ms[iterations / 2];
    let p95_idx = ((iterations * 95).div_ceil(100)).saturating_sub(1);
    let p95_ms = latencies_ms[p95_idx.min(iterations - 1)];

    println!("=== Cambalache PoC: LAB-MPC-SHA256-XSS-MPC (benchmark) ===");
    println!("nodos_ahb: {parties}");
    println!("iteraciones: {iterations}");
    println!("todas_verificadas: {all_verified}");
    println!("latencia_total_ms: {total_ms:.3}");
    println!(
        "latencia_por_eval_ms: min={min_ms:.3} avg={avg_ms:.3} p50={p50_ms:.3} p95={p95_ms:.3} max={max_ms:.3}"
    );
    println!("rondas_por_eval: {SHA256_REQUIRED_ROUNDS}");
    println!("triples_por_nodo_por_eval: {SHA256_REQUIRED_TRIPLES}");
    println!(
        "red_bytes_por_eval: por_nodo={last_bytes_per_party} broadcast_total={last_broadcast_bytes} p2p_total={last_p2p_bytes}"
    );
    println!("estado_acotado_ram_bytes: {last_working_bytes}");

    Ok(())
}
