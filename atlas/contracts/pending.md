# Pendientes — Módulo `contracts`

**ID:** `ATLAS-CONTRACTS-PENDING`  
Ley correspondiente: [law/contracts/index.md](../../law/contracts/index.md) · Plantilla: [law/cambalache/templates/pending-item.md](../../law/cambalache/templates/pending-item.md).

---

## Implementar y verificar PoC `LAB-CONTRACTS-HTLC-EVM`

- **ID:** `PEND-CONTRACTS-001`
- **Estado:** `hecho`
- **Creado:** `2026-12-09`
- **Ley:** `CONT-HTLC-001`..`004`, `CONT-ADAPT-001`, `CONT-ADAPT-002`, `CAMB-LAB-001`, `CAMB-LAB-004`

### Descripción
Crear `lab/contracts/htlc-evm/` con `CambalacheHTLC.sol`, `MockERC20.sol`, suite Foundry (unitarias, fuzzing e invariantes), scripts `Deploy.s.sol` / `Recover.s.sol`, adaptador Rust `HtlcReader` y evidencia manual en `evidencia/pruebas-manuales.md`.

### Siguiente paso
Usar `lab/.agents/skills/nuevo-poc/SKILL.md` para inicializar `lab/contracts/htlc-evm/` y probar en `nix develop .#contracts`.
