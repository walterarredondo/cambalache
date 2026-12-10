# Ley — Módulo `contracts`

**ID:** `LAW-CONTRACTS`  
Volver a [law/index.md](../index.md) · Estado actual en [atlas/contracts/index.md](../../atlas/contracts/index.md).

## Propósito

Especificar el contrato inteligente **HTLC** inmutable y sin custodia sobre EVM (`CambalacheHTLC.sol`) y el adaptador de lectura en Rust agnóstico de cadena que utilizan el **AHB** y el servidor Cambalache (`CAMB-PRIN-001`, `CAMB-PRIN-002`, `CAMB-PRIN-003`, `CAMB-PRIN-004`, `CAMB-PRIN-008`).

## Documentos normativos

| Tema | Archivo | ID |
|---|---|---|
| Contrato HTLC en EVM | [htlc-evm.md](./htlc-evm.md) | `LAW-CONTRACTS-HTLC` |
| Adaptador Rust agnóstico de cadena | [chain-adapter.md](./chain-adapter.md) | `LAW-CONTRACTS-ADAPTER` |

## Referencias

- PoC aislada prevista: `lab/contracts/htlc-evm/` (`LAB-CONTRACTS-HTLC-EVM`).
- Destino integrado previsto: `contracts/evm/` y `crates/cambalache-htlc/`.
- Decisión marco: [ADR-CAMB-0002](../cambalache/decisions/0002-especificacion-v1.md).
