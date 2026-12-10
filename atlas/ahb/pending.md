# Pendientes — Módulo `ahb`

**ID:** `ATLAS-AHB-PENDING`  
Ley correspondiente: [law/ahb/index.md](../../law/ahb/index.md) · Plantilla: [law/cambalache/templates/pending-item.md](../../law/cambalache/templates/pending-item.md).

---

## Implementar y verificar PoC `LAB-AHB-EPHEMERAL-CLUSTER`

- **ID:** `PEND-AHB-001`
- **Estado:** `hecho`
- **Creado:** `2026-12-09`
- **Ley:** `AHB-LIFE-001`..`003`, `AHB-VERIF-001`..`002`, `AHB-DEL-001`..`002`, `CAMB-LAB-001`, `CAMB-LAB-004`

### Descripción
Crear `lab/ahb/ephemeral-cluster/` con `cambalache-ahb-node`, `DockerAhbDriver` y `ProcessAhbDriver`, entrega E2EE de shares, consenso de veredicto EIP-712, liberación simultánea, `delete(self)` verificable en vivo en `docker ps` y evidencia en `evidencia/pruebas-manuales.md`.

### Siguiente paso
Usar `lab/.agents/skills/nuevo-poc/SKILL.md` para inicializar `lab/ahb/ephemeral-cluster/` y probar en `nix develop .#rust` + Docker.
