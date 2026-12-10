# Ley — Módulo `server`

**ID:** `LAW-SERVER`  
Volver a [law/index.md](../index.md) · Estado actual en [atlas/server/index.md](../../atlas/server/index.md).

## Propósito

Especificar el servidor **Cambalache** autoalojado en Rust (`Axum` + `SQLite`): autenticación sin custodia por wallet (SIWE), API de trueque de bienes/servicios/activos con RBAC estricto, proxy opaco E2EE hacia el **AHB**, eventos en tiempo real SSE, retención mínima post-cierre y empaquetado de despliegue propio (`CAMB-PRIN-001`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`, `CAMB-PRIN-007`).

## Documentos normativos

| Tema | Archivo | ID |
|---|---|---|
| Autenticación sin custodia (SIWE) | [auth-siwe.md](./auth-siwe.md) | `LAW-SERVER-AUTH` |
| API de tratos, RBAC y retención mínima | [deals-api.md](./deals-api.md) | `LAW-SERVER-DEALS` |
| Despliegue de servidor propio (Self-Hosting) | [self-hosting.md](./self-hosting.md) | `LAW-SERVER-DEPLOY` |

## Referencias

- PoC aislada prevista: `lab/server/selfhost-api/` (`LAB-SERVER-SELFHOST-API`).
- Destino integrado previsto: `crates/cambalache-server/` y `deploy/`.
- Decisión marco: [ADR-CAMB-0002](../cambalache/decisions/0002-especificacion-v1.md).
