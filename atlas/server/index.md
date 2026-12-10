# Atlas — Módulo `server` (estado actual)

**ID:** `ATLAS-SERVER`  
Ley correspondiente: [law/server/index.md](../../law/server/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

PoC aislada `LAB-SERVER-SELFHOST-API` implementada, auditada y en estado `verificado` (11/11 pruebas Rust con integración real de clúster **AHB** de 3 procesos, `clippy` limpio, `server-demo` en modos `ephemeral` y `minimal` con `PRAGMA secure_delete = ON` y 0 fugas en escaneo binario SQLite, y `docker compose config` validado para perfiles `local` y `tls`). Pendiente de aprobación explícita del usuario antes de integrar a `crates/cambalache-server/` y `deploy/` (`CAMB-LAB-005`).

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [law/server/](../../law/server/index.md) | Activo | Reglas `SRV-AUTH-001`..`002`, `SRV-DEAL-001`..`003`, `SRV-DEPLOY-001`..`002` |
| [lab/server/selfhost-api/](../../lab/server/selfhost-api/README.md) | `verificado` | Crate Rust `cambalache-server` + CLI `server-demo` + artefactos `deploy/` (`docker-compose.yml` perfiles `local` y `tls`, `Dockerfile.server`, `Caddyfile.example`, `.env.example`) |
| `crates/cambalache-server/` | Pendiente | Destino integrado del servidor autoalojado Axum + SQLite tras aprobación del usuario |
| `deploy/` | Pendiente | Destino integrado de `docker-compose.yml`, Dockerfiles y `.env.example` tras aprobación del usuario |

## PoCs en `lab/`

- [LAB-SERVER-SELFHOST-API](../../lab/server/selfhost-api/README.md) (`verificado`) — Servidor Cambalache autoalojado (`Axum` + `SQLite`) con SIWE, RBAC, SSE, proxy opaco E2EE y purga post-cierre; evidencia en [pruebas-manuales.md](../../lab/server/selfhost-api/evidencia/pruebas-manuales.md).

## Archivos operativos del módulo

- [inbox.md](./inbox.md)
- [pending.md](./pending.md)
- [log.md](./log.md)
