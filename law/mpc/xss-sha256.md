# Esquema XSS y circuito MPC de SHA-256

**ID:** `LAW-MPC-SHA256`  
Volver a [law/mpc/index.md](./index.md).

---

## MPC-XSS-001 — Formato fijo de `Preimage` y división $n$-de-$n$
- **ID:** `MPC-XSS-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Todo `preimage` tiene exactamente 32 bytes (256 bits) y se divide en $n \ge 2$ fragmentos **XSS** (por defecto $n = 3$) mediante $X = X_0 \oplus X_1 \oplus \dots \oplus X_{n-1}$, generando $n - 1$ fragmentos con CSPRNG y el último por XOR. Ningún subconjunto menor a $n$ revela información sobre $X$.

**Razón:** Garantiza privacidad incondicional de secretos compartidos (`TERM-XSS`) y permite un padding determinista de un único bloque SHA-256 de 512 bits.

---

## MPC-SHA256-001 — Evaluación booleana FIPS 180-4 sin reconstrucción de entrada
- **ID:** `MPC-SHA256-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El motor de **MPC de SHA-256** evalúa SHA-256 (FIPS 180-4) sobre los fragmentos **XSS** en $\mathbb{F}_2$ ejecutando localmente XOR, NOT, `ROTR`, `SHR`, $\Sigma_0$, $\Sigma_1$, $\sigma_0$ y $\sigma_1$, y evaluando `Ch`, `Maj` y sumas modulares de 32 bits (sumador paralelo de prefijos Kogge-Stone) mediante triples de Beaver vectorizados. Al finalizar abre únicamente el digest de 256 bits y lo compara con el `hashlock` declarado, sin reconstruir jamás el `preimage` de entrada.

**Razón:** Permite comprobar matemáticamente que los nodos **AHB** poseen fragmentos válidos de ambos `preimages` antes de fondear los **HTLC** (`TERM-MPC-SHA256`, `CAMB-PRIN-002`).

---

## MPC-SHA256-002 — Poda de estados intermedios y borrado seguro
- **ID:** `MPC-SHA256-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El motor MPC poda los estados enmascarados y triples de Beaver consumidos al completar cada paso, manteniendo uso de estado acotado $O(1)$, y aplica `zeroize` en memoria sobre `Preimage`, `XssShare` y `BeaverTriple32` al descartarse (`ZeroizeOnDrop`).

**Razón:** Implementa la optimización de eliminación de historial MPC del artículo AHB y refuerza `CAMB-PRIN-006`.

---

## MPC-API-001 — Abstracción de transporte y proveedor de triples
- **ID:** `MPC-API-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El crate expone los traits `MpcTransport` (con implementación en memoria para pruebas y canal de red autenticado para `ahb`) y `TripleProvider` (con `OfflineDealerTripleProvider` en v1), sin acoplar el circuito SHA-256 a un transporte concreto.

**Razón:** Permite validar el circuito de forma aislada en `lab/` y sustituir en el futuro el generador offline de triples por OT post-cuántico sin reescribir SHA-256.
