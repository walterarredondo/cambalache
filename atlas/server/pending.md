# Pendientes — Módulo `server`

**ID:** `ATLAS-SERVER-PENDING`  
Ley correspondiente: [law/server/index.md](../../law/server/index.md) · Plantilla: [law/cambalache/templates/pending-item.md](../../law/cambalache/templates/pending-item.md).

---

## Implementar y verificar PoC `LAB-SERVER-SELFHOST-API`

- **ID:** `PEND-SERVER-001`
- **Estado:** `hecho`
- **Creado:** `2026-12-09`
- **Ley:** `SRV-AUTH-001`..`002`, `SRV-DEAL-001`..`003`, `SRV-DEPLOY-001`..`002`, `CAMB-LAB-001`, `CAMB-LAB-004`

### Descripción
Crear `lab/server/selfhost-api/` con autenticación SIWE, SQLite, API de tratos de bienes/servicios/activos con RBAC estricto, SSE, proxy opaco E2EE hacia el AHB, purga `RETENTION_MODE=ephemeral`, empaquetado de despliegue propio y evidencia en `evidencia/pruebas-manuales.md`.

### Siguiente paso
Usar `lab/.agents/skills/nuevo-poc/SKILL.md` para inicializar `lab/server/selfhost-api/` y probar en `nix develop .#rust`.
