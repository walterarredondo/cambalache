# LAB-UI-WEB-APP — Interfaz web en lenguaje humano y recuperación autónoma sin servidor

- **ID:** `LAB-UI-WEB-APP`
- **Estado:** `integrado`
- **Ley:** `CAMB-PRIN-001, CAMB-PRIN-003, CAMB-PRIN-004, CAMB-PRIN-005, CAMB-PRIN-006, CAMB-PRIN-007, CAMB-PRIN-008, UI-LANG-001, UI-LANG-002, UI-FLOW-001, UI-FLOW-002, UI-FLOW-003, UI-REC-001, UI-REC-002`
- **Destino:** `apps/web/`

> Estados válidos: `borrador` | `activo` | `verificado` | `aceptado` | `integrado` | `abandonado`.

## Objetivo

Validar de forma aislada la interfaz web TypeScript (`React 19` + `Vite`) de **Cambalache**, garantizando:

1. **Lenguaje humano cotidiano verificable (`CAMB-PRIN-007`, `UI-LANG-001`):** las 6 vistas principales (`/ingresar`, `/`, `/tratos/nuevo`, `/tratos/:id`, `/tratos/:id/verificar`, `/recuperar`) —incluyendo el banner de espera NFC de Tangem (`awaiting_nfc_tap`) y todos los estados del trato con el acordeón técnico cerrado— expresan el negocio en español cotidiano sin ninguna jerga criptográfica prohibida.
2. **Honestidad técnica explícita para revisores (`CAMB-PRIN-008`, `UI-LANG-002`):** el acordeón colapsado (cerrado por defecto) *"Detalles técnicos y honestidad técnica"* documenta con claridad que el **MPC de SHA-256** es resistente a ataques cuánticos mientras que las firmas nativas EVM y de **Tangem Wallet** (`secp256k1` / EIP-712) no lo son, además de mostrar identificadores de contenedores destruidos y enlaces de transacción.
3. **Criptografía local estricta en el navegador (`UI-FLOW-001`, `CAMB-PRIN-001`, `CAMB-PRIN-004`):** generación de `preimage` de 32 bytes con Web Crypto CSPRNG, `SHA-256`, división **XSS** $n$-de-$n$ ($n = 3$) y cifrado E2EE `X25519 + HKDF-SHA256 + ChaCha20-Poly1305` interoperable 1:1 con Rust (`cambalache-ahb-node`). El secreto en claro nunca se envía al servidor.
4. **Reutilización directa del módulo `wallet` (`lab/wallet/tangem-connector/src/lib/`):** soporte para **Tangem Wallet** (QR SVG, enlace móvil `tangem://wc?uri=...`, aviso NFC con cuenta regresiva de 180 s y pasos `Paso 1 de 2` / `Paso 2 de 2`), billetera de navegador EIP-1193 y cuentas locales de pruebas (Ana, Beto y Carlos).
5. **Pantalla binaria del Verificador (`UI-FLOW-002`, `CAMB-PRIN-005`):** `/tratos/:id/verificar` muestra únicamente el resumen del bien o servicio, la condición acordada, el tiempo restante y exactamente dos botones: **"Aprobar entrega"** y **"Rechazar trato"**, firmando mediante `WalletAdapter.signVerdict`.
6. **Panel visual en vivo de `delete(self)` (`UI-FLOW-003`, `CAMB-PRIN-006`):** las 3 tarjetas (*Nodo temporal 1/2/3*) transicionan en vivo por SSE de *Activo* -> *Borrando memoria* -> *Destruido y eliminado*.
7. **Recuperación autónoma 100 % sin servidor (`UI-REC-001`, `UI-REC-002`, `CAMB-PRIN-001`, `CAMB-PRIN-003`):** descarga de `respaldo-trato-<id>.json` sin secretos ajenos ni claves privadas y ruta `/recuperar` completamente desconectada de `/api/v1/*`, consultando directamente `CambalacheHTLC.sol` vía `viem` y soportando tanto **Tangem Wallet** como billetera de navegador.

## Enfoque

- **Entorno reproducible:** usa el shell raíz `nix develop .#ui` (Node 24 + TypeScript + Vite + Vitest); compatible también directamente con `npm`.
- **Reutilización limpia del módulo `wallet`:** alias `@cambalache/wallet` configurado en `tsconfig.json`, `vite.config.ts` y `vitest.config.ts` apuntando a `../../wallet/tangem-connector/src/lib/index.ts`.
- **Criptografía local (`src/crypto/local-secrets.ts`):** `@noble/curves/ed25519` (`x25519`) + `@noble/hashes/hkdf` + `@noble/hashes/sha2` + `@noble/ciphers/chacha` (`chacha20poly1305`), con `salt` vacío e `info = UTF8("cambalache-ahb-share-v1|" + dealId + "|" + partyId)` y limpieza explícita de buffers (`wipeBytes`).
- **Cliente API + modo demostración aislada (`src/api/client.ts`):** implementa el contrato HTTP + `EventSource` SSE de la sección 5.5 (`HttpCambalacheApiClient`) junto a `DemoCambalacheApiClient` para probar la PoC sin servidor levantado manteniendo real la criptografía local XSS/E2EE, la validación de firmas SIWE/EIP-712 y los eventos SSE de destrucción de nodos.
- **Aislamiento arquitectónico de `/recuperar`:** la ruta `/recuperar` se monta fuera de `AppProvider` y no importa `src/api/client.ts`, garantizando cero peticiones hacia `/api/v1/*`.

## Plan de pruebas manuales

1. Entrar a `lab/ui/web-app/` e instalar dependencias (`npm install --no-package-lock` o `pnpm install`).
2. Ejecutar verificación de tipos, suite automatizada y compilación de producción:
   ```bash
   npm run typecheck
   npm test
   npm run build
   ```
3. Levantar la aplicación compilada en vista previa (`npm run preview -- --host 127.0.0.1 --port 4176`) o modo desarrollo (`npm run dev`):
   - En `/ingresar`: comprobar el botón **"Conectar Tangem Wallet (tarjeta física)"** (QR SVG, enlace móvil y botón reiniciar sesión), **"Conectar billetera del navegador"** y los 3 perfiles de **"Modo de pruebas local"** (*Ana*, *Beto*, *Carlos*).
   - En `/`: recorrer las pestañas *Activos*, *Pendientes de revisar* y *Finalizados*, verificar el botón *"Crear nuevo trato"* y el enlace *"Recuperar fondos sin servidor"*.
   - En `/tratos/nuevo`: completar los 3 pasos eligiendo *Un bien*, *Un servicio* o *Intercambio directo de activos*.
   - En `/tratos/:id`: ejecutar la preparación privada local, *"Proteger mis fondos ahora"*, descargar `respaldo-trato-<id>.json`, observar las 3 tarjetas de nodos temporales transicionar hasta *Destruido y eliminado* y comprobar que *"Detalles técnicos y honestidad técnica"* inicia cerrado.
   - En `/tratos/:id/verificar` (como *Carlos (Verificador)*): verificar que existen exactamente dos botones (*"Aprobar entrega"* y *"Rechazar trato"*), confirmar diálogo y firmar.
   - En `/recuperar` (con el servidor backend apagado o inaccesible): cargar `respaldo-trato-<id>.json`, consultar el estado directamente contra el RPC EVM y confirmar las acciones *"Recuperar mis fondos ahora"* y *"Completar cobro"*.
4. **Criterio de éxito:** `tsc --noEmit`, `vitest run` (incluyendo `UI-LANG-001`, `UI-LANG-002`, `UI-FLOW-001`, `UI-FLOW-002`, `UI-REC-001`, `UI-REC-002` y transición live de `delete(self)`), `vite build` y verificación HTTP del bundle servido en verde.

## Evidencia

- Resultados reales de ejecución, vector determinista E2EE para cotejo con Rust y verificación HTTP del bundle en [`evidencia/pruebas-manuales.md`](./evidencia/pruebas-manuales.md).

## Notas de estado

- `2026-12-09`: PoC aislada creada en `lab/ui/web-app/` y promovida a `verificado` tras pasar `tsc --noEmit` (0 errores), `vitest run` (6 archivos, 14/14 pruebas en verde incluyendo `UI-LANG-001`, `UI-LANG-002`, `UI-FLOW-001`, `UI-FLOW-002`, `UI-FLOW-003`, `UI-REC-001` y `UI-REC-002`), `vite build`, verificación HTTP del bundle servido sobre las 6 rutas y `./scripts/check-repo.sh`.
- `2026-12-09`: `integrado` a pedido del usuario («integrar en una aplicación funcional»). Destino: `apps/web/` (interfaz rediseñada). Pruebas posintegración: 14/14 Vitest (incluye `UI-LANG-001`/`002`, `UI-FLOW-001`..`003`, `UI-REC-001`/`002`) y flujo E2E real en navegador con 3 personas (aprobación y rechazo/reembolso). Carpeta congelada (`CAMB-LAB-006`).
