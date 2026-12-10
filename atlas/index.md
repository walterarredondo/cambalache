# Atlas de Cambalache — Índice

**ID:** `ATLAS-INDEX`  
Ley correspondiente: [law/index.md](../law/index.md).

`atlas/` describe lo que existe hoy en el repositorio para ayudar a agentes y personas a navegarlo sin adivinar. `law/` define lo que debe ser cierto; cuando haya diferencias, se registran como `DERIVA` en el `inbox.md` del módulo.

## Mapa de módulos

| Módulo | Atlas (estado actual) | Ley (especificación) | Estado |
|---|---|---|---|
| `cambalache` | [atlas/cambalache/index.md](./cambalache/index.md) | [law/cambalache/index.md](../law/cambalache/index.md) | Activo (`ADR-CAMB-0002` aceptado) |
| `mpc` | [atlas/mpc/index.md](./mpc/index.md) | [law/mpc/index.md](../law/mpc/index.md) | PoC `verificado` en `lab/` |
| `contracts` | [atlas/contracts/index.md](./contracts/index.md) | [law/contracts/index.md](../law/contracts/index.md) | PoC `verificado` en `lab/` |
| `wallet` | [atlas/wallet/index.md](./wallet/index.md) | [law/wallet/index.md](../law/wallet/index.md) | PoC `activo` en `lab/` (pendiente prueba física Tangem) |
| `ahb` | [atlas/ahb/index.md](./ahb/index.md) | [law/ahb/index.md](../law/ahb/index.md) | PoC `verificado` en `lab/` |
| `server` | [atlas/server/index.md](./server/index.md) | [law/server/index.md](../law/server/index.md) | PoC `verificado` en `lab/` |
| `ui` | [atlas/ui/index.md](./ui/index.md) | [law/ui/index.md](../law/ui/index.md) | PoC `verificado` en `lab/` |

## Navegación rápida del repositorio

- **Especificaciones y principios:** [law/index.md](../law/index.md)
- **Laboratorio de PoCs aislados:** [lab/index.md](../lab/index.md)
- **Entorno Nix y devShells:** [flake.nix](../flake.nix)
- **Verificación de invariantes:** [scripts/check-repo.sh](../scripts/check-repo.sh)
- **Skills raíz:** `.agents/skills/` (enlazado en `.claude/skills`)
- **Skills anidados:** `atlas/.agents/skills/` y `lab/.agents/skills/`
