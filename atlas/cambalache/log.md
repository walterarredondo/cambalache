# Bitácora — Cambalache

**ID:** `ATLAS-CAMB-LOG`  
Ley correspondiente: [law/cambalache/index.md](../../law/cambalache/index.md).

Registro cronológico de hitos e ítems cerrados desde [inbox.md](./inbox.md).

---

## 2026-12-09 — Inicialización base del repositorio

- **Referencia:** `ADR-CAMB-0001`
- **Resumen:** Se inicializó la estructura base de Cambalache en español y Markdown: `law/cambalache/` (con los 8 principios y gobernanza), `atlas/cambalache/`, `lab/`, `AGENTS.md` anidados con symlinks `CLAUDE.md`, skills anidados en `.agents/skills/` con symlinks `.claude/skills`, `flake.nix` con devShells base y por módulo, y `scripts/check-repo.sh`.

## 2026-12-09 — Enmienda de `CAMB-PRIN-008` y `UI-LANG-002` (sin promesas post-cuánticas)

- **Referencia:** permiso explícito del usuario en la conversación (`CAMB-AGENT-001`).
- **Resumen:** Tangem aún no ofrece firmas resistentes a ataques cuánticos; para no prometer lo que no se
  puede cumplir, el sitio deja de afirmar resistencia cuántica. El acordeón técnico pasa a mostrar
  «Funciona hoy» y «En desarrollo (WIP)». Se actualizaron `apps/web` (acordeón y su prueba) y `README.md`.

## 2026-12-09 — Integración en aplicación funcional

- **Referencia:** `CAMB-LAB-005`, instrucción del usuario «integrar en una aplicación funcional».
- **Resumen:** `mpc`, `contracts`, `ahb`, `server` y `ui` integrados en `crates/`, `contracts/evm/`, `apps/web/`
  y `deploy/`; interfaz rediseñada (identidad visual en `assets/identidad-visual.md`, recorrido animado
  `/como-funciona`); flujo real completo verificado en navegador (aprobación con cobro y rechazo con
  reembolso); despliegue con `./deploy/cambalache.sh`. `wallet` sigue `activo` (ver `atlas/wallet/inbox.md`).

