# Atlas â€” Cambalache (estado actual)

**ID:** `ATLAS-CAMB`  
Ley correspondiente: [law/cambalache/index.md](../../law/cambalache/index.md) Â· Volver a [atlas/index.md](../index.md).

## Resumen de estado

El repositorio cuenta con su estructura base inicializada conforme a `ADR-CAMB-0001`. AÃºn no se han fijado mÃ³dulos funcionales de cÃ³digo (`mpc`, `ahb`, `contracts`, `ui`, etc.); se irÃ¡n definiendo e integrando desde `lab/` conforme avance el diseÃ±o del PoC/MVP.

## Componentes actuales

| Ruta | Estado | DescripciÃ³n |
|---|---|---|
| [flake.nix](../../flake.nix) | Activo | `devShells.default` (Rust + Node/pnpm), `.#rust`, `.#ui`, `.#contracts` y `checks.<sys>.repo-invariants` |
| [law/cambalache/](../../law/cambalache/index.md) | Activo | 8 principios (`CAMB-PRIN-001`..`008`), gobernanza, estructura, lab, skills, build, glosario, ADR-0001 y plantillas |
| [atlas/cambalache/](./index.md) | Activo | Mapa vivo, [inbox.md](./inbox.md), [pending.md](./pending.md) y [log.md](./log.md) |
| [lab/](../../lab/index.md) | VacÃ­o (listo) | Espacio para PoCs aislados con pruebas manuales previas a la integraciÃ³n |
| [scripts/check-repo.sh](../../scripts/check-repo.sh) | Activo | Valida symlinks `CLAUDE.md -> AGENTS.md`, skills anidados y espejo `law/` <-> `atlas/` |
| `docs/` | Local (ignorado en git) | Contiene material de referencia local como el artÃ­culo base de AHB |

## PoCs en `lab/`

- [LAB-UI-FLUJO-TRATO](../../lab/ui/flujo-trato/README.md) (`verificado`) — Interfaz web en TypeScript en lenguaje humano y flujo completo del Verificador.

## Archivos operativos del mÃ³dulo

- [inbox.md](./inbox.md) â€” Ãtems abiertos de `DERIVA`, `AMBIGUEDAD`, `CONFLICTO` y `PROPUESTA`.
- [pending.md](./pending.md) â€” Trabajo pendiente diferido.
- [log.md](./log.md) â€” Historial de eventos e Ã­tems cerrados.

