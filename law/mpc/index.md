# Ley — Módulo `mpc`

**ID:** `LAW-MPC`  
Volver a [law/index.md](../index.md) · Estado actual en [atlas/mpc/index.md](../../atlas/mpc/index.md).

## Propósito

Especificar las primitivas criptográficas en Rust de **XSS** ($n$-de-$n$) y **MPC de SHA-256** que permiten a un **AHB** verificar de forma distribuida el compromiso SHA-256 de un `preimage` sin reconstruirlo ni exponerlo antes del cierre del trato (`CAMB-PRIN-002`, `CAMB-PRIN-008`, `CAMB-BUILD-001`).

## Documentos normativos

| Tema | Archivo | ID |
|---|---|---|
| Esquema XSS y circuito MPC de SHA-256 | [xss-sha256.md](./xss-sha256.md) | `LAW-MPC-SHA256` |
| Límites de seguridad y honestidad técnica | [security-bounds.md](./security-bounds.md) | `LAW-MPC-SEC` |

## Referencias

- PoC aislada prevista: `lab/mpc/sha256-xss-mpc/` (`LAB-MPC-SHA256-XSS-MPC`).
- Destino integrado previsto: `crates/cambalache-mpc/`.
- Decisión marco: [ADR-CAMB-0002](../cambalache/decisions/0002-especificacion-v1.md).
