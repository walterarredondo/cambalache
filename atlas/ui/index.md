# Atlas — Módulo `ui` (estado actual)

**ID:** `ATLAS-UI`  
Ley correspondiente: [law/ui/index.md](../../law/ui/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

PoC `LAB-UI-WEB-APP` **integrada** el 2026-12-09 en el proyecto principal (carpeta de lab congelada); antes verificada (14/14 pruebas Vitest incluyendo `UI-LANG-001` sobre las 6 rutas y 11 estados, `UI-LANG-002`, `UI-FLOW-001`..`003`, `UI-REC-001`..`002`, `tsc --noEmit`, `vite build` y verificación HTTP del bundle servido). Pendiente de aprobación explícita del usuario antes de integrar a `apps/web/` (`CAMB-LAB-005`).

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [law/ui/](../../law/ui/index.md) | Activo | Reglas `UI-LANG-001`..`002`, `UI-FLOW-001`..`003`, `UI-REC-001`..`002` |
| [lab/ui/web-app/](../../lab/ui/web-app/README.md) | `integrado` | App React 19 + Vite en lenguaje humano (6 rutas, criptografía local XSS/E2EE, panel live `delete(self)`, `/recuperar` sin servidor) reutilizando `@cambalache/wallet` |
| [`apps/web/`](../../apps/web/) | Integrado | Destino integrado de la interfaz web TypeScript (integrado 2026-12-09) |

## PoCs en `lab/`

- [LAB-UI-WEB-APP](../../lab/ui/web-app/README.md) (`integrado`) — Interfaz web en lenguaje humano y recuperación autónoma sin servidor; evidencia en [pruebas-manuales.md](../../lab/ui/web-app/evidencia/pruebas-manuales.md).

## Archivos operativos del módulo

- [inbox.md](./inbox.md)
- [pending.md](./pending.md)
- [log.md](./log.md)
