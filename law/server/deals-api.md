# API de tratos, RBAC y retención mínima

**ID:** `LAW-SERVER-DEALS`  
Volver a [law/server/index.md](./index.md).

---

## SRV-DEAL-001 — Tipos de trato, modalidades HTLC y control de acceso por trato
- **ID:** `SRV-DEAL-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

La API `/api/v1/deals*` soporta los tipos `bien`, `servicio` y `activo_por_activo` con modalidades HTLC `intercambio`, `pago_con_garantia` y `garantia_mutua`, exigiendo siempre tres direcciones distintas (`party_a`, `party_b`, `verifier`). Todos los endpoints de lectura, acción y SSE (`/api/v1/deals/{id}/events`) restringen el acceso exclusivamente a esas tres wallets y devuelven `404` a terceros.

**Razón:** Abarca trueque de bienes, servicios y activos protegiendo la privacidad del trato (`CAMB-PRIN-004`).

---

## SRV-DEAL-002 — Proxy opaco E2EE y prohibición de almacenar secretos
- **ID:** `SRV-DEAL-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El servidor reenvía sobres E2EE hacia los nodos **AHB** y recolecta fragmentos liberados en tránsito sin registrar ni persistir jamás `preimages`, fragmentos **XSS** ni claves privadas en SQLite ni en logs.

**Razón:** Preserva `CAMB-PRIN-001` y `CAMB-LAYOUT-005` en el plano del portal.

---

## SRV-DEAL-003 — Purga post-cierre (`RETENTION_MODE`)
- **ID:** `SRV-DEAL-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El servidor expone `RETENTION_MODE` con valor predeterminado `ephemeral` (al confirmarse `AHB_CLUSTER_DESTROYED`, purga `description`, `verification_condition`, `verifier`, `hashlock_a` y `hashlock_b` en SQLite) y opción `minimal` (conserva resumen no sensible del historial).

**Razón:** Extiende la garantía de mínimo rastro tras `delete(self)` (`CAMB-PRIN-006`) a la base local del servidor propio.
