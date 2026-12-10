# Evidencia de pruebas manuales y automatizadas — `LAB-AHB-EPHEMERAL-CLUSTER`

- **PoC:** `LAB-AHB-EPHEMERAL-CLUSTER` (`lab/ahb/ephemeral-cluster/`)
- **Fecha:** `2026-12-09`
- **Entorno:** Linux `x86_64`, `rustc 1.99.1`, `cargo 1.99.1`, Docker `29.9.3`, `anvil` (Foundry, `chainId = 31337`, cuentas efímeras desechables de desarrollo local sin claves reales conforme a `CAMB-LAYOUT-005`).

---

## 1. Análisis estático y pruebas automatizadas (`ProcessAhbDriver`)

Comandos ejecutados dentro de `lab/ahb/ephemeral-cluster/`:

```bash
cargo clippy --all-targets -- -D warnings
cargo clippy --no-default-features --bin cambalache-ahb-node -- -D warnings
cargo test
```

### Resultado de `clippy`

- `cargo clippy --all-targets -- -D warnings`: **0 advertencias, 0 errores**.
- `cargo clippy --no-default-features --bin cambalache-ahb-node -- -D warnings`: **0 advertencias, 0 errores**.

### Resultado de `cargo test` (14/14 pruebas aprobadas)

**Pruebas unitarias (`src/lib.rs`, 6/6 en verde):**

1. `e2ee::tests::e2ee_roundtrip_and_deterministic_interop_vector` — cifrado/descifrado `X25519` + `HKDF-SHA256` + `ChaCha20-Poly1305`, separación de dominio por `deal_id` y `party_id`, rechazo de 1 bit alterado, redacción `[REDACTED]` y paridad bit a bit contra Node.js OpenSSL (RFC 7748 + RFC 5869 + RFC 8439).
2. `e2ee::tests::e2ee_rejects_non_contributory_zero_pubkey` — rechazo de clave pública no contributoria.
3. `verdict::tests::deal_commitment_matches_wallet_ts_concat_sha256_specification` — paridad exacta de `dealCommitment` y del digest EIP-712 `Verdict` contra `lab/wallet/tangem-connector/src/lib/eip712.ts` (`viem`).
4. `verdict::tests::verifies_binary_eip712_verdict_and_rejects_invalid_decision_or_signer` — aceptación de `decision = 1 | 2`, rechazo HTTP `400` para `decision = 3`, rechazo HTTP `403` para firmante distinto de `VERIFIER_ADDR` y validación de 3 direcciones distintas (`AHB-VERIF-001`, `AHB-VERIF-002`).
5. `peer_transport::tests::ed25519_signs_and_verifies_mpc_round_vote_and_cert` — firma y verificación `Ed25519` de rondas MPC, `NodeVote` y `MpcVerifiedCert`.
6. `peer_transport::tests::offline_dealer_triples_roundtrip_hex_and_preserve_beaver_relation` — provisión y preservación de relación de Beaver $(a_0 \oplus a_1 \oplus a_2) \land (b_0 \oplus b_1 \oplus b_2) = c_0 \oplus c_1 \oplus c_2$ desde `cambalache_mpc::OfflineDealerTripleProvider`.

**Pruebas de integración multi-proceso reales (`tests/cluster_lifecycle.rs`, 8/8 en verde — 3 procesos `cambalache-ahb-node` por prueba + RPC EVM + webhooks HMAC-SHA256):**

1. `full_approve_lifecycle_mpc_consensus_release_claim_and_delete_self` — ciclo completo: arranque de 3 procesos en puertos efímeros `127.0.0.1:0` -> entrega E2EE -> **MPC de SHA-256** real (2 × 1 607 rondas firmadas `Ed25519`) -> verificación independiente de ambos **HTLC** -> veredicto EIP-712 `aprobado (1)` -> rechazo de segundo veredicto contradictorio (`409`) -> rechazo de `/node/release` al Verificador (`403`) -> consenso 3/3 -> liberación simultánea y reconstrucción exacta de `X_A` y `X_B` -> ambos `Claimed` -> `delete(self)` automático (`clean_exit_count = 3`, `forced_kill_count = 0`) -> webhooks HMAC-SHA256 verificados (`MPC_VERIFIED` ×3, `RELEASED` ×3, `AHB_NODE_SELF_DESTRUCTING` ×3 con `zeroized = true`, `AHB_CLUSTER_DESTROYED` ×1).
2. `reject_verdict_releases_nothing_and_deletes_self_immediately` — veredicto `rechazado (2)` -> cero liberación (`403` / socket cerrado) -> `delete(self)` inmediato (`clean_exit_count = 3`).
3. `unauthorized_verifier_gets_403_and_non_binary_decision_gets_400` — firma de wallet no autorizada -> HTTP `403 Forbidden`; `decision = 3` -> HTTP `400 Bad Request` (`AHB-VERIF-001`).
4. `late_verdict_inside_safety_margin_transitions_to_expired_and_deletes_self` — veredicto tardío con menos de `SAFETY_MARGIN_SECS` restantes -> HTTP `409` con `state = "EXPIRED"` -> cero liberación -> `delete(self)` inmediato (`clean_exit_count = 3`).
5. `ahb_del_001_never_destroys_while_only_one_htlc_is_claimed` — invariante `AHB-DEL-001` (`CAMB-PRIN-002`): en `RELEASED`, con solo `HTLC_A` en estado `CLAIMED` y `HTLC_B` aún `LOCKED`, tras >5 ciclos de vigilancia los 3 nodos siguen activos sirviendo `GET /node/release` y rechazan `/node/delete-self` (`409`); en cuanto `HTLC_B` pasa a `CLAIMED`, los 3 nodos se autodestruyen limpiamente (`clean_exit_count = 3`).
6. `corrupted_share_bit_aborts_mpc_and_deletes_self` — inversión de 1 solo bit en el fragmento del nodo 1 para `X_A` -> **MPC de SHA-256** detecta discrepancia -> `ABORTED` -> `delete(self)` inmediato sin alcanzar jamás `MPC_VERIFIED` (`clean_exit_count = 3`).
7. `ahb_del_001_both_signed_acks_trigger_delete_self_after_grace` — condición 2 de `AHB-DEL-001`: solo `ack_a` mantiene el clúster vivo; al llegar `ack_b` y vencer la ventana corta de gracia, los 3 nodos ejecutan `delete(self)` (`clean_exit_count = 3`).
8. `ahb_del_001_timelock_expiration_after_release_triggers_delete_self` — condición 3 de `AHB-DEL-001`: al alcanzarse `max(T_A, T_B)` en `RELEASED`, los 3 nodos ejecutan `delete(self)` (`clean_exit_count = 3`).

---

## 2. Construcción de la imagen Docker mínima (`Dockerfile.ahb-node`)

Comando ejecutado desde la raíz del repositorio:

```bash
docker build -f lab/ahb/ephemeral-cluster/Dockerfile.ahb-node -t cambalache-ahb-node:lab lab/
docker images cambalache-ahb-node:lab --format '{{.Repository}}:{{.Tag}} {{.Size}} {{.ID}}'
```

Salida verificada:

```text
cambalache-ahb-node:lab 14.6MB 2624504ea2bf
```

Configuración de aislamiento aplicada por `DockerAhbDriver` a cada contenedor:
- Raíz de solo lectura (`--read-only`), `/tmp` efímero (`--tmpfs /tmp:rw,noexec,nosuid,size=16m`), límite `--memory=64m` sin swap, usuario sin privilegios `ahb`, `cap_drop = ["ALL"]`, `no-new-privileges:true`, cero volúmenes montados y red bridge efímera dedicada `cambalache-ahb-<deal_short>` con etiqueta `cambalache.deal_id=<deal_id>`.

---

## 3. Prueba manual real con `DockerAhbDriver` + `anvil` (`CambalacheHTLC.sol`)

Se levantó un nodo `anvil` efímero (`chainId = 31337`), se desplegó el contrato real `CambalacheHTLC.sol` en `0x5FbDB2315678afecb367f032d93F642f64180aa3` y se ejecutaron ambos escenarios con 3 contenedores Docker reales (`cambalache-ahb-node:lab`), más una corrida adicional de paridad con `ProcessAhbDriver` contra el mismo `anvil`.

### 3.1 Escenario `approve` en Docker (liberación simultánea + `claim` + `delete(self)`)

```text
=== Cambalache AHB Demo (Docker / Approve) ===
deal_id       : deal-docker-approve-001
chain_id      : 31337
htlc_contract : 0x5FbDB2315678afecb367f032d93F642f64180aa3
party_a       : 0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266
party_b       : 0x70997970C51812dc3A010C7d01b50e0d17dc79C8
verifier      : 0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC
block_ts      : 1796859001 | timelock_a=1796859301 | timelock_b=1796859301

[1/7] Levantando clúster efímero AHB de 3 nodos...
  nodo 0: cambalache-ahb-ebc0496bea4e-n0 -> host=http://127.0.0.1:32770 peer=http://cambalache-ahb-ebc0496bea4e-n0:9100 x25519=0x55768a1dba1076bf..
  nodo 1: cambalache-ahb-ebc0496bea4e-n1 -> host=http://127.0.0.1:32771 peer=http://cambalache-ahb-ebc0496bea4e-n1:9100 x25519=0x07703204d01671fd..
  nodo 2: cambalache-ahb-ebc0496bea4e-n2 -> host=http://127.0.0.1:32772 peer=http://cambalache-ahb-ebc0496bea4e-n2:9100 x25519=0xe8ea9bfaea54414b..

--- EVIDENCIA DOCKER DURANTE EL TRATO (3 contenedores activos) ---
$ docker ps --filter label=cambalache.deal_id=deal-docker-approve-001 --format table {{.Names}}	{{.Status}}	{{.Image}}	{{.Ports}}
NAMES                            STATUS                  IMAGE                     PORTS
cambalache-ahb-ebc0496bea4e-n2   Up Less than a second   cambalache-ahb-node:lab   127.0.0.1:32772->9100/tcp
cambalache-ahb-ebc0496bea4e-n1   Up Less than a second   cambalache-ahb-node:lab   127.0.0.1:32771->9100/tcp
cambalache-ahb-ebc0496bea4e-n0   Up Less than a second   cambalache-ahb-node:lab   127.0.0.1:32770->9100/tcp
$ docker network ls --filter label=cambalache.deal_id=deal-docker-approve-001
NAME                          DRIVER
cambalache-ahb-ebc0496bea4e   bridge

[2/7] Generando Preimages localmente (Preimage([REDACTED])), dividiendo por XSS (3-de-3) y cifrando E2EE...
  H_A = 0x6712e13b8ab19ab2509b7972ee5f7f7a712f8ac1d957075f123514291da6e54c
  H_B = 0x2947af69cc8eb3ff56b3ec9607d47f557887759a973cf60527df8acb1b2befe2

[3/7] Ejecutando MPC de SHA-256 real sobre HTTP firmado Ed25519 (2 x 1 607 rondas)...
  MPC_VERIFIED=true en los 3 nodos en 1.56s (certificados Ed25519 emitidos: 3)

[4/7] Bloqueando HTLC_A (1 ETH) y HTLC_B (0.5 ETH) en CambalacheHTLC.sol...
  HTLC_A lockId=0x341aee3b028d577bf91d117024f797d341048cd30f4aa8ed68ef3681d9b348e1 tx=0x73384cf1b93cde2b8614109c1588d300c2c688a19224a0745bcce8bb751bbc43
  HTLC_B lockId=0xdf72489297640bbebdb02683ea7db311230547c9e6ad2ce6e9858061c10bfe37 tx=0xad14ec7d1b3beb22def71e2e3358c618c5c5abbedc455c92c0ad4101352cec38
  Los 3 nodos validaron independientemente ambos HTLCs on-chain -> AWAITING_VERIFIER

[5/7] Verificador firma veredicto binario EIP-712: aprobado (1)...

[6/7] Consenso 3/3 alcanzado (RELEASED). Recolectando fragmentos y reclamando HTLCs on-chain...
  claim HTLC_A status=Claimed tx=0xe8ac5b552f2c99a43856a4f3c5b8af58ff46e327182c9942733fda2c1df91d28
  claim HTLC_B status=Claimed tx=0xf636641ce0461006835a0b80f4a9dab38d0fcdf7f4ef69232ffece7dbd0f01b8

[7/7] Esperando delete(self) y eliminando infraestructura temporal...
AHB_CLUSTER_DESTROYED: driver=docker clean_exit=3 forced_kill=0 nodes=3 network=Some("cambalache-ahb-ebc0496bea4e")

--- EVIDENCIA DOCKER TRAS delete(self) (0 contenedores y 0 redes residuales) ---
$ docker ps -a --filter label=cambalache.deal_id=deal-docker-approve-001 --format table {{.Names}}	{{.Status}}	{{.Image}}	{{.Ports}}
NAMES     STATUS    IMAGE     PORTS
$ docker network ls --filter label=cambalache.deal_id=deal-docker-approve-001
NAME      DRIVER

DEMO COMPLETADA CON EXITO.
```

### 3.2 Escenario `reject` en Docker (cero liberación + `delete(self)` inmediato + `refund`)

```text
=== Cambalache AHB Demo (Docker / Reject) ===
deal_id       : deal-docker-reject-001
chain_id      : 31337
htlc_contract : 0x5FbDB2315678afecb367f032d93F642f64180aa3
party_a       : 0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266
party_b       : 0x70997970C51812dc3A010C7d01b50e0d17dc79C8
verifier      : 0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC
block_ts      : 1796859006 | timelock_a=1796859306 | timelock_b=1796859306

[1/7] Levantando clúster efímero AHB de 3 nodos...
  nodo 0: cambalache-ahb-8db6aaf21dbf-n0 -> host=http://127.0.0.1:32773 peer=http://cambalache-ahb-8db6aaf21dbf-n0:9100 x25519=0xe04602232f43c094..
  nodo 1: cambalache-ahb-8db6aaf21dbf-n1 -> host=http://127.0.0.1:32774 peer=http://cambalache-ahb-8db6aaf21dbf-n1:9100 x25519=0x3a55c76ad1fb77b2..
  nodo 2: cambalache-ahb-8db6aaf21dbf-n2 -> host=http://127.0.0.1:32775 peer=http://cambalache-ahb-8db6aaf21dbf-n2:9100 x25519=0x782fae523a1a36a9..

--- EVIDENCIA DOCKER DURANTE EL TRATO (3 contenedores activos) ---
$ docker ps --filter label=cambalache.deal_id=deal-docker-reject-001 --format table {{.Names}}	{{.Status}}	{{.Image}}	{{.Ports}}
NAMES                            STATUS                  IMAGE                     PORTS
cambalache-ahb-8db6aaf21dbf-n2   Up Less than a second   cambalache-ahb-node:lab   127.0.0.1:32775->9100/tcp
cambalache-ahb-8db6aaf21dbf-n1   Up Less than a second   cambalache-ahb-node:lab   127.0.0.1:32774->9100/tcp
cambalache-ahb-8db6aaf21dbf-n0   Up Less than a second   cambalache-ahb-node:lab   127.0.0.1:32773->9100/tcp
$ docker network ls --filter label=cambalache.deal_id=deal-docker-reject-001
NAME                          DRIVER
cambalache-ahb-8db6aaf21dbf   bridge

[2/7] Generando Preimages localmente (Preimage([REDACTED])), dividiendo por XSS (3-de-3) y cifrando E2EE...
  H_A = 0x152d40d0e503b8fd2b2c58d46b9e7ed6d9dfb4586af60823bac7f2dd1a4fe063
  H_B = 0xd26dcbc4f597db0a317bdee7d45fdf9299f8884334b8f8a79eef05a37fbf1c69

[3/7] Ejecutando MPC de SHA-256 real sobre HTTP firmado Ed25519 (2 x 1 607 rondas)...
  MPC_VERIFIED=true en los 3 nodos en 1.67s (certificados Ed25519 emitidos: 3)

[4/7] Bloqueando HTLC_A (1 ETH) y HTLC_B (0.5 ETH) en CambalacheHTLC.sol...
  HTLC_A lockId=0x13795c590fd674f71a169620c9e58bdd0bd1a27c611453c62700aa30868959c7 tx=0x2796965d0f1e0d41fe03cdc4f79de7dd2699cb494aa52fc04315426646c82246
  HTLC_B lockId=0xd7e4d7843d53f7fa4edb4c0c8f67e56fe684f65af0d550d3f0ecb73a8f6e44a8 tx=0x5d3e0acf6208424048a8f07cb97e8f6fff0f6a4494d5247a5d4ada38b43f7cca
  Los 3 nodos validaron independientemente ambos HTLCs on-chain -> AWAITING_VERIFIER

[5/7] Verificador firma veredicto binario EIP-712: rechazado (2)...

[6/7] Veredicto RECHAZADO: verificando cero liberación de fragmentos y refund por timelock...
  refund HTLC_A status=Refunded tx=0x7655222b37e4f0269d3b6346f24d781d6a15349b9574ce7f554f7d9445d5d140
  refund HTLC_B status=Refunded tx=0x00277d52df94d99d46c8b280efd0a39bf2ff5d374e7121c26e81a52c017be0fe

[7/7] Esperando delete(self) y eliminando infraestructura temporal...
AHB_CLUSTER_DESTROYED: driver=docker clean_exit=3 forced_kill=0 nodes=3 network=Some("cambalache-ahb-8db6aaf21dbf")

--- EVIDENCIA DOCKER TRAS delete(self) (0 contenedores y 0 redes residuales) ---
$ docker ps -a --filter label=cambalache.deal_id=deal-docker-reject-001 --format table {{.Names}}	{{.Status}}	{{.Image}}	{{.Ports}}
NAMES     STATUS    IMAGE     PORTS
$ docker network ls --filter label=cambalache.deal_id=deal-docker-reject-001
NAME      DRIVER

DEMO COMPLETADA CON EXITO.
```

### 3.3 Paridad con `ProcessAhbDriver` contra `anvil` real y limpieza final

- Escenario `process` + `approve` contra el mismo `anvil`: `MPC_VERIFIED=true` en los 3 subprocesos locales -> `lockNative` -> `claim` (`Status=Claimed`) -> `delete(self)` (`AHB_CLUSTER_DESTROYED: driver=process clean_exit=3 forced_kill=0 nodes=3`).
- Verificación final de limpieza tras apagar `anvil`:

```text
$ docker ps -a --filter name=cambalache
NAMES     STATUS
$ docker network ls --filter name=cambalache
NAME      DRIVER
```

Resultado: **0 contenedores residuales, 0 redes residuales, 0 procesos huérfanos**.
