# Evidencia de pruebas — `LAB-WALLET-TANGEM-CONNECTOR`

- **PoC:** [`lab/wallet/tangem-connector/`](../README.md) (`ID: LAB-WALLET-TANGEM-CONNECTOR`)
- **Fecha:** `2026-12-09`
- **Estado de la PoC:** `activo` *(suite automatizada headless, verificación de tipos y compilación Vite verificadas en verde; pendiente únicamente la ronda manual con la tarjeta física Tangem Wallet del usuario sobre Base `8453` o Polygon `137` — honestidad técnica conforme a `CAMB-LAB-004` y `CAMB-PRIN-008`)*
- **Privacidad (`CAMB-LAYOUT-005`):** este archivo no contiene rutas locales personales, claves privadas reales, `preimages` reales ni `WALLETCONNECT_PROJECT_ID`.

---

## 1. Verificación automatizada (Nivel 1 — protocolo headless, tipos y compilación)

Entorno verificado: Node `v24.22.3`, npm `11.19.1` (compatible con `pnpm` bajo `nix develop .#ui`).

### 1.1 Verificación de tipos (`tsc --noEmit`)

```text
$ npm --prefix lab/wallet/tangem-connector run typecheck

> @cambalache/wallet-poc@0.1.0 typecheck
> tsc --noEmit
```

Resultado: **código de salida 0** (0 errores de tipos en modo `strict: true`).

### 1.2 Suite de pruebas headless (`vitest run --reporter=verbose`)

Cobertura ejecutada con firmas reales `secp256k1` (`viem/accounts`), validación con `viem.verifyMessage` y `viem.verifyTypedData`, codificación/decodificación ABI exacta de `CambalacheHTLC.sol` y ERC-20, verificación SHA-256 determinista de `lockId` (comparada byte a byte contra Web Crypto `SubtleCrypto`), estado `awaiting_nfc_tap` libre de jerga prohibida, timeout mínimo de `180_000 ms`, cancelación vía `AbortController` / `cancelPending()`, `session_delete` / `session_expire` / `disconnect` / `resetSession()`, rechazo por `chainId` equivocado y bloqueo estricto de `DevAnvilAdapter` fuera de `chainId === 31337`:

```text
$ npm --prefix lab/wallet/tangem-connector exec -- vitest run --reporter=verbose

 RUN  v3.2.7 <repo>

 ✓ lab/wallet/tangem-connector/src/__tests__/eip712-and-htlc.test.ts (6 tests) 570ms
   ✓ HTLC deterministic computeLockId y verificación de recibos (WALL-ADAPT-002) (3)
     ✓ computeLockId coincide byte a byte con Web Crypto SHA-256 para lockNative y lockERC20 20ms
     ✓ cualquier cambio en un parámetro altera el lockId determinista 4ms
     ✓ verifyLockedReceipt rechaza un evento Locked con lockId alterado 10ms
   ✓ Serialización EIP-712 estricta de Verdict (WALL-TANGEM-003 y CAMB-PRIN-005) (2)
     ✓ serializa types.EIP712Domain + types.Verdict sin BigInt crudos y soporta uint64 grandes  524ms
     ✓ rechaza cualquier decisión fuera de {1, 2} (CAMB-PRIN-005) 1ms
   ✓ Mensajes humanos de confirmación NFC libres de jerga prohibida (CAMB-PRIN-007) (1)
     ✓ todos los mensajes predeterminados evitan jerga criptográfica prohibida 3ms

 ✓ lab/wallet/tangem-connector/src/__tests__/injected-adapter.test.ts (2 tests) 608ms
   ✓ InjectedEip1193Adapter (MetaMask / Rabby) (2)
     ✓ informa PROVIDER_UNAVAILABLE si no existe window.ethereum 7ms
     ✓ conecta, cambia de red, firma SIWE/Verdict y ejecuta lockERC20 + claim  594ms

 ✓ lab/wallet/tangem-connector/src/__tests__/dev-anvil-adapter.test.ts (3 tests) 728ms
   ✓ DevAnvilAdapter — restricción estricta a chainId 31337 y bandera devWalletsEnabled (WALL-ADAPT-001) (3)
     ✓ rechaza conectar si devWalletsEnabled !== true incluso en 31337 8ms
     ✓ rechaza cualquier chainId !== 31337 incluso con devWalletsEnabled === true 3ms
     ✓ opera en chainId 31337 con cuentas Anvil #0, #1 y #2 para SIWE, Verdict y HTLC  713ms

 ✓ lab/wallet/tangem-connector/src/__tests__/tangem-adapter.test.ts (9 tests) 1652ms
   ✓ TangemWalletConnectAdapter — protocolo WalletConnect v2, NFC y HTLC (9)
     ✓ rechaza conectar si falta WALLETCONNECT_PROJECT_ID 24ms
     ✓ conecta exponiendo qrUri y tangemDeepLink, solicita namespaces exactos y optionalChains (WALL-TANGEM-001)  683ms
     ✓ firma SIWE (personal_sign) emitiendo awaiting_nfc_tap en lenguaje humano y verifica con viem.verifyMessage 206ms
     ✓ firma Verdict EIP-712 (aprobado y rechazado) con serialización estricta y verifica con viem.verifyTypedData 190ms
     ✓ ejecuta lockNative, verifica lockId determinista, claim y refund tras timelock 95ms
     ✓ falla con LockIdMismatchError si el evento Locked on-chain no coincide con computeLockId (WALL-ADAPT-002) 65ms
     ✓ lockERC20 ejecuta flujo secuencial en 2 pasos (approve monto exacto -> lockERC20) y omite approve si allowance alcanza (WALL-TANGEM-002) 78ms
     ✓ impone timeout mínimo de 180_000 ms y cancela limpiamente al vencer o vía AbortController 45ms
     ✓ maneja rechazo de usuario (4001), chainId equivocado, ensureChain, session_delete, session_expire y resetSession() 262ms

 Test Files  4 passed (4)
      Tests  20 passed (20)
   Duration  4.28s
```

### 1.3 Compilación de producción del banco aislado (`tsc --noEmit && vite build`)

```text
$ npm --prefix lab/wallet/tangem-connector run build

> @cambalache/wallet-poc@0.1.0 build
> tsc --noEmit && vite build

vite v6.4.6 building for production...
✓ 1925 modules transformed.
dist/assets/index-ZpYa2H2b.js                  98.45 kB │ gzip:  27.15 kB │ map:   194.79 kB
dist/assets/basic-CgOswi1Q.js                 106.74 kB │ gzip:  27.93 kB │ map:   345.98 kB
dist/assets/w3m-modal-DgCyFKYw.js             166.07 kB │ gzip:  34.73 kB │ map:   444.39 kB
dist/assets/index-ByX0UgmV.js                 466.79 kB │ gzip: 142.33 kB │ map: 1,642.87 kB
dist/assets/core-muEC9Xxl.js                  601.47 kB │ gzip: 177.02 kB │ map: 2,020.43 kB
dist/assets/index-Cqx8s9I-.js                 699.12 kB │ gzip: 218.03 kB │ map: 3,547.74 kB
✓ built in 10.83s
```

Resultado: **código de salida 0** (`1925` módulos transformados y bundle estático generado en `dist/` sin errores).

### 1.4 Invariantes del repositorio (`./scripts/check-repo.sh`)

```text
$ ./scripts/check-repo.sh
OK: todos los invariantes del repositorio Cambalache se cumplen.
```

---

## 2. Checklist de prueba manual con tarjeta física Tangem Wallet (Nivel 2 — pendiente de hardware del usuario)

> **Honestidad técnica (`CAMB-PRIN-008`, `WALL-TANGEM-004`):** Esta sección requiere interacción física NFC con una tarjeta **Tangem Wallet** real emparejada con la app móvil comercial de Tangem sobre una L2 EVM mainnet económica (**Base `8453`** o **Polygon `137`**), dado que la app comercial de Tangem no permite Sepolia ni Anvil (`31337`). Una vez ejecutada esta lista y registrados los resultados públicos (nunca claves privadas ni `WALLETCONNECT_PROJECT_ID`), la PoC podrá promoverse de `activo` a `verificado`.

### Preparación

- [ ] Copiar `lab/wallet/tangem-connector/.env.example` a `.env.local` (ignorado por git) y asignar `VITE_WALLETCONNECT_PROJECT_ID`.
- [ ] Ejecutar `pnpm dev` (o `npm run dev`) dentro de `lab/wallet/tangem-connector/` y abrir el banco aislado en el navegador.
- [ ] Seleccionar **Base Mainnet (`8453`)** o **Polygon Mainnet (`137`)**.

### Pruebas de conexión y firma sin costo de gas ($0)

- [ ] **Emparejamiento QR / enlace móvil:** escanear el QR SVG desde la app oficial de Tangem Wallet (o pulsar el enlace `tangem://wc?uri=...` en móvil). Confirmar que aparece la dirección EIP-55 correcta y la red esperada.
- [ ] **Prueba SIWE (`personal_sign`, $0 gas):** pulsar **"Firmar acceso de prueba"**, observar el aviso NFC con cuenta regresiva de 180 s, acercar la tarjeta física Tangem y confirmar `SIGNATURE_VALID = true`.
- [ ] **Prueba Verificador binario (`eth_signTypedData_v4`, $0 gas):** pulsar **"Aprobar entrega"** y luego **"Rechazar trato"**. Verificar que la app Tangem muestra el objeto estructurado sin errores de parseo ni alertas falsas, acercar la tarjeta y confirmar `VERDICT_SIGNATURE_VALID = true` en ambos casos.
- [ ] **Resiliencia de sesión:** desconectar la sesión desde la app Tangem móvil y confirmar que la página vuelve a `Sin conexión` de inmediato; probar **"Reiniciar conexión"** y reconectar limpiamente.

### Pruebas on-chain sobre `CambalacheHTLC.sol` verificado en L2 (montos simbólicos mínimos)

- [ ] **Red y contrato verificado:** indicar dirección pública de `CambalacheHTLC.sol` verificada en Basescan / Polygonscan / Sourcify: `TBD`
- [ ] **`lockNative` + `claim`:**
  - Ejecutar **"Proteger moneda nativa"** (toque NFC), confirmar `txHash` y verificación automática de `lockId`: `txHash = TBD`, `lockId = TBD`
  - Ejecutar **"Completar cobro"** (toque NFC) y confirmar recepción de fondos: `txHash = TBD`
- [ ] **`lockNative` + `refund` tras vencimiento (`CAMB-PRIN-003`):**
  - Ejecutar un segundo depósito con plazo límite de `180 s`: `txHash = TBD`, `lockId = TBD`
  - Esperar vencimiento del plazo y ejecutar **"Recuperar tras vencimiento"** (toque NFC): `txHash = TBD`
- [ ] *(Opcional recomendado)* **`lockERC20` en 2 pasos exactos (`WALL-TANGEM-002`):**
  - Confirmar *"Paso 1 de 2"* (`approve` por el monto exacto, sin aprobación ilimitada) -> espera de confirmación -> *"Paso 2 de 2"* (`lockERC20`): `approveTxHash = TBD`, `txHash = TBD`, `lockId = TBD`
