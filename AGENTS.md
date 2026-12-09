# AGENTS.md — Cambalache

Este archivo es un mapa mínimo. Las reglas viven en `law/` y no se repiten aquí.

## Autoridad
1. `law/` es la fuente autoritativa. NO modifiques ningún archivo en `law/` sin permiso explícito del usuario (`CAMB-AGENT-001`).
2. Si una tarea entra en conflicto con una regla, detente, informa al usuario y cita el ID (`CAMB-AGENT-002`).
3. Cuando apliques una regla, da su ID y cita su texto literal (`CAMB-AGENT-003`).
4. Usa los términos de `law/cambalache/dictionary.md` sin inventar sinónimos (`CAMB-AGENT-004`).

## Leer primero
1. `law/index.md`
2. `law/cambalache/principles.md` y `law/cambalache/governance.md`
3. `law/<modulo>/index.md` y `atlas/<modulo>/index.md` del módulo de tu tarea.

Cada subdirectorio puede tener su propio `AGENTS.md` y sus propios skills anidados en `.agents/skills/`. Léelos al entrar en ese directorio.

## Mapa
| Ruta | Propósito | Acceso de agente |
|---|---|---|
| `law/` | Principios, especificaciones por módulo, ADRs y plantillas | Solo lectura (requiere permiso explícito para editar) |
| `atlas/` | Estado actual, mapa de navegación, inbox, pendientes y bitácora | Lectura y escritura |
| `lab/` | PoCs aislados por módulo y evidencia de pruebas manuales | Lectura y escritura |
| `.agents/skills/` | Skills transversales del repositorio (enlazados en `.claude/skills`) | Solo lectura |
| `scripts/` | Verificación de invariantes y utilidades | Lectura y escritura |
| `docs/` | Artículos y PDFs de referencia local (ignorado en git) | Solo lectura |

## Flujo modular y entorno
- Todo módulo nuevo se desarrolla y prueba manualmente primero como PoC aislada en `lab/`, y solo después se integra al proyecto principal y se vuelve a probar en conjunto (`CAMB-LAB-004`, `CAMB-LAB-005`).
- Entorno reproducible con Nix flakes: `nix develop` (o `.#rust`, `.#ui`, `.#contracts`).
- Valida los invariantes del repositorio con `./scripts/check-repo.sh` o `nix flake check`.
- Registra derivas, ambigüedades, conflictos o propuestas en `atlas/<modulo>/inbox.md`.

## Secretos y privacidad
- Nunca imprimas, registres ni versiones claves privadas, preimages reales, secretos ni rutas personales locales (`CAMB-LAYOUT-005`).
