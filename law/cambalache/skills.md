# Skills anidados

**ID:** `LAW-CAMB-SKILLS`  
Volver a [law/cambalache/index.md](./index.md).

---

## CAMB-SKILL-001 — Ubicación canónica y anidamiento por alcance
- **ID:** `CAMB-SKILL-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Los skills canónicos viven en `.agents/skills/<nombre>/SKILL.md`. El repositorio usa **skills anidados**:

- `.agents/skills/` en la raíz contiene únicamente skills transversales a todo el repositorio.
- Cada subdirectorio o módulo que tenga flujos propios (p. ej. `atlas/`, `lab/` o futuros módulos) aloja sus skills locales en `<ruta>/.agents/skills/<nombre>/SKILL.md`.

---

## CAMB-SKILL-002 — Enlaces simbólicos para otros harnesses, nunca copias
- **ID:** `CAMB-SKILL-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

En cada directorio donde exista `.agents/skills/`, DEBE existir `.claude/skills` como enlace simbólico relativo apuntando a `../.agents/skills`. Nunca se mantienen copias editadas de un mismo skill.

---

## CAMB-SKILL-003 — Secciones obligatorias `## Ley` y `## Invariantes`
- **ID:** `CAMB-SKILL-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Todo `SKILL.md` incluye:
1. Frontmatter YAML con `name` y `description`.
2. Sección `## Pasos` con instrucciones concretas y verificables.
3. Sección `## Ley` con los IDs exactos de las reglas que gobiernan el skill.
4. Sección `## Invariantes` con las garantías que DEBEN mantenerse aunque el skill evolucione.

---

## CAMB-SKILL-004 — Ningún skill puede ordenar editar `law/` sin permiso
- **ID:** `CAMB-SKILL-004`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Un skill NUNCA instruye a un agente a crear o modificar archivos en `law/` sin obtener primero permiso explícito del usuario (`CAMB-AGENT-001`).

---

## CAMB-SKILL-005 — Cambios a skills requieren permiso del usuario
- **ID:** `CAMB-SKILL-005`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Un agente no modifica ni agrega skills en `.agents/skills/` sin aprobación del usuario. Para sugerir un skill nuevo, se registra una `PROPUESTA` en `atlas/<modulo>/inbox.md`.
