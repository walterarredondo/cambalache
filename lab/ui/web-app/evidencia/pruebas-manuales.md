# Evidencia de pruebas — `LAB-UI-WEB-APP`

- **PoC:** [`lab/ui/web-app/`](../README.md) (`ID: LAB-UI-WEB-APP`)
- **Fecha:** `2026-12-09`
- **Estado de la PoC:** `verificado`
- **Privacidad (`CAMB-LAYOUT-005`):** este archivo no contiene rutas locales personales, claves privadas reales, `preimages` reales ni `WALLETCONNECT_PROJECT_ID` reales.

---

## 1. Entorno de verificación

- Node: `v24.22.3`
- npm: `11.19.1` (compatible con `pnpm` bajo `nix develop .#ui`)
- Librería de billeteras reutilizada por alias `@cambalache/wallet`: `lab/wallet/tangem-connector/src/lib/`

---

## 2. Verificación de tipos (`tsc --noEmit`)

```text
$ npm --prefix lab/ui/web-app run typecheck

> @cambalache/web-app-poc@0.1.0 typecheck
> tsc --noEmit
```

Resultado: **código de salida 0** (0 errores con `strict: true`, `noUnusedLocals: true`, `noUncheckedIndexedAccess: true`).

---

## 3. Suite automatizada (`vitest run --reporter=verbose`)

Cobertura ejecutada:

- **`UI-LANG-001` (`CAMB-PRIN-007`):** recorre las 6 vistas principales (`/ingresar` con QR Tangem y aviso `awaiting_nfc_tap`, `/` con las 3 pestañas, `/tratos/nuevo` en sus 3 pasos, `/tratos/:id` en todos los estados `DRAFT`..`DESTROYED` con acordeón técnico cerrado y aviso NFC `Paso 1 de 2`, `/tratos/:id/verificar` con diálogo de confirmación y `/recuperar` completo), fallando si el DOM visible contiene cualquier palabra de `/\b(preimage|hashlock|htlc|timelock|beaver|xss|mpc|eip-712|bytes32|keccak|sha-256|personal_sign|eth_sendtransaction|caip-10|apdu)\b/i`.
- **`UI-LANG-002` (`CAMB-PRIN-008`):** confirma que el acordeón *"Detalles técnicos y honestidad técnica"* inicia cerrado (`aria-expanded="false"`, sin montar contenido técnico en el DOM) y al abrirse explícitamente expone la honestidad técnica (MPC de SHA-256 post-cuántico frente a firmas EVM/Tangem `secp256k1` no post-cuánticas, contenedores destruidos y contrato `CambalacheHTLC.sol`).
- **`UI-FLOW-001`:** verifica `generatePreimage()`, coincidencia byte a byte de `SHA-256` con Web Crypto, `splitXss`/`reconstructXss` (3 fragmentos), cifrado/descifrado E2EE `X25519 + HKDF-SHA256 + ChaCha20-Poly1305` en hex y base64, rechazo ante alteraciones y vector determinista reproducible para cotejar 1:1 con Rust.
- **`UI-FLOW-002` (`CAMB-PRIN-005`):** verifica que `/tratos/:id/verificar` muestra únicamente resumen del bien/servicio, condición acordada, tiempo restante y exactamente 2 botones de decisión (*"Aprobar entrega"* y *"Rechazar trato"*), firmando EIP-712 real con `WalletAdapter.signVerdict`.
- **`UI-FLOW-003` (`CAMB-PRIN-006`):** verifica que el envío de sobres E2EE jamás transmite el secreto en claro y que los eventos SSE transicionan en vivo las 3 tarjetas (*Nodo temporal 1/2/3*) de *Activo* -> *Borrando memoria* -> *Destruido y eliminado*.
- **`UI-REC-001` / `UI-REC-002` (`CAMB-PRIN-001`, `CAMB-PRIN-003`):** verifica que `respaldo-trato-<id>.json` jamás contiene secretos ajenos ni claves privadas y que `/recuperar` opera 100 % cuando `fetch` hacia el backend falla con `TypeError: Failed to fetch` (0 peticiones a `/api/v1/*`), consultando solo el RPC y ejecutando `refund` y `claim`.

```text
$ npm --prefix lab/ui/web-app run test -- --reporter=verbose

> @cambalache/web-app-poc@0.1.0 test
> vitest run --reporter=verbose

 RUN  v3.2.7 <repo>/lab/ui/web-app

 ✓ src/__tests__/local-secrets.test.ts (5 tests) 164ms
   ✓ Criptografía local en navegador: XSS n-de-n, SHA-256 y E2EE (UI-FLOW-001) (5)
     ✓ genera preimages de 32 bytes y coincide byte a byte entre @noble/hashes y Web Crypto SHA-256 13ms
     ✓ divide y reconstruye secretos por XSS (3 fragmentos) exactamente igual que cambalache-mpc 10ms
     ✓ cifra y descifra sobres E2EE (X25519 + HKDF-SHA256 + ChaCha20-Poly1305) en hex y base64, rechazando alteraciones 49ms
     ✓ produce un vector determinista reproducible para cotejar 1:1 con Rust (cambalache-ahb-node) 25ms
     ✓ prepareEncryptedSharesForDeal entrega solo compromiso público y sobres cifrados reconstruibles por los 3 nodos 62ms

 ✓ src/__tests__/verifier-flow.test.tsx (2 tests) 1053ms
   ✓ Pantalla estrictamente binaria del Verificador (UI-FLOW-002, CAMB-PRIN-005) (2)
     ✓ muestra resumen, condición, cuenta regresiva y EXACTAMENTE dos botones de decisión (Aprobar entrega y Rechazar trato) firmando EIP-712  747ms
     ✓ permite rechazar el trato con firma EIP-712 binaria (decision=2) disparando destrucción inmediata  304ms

 ✓ src/__tests__/delete-self-live.test.tsx (2 tests) 1143ms
   ✓ Flujo local XSS/E2EE y panel en vivo delete(self) (CAMB-PRIN-006, UI-FLOW-001, UI-FLOW-003) (2)
     ✓ envía solo sobres cifrados E2EE desde el navegador (nunca el secreto en claro) y completa verificación privada  923ms
     ✓ transiciona en vivo por SSE las 3 tarjetas de nodos temporales: Activo -> Borrando memoria -> Destruido y eliminado 217ms

 ✓ src/__tests__/recovery-offline.test.tsx (2 tests) 1937ms
   ✓ Respaldo local sin secretos (UI-REC-001) y recuperación autónoma /recuperar sin servidor (UI-REC-002) (2)
     ✓ UI-REC-001: respaldo-trato-<id>.json contiene los campos exigidos y jamás claves privadas ni secretos ajenos 67ms
     ✓ UI-REC-002: /recuperar funciona 100% cuando el backend falla con TypeError: Failed to fetch, consultando solo el RPC  1867ms

 ✓ src/__tests__/login-and-wizard.test.tsx (1 test) 2676ms
   ✓ Acceso sin custodia (/ingresar) y asistente de creación (/tratos/nuevo) (1)
     ✓ permite iniciar sesión con cuenta de pruebas local (SIWE real), personalizar alias y crear un trato en 3 pasos  2673ms

 ✓ src/__tests__/human-language.test.tsx (2 tests) 2974ms
   ✓ Lenguaje humano estricto (UI-LANG-001) y acordeón de honestidad técnica (UI-LANG-002) (2)
     ✓ UI-LANG-001: las 6 rutas principales, estados del trato y banner NFC de Tangem tienen CERO jerga criptográfica prohibida  2900ms
     ✓ UI-LANG-002: al abrir explícitamente el acordeón 'Detalles técnicos y honestidad técnica' se muestra la explicación CAMB-PRIN-008 71ms

 Test Files  6 passed (6)
      Tests  14 passed (14)
   Duration  7.75s
```

---

## 4. Vector determinista E2EE para cotejo 1:1 con Rust (`cambalache-ahb-node`)

Parámetros del sobre E2EE (`X25519` + `HKDF-SHA256` con `salt = ""`, `info = UTF8("cambalache-ahb-share-v1|" + dealId + "|" + partyId)` + `ChaCha20-Poly1305` con nonce de 12 bytes y AAD vacío). Verificado independientemente contra OpenSSL (`node:crypto` RFC 7748 / RFC 5869 / RFC 8439: `matchNodePub = true`, `matchEphPub = true`, `matchShared = true`, `matchKey = true`, `matchCiphertext = true`):

| Campo | Valor de prueba desechable (jamás usar en producción) |
|---|---|
| `dealId` | `deal-interop-v1` |
| `partyId` | `1` |
| `hkdfInfo` (UTF-8) | `cambalache-ahb-share-v1\|deal-interop-v1\|1` |
| `hkdfSalt` | *(vacío — 0 bytes / `None` en Rust `hkdf`)* |
| `nodeX25519Privkey` (hex) | `0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20` |
| `nodeX25519Pubkey` (hex) | `07a37cbc142093c8b755dc1b10e86cb426374ad16aa853ed0bdfc0b2b86d1c7c` |
| `ephemeralX25519Privkey` (hex) | `2122232425262728292a2b2c2d2e2f303132333435363738393a3b3c3d3e3f40` |
| `e2eeEphemeralPubkey` (hex) | `5869aff450549732cbaaed5e5df9b30a6da31cb0e5742bad5ad4a1a768f1a67b` |
| `e2eeEphemeralPubkeyBase64` | `WGmv9FBUlzLLqu1eXfmzCm2jHLDldCutWtShp2jxpns=` |
| `x25519SharedSecret` (hex) | `a84dc7c3c8f058b1b2dc4cd1e9b5dc0a7987f88b6a9564cde3391fc421159e77` |
| `chacha20AeadKey` (hex) | `13179601c488221e86e69cf91fe884bde575c92685f4834cee96e422de55b230` |
| `nonce` (hex) | `000102030405060708090a0b` |
| `nonceBase64` | `AAECAwQFBgcICQoL` |
| `sharePlaintext` (hex, 32 bytes) | `a0a1a2a3a4a5a6a7a8a9aaabacadaeafb0b1b2b3b4b5b6b7b8b9babbbcbdbebf` |
| `ciphertext` (hex, 48 bytes = 32 + 16 tag) | `78c3bed11899a36fdd53b647de206b72a10bb732972f5bbbf012043fc2ce39c25635becb1428a1db0f4e652c6c7b70ad` |
| `ciphertextBase64` | `eMO+0RiZo2/dU7ZH3iBrcqELtzKXL1u78BIEP8LOOcJWNb7LFCih2w9OZSxse3Ct` |

---

## 5. Compilación de producción (`tsc --noEmit && vite build`)

```text
$ npm --prefix lab/ui/web-app run build

> @cambalache/web-app-poc@0.1.0 build
> tsc --noEmit && vite build

vite v6.4.6 building for production...
✓ 1942 modules transformed.
dist/assets/index-DXNZ1llQ.js                  98.45 kB │ gzip:  27.16 kB │ map:   194.79 kB
dist/assets/basic-Clm9BjHS.js                 106.74 kB │ gzip:  27.94 kB │ map:   345.98 kB
dist/assets/w3m-modal-DJgn6WUa.js             166.07 kB │ gzip:  34.73 kB │ map:   444.39 kB
dist/assets/index-lR3YDE9q.js                 423.92 kB │ gzip: 126.68 kB │ map: 1,381.01 kB
dist/assets/core-BXPRPYde.js                  601.47 kB │ gzip: 177.03 kB │ map: 2,020.43 kB
dist/assets/index-D7YG8DTB.js                 833.46 kB │ gzip: 263.71 kB │ map: 4,322.00 kB
✓ built in 9.03s
```

---

## 6. Verificación HTTP del bundle compilado (`vite preview`)

Servidor levantado localmente en `http://127.0.0.1:4176` sobre `dist/`:

```text
GET / -> HTTP 200 (426 bytes, hasRoot=true)
GET /ingresar -> HTTP 200 (426 bytes, hasRoot=true)
GET /tratos/nuevo -> HTTP 200 (426 bytes, hasRoot=true)
GET /tratos/trato-auto-01 -> HTTP 200 (426 bytes, hasRoot=true)
GET /tratos/trato-auto-01/verificar -> HTTP 200 (426 bytes, hasRoot=true)
GET /recuperar -> HTTP 200 (426 bytes, hasRoot=true)
GET /assets/index-D7YG8DTB.js -> HTTP 200 (833464 bytes, content-type=text/javascript)
GET /assets/index-tQwijW8q.css -> HTTP 200 (15069 bytes, content-type=text/css)
```

---

## 7. Invariantes del repositorio (`./scripts/check-repo.sh`)

```text
$ ./scripts/check-repo.sh
OK: todos los invariantes del repositorio Cambalache se cumplen.
```
