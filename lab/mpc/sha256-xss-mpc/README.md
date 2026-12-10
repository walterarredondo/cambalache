# LAB-MPC-SHA256-XSS-MPC — XSS $n$-de-$n$ y MPC de SHA-256

- **ID:** `LAB-MPC-SHA256-XSS-MPC`
- **Estado:** `integrado`
- **Ley:** `CAMB-PRIN-002, CAMB-PRIN-008, MPC-XSS-001, MPC-SHA256-001, MPC-SHA256-002, MPC-API-001, MPC-SEC-001, MPC-SEC-002`
- **Destino:** `crates/cambalache-mpc/`

> Estados válidos: `borrador` | `activo` | `verificado` | `aceptado` | `integrado` | `abandonado`.

## Objetivo

Validar de forma aislada en Rust las primitivas criptográficas del módulo `mpc` de **Cambalache**:

1. División y reconstrucción de un `Preimage` de longitud fija de 32 bytes (256 bits) mediante **XSS** ($n$-de-$n$) sin fuga de información en ningún subconjunto menor a $n$ (`MPC-XSS-001`).
2. Evaluación distribuida del circuito booleano completo de **MPC de SHA-256** (FIPS 180-4) sobre fragmentos **XSS** en $\mathbb{F}_2$, abriendo exclusivamente el digest final de 256 bits y comparándolo en tiempo constante con el `hashlock` esperado, sin reconstruir jamás el `Preimage` (`MPC-SHA256-001`, `CAMB-PRIN-002`).
3. Poda inmediata de estados intermedios en RAM con memoria acotada $O(1)$, borrado seguro `ZeroizeOnDrop` y redacción `[REDACTED]` obligatoria en `Debug`, `Display` y mensajes de error (`MPC-SHA256-002`, `MPC-SEC-001`).
4. Desacoplamiento limpio del circuito respecto al transporte y al generador de triples mediante los traits `MpcTransport` y `TripleProvider` (`MPC-API-001`).

## Enfoque

### Entorno reproducible

Esta **PoC** utiliza el shell Rust definido en el `flake.nix` raíz (`nix develop .#rust`), sin requerir dependencias externas fuera del flake (`CAMB-BUILD-004`).

### Diseño del crate `cambalache-mpc`

- **Secretos y XSS (`src/secret.rs`):**
  - `Preimage([u8; 32])` y `XssShare` con `Zeroize` + `ZeroizeOnDrop`, igualdad en tiempo constante (`subtle::ConstantTimeEq`) y `Debug`/`Display` redactados (`[REDACTED]`).
  - `split_xss` y `reconstruct_xss` validan $n \ge 2$, presencia completa de `party_id` en `0..n-1` sin duplicados ni inconsistencias.
- **Triples de Beaver (`src/beaver.rs`):**
  - `BeaverTriple32 { a, b, c }` sobre $\mathbb{F}_2^{32}$ con `ZeroizeOnDrop` y `[REDACTED]`.
  - Trait `TripleProvider` e implementación v1 `OfflineDealerTripleProvider` con precalculado exacto de los **6 128** triples por nodo requeridos por SHA-256.
- **Transporte MPC (`src/transport.rs`):**
  - Trait asíncrono `MpcTransport` (`broadcast_round`).
  - `InMemoryMeshTransport` para pruebas aisladas con sincronización por ronda, conteo de rondas y bytes transferidos, poda/zeroization inmediata de rondas completadas y captura opcional de transcript para pruebas de privacidad.
- **Circuito booleano FIPS 180-4 (`src/sha256.rs`):**
  - Padding determinista de un único bloque de 512 bits para `Preimage` de 32 bytes (`W[0..8]` compartidos, `W[8]=0x8000_0000`, `W[9..15]=0`, `W[15]=0x0000_0100`).
  - Puertas locales (0 rondas de red): `xor`, `xor_const`, `not`, `rotr`, `shr`, $\Sigma_0$, $\Sigma_1$, $\sigma_0$, $\sigma_1$.
  - Puertas no lineales con triples de Beaver vectorizados de 32 bits: `Ch` y `Maj` en paralelo (1 ronda, 2 triples) y suma modular de 32 bits `add32` mediante sumador paralelo de prefijos **Kogge-Stone** (profundidad fija de 6 rondas multiplicativas, 10 triples por suma, vectorizando `g_next` y `p_next` por nivel).
  - Ventana deslizante de 16 palabras (`W[t % 16]`) junto con los 8 registros de compresión = **96 bytes fijos ($O(1)$)** en RAM, podando y zeroizando cada lote de triples y valores enmascarados `(d, e)` al concluir cada ronda (`MPC-SHA256-002`).
  - Total exacto por evaluación: **1 607 rondas de red**, **6 128 triples** por nodo y **49 056 bytes** enviados por nodo.
- **Binario CLI (`src/bin/mpc-demo.rs`):**
  - Subcomandos `verify --parties <n> [--tamper-party <id>]` y `benchmark --parties <n> --iterations <k>` para verificación manual reproducible.

### Frontera de honestidad técnica (`CAMB-PRIN-008`, `MPC-SEC-002`)

1. La fase online de **MPC de SHA-256** sobre **XSS** es **resistente a ataques cuánticos** (se apoya únicamente en aritmética simétrica sobre $\mathbb{F}_2$ y SHA-256) y es privada frente a cualquier coalición de hasta $n - 1$ nodos **AHB**.
2. El esquema **XSS** $n$-de-$n$ prioriza la confidencialidad sobre la disponibilidad: si cae un nodo antes de completar el protocolo, no se revela el `Preimage` y el trato falla de forma segura hacia el reembolso por `timelock` en el **HTLC** (`CAMB-PRIN-003`).
3. En v1 los triples de Beaver se pregeneran mediante `OfflineDealerTripleProvider` (asumiendo aislamiento respecto al tráfico online). La generación distribuida de triples mediante Oblivious Transfer post-cuántico queda desacoplada detrás del trait `TripleProvider` para una evolución v2.
4. Esta **PoC** valida exclusivamente la capa criptográfica `mpc`; las firmas nativas de cadenas públicas como Ethereum o Solana no son post-cuánticas (`CAMB-PRIN-008`).

## Plan de pruebas manuales

Dentro del entorno `nix develop .#rust` (y desde el directorio `lab/mpc/sha256-xss-mpc/`):

1. **Suite automatizada y análisis estático:**
   ```bash
   cargo test
   cargo clippy --all-targets -- -D warnings
   ```
   - *Criterio de éxito:* todas las pruebas pasan (incluyendo vectores conocidos y 50 `Preimage` aleatorios para $n \in \{2, 3, 5\}$, corrupción de 1 bit, privacidad de subconjuntos y transcript, redacción `[REDACTED]` y conteo exacto de triples/estado $O(1)$) y `clippy` concluye con 0 advertencias.
2. **Verificación honesta distribuida (3 nodos AHB):**
   ```bash
   cargo run -- verify --parties 3
   ```
   - *Criterio de éxito:* imprime `Preimage([REDACTED])` y fragmentos redactados, muestra `expected_hashlock == computed_digest`, `VERIFIED=true`, `rondas_red: 1607`, `triples_por_nodo: consumidos=6128 zeroizados=6128 restantes=0` y `retained_round_history=0`.
3. **Detección de corrupción de 1 bit en un nodo:**
   ```bash
   cargo run -- verify --parties 3 --tamper-party 1
   ```
   - *Criterio de éxito:* invierte 1 bit en el fragmento del nodo 1, obtiene un digest distinto al `hashlock` y reporta `VERIFIED=false` en los 3 nodos.
4. **Medición de desempeño y volumen de red:**
   ```bash
   cargo run -- benchmark --parties 3 --iterations 10
   ```
   - *Criterio de éxito:* `todas_verificadas: true`, 1 607 rondas y 49 056 bytes por nodo en cada evaluación, con latencias registradas de forma reproducible.

## Evidencia

- Registro completo de pruebas automatizadas y manuales: [evidencia/pruebas-manuales.md](./evidencia/pruebas-manuales.md).

## Notas de estado

- `2026-12-09`: creada estructura inicial e implementación en estado `activo` (`LAB-MPC-SHA256-XSS-MPC`).
- `2026-12-09`: promovido a estado `verificado` tras pasar `cargo test` (9/9 pruebas, incluyendo 171 evaluaciones SHA-256 MPC), `cargo clippy --all-targets -- -D warnings` (0 advertencias) y las pruebas manuales de `mpc-demo` (`verify`, `verify --tamper-party 1`, `benchmark`) registradas en [evidencia/pruebas-manuales.md](./evidencia/pruebas-manuales.md).
- `2026-12-09`: `integrado` a pedido del usuario («integrar en una aplicación funcional»). Destino: `crates/cambalache-mpc/`. Pruebas posintegración: pruebas del crate en el workspace raíz y flujo real completo (aprobación y rechazo) en la app integrada. Carpeta congelada (`CAMB-LAB-006`).
