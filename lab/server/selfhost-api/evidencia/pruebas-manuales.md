# Evidencia de pruebas manuales y automatizadas — `LAB-SERVER-SELFHOST-API`

- **PoC:** `lab/server/selfhost-api/` (`LAB-SERVER-SELFHOST-API`)
- **Fecha:** `2026-12-09`
- **Entorno:** Linux, `rustc 1.99.1`, `cargo 1.99.1`, `Docker 29.9.3`, `Docker Compose 5.7.1`, SQLite embebido (`rusqlite 0.32.1` con feature `bundled` + `PRAGMA secure_delete = ON`)
- **Leyes verificadas:** `CAMB-PRIN-001`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`, `CAMB-PRIN-007`, `SRV-AUTH-001`, `SRV-AUTH-002`, `SRV-DEAL-001`, `SRV-DEAL-002`, `SRV-DEAL-003`, `SRV-DEPLOY-001`, `SRV-DEPLOY-002`

> **Nota de privacidad (`CAMB-LAYOUT-005`, `SRV-DEAL-002`):** Todas las identidades utilizadas son cuentas deterministas desechables de prueba sobre `chainId = 31337`. No se registra ninguna clave privada, `preimage`, fragmento **XSS**, sobre cifrado ni ruta local personal.

---

## 1. Análisis estático (`cargo clippy --all-targets -- -D warnings`)

Comando ejecutado desde `lab/server/selfhost-api/`:

```bash
cargo clippy --all-targets -- -D warnings
```

Resultado (código de salida `0`, 0 advertencias, `#![forbid(unsafe_code)]`):

```text
    Checking cambalache-server v0.1.0 (lab/server/selfhost-api)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.99s
```

---

## 2. Batería completa de pruebas automatizadas (`cargo test`)

Comando ejecutado desde `lab/server/selfhost-api/`:

```bash
cargo test
```

Resultado: **11/11 pruebas en verde** (3 unitarias + 8 de integración reales, incluyendo clústeres **AHB** reales de 3 procesos `cambalache-ahb-node` con **MPC de SHA-256** completo, SSE en vivo, `delete(self)` y auditoría binaria de SQLite):

```text
running 3 tests
test config::tests::dev_wallets_strictly_requires_anvil_chain_id ... ok
test config::tests::parses_sqlite_urls_and_supported_tokens ... ok
test siwe::tests::parses_standard_and_spanish_siwe_headers_and_verifies_signature ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

running 8 tests
test https_origin_sets_secure_cookie_flag ... ok
test allowed_wallets_rejects_unauthorized_with_403_and_allows_member ... ok
test dev_wallets_blocked_outside_31337_and_health_checks_all_subsystems ... ok
test siwe_full_flow_nonce_replay_invalid_sig_cookie_profile_and_logout ... ok
test static_ui_dir_serves_spa_fallback_without_shadowing_api_404 ... ok
test rejects_duplicate_roles_and_enforces_strict_rbac_404_for_fourth_user ... ok
test e2e_bien_pago_con_garantia_approved_real_ahb_3_processes_and_sqlite_ephemeral_purge ... ok
test e2e_servicio_garantia_mutua_rejected_with_live_sse_and_cancel_minimal_mode ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.16s
```

### Matriz de reglas verificadas en `cargo test`

| Regla | Prueba que la valida | Criterio confirmado |
|---|---|---|
| `SRV-AUTH-001` | `siwe_full_flow_nonce_replay_invalid_sig_cookie_profile_and_logout`, `https_origin_sets_secure_cookie_flag` | Nonce CSPRNG 16 B hex; replay rechazado (`401`); firma inválida rechazada (`401`); cookie `HttpOnly; SameSite=Strict` (+ `Secure` bajo `https://`); `/auth/me`; alias humano UTF-8 máx. 40 chars; `/auth/logout` revoca sesión en SQLite. |
| `SRV-AUTH-002` | `allowed_wallets_rejects_unauthorized_with_403_and_allows_member`, `dev_wallets_blocked_outside_31337_and_health_checks_all_subsystems` | Wallet externa a `ALLOWED_WALLETS` recibe `403`; `CAMBALACHE_DEV_WALLETS=true` con `chainId != 31337` (p. ej. Base `8453`) se fuerza a `devWalletsEnabled: false`. |
| `SRV-DEAL-001` | `rejects_duplicate_roles_and_enforces_strict_rbac_404_for_fourth_user` | Rechazo (`400`) si `party_a`, `party_b` y `verifier` no son 3 direcciones distintas; 4.º usuario autenticado recibe `404 Not Found` en `GET /deals/{id}`, `GET /events`, `POST /accept`, `POST /verdict` y `GET /release`; webhook sin HMAC válido rechazado (`403`). |
| `SRV-DEAL-002` | `e2e_bien_pago_con_garantia_approved_real_ahb_3_processes_and_sqlite_ephemeral_purge` | Proxy opaco E2EE y recolección `/release` en tránsito; 0 columnas de secretos en SQLite y **0 bytes** de `preimages`, fragmentos **XSS** o `ciphertext` en el archivo SQLite crudo. |
| `SRV-DEAL-003` | `e2e_bien_...`, `e2e_servicio_...` | `RETENTION_MODE=ephemeral` purga a `NULL` `description`, `verification_condition`, `verifier`, `hashlock_a`, `hashlock_b` y `ahb_cluster_ref` al recibirse `AHB_CLUSTER_DESTROYED`; `RETENTION_MODE=minimal` conserva resumen no sensible y limpia `ahb_cluster_ref`. |
| `SRV-DEPLOY-001` | `static_ui_dir_serves_spa_fallback_without_shadowing_api_404` | `STATIC_UI_DIR` sirve `index.html` en `/` y rutas SPA (`/tratos/...`) con `200 OK`, manteniendo `404` JSON en `/api/v1/*`. |
| `SRV-DEPLOY-002` | `dev_wallets_blocked_outside_31337_and_health_checks_all_subsystems` | `GET /api/v1/config` expone configuración pública (incluyendo `walletConnectProjectId`, `tangemEnabled`, `retentionMode`); `GET /api/v1/health` valida SQLite, RPC, bytecode de contrato HTLC (`200 ok` / `503 degraded`) y driver **AHB**. |

---

## 3. Prueba manual reproducible (`server-demo` en modo `ephemeral` y `minimal`)

### 3.1 Ejecución en modo `RETENTION_MODE=ephemeral` (predeterminado)

Comando ejecutado desde `lab/server/selfhost-api/`:

```bash
cargo run --bin server-demo -- --retention-mode ephemeral
```

Salida real (resumida sin rutas personales ni secretos):

```text
=== Cambalache Server Demo (LAB-SERVER-SELFHOST-API) ===
RETENTION_MODE = ephemeral
[1/6] GET /api/v1/health -> status=ok sqlite_ok=true rpc_connected=true contract_verified=true ahb_driver=process
[2/6] GET /api/v1/config -> appName='Cambalache Demo Local' chainId=31337 devWalletsEnabled=true retentionMode=Ephemeral
[3/6] SIWE autenticado: Ana (0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf), Beto (0x2B5AD5c4795c026514f8317c7a215E218DcCD6cF), Carlos (0x6813Eb9362372EEF6200f3b1dbC3f819671cBA69)
[4/6] Escenario 1: Trato 'bien' (pago_con_garantia) — flujo completo aprobado + purga
  -> Trato deal-de18e2a1-6a5e-4f40-82fa-4f172876c668 aceptado: estado=AhbReady, nodos AHB activos=3
  -> MPC de SHA-256 verificado por los 3 nodos AHB: mpcVerified=true estado=FundingPending
  -> Ambos HTLCs validados on-chain por los 3 nodos AHB: estado=AwaitingVerifier
  -> Veredicto aprobado (EIP-712) con unanimidad 3/3: estado=Released
  -> Liberación atómica verificada localmente (SHA-256 == hashlock A y B; cero secretos logueados)
  -> delete(self) completado: estado=Destroyed destroyedAt=Some("2026-12-09T23:54:27.914457194+00:00")
     eventos SSE=["DEAL_UPDATED", ..., "AHB_NODE_STATE", "MPC_VERIFIED", ..., "HTLCS_LOCKED", ..., "RELEASED", ..., "AHB_NODE_SELF_DESTRUCTING", "AHB_NODE_SELF_DESTRUCTING", "AHB_NODE_SELF_DESTRUCTING", "AHB_CLUSTER_DESTROYED"]
[5/6] Escenario 2: Trato 'servicio' (garantia_mutua) — rechazo + SSE + delete(self)
  -> Trato deal-ef4c94cc-3fe6-4f96-b2cd-31bbcbad0f18 rechazado y autodestruido: estado=Destroyed
     eventos SSE=["DEAL_UPDATED", ..., "AHB_NODE_STATE", "MPC_VERIFIED", ..., "HTLCS_LOCKED", ..., "REJECTED", ..., "AHB_NODE_SELF_DESTRUCTING", "AHB_NODE_SELF_DESTRUCTING", "AHB_NODE_SELF_DESTRUCTING", "AHB_CLUSTER_DESTROYED"]
[6/6] Auditoría SQLite directa (purga post-cierre y cero secretos):
  -> id=deal-de18e2a1-6a5e-4f40-82fa-4f172876c668 kind=bien mode=pago_con_garantia state=DESTROYED description=None verification_condition=None verifier=None hashlock_a=None hashlock_b=None ahb_cluster_ref=None destroyed_at=Some("2026-12-09T23:54:27.914457194+00:00")
  -> id=deal-ef4c94cc-3fe6-4f96-b2cd-31bbcbad0f18 kind=servicio mode=garantia_mutua state=DESTROYED description=None verification_condition=None verifier=None hashlock_a=None hashlock_b=None ahb_cluster_ref=None destroyed_at=Some("2026-12-09T23:54:33.674556912+00:00")
  -> Escaneo binario SQLite (53248 bytes, 28 artefactos secretos comprobados): fugas detectadas = 0
=== DEMO COMPLETADA EN VERDE ===
```

### 3.2 Ejecución en modo `RETENTION_MODE=minimal`

Comando ejecutado desde `lab/server/selfhost-api/`:

```bash
cargo run --bin server-demo -- --retention-mode minimal
```

Auditoría SQLite resultante (conserva resumen no sensible histórico con `ahb_cluster_ref=None`, `state=DESTROYED` y 0 fugas de secretos):

```text
[6/6] Auditoría SQLite directa (purga post-cierre y cero secretos):
  -> id=deal-e0c8133f-2416-47e7-9862-cdcc22d23072 kind=bien mode=pago_con_garantia state=DESTROYED description=Some("Entrega presencial de bicicleta carbono talla M con factura original") verification_condition=Some("El mecánico del taller revisó cuadro, frenos y transmisión y se entregó la bicicleta") verifier=Some("0x6813Eb9362372EEF6200f3b1dbC3f819671cBA69") hashlock_a=Some("0xd8391187ab1b0e74524a46531e245d469e7bb657fb95cf24a694b15a3dd892cc") hashlock_b=Some("0x68d8fb2cb35f2f20042be9bace65088fd204f02e4a8897700aa92042b154f2a2") ahb_cluster_ref=None destroyed_at=Some("2026-12-09T23:54:59.542306324+00:00")
  -> id=deal-7d3a1562-5bd6-4643-8915-e3af4ac94f90 kind=servicio mode=garantia_mutua state=DESTROYED description=Some("Revisión completa de tablero principal con dictamen técnico") verification_condition=Some("Inspector certificó continuidad y protecciones operativas") verifier=Some("0x6813Eb9362372EEF6200f3b1dbC3f819671cBA69") hashlock_a=Some("0x2d463215867e37d9ceaf357b93587501fa8bfb97c0b0e0e18a051caa33f24a09") hashlock_b=Some("0x3d1799f8dcc71869e9507f1e4c71cfdfd3a911736f5148d38ffd36f1531ccd17") ahb_cluster_ref=None destroyed_at=Some("2026-12-09T23:55:05.081666950+00:00")
  -> Escaneo binario SQLite (53248 bytes, 28 artefactos secretos comprobados): fugas detectadas = 0
=== DEMO COMPLETADA EN VERDE ===
```

Se comprobó además que al finalizar no quedó ningún subproceso residual `cambalache-ahb-node` activo en el sistema.

---

## 4. Validación de despliegue propio (`deploy/docker-compose.yml`) e invariantes del repositorio

Comandos ejecutados:

```bash
cd lab/server/selfhost-api
docker compose -f deploy/docker-compose.yml --env-file deploy/.env.example --profile local config --services
docker compose -f deploy/docker-compose.yml --env-file deploy/.env.example --profile tls config --services
docker compose -f deploy/docker-compose.yml --env-file deploy/.env.example --profile local config --quiet
docker compose -f deploy/docker-compose.yml --env-file deploy/.env.example --profile tls config --quiet
```

Salida real (código de salida `0` en ambos perfiles):

```text
anvil
docker-socket-proxy
cambalache-server
htlc-deployer
---
docker-socket-proxy
cambalache-server
caddy
---
DOCKER_COMPOSE_CONFIG_OK
```

Verificación de invariantes del repositorio desde la raíz:

```bash
./scripts/check-repo.sh
```

```text
OK: todos los invariantes del repositorio Cambalache se cumplen.
```
