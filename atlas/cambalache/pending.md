# Pendientes — Cambalache

**ID:** `ATLAS-CAMB-PENDING`  
Ley correspondiente: [law/cambalache/index.md](../../law/cambalache/index.md) · Plantilla: [law/cambalache/templates/pending-item.md](../../law/cambalache/templates/pending-item.md).

---

## Definir los módulos funcionales del MVP

- **ID:** `PEND-CAMB-001`
- **Estado:** `hecho`
- **Creado:** `2026-12-09`
- **Ley:** `ADR-CAMB-0001`, `ADR-CAMB-0002`, `CAMB-LAYOUT-002`

### Descripción
Decidir qué módulos funcionales formarán el PoC/MVP de Cambalache (por ejemplo: criptografía MPC de SHA-256 en Rust, coordinador efímero AHB con `delete(self)`, contratos HTLC e interfaz web en TypeScript) y redactar su especificación en `law/<modulo>/` con permiso del usuario.

### Siguiente paso
Completado con `ADR-CAMB-0002`: registrados los 6 módulos espejo (`mpc`, `contracts`, `wallet`, `ahb`, `server`, `ui`) en `law/` y `atlas/`.

---

## Crear y verificar el primer PoC aislado en `lab/`

- **ID:** `PEND-CAMB-002`
- **Estado:** `hecho`
- **Creado:** `2026-12-09`
- **Ley:** `CAMB-LAB-001`, `CAMB-LAB-004`

### Descripción
Construir el primer componente aislado dentro de `lab/<modulo>/<slug>/`, ejecutar pruebas manuales documentando evidencia en `evidencia/` y validar el flujo completo de integración al proyecto principal.

### Siguiente paso
Completado: las 6 PoCs aisladas de Cambalache v1 (`mpc`, `contracts`, `wallet`, `ahb`, `server`, `ui`) están implementadas en `lab/` con evidencia reproducible y listas para pruebas manuales y compuerta de aprobación del usuario (`CAMB-LAB-005`).
