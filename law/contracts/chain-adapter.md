# Adaptador Rust agnóstico de cadena

**ID:** `LAW-CONTRACTS-ADAPTER`  
Volver a [law/contracts/index.md](./index.md).

---

## CONT-ADAPT-001 — Puerto de solo lectura `HtlcReader`
- **ID:** `CONT-ADAPT-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`crates/cambalache-htlc/` expone el trait `HtlcReader` (operaciones de consulta `get_lock` y `current_block_timestamp`) implementado para EVM con `alloy` (`EvmHtlcAdapter`) y tipado con `ChainKind` preparado para añadir Solana en v2. Ningún componente del servidor o del **AHB** firma transacciones de fondos.

**Razón:** Mantiene la arquitectura preparada para soporte multi-cadena sin violar `CAMB-PRIN-001`.

---

## CONT-ADAPT-002 — Verificación en Foundry y herramienta de recuperación
- **ID:** `CONT-ADAPT-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

La suite de contratos incluye pruebas unitarias, fuzzing de `preimages` y montos, invariante de conservación de fondos, contrato `MockERC20.sol` exclusivo para desarrollo local y scripts reproducibles `Deploy.s.sol` y `Recover.s.sol` para reclamar o reembolsar sin depender del servidor Cambalache.

**Razón:** Demuestra de forma verificable `CAMB-PRIN-001` y `CAMB-PRIN-003`.
