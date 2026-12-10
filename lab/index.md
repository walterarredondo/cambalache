# Laboratorio de PoCs (`lab/`)

**ID:** `LAB-INDEX`  
Reglas: [law/cambalache/lab.md](../law/cambalache/lab.md) (`CAMB-LAB-001` a `CAMB-LAB-007`).

Aquí viven los módulos desarrollados de forma aislada como PoCs. Cada módulo se prueba manualmente aquí antes de integrarse al PoC/MVP principal y volver a probarse en conjunto.

## Registro de PoCs

| ID | Módulo | Ruta | Estado | Destino |
|---|---|---|---|---|
| `LAB-MPC-SHA256-XSS-MPC` | `mpc` | [lab/mpc/sha256-xss-mpc/](./mpc/sha256-xss-mpc/README.md) | `integrado` | `crates/cambalache-mpc/` |
| `LAB-CONTRACTS-HTLC-EVM` | `contracts` | [lab/contracts/htlc-evm/](./contracts/htlc-evm/README.md) | `integrado` | `contracts/evm/` y `crates/cambalache-htlc/` |
| `LAB-WALLET-TANGEM-MCP` | `wallet` | [lab/wallet/tangem-mcp/](./wallet/tangem-mcp/README.md) | `borrador` | `packages/cambalache-wallet/` |
| `LAB-WALLET-TANGEM-CONNECTOR` | `wallet` | [lab/wallet/tangem-connector/](./wallet/tangem-connector/README.md) | `activo` | `packages/cambalache-wallet/` |
| `LAB-AHB-EPHEMERAL-CLUSTER` | `ahb` | [lab/ahb/ephemeral-cluster/](./ahb/ephemeral-cluster/README.md) | `integrado` | `crates/cambalache-ahb-node/` y `crates/cambalache-ahb-orchestrator/` |
| `LAB-SERVER-SELFHOST-API` | `server` | [lab/server/selfhost-api/](./server/selfhost-api/README.md) | `integrado` | `crates/cambalache-server/` y `deploy/` |
| `LAB-UI-WEB-APP` | `ui` | [lab/ui/web-app/](./ui/web-app/README.md) | `integrado` | `apps/web/` |

## Flujo de estados

`borrador` -> `activo` -> `verificado` -> `aceptado` -> `integrado` (o `abandonado`).

- Para iniciar una PoC: usa el skill local [nuevo-poc](./.agents/skills/nuevo-poc/SKILL.md).
- Para integrar una PoC aprobada: usa el skill local [integrar-poc](./.agents/skills/integrar-poc/SKILL.md).
