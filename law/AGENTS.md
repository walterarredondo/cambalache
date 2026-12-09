# AGENTS.md — law

`law/` contiene las especificaciones autoritativas, principios y decisiones de Cambalache.

## Reglas fundamentales
- **Solo lectura por defecto:** NO crees, edites ni elimines archivos en `law/` sin permiso explícito del usuario (`CAMB-AGENT-001`).
- Para proponer un cambio o reportar una ambigüedad, agrega un ítem en `atlas/<modulo>/inbox.md` (`CAMB-AGENT-005`, `CAMB-AGENT-007`).
- Cita las reglas textualmente junto con su ID (`CAMB-AGENT-003`).

## Cómo navegar `law/`
1. Lee `law/index.md` para ver los módulos registrados.
2. Entra a `law/<modulo>/index.md` y lee los documentos temáticos enlazados.
3. Busca un ID exacto con:
   ```bash
   rg -n 'ID:`? ?<ID>' law atlas lab
   ```
   O usa el skill raíz `.agents/skills/consultar-ley/SKILL.md`.
