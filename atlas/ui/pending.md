# Pendientes — Módulo `ui`

**ID:** `ATLAS-UI-PENDING`  
Ley correspondiente: [law/ui/index.md](../../law/ui/index.md) · Plantilla: [law/cambalache/templates/pending-item.md](../../law/cambalache/templates/pending-item.md).

---

## Implementar y verificar PoC `LAB-UI-WEB-APP`

- **ID:** `PEND-UI-001`
- **Estado:** `hecho`
- **Creado:** `2026-12-09`
- **Ley:** `UI-LANG-001`..`002`, `UI-FLOW-001`..`003`, `UI-REC-001`..`002`, `CAMB-LAB-001`, `CAMB-LAB-004`

### Descripción
Crear `lab/ui/web-app/` consumiendo el conector `wallet` (Tangem + EIP-1193 + DevAnvil), con lenguaje humano verificado por test automático, panel en vivo `delete(self)`, pantalla binaria del Verificador, `/recuperar` sin servidor y evidencia en `evidencia/pruebas-manuales.md`.

### Siguiente paso
Usar `lab/.agents/skills/nuevo-poc/SKILL.md` para inicializar `lab/ui/web-app/` y probar en `nix develop .#ui`.
