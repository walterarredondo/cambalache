# LAB-SERVER-SELFHOST-API — Servidor Cambalache autoalojado (`Axum` + `SQLite`)

- **ID:** `LAB-SERVER-SELFHOST-API`
- **Estado:** `integrado`
- **Ley:** `CAMB-PRIN-001, CAMB-PRIN-004, CAMB-PRIN-005, CAMB-PRIN-006, CAMB-PRIN-007, SRV-AUTH-001, SRV-AUTH-002, SRV-DEAL-001, SRV-DEAL-002, SRV-DEAL-003, SRV-DEPLOY-001, SRV-DEPLOY-002`
- **Destino:** `crates/cambalache-server/` y `deploy/`

> Estados válidos: `borrador` | `activo` | `verificado` | `aceptado` | `integrado` | `abandonado`.

## Objetivo

Validar de forma aislada en Rust el módulo `server` de **Cambalache**:

1. **Autenticación sin custodia SIWE / EIP-4361 (`SRV-AUTH-001`, `SRV-AUTH-002`, `CAMB-PRIN-001`):** inicio de sesión exclusivo por wallet sin contraseñas ni proveedores externos, nonce CSPRNG de 16 bytes con consumo atómico de un solo uso (TTL 300 s), sesiones con token opaco de 256 bits hasheado con SHA-256 en SQLite, cookies `HttpOnly; SameSite=Strict` (+ `Secure` bajo HTTPS), lista blanca opcional `ALLOWED_WALLETS` y aislamiento estricto de `CAMBALACHE_DEV_WALLETS` únicamente para cadenas locales (`chainId == 31337`).
2. **API de tratos, RBAC estricto y eventos en tiempo real SSE (`SRV-DEAL-001`, `CAMB-PRIN-004`, `CAMB-PRIN-005`):** soporte para tipos `bien`, `servicio` y `activo_por_activo` con modalidades **HTLC** `intercambio`, `pago_con_garantia` y `garantia_mutua`; exigencia obligatoria de tres direcciones distintas (`party_a`, `party_b`, `verifier`); control de acceso por trato devolviendo `404 Not Found` a cualquier cuarto usuario autenticado; flujo SSE en vivo `/api/v1/deals/{id}/events`.
3. **Proxy opaco E2EE y cero persistencia de secretos (`SRV-DEAL-002`, `CAMB-PRIN-001`, `CAMB-LAYOUT-005`):** reenvío de sobres cifrados E2EE hacia los 3 nodos efímeros **AHB** (`cambalache-ahb`) y recolección en tránsito de fragmentos liberados sin almacenar jamás `preimages`, fragmentos **XSS** ni claves privadas en SQLite ni en logs.
4. **Purga post-cierre (`SRV-DEAL-003`, `CAMB-PRIN-006`):** recepción autenticada por HMAC-SHA256 de eventos **AHB** (`POST /api/v1/internal/ahb-events`) y aplicación automática de `RETENTION_MODE` (`ephemeral` por defecto: purga con `PRAGMA secure_delete = ON` de `description`, `verification_condition`, `verifier`, `hashlock_a`, `hashlock_b` y `ahb_cluster_ref` al confirmarse `AHB_CLUSTER_DESTROYED`; `minimal`: conserva resumen no sensible del historial).
5. **Empaquetado de despliegue propio (`SRV-DEPLOY-001`, `SRV-DEPLOY-002`):** configuración pública segura en `GET /api/v1/config`, observabilidad en `GET /api/v1/health`, servicio opcional de estáticos `ui` (`STATIC_UI_DIR`) con fallback SPA, y artefactos reproducibles en `deploy/` (`Dockerfile.server`, `docker-compose.yml` con perfiles `local` y `tls`, `Caddyfile.example` y `.env.example`).

## Enfoque

### Entorno reproducible (`CAMB-BUILD-001`)

- Compilación y pruebas en Rust (`#![forbid(unsafe_code)]`): `nix develop .#rust`.
- Base de datos SQLite embebida con `rusqlite` (`bundled`), `PRAGMA journal_mode = WAL`, `PRAGMA foreign_keys = ON` y `PRAGMA secure_delete = ON`.
- Reutiliza directamente las PoCs verificadas `cambalache-ahb` (`lab/ahb/ephemeral-cluster`) y `cambalache-htlc` (`lab/contracts/htlc-evm/src/rust`), y mantiene paridad 1:1 de rutas HTTP, campos JSON `camelCase` y eventos SSE con `lab/ui/web-app/`.

### Arquitectura del crate `cambalache-server`

| Ruta | Responsabilidad |
|---|---|
| `src/config.rs` | Carga de variables de entorno, `RetentionMode` (`ephemeral` \| `minimal`), `ServerPublicConfig` y bloqueo estricto de `CAMBALACHE_DEV_WALLETS` cuando `chainId != 31337`. |
| `src/db.rs` | Esquema SQLite sin columnas de secretos (`users`, `auth_nonces`, `sessions`, `deals`), consumo atómico anti-replay de nonces, sesiones por hash SHA-256 y purga `ephemeral` post-cierre. |
| `src/siwe.rs` | Parser y verificador EIP-4361 / EIP-191 compatible con formato estándar SIWE y encabezado humano de `ui`. |
| `src/models.rs` | Contratos JSON alineados 1:1 con `lab/ui/web-app/src/types/cambalache.ts`. |
| `src/state.rs` | Estado compartido de la aplicación: driver **AHB** (`ProcessAhbDriver` / `DockerAhbDriver`), lector on-chain (`HtlcReader`), handles efímeros en RAM y canales SSE por trato. |
| `src/routes/` | Endpoints de sistema (`/config`, `/health`), autenticación SIWE (`/auth/*`), API de tratos + RBAC + proxy opaco E2EE + SSE + webhook HMAC (`/deals*`, `/internal/ahb-events`) y soporte `STATIC_UI_DIR`. |
| `src/bin/cambalache-server.rs` | Binario principal del servidor autoalojado. |
| `src/bin/server-demo.rs` | CLI reproducible de verificación manual con servidor real + clúster **AHB** de 3 procesos + auditoría SQLite. |
| `deploy/` | `Dockerfile.server`, `docker-compose.yml` (perfiles `local` y `tls`), `Caddyfile.example` y `.env.example`. |

## Plan de pruebas manuales

Desde `lab/server/selfhost-api/`:

1. **Análisis estático y pruebas automatizadas:**
   ```bash
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```
   - *Criterio de éxito:* 0 advertencias en `clippy` y todas las pruebas unitarias e integradas en verde (incluyendo SIWE, anti-replay, `ALLOWED_WALLETS`, bloqueo de `CAMBALACHE_DEV_WALLETS` fuera de `31337`, RBAC `404`, flujo real completo `bien` + `pago_con_garantia` con 3 procesos **AHB** y purga SQLite, y flujo `servicio` + `garantia_mutua` con rechazo y eventos SSE).
2. **Demostración manual reproducible (`server-demo`):**
   ```bash
   cargo run --bin server-demo
   ```
   - *Criterio de éxito:* verifica `GET /api/v1/health` y `GET /api/v1/config`, autentica 3 wallets por SIWE, ejecuta el trato de tipo `bien` (`pago_con_garantia`, aprobado -> liberación -> `Claimed` -> `delete(self)` -> `DESTROYED`) y el trato de tipo `servicio` (`garantia_mutua`, rechazado -> SSE -> `delete(self)` -> `DESTROYED`), e inspecciona la base SQLite confirmando **0 bytes de preimages/shares** y purga efectiva en modo `RETENTION_MODE=ephemeral`.
3. **Validación de artefactos de despliegue propio:**
   ```bash
   docker compose -f deploy/docker-compose.yml --env-file deploy/.env.example --profile local config --quiet
   docker compose -f deploy/docker-compose.yml --env-file deploy/.env.example --profile tls config --quiet
   ```
   - *Criterio de éxito:* configuración Docker Compose válida sin errores en ambos perfiles (`local` y `tls`).

## Evidencia

- Registro completo de salidas reales (`cargo test`, `clippy`, `server-demo`, `GET /api/v1/health`, inspección SQLite y validación `docker compose config`): [evidencia/pruebas-manuales.md](./evidencia/pruebas-manuales.md).

## Notas de estado

- `2026-12-09`: creada estructura inicial de la PoC `LAB-SERVER-SELFHOST-API` en estado `activo`.
- `2026-12-09`: promovido a estado `verificado` tras aprobar `cargo clippy --all-targets -- -D warnings` (0 advertencias), `cargo test` (11/11 pruebas en verde con clústeres **AHB** reales de 3 procesos), `server-demo` en modos `ephemeral` y `minimal` (0 fugas en escaneo binario de SQLite y purga confirmada), validación `docker compose config` para perfiles `local` y `tls`, y `./scripts/check-repo.sh` (`evidencia/pruebas-manuales.md`).
- `2026-12-09`: `integrado` a pedido del usuario («integrar en una aplicación funcional»). Destino: `crates/cambalache-server/` y `deploy/`. Pruebas posintegración: pruebas de integración del servidor, flujo completo real en navegador y despliegue Docker Compose (`deploy/cambalache.sh demo`). Carpeta congelada (`CAMB-LAB-006`).
