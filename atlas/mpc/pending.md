# Pendientes — Módulo `mpc`

**ID:** `ATLAS-MPC-PENDING`  
Ley correspondiente: [law/mpc/index.md](../../law/mpc/index.md) · Plantilla: [law/cambalache/templates/pending-item.md](../../law/cambalache/templates/pending-item.md).

---

## Implementar y verificar PoC `LAB-MPC-SHA256-XSS-MPC`

- **ID:** `PEND-MPC-001`
- **Estado:** `hecho`
- **Creado:** `2026-12-09`
- **Ley:** `MPC-XSS-001`, `MPC-SHA256-001`, `MPC-SHA256-002`, `CAMB-LAB-001`, `CAMB-LAB-004`

### Descripción
Crear `lab/mpc/sha256-xss-mpc/` con XSS $n$-de-$n$, circuito booleano FIPS 180-4 SHA-256 (Kogge-Stone), poda de estados, `zeroize`, pruebas automatizadas y evidencia manual en `evidencia/pruebas-manuales.md`.

### Siguiente paso
Usar `lab/.agents/skills/nuevo-poc/SKILL.md` para inicializar `lab/mpc/sha256-xss-mpc/` y compilar/probar en `nix develop .#rust`.
