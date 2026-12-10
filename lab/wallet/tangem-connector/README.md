# LAB-WALLET-TANGEM-CONNECTOR — Conector sin custodia para Tangem Wallet (WalletConnect v2 + NFC)

- **ID:** `LAB-WALLET-TANGEM-CONNECTOR`
- **Estado:** `activo`
- **Ley:** `CAMB-PRIN-001, CAMB-PRIN-003, CAMB-PRIN-005, CAMB-PRIN-007, CAMB-PRIN-008, WALL-TANGEM-001, WALL-TANGEM-002, WALL-TANGEM-003, WALL-TANGEM-004, WALL-ADAPT-001, WALL-ADAPT-002`
- **Destino:** `packages/cambalache-wallet/`

> Estados válidos: `borrador` | `activo` | `verificado` | `aceptado` | `integrado` | `abandonado`.
>
> **Nota de estado (`CAMB-LAB-004`, `CAMB-PRIN-008`):** La suite automatizada headless (protocolo WalletConnect v2, firmas criptográficas reales `personal_sign` / EIP-712 `Verdict`, flujo ERC-20 de 2 pasos exactos, verificación determinista SHA-256 de `lockId`, resiliencia y `DevAnvilAdapter`), la verificación de tipos y la compilación del banco aislado están en verde. La PoC permanece en estado `activo` hasta completar la firma física manual con la tarjeta **Tangem Wallet** del usuario sobre una L2 mainnet EVM (Base `8453` o Polygon `137`).

## Objetivo

Validar de forma aislada la capa TypeScript sin custodia del módulo `wallet` (`WalletAdapter`), con soporte prioritario para **Tangem Wallet** (hardware cold wallet NFC mediante WalletConnect v2) junto con `InjectedEip1193Adapter` y `DevAnvilAdapter`, antes de integrarla en `packages/cambalache-wallet/` para su consumo por `ui` y `/recuperar`.

En particular, esta PoC verifica:

1. **Transporte WalletConnect v2 y namespaces EVM (`WALL-TANGEM-001`):** generación de QR `wc:...` y enlace móvil `tangem://wc?uri=...`, solicitud de `eth_sendTransaction`, `personal_sign`, `eth_signTypedData_v4`, `wallet_switchEthereumChain` y eventos `chainChanged`/`accountsChanged`, uso de `optionalChains` para redes EVM adicionales y validación estricta de `chainId` antes de cada operación.
2. **Ergonomía NFC, timeouts largos y flujo ERC-20 en dos pasos (`WALL-TANGEM-002`, `CAMB-PRIN-007`):** emisión del estado `awaiting_nfc_tap` con mensajes en lenguaje humano sin jerga criptográfica prohibida, timeout configurable con mínimo de **180 segundos** cancelable (`AbortController` o botón cancelar), manejo de `session_delete`, `session_expire`, `disconnect`, `accountsChanged`, `chainChanged` y `resetSession()`, más flujo ERC-20 seguro (`allowance` -> `approve` por el **monto exacto**, nunca `MaxUint256` -> espera de confirmación -> `lockERC20`).
3. **Serialización EIP-712 estricta (`WALL-TANGEM-003`, `CAMB-PRIN-005`):** envío de `eth_signTypedData_v4` con `[checksumAddress, JSON.stringify(fullEip712Object)]` declarando explícitamente `types.EIP712Domain` y `types.Verdict` sin valores `BigInt` sin serializar y aceptando únicamente decisión binaria (`1 = aprobado`, `2 = rechazado`).
4. **Cero custodia y verificación determinista de `lockId` (`WALL-ADAPT-002`, `CAMB-PRIN-001`, `CAMB-PRIN-003`):** el módulo nunca persiste claves privadas ni `preimages`; tras confirmar `lockNative` o `lockERC20`, lee el recibo on-chain, extrae el evento `Locked` y comprueba que `lockId` coincide con `sha256(abi.encode(chainId, contractAddress, sender, recipient, token, amount, hashlock, timelock, salt))`.
5. **Interfaz unificada y restricción de pruebas locales (`WALL-ADAPT-001`):** `DevAnvilAdapter` queda estrictamente bloqueado salvo cuando `devWalletsEnabled === true` y `chainId === 31337`.
6. **Honestidad técnica (`CAMB-PRIN-008`, `WALL-TANGEM-004`):** documentación explícita de que la app comercial de Tangem soporta exclusivamente mainnets (sin Sepolia ni Anvil), que el navegador opera vía WalletConnect v2 E2EE y no Web NFC directo, y que las firmas EVM `secp256k1` no son post-cuánticas.

## Enfoque

- **Entorno reproducible:** usa el shell raíz `nix develop .#ui` (Node + TypeScript + `pnpm`), sin necesidad de `flake.nix` propio. También funciona directamente con `npm`.
- **Librería aislada (`src/lib/`):** cero dependencias de React; exporta `WalletAdapter`, tipos, ABI completo de `CambalacheHTLC.sol` y ERC-20 mínimo, `computeLockId`, `buildVerdictTypedDataJson`, `TangemWalletConnectAdapter`, `InjectedEip1193Adapter` y `DevAnvilAdapter`.
- **Banco aislado de pruebas manuales (`src/harness/` + `index.html`):** aplicación Vite + React mínima en español y lenguaje humano para escanear el QR SVG con una tarjeta Tangem real (o usar enlace móvil `tangem://wc?uri=...`), verificar SIWE y veredicto binario del Verificador ($0 gas) y ejecutar `lockNative`, `lockERC20`, `claim` y `refund` mostrando el aviso NFC y cuenta regresiva de 180 s.
- **Suite automatizada (`src/__tests__/`):** simulador headless compatible con EIP-1193 / WalletConnect v2 respaldado por firmas criptográficas reales de `viem/accounts` y máquina de estados `CambalacheHTLC` + ERC-20 para validar el protocolo completo sin red externa.

## Plan de pruebas manuales

### Nivel 1 — Verificación automatizada local (sin hardware ni red externa)

1. Entrar al entorno de desarrollo (`nix develop .#ui`) y ubicarse en `lab/wallet/tangem-connector/`.
2. Instalar dependencias (`pnpm install` o `npm install --no-package-lock`).
3. Ejecutar:
   ```bash
   pnpm typecheck
   pnpm test
   pnpm build
   ```
   *(Con `npm`: `npm run typecheck && npm test && npm run build`.)*
4. **Criterio de éxito:** 0 errores de TypeScript, todas las pruebas unitarias e integradas headless en verde y compilación Vite limpia.

### Nivel 2 — Verificación manual con tarjeta física Tangem Wallet (pendiente de hardware del usuario)

1. Copiar `.env.example` a `.env.local` (nunca versionar `.env.local`; `CAMB-LAYOUT-005`) y configurar `VITE_WALLETCONNECT_PROJECT_ID` con un Project ID gratuito de Reown / WalletConnect Cloud.
2. Levantar el banco aislado con `pnpm dev` (o `npm run dev`) y abrir la URL local mostrada por Vite.
3. Seleccionar **Base Mainnet (`8453`)** o **Polygon Mainnet (`137`)** — redes principales económicas soportadas por la app comercial de Tangem (`WALL-TANGEM-004`).
4. Pulsar **"Conectar Tangem Wallet (tarjeta física)"**, escanear el código QR desde la app oficial de Tangem (o abrir el enlace móvil) y confirmar que la dirección EIP-55 y la red activa coinciden.
5. **Pruebas sin costo de gas ($0):**
   - Pulsar **"Firmar acceso de prueba"** (SIWE / `personal_sign`), acercar la tarjeta física Tangem al teléfono al ver el aviso NFC y confirmar `SIGNATURE_VALID = true`.
   - Pulsar **"Aprobar entrega"** y luego **"Rechazar trato"** (Verificador binario EIP-712), confirmar que la app Tangem muestra los campos legibles sin errores de parseo ni falsas alertas, acercar la tarjeta física y confirmar `VERDICT_SIGNATURE_VALID = true`.
6. **Pruebas on-chain de depósito protegido (con `CambalacheHTLC.sol` desplegado y verificado en explorador y monto simbólico mínimo):**
   - Ejecutar **"Proteger moneda nativa"** (`lockNative`), verificar el toque NFC y comprobar que el `lockId` devuelto coincide con el cálculo determinista.
   - Ejecutar **"Completar cobro"** (`claim`) y confirmar recepción de fondos.
   - Ejecutar un segundo depósito con plazo corto (~180 s), esperar el vencimiento y ejecutar **"Recuperar tras vencimiento"** (`refund`), comprobando devolución íntegra (`CAMB-PRIN-003`).
   - *(Opcional recomendado)* Probar **"Proteger token ERC-20"** verificando el flujo secuencial *"Paso 1 de 2 (autorizar monto exacto)"* -> *"Paso 2 de 2 (proteger fondos)"*.
7. Registrar los hashes públicos de transacción y resultados verificados en [`evidencia/pruebas-manuales.md`](./evidencia/pruebas-manuales.md) (nunca incluir claves privadas, `preimages` reales ni `WALLETCONNECT_PROJECT_ID`) y promover `Estado` a `verificado`.

## Evidencia

- Registro de ejecución automatizada y checklist de verificación física con tarjeta Tangem: [`evidencia/pruebas-manuales.md`](./evidencia/pruebas-manuales.md).

## Notas de estado

- `2026-12-09`: creada e implementada en estado `activo`. Suite automatizada (`vitest`: 20/20), verificación de tipos (`tsc --noEmit`) y compilación (`vite build`) en verde; pendiente únicamente la ronda manual con tarjeta física Tangem del usuario para pasar a `verificado`.
