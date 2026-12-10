# Ciclo de vida del clúster efímero AHB y consenso

**ID:** `LAW-AHB-LIFE`  
Volver a [law/ahb/index.md](./index.md).

---

## AHB-LIFE-001 — Clúster efímero de 3 nodos sin persistencia en disco
- **ID:** `AHB-LIFE-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cada trato acordado levanta su propia instancia **AHB** de $n = 3$ nodos independientes (`party_id` `0`, `1`, `2`) con estado estrictamente en RAM (sin volúmenes persistentes y con raíz de solo lectura en Docker). Al arrancar, cada nodo genera pares efímeros `Ed25519` (autenticación peer-to-peer) y `X25519` (recepción E2EE de fragmentos **XSS**).

**Razón:** Aísla cada trato en infraestructura desechable (`TERM-AHB`, `CAMB-PRIN-006`) e impide que el servidor portal lea los fragmentos en tránsito.

---

## AHB-LIFE-002 — Entrega E2EE de fragmentos y verificación previa al fondeo
- **ID:** `AHB-LIFE-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Los navegadores cifran cada fragmento **XSS** con la clave pública `X25519` del nodo destino (`X25519` + `HKDF-SHA256` + `ChaCha20-Poly1305`). Al recibir los 3 fragmentos de ambas piernas, los nodos ejecutan **MPC de SHA-256** para comprobar que coinciden con `H_A` y `H_B` antes de habilitar el bloqueo on-chain de los **HTLC**; si la comprobación falla, el **AHB** transiciona a `ABORTED` y ejecuta `delete(self)`.

**Razón:** Impide que una parte bloquee fondos contra fragmentos inválidos o corruptos.

---

## AHB-LIFE-003 — Consenso unánime y liberación atómica con margen de seguridad
- **ID:** `AHB-LIFE-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Para liberar `X_A` y `X_B`, cada nodo verifica de forma independiente por RPC (`HtlcReader`) que ambos **HTLC** están en estado `LOCKED` con los parámetros exactos del trato y que `min(T_A, T_B) - block_timestamp >= SAFETY_MARGIN_SECS`, verifica el veredicto `aprobado` del **Verificador**, e intercambia un `NodeVote` firmado con `Ed25519`. Solo con unanimidad (3/3) se liberan simultáneamente ambos `preimages`.

**Razón:** Garantiza la atomicidad bilateral y evita carreras contra el `timelock` (`CAMB-PRIN-002`, `CAMB-PRIN-003`).
