# AGENTS.md — atlas

`atlas/` describe el estado real actual del repositorio. `law/` define lo que debe ser cierto.

## Reglas fundamentales
- Mantén `atlas/<modulo>/index.md` sincronizado tras cualquier cambio relevante en código o estructura (usa el skill local `sincronizar-atlas`).
- Toda página de `atlas/<modulo>/` conserva su enlace a `law/<modulo>/index.md` (`CAMB-LAYOUT-002`).
- Registra discrepancias contra `law/` como `DERIVA` en `atlas/<modulo>/inbox.md` (usa el skill local `anotar-inbox`).
- Nunca cierres ni borres ítems de `inbox.md`; solo el usuario los cierra y mueve a `log.md` (`CAMB-AGENT-008`).

## Skills locales
- `atlas/.agents/skills/sincronizar-atlas/SKILL.md`
- `atlas/.agents/skills/anotar-inbox/SKILL.md`
