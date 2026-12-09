# Ley de Cambalache — Índice

**ID:** `LAW-INDEX`

`law/` contiene la especificación autoritativa del sistema y las reglas del repositorio, organizadas por módulo. Ningún agente modifica archivos en `law/` sin permiso explícito del usuario (`CAMB-AGENT-001`).

## Módulos registrados

| Módulo | Índice de ley | Índice de atlas | Alcance |
|---|---|---|---|
| `cambalache` | [law/cambalache/index.md](./cambalache/index.md) | [atlas/cambalache/index.md](../atlas/cambalache/index.md) | Principios del producto, reglas del repositorio, flujo `lab/` y arquitectura base |

> Los módulos funcionales concretos (por ejemplo criptografía MPC, nodos AHB, contratos HTLC o interfaz web) se registran aquí cuando el equipo define su alcance y aprueba su creación.

## Cómo registrar un módulo nuevo

1. Proponer el módulo mediante un ítem `PROPUESTA` en `atlas/cambalache/inbox.md` o con instrucción directa del usuario.
2. Con permiso explícito del usuario, crear los directorios espejo `law/<modulo>/` y `atlas/<modulo>/` (ver skill `registrar-modulo`).
3. Agregar la fila correspondiente en la tabla superior y en [atlas/index.md](../atlas/index.md).
