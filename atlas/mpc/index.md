# Atlas — Módulo `mpc` (estado actual)

**ID:** `ATLAS-MPC`  
Ley correspondiente: [law/mpc/index.md](../../law/mpc/index.md) · Volver a [atlas/index.md](../index.md).

## Resumen de estado

PoC `LAB-MPC-SHA256-XSS-MPC` **integrada** el 2026-12-09 en el proyecto principal (carpeta de lab congelada); antes verificada (9/9 pruebas automatizadas, 171 vectores SHA-256 bit a bit, `clippy`/`rustfmt` limpios y pruebas manuales en `evidencia/pruebas-manuales.md`). Pendiente de aprobación explícita del usuario antes de integrar a `crates/cambalache-mpc/` (`CAMB-LAB-005`).

## Componentes actuales

| Ruta | Estado | Descripción |
|---|---|---|
| [law/mpc/](../../law/mpc/index.md) | Activo | Reglas `MPC-XSS-001`, `MPC-SHA256-001`, `MPC-SHA256-002`, `MPC-API-001`, `MPC-SEC-001`, `MPC-SEC-002` |
| [lab/mpc/sha256-xss-mpc/](../../lab/mpc/sha256-xss-mpc/README.md) | `integrado` | Crate Rust `cambalache-mpc` + CLI `mpc-demo` (XSS $n$-de-$n$, Kogge-Stone SHA-256 MPC, poda $O(1)$ de 96 B, `ZeroizeOnDrop`) |
| [`crates/cambalache-mpc/`](../../crates/cambalache-mpc/) | Integrado | Destino integrado (integrado 2026-12-09) |

## PoCs en `lab/`

- [LAB-MPC-SHA256-XSS-MPC](../../lab/mpc/sha256-xss-mpc/README.md) (`integrado`) — XSS $n$-de-$n$ y MPC de SHA-256 con evidencia en [pruebas-manuales.md](../../lab/mpc/sha256-xss-mpc/evidencia/pruebas-manuales.md).

## Archivos operativos del módulo

- [inbox.md](./inbox.md)
- [pending.md](./pending.md)
- [log.md](./log.md)
