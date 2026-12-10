# Atlas — Módulo `ui` (estado actual)

**ID:** `ATLAS-UI`  
Ley correspondiente: [law/ui/index.md](../../law/ui/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

PoC aislada `LAB-UI-WEB-APP` implementada, auditada y en estado `verificado` (14/14 pruebas Vitest incluyendo `UI-LANG-001` sobre las 6 rutas y 11 estados, `UI-LANG-002`, `UI-FLOW-001`..`003`, `UI-REC-001`..`002`, `tsc --noEmit`, `vite build` y verificación HTTP del bundle servido). Pendiente de aprobación explícita del usuario antes de integrar a `apps/web/` (`CAMB-LAB-005`).

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [law/ui/](../../law/ui/index.md) | Activo | Reglas `UI-LANG-001`..`002`, `UI-FLOW-001`..`003`, `UI-REC-001`..`002` |
| [lab/ui/web-app/](../../lab/ui/web-app/README.md) | `verificado` | App React 19 + Vite en lenguaje humano (6 rutas, criptografía local XSS/E2EE, panel live `delete(self)`, `/recuperar` sin servidor) reutilizando `@cambalache/wallet` |
| `apps/web/` | Pendiente | Destino integrado de la interfaz web TypeScript tras aprobación explícita del usuario (`CAMB-LAB-005`) |

## PoCs en `lab/`

- [LAB-UI-WEB-APP](../../lab/ui/web-app/README.md) (`verificado`) — Interfaz web en lenguaje humano y recuperación autónoma sin servidor; evidencia en [pruebas-manuales.md](../../lab/ui/web-app/evidencia/pruebas-manuales.md).

## Archivos operativos del módulo

- [inbox.md](./inbox.md)
- [pending.md](./pending.md)
- [log.md](./log.md)
