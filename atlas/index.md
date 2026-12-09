# Atlas de Cambalache — Índice

**ID:** `ATLAS-INDEX`  
Ley correspondiente: [law/index.md](../law/index.md).

`atlas/` describe lo que existe hoy en el repositorio para ayudar a agentes y personas a navegarlo sin adivinar. `law/` define lo que debe ser cierto; cuando haya diferencias, se registran como `DERIVA` en el `inbox.md` del módulo.

## Mapa de módulos

| Módulo | Atlas (estado actual) | Ley (especificación) | Estado |
|---|---|---|---|
| `cambalache` | [atlas/cambalache/index.md](./cambalache/index.md) | [law/cambalache/index.md](../law/cambalache/index.md) | Inicializado |

## Navegación rápida del repositorio

- **Especificaciones y principios:** [law/index.md](../law/index.md)
- **Laboratorio de PoCs aislados:** [lab/index.md](../lab/index.md)
- **Entorno Nix y devShells:** [flake.nix](../flake.nix)
- **Verificación de invariantes:** [scripts/check-repo.sh](../scripts/check-repo.sh)
- **Skills raíz:** `.agents/skills/` (enlazado en `.claude/skills`)
- **Skills anidados:** `atlas/.agents/skills/` y `lab/.agents/skills/`
