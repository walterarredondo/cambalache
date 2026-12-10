# Evidencia de pruebas — `LAB-MPC-SHA256-XSS-MPC`

- **PoC:** [README.md](../README.md) (`LAB-MPC-SHA256-XSS-MPC`)
- **Fecha de ejecución:** `2026-12-09`
- **Entorno:** shell Rust reproducible (`nix develop .#rust`), `rustc 1.99.1`, `cargo 1.99.1`, `clippy 0.1.99`, `rustfmt 1.10.0`
- **Nota de privacidad (`CAMB-LAYOUT-005`):** Todas las ejecuciones utilizan `Preimage` efímeros y desechables generados únicamente para prueba y borrados en memoria mediante `ZeroizeOnDrop`. Ningún secreto real ni ruta local personal figura en este registro.

---

## 1. Pruebas automatizadas (`cargo test`)

Comando ejecutado desde `lab/mpc/sha256-xss-mpc/`:

```bash
cargo test
```

Resultado real:

```text
running 0 tests (unittests src/lib.rs)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 0 tests (unittests src/bin/mpc-demo.rs)
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 9 tests (tests/mpc_sha256_tests.rs)
test debug_display_redaction_and_zeroize_mpc_sec_001 ... ok
test local_linear_gates_match_plaintext ... ok
test ch_maj_gates_and_transport_party_mismatch_errors ... ok
test xss_split_and_reconstruct_validations ... ok
test kogge_stone_add32_edge_cases_and_exact_cost ... ok
test exact_triple_count_and_bounded_o1_state_pruning ... ok
test privacy_subset_cannot_reconstruct_and_transcript_hides_preimage ... ok
test single_bit_tamper_in_any_share_returns_ok_false ... ok
test sha256_mpc_matches_reference_for_known_and_50_random_vectors_across_n_2_3_5 ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 15.10s

Doc-tests cambalache_mpc
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### Cobertura verificada por la suite automatizada

- **Coincidencia bit a bit contra `sha2::Sha256` (`MPC-SHA256-001`):** 7 vectores conocidos (todo ceros, todo `0xFF`, `0xAA`, `0x55`, secuencia `0x00..0x1F`, cadena ASCII de 32 bytes y `SHA-256("")` como entrada) más 50 `Preimage` aleatorios por cada configuración $n \in \{2, 3, 5\}$ (171 evaluaciones completas de **MPC de SHA-256**).
- **Validaciones XSS $n$-de-$n$ (`MPC-XSS-001`):** rechazo de $n < 2$, lista vacía, `< n` fragmentos, `party_id` duplicados o fuera de rango y `total_parties` inconsistente; reconstrucción exacta incluso con fragmentos permutados.
- **Sumador paralelo Kogge-Stone (`MPC-SHA256-001`):** casos borde de acarreo completo (`u32::MAX + 1`, `0x7FFF_FFFF + 1`, `0x8000_0000 + 0x8000_0000`, `u32::MAX + u32::MAX`, entre otros) verificando exactamente **6 rondas multiplicativas** y **10 triples** por `add32`.
- **Detección de corrupción de 1 bit (`CAMB-PRIN-002`):** invertir 1 bit (posiciones `0`, `127`, `255`) en cualquier fragmento (`party_id` `0`, `1` o `2`) devuelve `Ok(false)` en todos los nodos **AHB**.
- **Privacidad de subconjuntos y transcript (`MPC-XSS-001`, `MPC-SHA256-001`):** `< n` fragmentos no reconstruyen el secreto (propiedad de secreto perfecto verificada construyendo un fragmento alternativo consistente con otro `Preimage`); en las 1 606 rondas de triples de Beaver `(d_i, e_i)`, ni los mensajes por nodo ni los valores enmascarados `(d, e)` contienen el `Preimage`, y solo la ronda final `1606` abre el digest de 256 bits.
- **Redacción y borrado seguro (`MPC-SEC-001`, `MPC-SHA256-002`):** `Debug` y `Display` de `Preimage`, `XssShare`, `BeaverTriple32` y `OfflineDealerTripleProvider` imprimen `[REDACTED]` y cero bytes hex del secreto; `Zeroize` borra a cero la memoria subyacente.
- **Conteo exacto de triples y estado acotado $O(1)$ (`MPC-SHA256-002`):** exactamente **6 128 triples** consumidos y zeroizados por nodo (`0` restantes), **1 607 rondas**, **96 bytes** de estado de trabajo en RAM (`[u32; 8]` + ventana `[u32; 16]`), pico máximo de **16 triples** en lote, `0` rondas de historial retenido y fallo controlado `MpcError::InsufficientTriples` si falta 1 solo triple.

---

## 2. Análisis estático (`cargo clippy`)

Comando ejecutado desde `lab/mpc/sha256-xss-mpc/`:

```bash
cargo clippy --all-targets -- -D warnings
```

Resultado real:

```text
    Checking cambalache-mpc v0.1.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.49s
```

Código de salida: `0` (cero advertencias y cero errores en librería, binario y pruebas).

---

## 3. Prueba manual 1 — Verificación honesta (`verify --parties 3`)

Comando ejecutado desde `lab/mpc/sha256-xss-mpc/`:

```bash
cargo run -- verify --parties 3
```

Salida real:

```text
=== Cambalache PoC: LAB-MPC-SHA256-XSS-MPC (verify) ===
nodos_ahb: 3
preimage_local: Preimage([REDACTED])
fragmento_xss[0]: XssShare { party_id: 0, total_parties: 3, bytes: "[REDACTED]" }
fragmento_xss[1]: XssShare { party_id: 1, total_parties: 3, bytes: "[REDACTED]" }
fragmento_xss[2]: XssShare { party_id: 2, total_parties: 3, bytes: "[REDACTED]" }
corrupcion_simulada: ninguna
expected_hashlock: e270841ae46d6ff7ea63ed9e74ab9855a78c5c0ab14d41bc8f5035b97423b10f
computed_digest:   e270841ae46d6ff7ea63ed9e74ab9855a78c5c0ab14d41bc8f5035b97423b10f
VERIFIED=true
verificacion_por_nodo: [true, true, true]
rondas_red: 1607 (esperado: 1607)
triples_por_nodo: consumidos=6128 zeroizados=6128 restantes=0 (esperado: 6128)
estado_acotado_ram: working_state_bytes=96 max_live_batch_triples=16 retained_round_history=0
red_bytes: por_nodo=49056 broadcast_total=147168 p2p_total=294336
latencia_ms: 188.601
privacidad: ningun nodo reconstruyo el Preimage; solo se abrio el digest SHA-256 final.
honestidad_tecnica (MPC-SEC-002): fase online post-cuantica (3-de-3 XSS); triples v1 via OfflineDealerTripleProvider.
```

**Criterio de éxito:** cumplido (`VERIFIED=true`, `expected_hashlock == computed_digest`, salidas secretas redactadas, poda confirmada).

---

## 4. Prueba manual 2 — Detección de corrupción (`verify --parties 3 --tamper-party 1`)

Comando ejecutado desde `lab/mpc/sha256-xss-mpc/`:

```bash
cargo run -- verify --parties 3 --tamper-party 1
```

Salida real:

```text
=== Cambalache PoC: LAB-MPC-SHA256-XSS-MPC (verify) ===
nodos_ahb: 3
preimage_local: Preimage([REDACTED])
fragmento_xss[0]: XssShare { party_id: 0, total_parties: 3, bytes: "[REDACTED]" }
fragmento_xss[1]: XssShare { party_id: 1, total_parties: 3, bytes: "[REDACTED]" }
fragmento_xss[2]: XssShare { party_id: 2, total_parties: 3, bytes: "[REDACTED]" }
corrupcion_simulada: 1 bit invertido en fragmento_xss[1]
expected_hashlock: 141d75d54792bf1fe8e8c9e0cb048c5631f42af0ff5285e3786c95d1428f099a
computed_digest:   a425bc8d9f9d8656d65e5bc1566d9d4ff61e94c1c60278284f01a4256167b004
VERIFIED=false
verificacion_por_nodo: [false, false, false]
rondas_red: 1607 (esperado: 1607)
triples_por_nodo: consumidos=6128 zeroizados=6128 restantes=0 (esperado: 6128)
estado_acotado_ram: working_state_bytes=96 max_live_batch_triples=16 retained_round_history=0
red_bytes: por_nodo=49056 broadcast_total=147168 p2p_total=294336
latencia_ms: 104.140
privacidad: ningun nodo reconstruyo el Preimage; solo se abrio el digest SHA-256 final.
honestidad_tecnica (MPC-SEC-002): fase online post-cuantica (3-de-3 XSS); triples v1 via OfflineDealerTripleProvider.
```

**Criterio de éxito:** cumplido (`VERIFIED=false` en los 3 nodos al invertir 1 bit del fragmento 1).

---

## 5. Prueba manual 3 — Benchmark de latencia y red (`benchmark --parties 3 --iterations 10`)

### Perfil `dev` (comando del plan manual)

```bash
cargo run -- benchmark --parties 3 --iterations 10
```

Salida real:

```text
=== Cambalache PoC: LAB-MPC-SHA256-XSS-MPC (benchmark) ===
nodos_ahb: 3
iteraciones: 10
todas_verificadas: true
latencia_total_ms: 1255.001
latencia_por_eval_ms: min=115.451 avg=125.465 p50=124.913 p95=137.367 max=137.367
rondas_por_eval: 1607
triples_por_nodo_por_eval: 6128
red_bytes_por_eval: por_nodo=49056 broadcast_total=147168 p2p_total=294336
estado_acotado_ram_bytes: 96
```

### Perfil `release` (referencia optimizada)

```bash
cargo run --release -- benchmark --parties 3 --iterations 10
```

Salida real:

```text
=== Cambalache PoC: LAB-MPC-SHA256-XSS-MPC (benchmark) ===
nodos_ahb: 3
iteraciones: 10
todas_verificadas: true
latencia_total_ms: 475.807
latencia_por_eval_ms: min=44.694 avg=47.574 p50=47.636 p95=51.813 max=51.813
rondas_por_eval: 1607
triples_por_nodo_por_eval: 6128
red_bytes_por_eval: por_nodo=49056 broadcast_total=147168 p2p_total=294336
estado_acotado_ram_bytes: 96
```

---

## 6. Resumen de cumplimiento normativo

| Regla / Principio | Estado | Verificación |
|---|---|---|
| `CAMB-PRIN-002` | Cumplido | Verificación distribuida y detección de corrupción de 1 bit antes de comprometer fondos en **HTLC**. |
| `CAMB-PRIN-008` / `MPC-SEC-002` | Cumplido | Frontera explícita documentada en `README.md`, doc-comments de crate y salida CLI (`OfflineDealerTripleProvider` en v1; fase online resistente a ataques cuánticos). |
| `MPC-XSS-001` | Cumplido | `Preimage` fijo de 32 bytes y división/reconstrucción **XSS** $n$-de-$n$ validada para $n \in \{2, 3, 5, 7\}$. |
| `MPC-SHA256-001` | Cumplido | Circuito FIPS 180-4 completo en $\mathbb{F}_2$ con `Ch`, `Maj` y Kogge-Stone `add32`, verificado bit a bit frente a `sha2::Sha256`. |
| `MPC-SHA256-002` | Cumplido | Estado fijo de 96 bytes ($O(1)$), poda inmediata de rondas (`retained_round_history = 0`) y `ZeroizeOnDrop` sobre `Preimage`, `XssShare` y `BeaverTriple32`. |
| `MPC-API-001` | Cumplido | Traits `MpcTransport` (`InMemoryMeshTransport`) y `TripleProvider` (`OfflineDealerTripleProvider`) desacoplados del circuito. |
| `MPC-SEC-001` | Cumplido | Redacción `[REDACTED]` verificada automáticamente en `Debug`, `Display` y variantes de `MpcError`. |
| `CAMB-LAB-004` | Cumplido | Pruebas manuales reproducibles ejecutadas y documentadas en este archivo. |
