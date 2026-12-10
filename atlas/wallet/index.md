# Atlas — Módulo `wallet` (estado actual)

**ID:** `ATLAS-WALLET`  
Ley correspondiente: [law/wallet/index.md](../../law/wallet/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

PoC aislada `LAB-WALLET-TANGEM-CONNECTOR` implementada y auditada en estado `activo` (20/20 pruebas automatizadas con simulador WalletConnect v2 headless, `tsc --noEmit` y `vite build` en verde; pendiente únicamente la verificación manual con tarjeta física Tangem del usuario en Base `8453` o Polygon `137` conforme a `CAMB-LAB-004` y `WALL-TANGEM-004`).

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [law/wallet/](../../law/wallet/index.md) | Activo | Reglas `WALL-TANGEM-001`..`004`, `WALL-ADAPT-001`..`002` |
| [lab/wallet/tangem-connector/](../../lab/wallet/tangem-connector/README.md) | `activo` | Librería `WalletAdapter` (`TangemWalletConnectAdapter`, `InjectedEip1193Adapter`, `DevAnvilAdapter`) + harness manual QR/NFC |
| `packages/cambalache-wallet/` | Pendiente | Destino integrado tras completar verificación física y aprobación del usuario (`CAMB-LAB-005`) |

## PoCs en `lab/`

- [LAB-WALLET-TANGEM-CONNECTOR](../../lab/wallet/tangem-connector/README.md) (`activo`) — Conector Tangem Wallet (WalletConnect v2 + NFC) y adaptadores sin custodia; resultados automatizados y checklist físico en [pruebas-manuales.md](../../lab/wallet/tangem-connector/evidencia/pruebas-manuales.md).

## Archivos operativos del módulo

- [inbox.md](./inbox.md)
- [pending.md](./pending.md)
- [log.md](./log.md)
