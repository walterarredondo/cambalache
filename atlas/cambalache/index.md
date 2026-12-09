# Atlas — Cambalache (estado actual)

**ID:** `ATLAS-CAMB`  
Ley correspondiente: [law/cambalache/index.md](../../law/cambalache/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

El repositorio cuenta con su estructura base inicializada conforme a `ADR-CAMB-0001`. Aún no se han fijado módulos funcionales de código (`mpc`, `ahb`, `contracts`, `ui`, etc.); se irán definiendo e integrando desde `lab/` conforme avance el diseño del PoC/MVP.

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

- [inbox.md](./inbox.md) — Ítems abiertos de `DERIVA`, `AMBIGUEDAD`, `CONFLICTO` y `PROPUESTA`.
- [pending.md](./pending.md) — Trabajo pendiente diferido.
- [log.md](./log.md) — Historial de eventos e ítems cerrados.
