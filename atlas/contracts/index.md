# Atlas — Módulo `contracts` (estado actual)

**ID:** `ATLAS-CONTRACTS`  
Ley correspondiente: [law/contracts/index.md](../../law/contracts/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

PoC aislada `LAB-CONTRACTS-HTLC-EVM` implementada, auditada y en estado `verificado` (22 pruebas Foundry incluyendo fuzzing e invariantes de conservación de fondos, 9 pruebas Rust + `clippy` limpio y prueba manual completa en `anvil` efímero). Pendiente de aprobación explícita del usuario antes de integrar a `contracts/evm/` y `crates/cambalache-htlc/` (`CAMB-LAB-005`).

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [law/contracts/](../../law/contracts/index.md) | Activo | Reglas `CONT-HTLC-001`..`004`, `CONT-ADAPT-001`..`002` |
| [lab/contracts/htlc-evm/](../../lab/contracts/htlc-evm/README.md) | `verificado` | `CambalacheHTLC.sol` inmutable + `MockERC20.sol` + scripts `Deploy`/`Recover` + adaptador Rust `cambalache-htlc` (`alloy`) |
| `contracts/evm/` | Pendiente | Destino integrado del proyecto Foundry tras aprobación del usuario |
| `crates/cambalache-htlc/` | Pendiente | Destino integrado del adaptador Rust `HtlcReader` |

## PoCs en `lab/`

- [LAB-CONTRACTS-HTLC-EVM](../../lab/contracts/htlc-evm/README.md) (`verificado`) — Contrato HTLC inmutable en EVM y adaptador Rust `HtlcReader` con evidencia en [pruebas-manuales.md](../../lab/contracts/htlc-evm/evidencia/pruebas-manuales.md).

## Archivos operativos del módulo

- [inbox.md](./inbox.md)
- [pending.md](./pending.md)
- [log.md](./log.md)
