---
name: sincronizar-atlas
description: Después de modificar código o estructura del repositorio, actualizar atlas/<modulo>/index.md para reflejar el estado real y registrar cualquier discrepancia contra law/ como DERIVA.
---

# sincronizar-atlas

## Pasos
1. Revisa qué cambió en el repositorio (`git status` y `git diff --stat`).
2. Lee `atlas/<modulo>/index.md` y su especificación correspondiente en `law/<modulo>/index.md`.
3. Actualiza `atlas/<modulo>/index.md` para describir con precisión lo que existe ahora, preservando el enlace hacia `law/<modulo>/index.md`.
4. Compara la implementación real contra las reglas y principios en `law/`. Por cada discrepancia encontrada, registra un ítem `DERIVA` usando `atlas/.agents/skills/anotar-inbox/SKILL.md`.
5. Informa al usuario qué archivos de `atlas/` actualizaste y qué ítems agregaste al inbox.

## Ley
`CAMB-AGENT-001`, `CAMB-AGENT-006`, `CAMB-LAYOUT-002`.

## Invariantes
- Nunca modificar `law/` durante la sincronización de `atlas/`.
- Registrar toda deriva objetivamente; nunca ocultarla ni decidir unilateralmente si cambia el código o la ley.
- Toda página de `atlas/<modulo>/` mantiene su enlace a `law/<modulo>/index.md`.
