# Contrato del adaptador `WalletAdapter`

**ID:** `LAW-WALLET-ADAPTER`  
Volver a [law/wallet/index.md](./index.md).

---

## WALL-ADAPT-001 — Interfaz única consumida por `ui` y `/recuperar`
- **ID:** `WALL-ADAPT-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`packages/cambalache-wallet/` expone una única interfaz tipada `WalletAdapter` (`connect`, `disconnect`, `ensureChain`, `signSiweMessage`, `signVerdict`, `lockNative`, `lockERC20`, `claim`, `refund` y suscripción a `WalletInteractionState`) implementada por `TangemWalletConnectAdapter`, `InjectedEip1193Adapter` y `DevAnvilAdapter` (este último habilitado únicamente cuando `CAMBALACHE_DEV_WALLETS=true` y `chainId === 31337`).

**Razón:** Mantiene a la UI desacoplada del proveedor de wallet y garantiza que `/recuperar` funcione con Tangem Wallet y wallets de navegador sin servidor.

---

## WALL-ADAPT-002 — Cero custodia y verificación de `lockId`
- **ID:** `WALL-ADAPT-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El módulo `wallet` nunca persiste claves privadas ni `preimages` en almacenamiento local ni los envía a terceros. Tras confirmar `lockNative` o `lockERC20`, lee el recibo on-chain, extrae el evento `Locked` y verifica que `lockId` coincide con el `sha256` determinista de los parámetros pactados.

**Razón:** Previene discrepancias de parámetros on-chain y refuerza `CAMB-PRIN-001`.
