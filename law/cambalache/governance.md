# Gobernanza de agentes

**ID:** `LAW-CAMB-AGENTS`  
Volver a [law/cambalache/index.md](./index.md).

---

## CAMB-AGENT-001 — `law/` es la autoridad y requiere permiso explícito
- **ID:** `CAMB-AGENT-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`law/` es la fuente autoritativa de especificaciones y reglas del proyecto. Un agente NO DEBE crear, modificar ni eliminar archivos dentro de `law/` sin permiso explícito del usuario en la conversación actual.

---

## CAMB-AGENT-002 — Detenerse ante conflicto
- **ID:** `CAMB-AGENT-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Si una tarea entra en conflicto con una regla vigente en `law/`, el agente se detiene, informa al usuario y cita el ID de la regla involucrada.

---

## CAMB-AGENT-003 — Citar reglas por ID sin parafrasear
- **ID:** `CAMB-AGENT-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Al invocar o aplicar una regla de `law/`, el agente indica su ID exacto y cita su texto literal en lugar de parafrasearlo.

---

## CAMB-AGENT-004 — Usar el glosario
- **ID:** `CAMB-AGENT-004`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Usar los términos definidos en [dictionary.md](./dictionary.md). No inventar nombres distintos para conceptos que ya tienen término oficial.

---

## CAMB-AGENT-005 — Reportar ambigüedad
- **ID:** `CAMB-AGENT-005`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Si la redacción de una regla o especificación puede interpretarse de más de una manera respecto a la intención del equipo, el agente registra un ítem `AMBIGUEDAD` en `atlas/<modulo>/inbox.md`, informa al usuario y espera aclaración antes de asumir.

---

## CAMB-AGENT-006 — Reportar deriva sin ocultarla
- **ID:** `CAMB-AGENT-006`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Si el código o `atlas/` discrepa de `law/`, el agente registra un ítem `DERIVA` en `atlas/<modulo>/inbox.md`. El agente no decide unilateralmente cuál lado es correcto.

---

## CAMB-AGENT-007 — Proponer cambios a `law/` por inbox
- **ID:** `CAMB-AGENT-007`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cuando un agente detecta que una regla o especificación debería crearse o actualizarse, escribe un ítem `PROPUESTA` en `atlas/<modulo>/inbox.md` usando [templates/inbox-item.md](./templates/inbox-item.md) y pide aprobación antes de tocar `law/`.

---

## CAMB-AGENT-008 — Solo el usuario cierra ítems del inbox
- **ID:** `CAMB-AGENT-008`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Un agente nunca cierra ni borra ítems de `atlas/<modulo>/inbox.md`. Cuando el usuario resuelve un ítem, se mueve a `atlas/<modulo>/log.md` con fecha y resolución.

---

## CAMB-AGENT-009 — Experimentar en `lab/` antes de integrar
- **ID:** `CAMB-AGENT-009`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Todo módulo o componente nuevo se desarrolla y prueba manualmente primero de forma aislada en `lab/<modulo>/<slug>/`. Solo se integra al proyecto principal cuando el PoC está verificado y el usuario aprueba la integración.

---

## CAMB-AGENT-010 — `AGENTS.md` anidados mínimos y `CLAUDE.md` como symlink
- **ID:** `CAMB-AGENT-010`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cada `AGENTS.md` contiene únicamente instrucciones fundamentales de su alcance (mapa, lectura obligatoria y restricciones clave) sin repetir reglas de `law/`. En todo directorio que tenga `AGENTS.md`, `CLAUDE.md` DEBE ser un enlace simbólico relativo apuntando a `AGENTS.md`.
