# Atlas — Módulo `contracts` (estado actual)

**ID:** `ATLAS-CONTRACTS`  
Ley correspondiente: [law/contracts/index.md](../../law/contracts/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

PoC `LAB-CONTRACTS-HTLC-EVM` **integrada** el 2026-12-09 en el proyecto principal (carpeta de lab congelada); antes verificada (22 pruebas Foundry incluyendo fuzzing e invariantes de conservación de fondos, 9 pruebas Rust + `clippy` limpio y prueba manual completa en `anvil` efímero). Pendiente de aprobación explícita del usuario antes de integrar a `contracts/evm/` y `crates/cambalache-htlc/` (`CAMB-LAB-005`).

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [law/contracts/](../../law/contracts/index.md) | Activo | Reglas `CONT-HTLC-001`..`004`, `CONT-ADAPT-001`..`002` |
| [lab/contracts/htlc-evm/](../../lab/contracts/htlc-evm/README.md) | `integrado` | `CambalacheHTLC.sol` inmutable + `MockERC20.sol` + scripts `Deploy`/`Recover` + adaptador Rust `cambalache-htlc` (`alloy`) |
| [`contracts/evm/`](../../contracts/evm/) | Integrado | Destino integrado del proyecto Foundry (integrado 2026-12-09) |
| [`crates/cambalache-htlc/`](../../crates/cambalache-htlc/) | Integrado | Adaptador Rust `HtlcReader` (integrado 2026-12-09) |

## PoCs en `lab/`

- [LAB-CONTRACTS-HTLC-EVM](../../lab/contracts/htlc-evm/README.md) (`integrado`) — Contrato HTLC inmutable en EVM y adaptador Rust `HtlcReader` con evidencia en [pruebas-manuales.md](../../lab/contracts/htlc-evm/evidencia/pruebas-manuales.md).

## Archivos operativos del módulo

- [inbox.md](./inbox.md)
- [pending.md](./pending.md)
- [log.md](./log.md)
