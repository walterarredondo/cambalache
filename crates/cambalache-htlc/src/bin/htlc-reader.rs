//! Binario CLI de solo lectura `htlc-reader` para consultar bloqueos de `CambalacheHTLC.sol`
//! y la marca de tiempo de cadena directamente contra un RPC EVM (`CONT-ADAPT-001`).

use cambalache_htlc::{
    parse_bytes32_hex, parse_evm_address, ChainKind, EvmHtlcAdapter, HtlcReader, OnChainLock,
    OnChainLockStatus,
};
use clap::{Parser, Subcommand};
use serde::Serialize;

#[derive(Debug, Parser)]
#[command(
    name = "htlc-reader",
    about = "Consulta de solo lectura para bloqueos CambalacheHTLC en EVM (cero custodia)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Consulta un bloqueo por su lockId junto con el timestamp actual de la cadena.
    Lock {
        /// URL HTTP del nodo RPC EVM (p. ej. http://127.0.0.1:8545)
        #[arg(long)]
        rpc: String,
        /// Dirección del contrato CambalacheHTLC desplegado (0x...)
        #[arg(long)]
        contract: String,
        /// Identificador del bloqueo de 32 bytes en hexadecimal (0x...)
        #[arg(long = "lock-id")]
        lock_id: String,
    },
    /// Consulta el timestamp Unix actual del bloque más reciente y el chainId.
    Timestamp {
        /// URL HTTP del nodo RPC EVM (p. ej. http://127.0.0.1:8545)
        #[arg(long)]
        rpc: String,
        /// Dirección del contrato CambalacheHTLC desplegado (0x...)
        #[arg(long)]
        contract: String,
    },
}

#[derive(Debug, Serialize)]
struct LockReport {
    chain: ChainKind,
    contract: String,
    current_block_timestamp: u64,
    claimable_now: bool,
    refundable_now: bool,
    lock: OnChainLock,
}

#[derive(Debug, Serialize)]
struct TimestampReport {
    chain: ChainKind,
    contract: String,
    current_block_timestamp: u64,
}

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    match cli.command {
        Command::Lock {
            rpc,
            contract,
            lock_id,
        } => {
            let contract_addr = parse_evm_address(&contract)?;
            let lock_id_bytes = parse_bytes32_hex(&lock_id)?;
            let adapter = EvmHtlcAdapter::connect(&rpc, contract_addr).await?;

            let current_ts = adapter.current_block_timestamp().await?;
            let lock = adapter.get_lock(lock_id_bytes).await?;

            let claimable_now =
                lock.status == OnChainLockStatus::Locked && current_ts < lock.timelock_unix;
            let refundable_now =
                lock.status == OnChainLockStatus::Locked && current_ts >= lock.timelock_unix;

            let report = LockReport {
                chain: adapter.chain_kind(),
                contract: adapter.contract_address().to_checksum(None),
                current_block_timestamp: current_ts,
                claimable_now,
                refundable_now,
                lock,
            };

            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Command::Timestamp { rpc, contract } => {
            let contract_addr = parse_evm_address(&contract)?;
            let adapter = EvmHtlcAdapter::connect(&rpc, contract_addr).await?;
            let current_ts = adapter.current_block_timestamp().await?;

            let report = TimestampReport {
                chain: adapter.chain_kind(),
                contract: adapter.contract_address().to_checksum(None),
                current_block_timestamp: current_ts,
            };

            println!("{}", serde_json::to_string_pretty(&report)?);
        }
    }

    Ok(())
}
