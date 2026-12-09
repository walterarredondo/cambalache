# Pendientes — Cambalache

**ID:** `ATLAS-CAMB-PENDING`  
Ley correspondiente: [law/cambalache/index.md](../../law/cambalache/index.md) · Plantilla: [law/cambalache/templates/pending-item.md](../../law/cambalache/templates/pending-item.md).

---

## Definir los módulos funcionales del MVP

- **ID:** `PEND-CAMB-001`
- **Estado:** `abierto`
- **Creado:** `2026-12-09`
- **Ley:** `ADR-CAMB-0001`, `CAMB-LAYOUT-002`

### Descripción
Decidir qué módulos funcionales formarán el PoC/MVP de Cambalache (por ejemplo: criptografía MPC de SHA-256 en Rust, coordinador efímero AHB con `delete(self)`, contratos HTLC e interfaz web en TypeScript) y redactar su especificación en `law/<modulo>/` con permiso del usuario.

### Siguiente paso
Acordar la lista inicial de módulos y usar el skill `registrar-modulo` para crear los directorios espejo en `law/` y `atlas/`.

---

## Crear y verificar el primer PoC aislado en `lab/`

- **ID:** `PEND-CAMB-002`
- **Estado:** `abierto`
- **Creado:** `2026-12-09`
- **Ley:** `CAMB-LAB-001`, `CAMB-LAB-004`

### Descripción
Construir el primer componente aislado dentro de `lab/<modulo>/<slug>/`, ejecutar pruebas manuales documentando evidencia en `evidencia/` y validar el flujo completo de integración al proyecto principal.

### Siguiente paso
Elegir el primer módulo candidato y ejecutar el skill `nuevo-poc` en `lab/.agents/skills/nuevo-poc/SKILL.md`.
