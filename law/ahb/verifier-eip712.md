# Veredicto binario EIP-712 del Verificador

**ID:** `LAW-AHB-VERIFIER`  
Volver a [law/ahb/index.md](./index.md).

---

## AHB-VERIF-001 — Decisión estrictamente binaria e inmutable
- **ID:** `AHB-VERIF-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El **Verificador** firma con su wallet un mensaje estructurado EIP-712 `Verdict` bajo dominio `{ name: "CambalacheAHB", version: "1", chainId, verifyingContract }` cuyo campo `decision` acepta únicamente `1` (`aprobado`) o `2` (`rechazado`). Cualquier otro valor se rechaza con HTTP `400`, y la primera firma válida congela el veredicto de forma irreversible.

**Razón:** Cumplimiento estricto de `CAMB-PRIN-005` y compatibilidad con firma física en **Tangem Wallet** (`WALL-TANGEM-003`).

---

## AHB-VERIF-002 — Protección anti-replay y separación de roles
- **ID:** `AHB-VERIF-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`Verdict` liga criptográficamente `dealCommitment = sha256("cambalache-verdict-v1" || deal_id || hashlock_a || hashlock_b || party_a || party_b || verifier)`, `hashlockA`, `hashlockB`, `issuedAt` y `expiresAt`. Cada nodo verifica `ecrecover == VERIFIER_ADDR`, vigencia temporal y que `party_a`, `party_b` y `verifier` sean tres direcciones distintas.

**Razón:** Impide reutilizar un veredicto en otro trato o suplantar al **Verificador**.
