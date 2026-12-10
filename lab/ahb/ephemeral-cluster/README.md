# LAB-AHB-EPHEMERAL-CLUSTER — Clúster efímero AHB de 3 nodos, Verificador EIP-712 y `delete(self)`

- **ID:** `LAB-AHB-EPHEMERAL-CLUSTER`
- **Estado:** `integrado`
- **Ley:** `CAMB-PRIN-002, CAMB-PRIN-004, CAMB-PRIN-005, CAMB-PRIN-006, AHB-LIFE-001, AHB-LIFE-002, AHB-LIFE-003, AHB-VERIF-001, AHB-VERIF-002, AHB-DEL-001, AHB-DEL-002`
- **Destino:** `crates/cambalache-ahb-node/` y `crates/cambalache-ahb-orchestrator/`

> Estados válidos: `borrador` | `activo` | `verificado` | `aceptado` | `integrado` | `abandonado`.

## Objetivo

Validar de forma aislada en Rust la infraestructura efímera **AHB** por trato ($n = 3$ nodos independientes) del módulo `ahb` de **Cambalache**:

1. **Aislamiento sin persistencia en disco (`AHB-LIFE-001`):** 3 nodos efímeros (`party_id` `0`, `1`, `2`) con estado estrictamente en RAM, pares efímeros `Ed25519` (autenticación entre pares) y `X25519` (entrega E2EE), ejecutados en contenedores Docker `--read-only` con `--tmpfs /tmp:noexec,nosuid,size=16m` y `--memory=64m`.
2. **Entrega E2EE y verificación previa por MPC de SHA-256 (`AHB-LIFE-002`):** recepción cifrada de fragmentos **XSS** y evaluación distribuida real de **MPC de SHA-256** (`cambalache-mpc`) sobre HTTP autenticado con `Ed25519` (2 × 1 607 rondas) antes del bloqueo on-chain de los **HTLC**, abortando con `delete(self)` ante cualquier corrupción de bit.
3. **Veredicto binario EIP-712 y consenso 3/3 (`AHB-VERIF-001`, `AHB-VERIF-002`, `AHB-LIFE-003`):** validación estrictamente binaria (`1 = aprobado`, `2 = rechazado`), protección anti-replay `dealCommitment`, separación de roles (`party_a`, `party_b`, `verifier`), verificación independiente on-chain de los 7 campos de ambos **HTLC** vía `cambalache-htlc::EvmHtlcAdapter` con margen `SAFETY_MARGIN_SECS`, consenso unánime 3/3 (`NodeVote` firmado `Ed25519`) y liberación simultánea de los fragmentos de `X_A` y `X_B`.
4. **Autodestrucción segura y verificable en vivo (`AHB-DEL-001`, `AHB-DEL-002`, `CAMB-PRIN-006`):** preservación obligatoria en `RELEASED` hasta confirmar ambos `Claimed`, ambos ACKs firmados + gracia corta o vencimiento de `max(T_A, T_B)`; borrado de RAM (`zeroize`), emisión de webhooks firmados HMAC-SHA256 (`AHB_NODE_SELF_DESTRUCTING`, `AHB_CLUSTER_DESTROYED`) y eliminación completa de los 3 contenedores y la red efímera en Docker (`docker ps -a` y `docker network ls` con 0 residuos).

## Enfoque

### Entorno reproducible (`CAMB-BUILD-001`, `CAMB-BUILD-004`)

- Compilación y pruebas en Rust: `nix develop .#rust` (reutiliza `cambalache-mpc` desde `lab/mpc/sha256-xss-mpc` y `cambalache-htlc` desde `lab/contracts/htlc-evm/src/rust` como dependencias de ruta).
- Prueba manual con cadena EVM local y contenedores reales: daemon Docker del host + `anvil` (vía `nix develop .#contracts` o contenedor efímero de Foundry).

### Arquitectura del crate `cambalache-ahb`

| Archivo | Responsabilidad |
|---|---|
| `src/e2ee.rs` | Cifrado y descifrado E2EE de fragmentos **XSS** (`X25519` + `HKDF-SHA256` + `ChaCha20-Poly1305`) con `ZeroizeOnDrop`. |
| `src/verdict.rs` | Dominio y tipo EIP-712 `Verdict` (`CambalacheAHB` v`1`), `dealCommitment`, `ecrecover` vía `alloy` y helpers EIP-191. |
| `src/peer_transport.rs` | Implementación `HttpSignedMpcTransport` de `cambalache_mpc::MpcTransport` sobre `POST /node/mpc/round` firmado con `Ed25519`, buzón de rondas con poda/zeroize y `StoredTripleProvider` (triples offline de `OfflineDealerTripleProvider`). |
| `src/node.rs` | Máquina de estados completa del nodo efímero (`INIT` -> `SHARES_RECEIVED` -> `MPC_VERIFIED` -> `HTLCS_LOCKED` -> `AWAITING_VERIFIER` -> `APPROVED_RELEASING`/`RELEASED`/`REJECTED`/`EXPIRED`/`ABORTED` -> `DELETING_SELF` -> `DESTROYED`), endpoints Axum, validación on-chain de 7 campos y vigilante RPC de `delete(self)`. |
| `src/orchestrator.rs` | Trait `AhbRuntimeDriver` con `ProcessAhbDriver` (3 subprocesos en `127.0.0.1:0`) y `DockerAhbDriver` (`bollard`, red efímera `cambalache-ahb-<deal_short>`, contenedores `--read-only`, limpieza forzada y evento `AHB_CLUSTER_DESTROYED`). |
| `src/bin/cambalache-ahb-node.rs` | Binario mínimo del nodo efímero (compilado sin el feature `orchestrator` dentro de `Dockerfile.ahb-node`). |
| `src/bin/ahb-demo.rs` | CLI de demostración end-to-end (`--driver process\|docker`, `--scenario approve\|reject`) contra `anvil`. |
| `Dockerfile.ahb-node` | Imagen multi-stage `rust:1-alpine` -> `alpine:3.22` (14.6 MB, usuario sin privilegios `ahb`, compatible con `--read-only` y `--tmpfs /tmp:noexec,nosuid,size=16m`). |

### Parámetros exactos de interoperabilidad E2EE para `ui` (`@noble/curves`, `@noble/hashes`, `@noble/ciphers`)

Para garantizar paridad bit a bit entre el navegador en TypeScript (`ui`) y `src/e2ee.rs` (`AHB-LIFE-002`):

- **Acuerdo de claves:** `X25519` (RFC 7748) entre la clave privada efímera de 32 bytes del cliente (`eph_sk`) y la clave pública `x25519_pubkey` de 32 bytes anunciada por el nodo en `GET /node/info`. Rechazar claves no contributorias (secreto compartido todo ceros).
- **Derivación de clave simétrica (`HKDF-SHA256`, RFC 5869):**
  - `ikm`: secreto compartido `X25519` de 32 bytes.
  - `salt`: vacío (`new Uint8Array(0)` / `None`).
  - `info`: bytes UTF-8 exactos de `"cambalache-ahb-share-v1|" + deal_id + "|" + party_id` (ej. `"cambalache-ahb-share-v1|deal-interop-001|1"`).
  - Longitud de salida: `32` bytes (`key`).
- **Cifrado autenticado (`ChaCha20-Poly1305`, RFC 8439):**
  - `key`: 32 bytes derivados por HKDF-SHA256.
  - `nonce`: 12 bytes CSPRNG únicos por sobre.
  - `aad`: vacío (`&[]` / omitido en `chacha20poly1305(key, nonce)`).
  - `plaintext`: 32 bytes crudos del fragmento **XSS**.
  - `ciphertext`: 48 bytes (`32` bytes cifrados || `16` bytes tag Poly1305).
- **Vector determinista verificado (paridad Rust `x25519-dalek`/`chacha20poly1305` ↔ Node.js OpenSSL):**
  - `deal_id`: `"deal-interop-001"`, `party_id`: `1`
  - `node_sk`: `0x1111...1111` (32 B) -> `node_x25519_pubkey`: `0x7b4e909bbe7ffe44c465a220037d608ee35897d31ef972f07f74892cb0f73f13`
  - `eph_sk`: `0x2222...2222` (32 B) -> `e2ee_ephemeral_pubkey`: `0x0faa684ed28867b97f4a6a2dee5df8ce974e76b7018e3f22a1c4cf2678570f20`
  - `nonce`: `0x333333333333333333333333` (12 B)
  - `share`: `0x4444...4444` (32 B)
  - `ciphertext` (48 B): `0xd16e15b4f18038a502adbbdac6cfabe4e755300759e6e28acf67a7b13dd00fa99b6853435bbdaad44d446dd6ba0b0c12`

### Interoperabilidad EIP-712 (`wallet` ↔ `ahb`) y contrato HTTP para `server`

- **Veredicto EIP-712 (`AHB-VERIF-001`, `AHB-VERIF-002`):** paridad bit a bit verificada contra `lab/wallet/tangem-connector/src/lib/eip712.ts` (`viem`):
  - Dominio: `{ name: "CambalacheAHB", version: "1", chainId, verifyingContract }`.
  - Tipo: `Verdict(bytes32 dealCommitment, bytes32 hashlockA, bytes32 hashlockB, uint8 decision, uint64 issuedAt, uint64 expiresAt)`.
  - `dealCommitment = sha256("cambalache-verdict-v1" || deal_id || hashlock_a || hashlock_b || party_a_20B || party_b_20B || verifier_20B)`.
  - Vector cruzado (`deal-001`, `chainId = 31337`, `contract = 0x1111...1111`, `decision = 1`, `issuedAt = 1760000000`, `expiresAt = 1760003600`):
    - `dealCommitment = 0x1e7c4f6db97829f05e1b6c8e3d8a2825a8f2d2e5aa2bbd892a1ab1e46c4897a3`
    - `eip712_signing_hash = 0x680a8591d824992418e785cdb82f54f062a4b5fb63de2d455849a6c4f6720a2f`
- **Endpoints HTTP del nodo:** `GET /node/info`, `POST /node/internal/bootstrap` (HMAC-SHA256, triples offline en RAM), `POST /node/shares`, `POST /node/mpc/round`, `POST /node/vote`, `POST /node/htlcs/register`, `POST /node/verdict`, `GET /node/release` (autenticado por firma EIP-191 o cabecera HMAC del servidor), `POST /node/ack-received`, `POST /node/delete-self`.
- **Webhooks salientes (`CALLBACK_EVENT_URL`):** firmados con `X-Cambalache-Hmac` (HMAC-SHA256 hex sobre el cuerpo JSON) para `MPC_VERIFIED`, `HTLCS_LOCKED`, `RELEASED`, `REJECTED`, `EXPIRED`, `ABORTED`, `AHB_NODE_SELF_DESTRUCTING` y `AHB_CLUSTER_DESTROYED`.

### Frontera de honestidad técnica (`CAMB-PRIN-008`)

1. La verificación distribuida mediante **MPC de SHA-256** sobre fragmentos **XSS** es **resistente a ataques cuánticos**. Las firmas EVM (`secp256k1` / EIP-712 / EIP-191), el cifrado de entrega `X25519` y la autenticación peer-to-peer `Ed25519` no son post-cuánticas.
2. En v1 los 3 nodos corren en el host autoalojado del operador con aislamiento por proceso/contenedor y entrega E2EE por nodo; la arquitectura peer-to-peer HTTP ya admite URLs remotas para distribuir nodos entre operadores independientes en v2.
3. Los triples de Beaver se generan en fase offline mediante `OfflineDealerTripleProvider` en memoria y se entregan por `POST /node/internal/bootstrap` sin escribir jamás en disco ni en variables de entorno; la generación por Oblivious Transfer post-cuántico queda prevista para v2 detrás de `TripleProvider`.

## Plan de pruebas manuales

Desde la raíz del repositorio (con `nix develop .#rust` y Docker en el host):

1. **Pruebas automatizadas y análisis estático:**
   ```bash
   cd lab/ahb/ephemeral-cluster
   cargo clippy --all-targets -- -D warnings
   cargo clippy --no-default-features --bin cambalache-ahb-node -- -D warnings
   cargo test
   ```
   - *Criterio de éxito:* 0 advertencias en `clippy` y 14/14 pruebas en verde (6 unitarias + 8 de integración multi-proceso reales con `ProcessAhbDriver`).
2. **Construcción de la imagen Docker mínima del nodo efímero:**
   ```bash
   docker build -f lab/ahb/ephemeral-cluster/Dockerfile.ahb-node -t cambalache-ahb-node:lab lab/
   ```
   - *Criterio de éxito:* imagen `cambalache-ahb-node:lab` construida (~14.6 MB sobre `alpine:3.22`), ejecutable con `--read-only` y `--tmpfs /tmp:noexec,nosuid,size=16m`.
3. **Prueba manual en vivo con `DockerAhbDriver` + `anvil` (`approve` y `reject`):**
   1. Levantar una red auxiliar `cambalache-anvil-net` y un contenedor efímero `anvil` (`chainId = 31337`), y desplegar `CambalacheHTLC.sol` (obteniendo `$HTLC_ADDR`).
   2. Ejecutar escenario `approve`:
      ```bash
      cargo run --bin ahb-demo -- \
        --driver docker \
        --scenario approve \
        --rpc-url http://127.0.0.1:18545 \
        --docker-rpc-url http://cambalache-anvil-lab:8545 \
        --docker-network cambalache-anvil-net \
        --htlc-contract "$HTLC_ADDR" \
        --deal-id deal-docker-approve-001
      ```
      - *Criterio de éxito:* `docker ps` muestra 3 contenedores activos y 1 red efímera durante el trato; **MPC de SHA-256** concluye con `MPC_VERIFIED=true`; ambos `claim` on-chain confirman `Claimed`; `AHB_CLUSTER_DESTROYED` reporta `clean_exit=3 forced_kill=0`; `docker ps -a` y `docker network ls` devuelven **0 filas**.
   3. Repetir con `--scenario reject --deal-id deal-docker-reject-001`:
      - *Criterio de éxito:* cero liberación de fragmentos, `delete(self)` inmediato (`clean_exit=3 forced_kill=0`), `refund` de ambos **HTLC** tras avanzar `timelock` (`Status=Refunded`) y **0 contenedores / 0 redes residuales**.
   4. Apagar y eliminar `cambalache-anvil-lab` y `cambalache-anvil-net`, verificando 0 contenedores y 0 redes con prefijo `cambalache`.

## Evidencia

- Registro completo de pruebas automatizadas, construcción Docker y ejecución real en vivo de `approve` y `reject` con `docker ps` antes/durante/después de `delete(self)`: [evidencia/pruebas-manuales.md](./evidencia/pruebas-manuales.md).

## Notas de estado

- `2026-12-09`: creada implementación aislada de `cambalache-ahb`, `cambalache-ahb-node`, `ahb-demo` y `Dockerfile.ahb-node` en estado `activo`.
- `2026-12-09`: promovido a estado `verificado` tras aprobar 14/14 pruebas automatizadas (`cargo test`), `cargo clippy --all-targets -- -D warnings` (0 advertencias), paridad criptográfica cruzada E2EE (`Node.js` OpenSSL) y EIP-712 (`viem`), y ejecución manual real en Docker (`cambalache-ahb-node:lab`, 14.6 MB) contra `anvil` con `delete(self)` verificado en vivo (`evidencia/pruebas-manuales.md`).
- `2026-12-09`: `integrado` a pedido del usuario («integrar en una aplicación funcional»). Destino: `crates/cambalache-ahb-node/` y `crates/cambalache-ahb-orchestrator/` (crate dividido en nodo y orquestador). Pruebas posintegración: pruebas del workspace (ciclo de vida del clúster en serie) y salas temporales reales creadas y destruidas en el flujo completo. Carpeta congelada (`CAMB-LAB-006`).
