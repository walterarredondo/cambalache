# Límites de seguridad y honestidad técnica del módulo `mpc`

**ID:** `LAW-MPC-SEC`  
Volver a [law/mpc/index.md](./index.md).

---

## MPC-SEC-001 — Redacción obligatoria en trazas y `Debug`
- **ID:** `MPC-SEC-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Los tipos `Preimage`, `XssShare` y `BeaverTriple32` NO DEBEN exponer bytes en implementaciones de `Debug`, `Display`, serialización de logs ni mensajes de error; sus representaciones de depuración imprimen únicamente marcadores redactados (`[REDACTED]`).

**Razón:** Refuerza en tiempo de compilación la prohibición de registrar secretos (`CAMB-LAYOUT-005`).

---

## MPC-SEC-002 — Frontera de honestidad técnica en v1
- **ID:** `MPC-SEC-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

La documentación y pruebas del módulo DEBEN declarar explícitamente que: (1) la fase online de **MPC de SHA-256** sobre **XSS** es resistente a ataques cuánticos y privada frente a cualquier coalición de hasta $n - 1$ nodos; (2) el esquema $n$-de-$n$ prioriza confidencialidad y falla de forma segura hacia reembolso por `timelock` si cae un nodo; y (3) en v1 los triples de Beaver se pregeneran mediante `OfflineDealerTripleProvider` (asumiendo aislamiento respecto al tráfico online), quedando la generación por Oblivious Transfer post-cuántico como evolución v2.

**Razón:** Cumplimiento estricto de `CAMB-PRIN-008`.
