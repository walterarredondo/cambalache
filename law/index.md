# Ley de Cambalache — Índice

**ID:** `LAW-INDEX`

`law/` contiene la especificación autoritativa del sistema y las reglas del repositorio, organizadas por módulo. Ningún agente modifica archivos en `law/` sin permiso explícito del usuario (`CAMB-AGENT-001`).

## Módulos registrados

| Módulo | Índice de ley | Índice de atlas | Alcance |
|---|---|---|---|
| `cambalache` | [law/cambalache/index.md](./cambalache/index.md) | [atlas/cambalache/index.md](../atlas/cambalache/index.md) | Principios del producto, reglas del repositorio, flujo `lab/` y arquitectura base |
| `mpc` | [law/mpc/index.md](./mpc/index.md) | [atlas/mpc/index.md](../atlas/mpc/index.md) | XSS $n$-de-$n$ y MPC de SHA-256 en Rust con poda de estados y límites de seguridad |
| `contracts` | [law/contracts/index.md](./contracts/index.md) | [atlas/contracts/index.md](../atlas/contracts/index.md) | Contrato HTLC sin custodia en EVM (ETH/ERC-20) y puerto Rust agnóstico de cadena |
| `wallet` | [law/wallet/index.md](./wallet/index.md) | [atlas/wallet/index.md](../atlas/wallet/index.md) | Integración con Tangem Wallet (WalletConnect v2 + NFC) y adaptadores sin custodia |
| `ahb` | [law/ahb/index.md](./ahb/index.md) | [atlas/ahb/index.md](../atlas/ahb/index.md) | Clúster efímero AHB, veredicto binario EIP-712 del Verificador y `delete(self)` |
| `server` | [law/server/index.md](./server/index.md) | [atlas/server/index.md](../atlas/server/index.md) | Servidor Cambalache autoalojado, autenticación SIWE, API de tratos y despliegue propio |
| `ui` | [law/ui/index.md](./ui/index.md) | [atlas/ui/index.md](../atlas/ui/index.md) | Interfaz web en lenguaje humano, flujos de trueque y recuperación sin servidor |

> Los módulos funcionales concretos (por ejemplo criptografía MPC, nodos AHB, contratos HTLC o interfaz web) se registran aquí cuando el equipo define su alcance y aprueba su creación.

## Cómo registrar un módulo nuevo

1. Proponer el módulo mediante un ítem `PROPUESTA` en `atlas/cambalache/inbox.md` o con instrucción directa del usuario.
2. Con permiso explícito del usuario, crear los directorios espejo `law/<modulo>/` y `atlas/<modulo>/` (ver skill `registrar-modulo`).
3. Agregar la fila correspondiente en la tabla superior y en [atlas/index.md](../atlas/index.md).
