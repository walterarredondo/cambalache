# Ley — Módulo `ui`

**ID:** `LAW-UI`  
Volver a [law/index.md](../index.md) · Estado actual en [atlas/ui/index.md](../../atlas/ui/index.md).

## Propósito

Especificar la interfaz web de **Cambalache** en TypeScript (`React` + `Vite`), construida estrictamente en lenguaje humano cotidiano (`CAMB-PRIN-007`), consumiendo `packages/cambalache-wallet` (Tangem Wallet y wallets de navegador), ejecutando generación local de `preimages` + división **XSS** + cifrado E2EE en el navegador e incluyendo la herramienta autónoma `/recuperar` sin servidor (`CAMB-PRIN-001`, `CAMB-PRIN-003`, `CAMB-PRIN-005`, `CAMB-PRIN-006`).

## Documentos normativos

| Tema | Archivo | ID |
|---|---|---|
| Lenguaje humano obligatorio | [human-language.md](./human-language.md) | `LAW-UI-LANG` |
| Flujos de usuario y panel `delete(self)` | [workflows.md](./workflows.md) | `LAW-UI-FLOWS` |
| Recuperación autónoma sin servidor | [recovery.md](./recovery.md) | `LAW-UI-RECOVERY` |

## Referencias

- PoC aislada prevista: `lab/ui/web-app/` (`LAB-UI-WEB-APP`).
- Destino integrado previsto: `apps/web/`.
- Decisión marco: [ADR-CAMB-0002](../cambalache/decisions/0002-especificacion-v1.md).
