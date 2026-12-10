# Ley — Módulo `ahb`

**ID:** `LAW-AHB`  
Volver a [law/index.md](../index.md) · Estado actual en [atlas/ahb/index.md](../../atlas/ahb/index.md).

## Propósito

Especificar la infraestructura efímera **AHB** por trato en Rust ($n = 3$ nodos aislados): entrega E2EE de fragmentos **XSS**, validación distribuida por **MPC de SHA-256**, verificación binaria EIP-712 del **Verificador**, liberación simultánea de `preimages` y autodestrucción verificable en vivo (`delete(self)`) (`CAMB-PRIN-002`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`).

## Documentos normativos

| Tema | Archivo | ID |
|---|---|---|
| Ciclo de vida del clúster efímero y consenso | [lifecycle.md](./lifecycle.md) | `LAW-AHB-LIFE` |
| Veredicto binario EIP-712 del Verificador | [verifier-eip712.md](./verifier-eip712.md) | `LAW-AHB-VERIFIER` |
| Protocolo de autodestrucción `delete(self)` | [delete-self.md](./delete-self.md) | `LAW-AHB-DELETE` |

## Referencias

- PoC aislada prevista: `lab/ahb/ephemeral-cluster/` (`LAB-AHB-EPHEMERAL-CLUSTER`).
- Destino integrado previsto: `crates/cambalache-ahb-node/` y `crates/cambalache-ahb-orchestrator/`.
- Decisión marco: [ADR-CAMB-0002](../cambalache/decisions/0002-especificacion-v1.md).
