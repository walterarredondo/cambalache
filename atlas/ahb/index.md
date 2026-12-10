# Atlas — Módulo `ahb` (estado actual)

**ID:** `ATLAS-AHB`  
Ley correspondiente: [law/ahb/index.md](../../law/ahb/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

PoC `LAB-AHB-EPHEMERAL-CLUSTER` **integrada** el 2026-12-09 en el proyecto principal (carpeta de lab congelada); antes verificada (14/14 pruebas Rust incluyendo 8 de integración multi-proceso reales, `clippy` limpio en ambos targets, paridad criptográfica cruzada E2EE con `ui` y EIP-712 con `wallet`, imagen Docker `cambalache-ahb-node:lab` de 14.6 MB `--read-only` y prueba manual real con 3 contenedores + `anvil` confirmando 0 contenedores y 0 redes tras `delete(self)`). Pendiente de aprobación explícita del usuario antes de integrar (`CAMB-LAB-005`).

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [law/ahb/](../../law/ahb/index.md) | Activo | Reglas `AHB-LIFE-001`..`003`, `AHB-VERIF-001`..`002`, `AHB-DEL-001`..`002` |
| [lab/ahb/ephemeral-cluster/](../../lab/ahb/ephemeral-cluster/README.md) | `integrado` | Crate Rust `cambalache-ahb` + binarios `cambalache-ahb-node`/`ahb-demo` + `Dockerfile.ahb-node` (14.6 MB) + `DockerAhbDriver`/`ProcessAhbDriver` |
| [`crates/cambalache-ahb-node/`](../../crates/cambalache-ahb-node/) | Integrado | Destino integrado del nodo efímero AHB (integrado 2026-12-09) |
| [`crates/cambalache-ahb-orchestrator/`](../../crates/cambalache-ahb-orchestrator/) | Integrado | Orquestador (`DockerAhbDriver` con acceso por red interna y `ProcessAhbDriver`) (integrado 2026-12-09) |

## PoCs en `lab/`

- [LAB-AHB-EPHEMERAL-CLUSTER](../../lab/ahb/ephemeral-cluster/README.md) (`integrado`) — Clúster efímero AHB de 3 nodos, Verificador EIP-712 y `delete(self)` en vivo; evidencia en [pruebas-manuales.md](../../lab/ahb/ephemeral-cluster/evidencia/pruebas-manuales.md).

## Archivos operativos del módulo

- [inbox.md](./inbox.md)
- [pending.md](./pending.md)
- [log.md](./log.md)
