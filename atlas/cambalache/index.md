# Atlas — Cambalache (estado actual)

**ID:** `ATLAS-CAMB`  
Ley correspondiente: [law/cambalache/index.md](../../law/cambalache/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

El repositorio cuenta con su estructura base (`ADR-CAMB-0001`) y los 6 módulos funcionales de Cambalache v1 registrados en espejo en `law/` y `atlas/` conforme a `ADR-CAMB-0002` (`mpc`, `contracts`, `wallet`, `ahb`, `server`, `ui`), listos para iniciar sus PoCs aisladas en `lab/`.

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [flake.nix](../../flake.nix) | Activo | `devShells.default` (Rust + Node/pnpm), `.#rust`, `.#ui`, `.#contracts` y `checks.<sys>.repo-invariants` |
| [law/cambalache/](../../law/cambalache/index.md) | Activo | 8 principios (`CAMB-PRIN-001`..`008`), gobernanza, estructura, lab, skills, build, glosario, ADR-0001 y plantillas |
| [atlas/cambalache/](./index.md) | Activo | Mapa vivo, [inbox.md](./inbox.md), [pending.md](./pending.md) y [log.md](./log.md) |
| [lab/](../../lab/index.md) | Vacío (listo) | Espacio para PoCs aislados con pruebas manuales previas a la integración |
| [scripts/check-repo.sh](../../scripts/check-repo.sh) | Activo | Valida symlinks `CLAUDE.md -> AGENTS.md`, skills anidados y espejo `law/` <-> `atlas/` |
| `docs/` | Local (ignorado en git) | Contiene material de referencia local como el artículo base de AHB |

## PoCs en `lab/`

_Ninguna PoC registrada todavía. Usa el skill `lab/.agents/skills/nuevo-poc/SKILL.md` para iniciar la primera._

## Archivos operativos del módulo

- [spec-v1-propuesta.md](./spec-v1-propuesta.md) — Propuesta detallada de especificación v1 (6 módulos en `lab/`, incluyendo módulo separado `wallet` para integración con Tangem Wallet, despliegue en servidor propio, autenticación SIWE y protocolo de trueque de bienes y servicios; pendiente de aprobación en `INBOX-CAMB-20261209-01` e `INBOX-CAMB-20261209-03`).
- [inbox.md](./inbox.md) — Ítems abiertos de `DERIVA`, `AMBIGUEDAD`, `CONFLICTO` y `PROPUESTA`.
- [pending.md](./pending.md) — Trabajo pendiente diferido.
- [log.md](./log.md) — Historial de eventos e ítems cerrados.
