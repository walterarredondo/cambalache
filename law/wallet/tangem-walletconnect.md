# Integración con Tangem Wallet (WalletConnect v2 + NFC)

**ID:** `LAW-WALLET-TANGEM`  
Volver a [law/wallet/index.md](./index.md).

---

## WALL-TANGEM-001 — Transporte WalletConnect v2 y namespaces EVM
- **ID:** `WALL-TANGEM-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`TangemWalletConnectAdapter` conecta navegadores web con la app oficial de **Tangem Wallet** mediante WalletConnect v2 (QR `wc:...` en escritorio y enlace móvil `tangem://wc?uri=...`), solicitando bajo el namespace `eip155` los métodos `personal_sign`, `eth_signTypedData_v4`, `eth_sendTransaction` y `wallet_switchEthereumChain`, con validación estricta de `chainId` antes de cada operación.

**Razón:** Tangem no publica SDK Web NFC de navegador; WalletConnect v2 es el canal oficial cifrado extremo a extremo hacia el chip EAL6+ de la tarjeta.

---

## WALL-TANGEM-002 — Ergonomía NFC, timeouts y flujo ERC-20 en dos pasos
- **ID:** `WALL-TANGEM-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cada solicitud de firma o transacción hacia Tangem emite el estado `awaiting_nfc_tap` con mensaje en lenguaje humano (`CAMB-PRIN-007`), usa un timeout mínimo de 180 segundos cancelable y maneja limpiamente `session_delete`, `session_expire` y `resetSession()`. En `lockERC20`, consulta `allowance` por RPC y, si es insuficiente, ejecuta `approve` por el **monto exacto** (nunca `MaxUint256`), esperando confirmación on-chain antes de disparar el segundo toque NFC para `lockERC20`.

**Razón:** A diferencia de las wallets de navegador, la firma física por NFC requiere interacción manual secuencial y puede sufrir bloqueos de pantalla en el teléfono.

---

## WALL-TANGEM-003 — Serialización EIP-712 estricta y compatibilidad Blockaid
- **ID:** `WALL-TANGEM-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`eth_signTypedData_v4` se envía con `[checksumAddress, JSON.stringify(fullEip712Object)]` declarando explícitamente `types.EIP712Domain` y `types.Verdict` sin valores `BigInt` sin serializar. Los despliegues de `CambalacheHTLC.sol` en L2 mainnet usados con Tangem DEBEN estar verificados en explorador para una simulación legible sin alertas falsas.

**Razón:** Evita rechazos de parseo en la app móvil de Tangem y falsos positivos del analizador de seguridad Blockaid.

---

## WALL-TANGEM-004 — Límites reales y verificación en dos niveles
- **ID:** `WALL-TANGEM-004`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El módulo documenta explícitamente (`CAMB-PRIN-008`) que: (1) la app comercial de Tangem soporta exclusivamente mainnets y no permite añadir Sepolia ni Anvil; (2) requiere `WALLETCONNECT_PROJECT_ID` opcional (el relay solo ve tráfico E2EE y nunca claves ni `preimages`); y (3) las firmas EVM `secp256k1` de Tangem no son post-cuánticas. Por ello, las pruebas automatizadas validan el protocolo con un respondedor simulado WalletConnect v2 sobre Anvil, mientras la prueba manual con tarjeta física Tangem en `lab/wallet/tangem-connector/` se ejecuta en una L2 EVM mainnet económica (p. ej. Base `8453` o Polygon `137`).

**Razón:** Asegura honestidad técnica y pruebas reproducibles tanto en CI como con hardware Tangem real.
