# Atlas — Módulo `mpc` (estado actual)

**ID:** `ATLAS-MPC`  
Ley correspondiente: [law/mpc/index.md](../../law/mpc/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

PoC aislada `LAB-MPC-SHA256-XSS-MPC` implementada, auditada y en estado `verificado` (9/9 pruebas automatizadas, 171 vectores SHA-256 bit a bit, `clippy`/`rustfmt` limpios y pruebas manuales en `evidencia/pruebas-manuales.md`). Pendiente de aprobación explícita del usuario antes de integrar a `crates/cambalache-mpc/` (`CAMB-LAB-005`).

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [law/mpc/](../../law/mpc/index.md) | Activo | Reglas `MPC-XSS-001`, `MPC-SHA256-001`, `MPC-SHA256-002`, `MPC-API-001`, `MPC-SEC-001`, `MPC-SEC-002` |
| [lab/mpc/sha256-xss-mpc/](../../lab/mpc/sha256-xss-mpc/README.md) | `verificado` | Crate Rust `cambalache-mpc` + CLI `mpc-demo` (XSS $n$-de-$n$, Kogge-Stone SHA-256 MPC, poda $O(1)$ de 96 B, `ZeroizeOnDrop`) |
| `crates/cambalache-mpc/` | Pendiente | Destino integrado tras aprobación explícita del usuario (`CAMB-LAB-005`) |

## PoCs en `lab/`

- [LAB-MPC-SHA256-XSS-MPC](../../lab/mpc/sha256-xss-mpc/README.md) (`verificado`) — XSS $n$-de-$n$ y MPC de SHA-256 con evidencia en [pruebas-manuales.md](../../lab/mpc/sha256-xss-mpc/evidencia/pruebas-manuales.md).

## Archivos operativos del módulo

- [inbox.md](./inbox.md)
- [pending.md](./pending.md)
- [log.md](./log.md)
