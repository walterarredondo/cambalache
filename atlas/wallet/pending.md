# Pendientes — Módulo `wallet`

**ID:** `ATLAS-WALLET-PENDING`  
Ley correspondiente: [law/wallet/index.md](../../law/wallet/index.md) · Plantilla: [law/cambalache/templates/pending-item.md](../../law/cambalache/templates/pending-item.md).

---

## Implementar y verificar PoC `LAB-WALLET-TANGEM-CONNECTOR`

- **ID:** `PEND-WALLET-001`
- **Estado:** `abierto`
- **Creado:** `2026-12-09`
- **Ley:** `WALL-TANGEM-001`..`004`, `WALL-ADAPT-001`..`002`, `CAMB-LAB-001`, `CAMB-LAB-004`

### Descripción
Crear `lab/wallet/tangem-connector/` con `WalletAdapter`, `TangemWalletConnectAdapter` (WalletConnect v2 + ergonomía NFC), `InjectedEip1193Adapter`, `DevAnvilAdapter`, tests automatizados contra respondedor WalletConnect v2 headless sobre Anvil, harness aislado de prueba manual con tarjeta física Tangem en L2 mainnet y evidencia en `evidencia/pruebas-manuales.md`.

### Siguiente paso
Usar `lab/.agents/skills/nuevo-poc/SKILL.md` para inicializar `lab/wallet/tangem-connector/` y probar en `nix develop .#ui`.
