# Evidencia de pruebas automatizadas y manuales — `LAB-CONTRACTS-HTLC-EVM`

- **ID de PoC:** `LAB-CONTRACTS-HTLC-EVM`
- **Fecha de verificación:** `2026-12-09`
- **Ley validada:** `CAMB-PRIN-001`, `CAMB-PRIN-002`, `CAMB-PRIN-003`, `CAMB-PRIN-004`, `CAMB-PRIN-008`, `CONT-HTLC-001`, `CONT-HTLC-002`, `CONT-HTLC-003`, `CONT-HTLC-004`, `CONT-ADAPT-001`, `CONT-ADAPT-002`, `CAMB-LAB-004`
- **Herramientas verificadas:**
  - `forge 1.8.6-dev`, `anvil 1.8.6-dev`, `cast 1.8.6-dev`, `solc 0.8.33` (vía `nixpkgs#foundry` / `nixpkgs#solc`; incluidos en `nix develop .#contracts`)
  - `rustc 1.99.1`, `cargo 1.99.1`, `clippy`, `alloy 1.8.3`

> **Nota de privacidad (`CAMB-LAYOUT-005`):** Todas las direcciones y secretos usados en esta evidencia corresponden exclusivamente a cuentas desechables estándar de `anvil` local (`0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266` y `0x70997970C51812dc3A010C7d01b50e0d17dc79C8`, invocadas en modo `--unlocked` sin incrustar claves privadas) y a `preimages` sintéticos desechables de prueba. No contiene rutas locales personales ni claves privadas reales.

---

## 1. Suite automatizada Foundry (`forge test -vvv`)

Comando ejecutado desde `lab/contracts/htlc-evm/src/evm/`:

```bash
forge test --use solc -vvv
```

### Resultado: **22 pruebas aprobadas, 0 fallidas, 0 omitidas**

#### Suite `CambalacheHTLCTest` (21 pruebas: 18 unitarias/seguridad/privacidad + 3 fuzz de 256 corridas c/u)

| Prueba | Qué verifica | Resultado |
|---|---|---|
| `test_LockNativeAndClaim` | Bloqueo de ETH nativo, `lockId` determinista, evento `Locked`, `claim` con `preimage` válido y evento `Claimed` | `PASS` |
| `test_LockERC20AndClaim` | `approve` + `lockERC20` + `claim` con `MockERC20` (`TestUSDC`, 6 decimales) | `PASS` |
| `test_LockERC20NonStandardNoBoolReturn` | Compatibilidad de `SafeTransfer` con tokens ERC-20 estilo USDT que no retornan `bool` (tanto en `claim` como en `refund`) | `PASS` |
| `test_ModeIntercambio_AtomicTwoWaySwap` | Modalidad `intercambio`: Parte A bloquea ETH y Parte B bloquea `TestUSDC`, cobro bilateral tras liberación simultánea | `PASS` |
| `test_ModePagoConGarantia_ApproveAndRejectPaths` | Modalidad `pago_con_garantia` (`recipient == sender` en la garantía, `T_B = T_A + Δ_garantia`): camino aprobado y camino rechazado/vencimiento | `PASS` |
| `test_ModeGarantiaMutua_BothSelfRecipient` | Modalidad `garantia_mutua` (ambos bloqueos con `recipient == sender`) | `PASS` |
| `test_RejectFeeOnTransferToken` | Rechazo de `MockFeeOnTransferERC20` con `FeeOnTransferNotSupported()` por verificación de delta de balance (`CONT-HTLC-001`) | `PASS` |
| `test_RejectInvalidLockParams` | Rechazo de `recipient == 0`, `amount == 0`, `token == 0`, `token` sin código (EOA), `hashlock == 0`, `timelock <= block.timestamp` y `lockId` duplicado | `PASS` |
| `test_DifferentSaltProducesDistinctLockIds` | Distinto `salt` permite múltiples bloqueos con los mismos parámetros sin colisión | `PASS` |
| `test_RejectClaimWrongPreimage` | `preimage` incorrecto revierte con `InvalidPreimage()` | `PASS` |
| `test_RejectClaimByThirdPartyOrSender` | Tercero o remitente no `recipient` revierte con `NotRecipient()` | `PASS` |
| `test_RejectClaimAtOrAfterTimelock` | `claim` en `block.timestamp >= timelock` revierte con `TimelockExpired()` | `PASS` |
| `test_RefundAtExactTimelockAndRejectEarlyOrUnauthorized` | `refund` revierte antes del plazo (`TimelockNotReached`) o por terceros (`NotSender`), y devuelve 100 % al `sender` en `block.timestamp == timelock` | `PASS` |
| `test_RejectDoubleClaimAndRefundAfterClaim` | Doble `claim` y `refund` tras `claim` revierten con `LockNotActive()` | `PASS` |
| `test_ReentrancyProtectionOnClaim` | Atacante malicioso intentando reentrar en `claim()` es detenido por `ReentrancyGuard` (`Reentrancy()`); fallo propagado revierte atómicamente (`NativeTransferFailed()`) | `PASS` |
| `test_ReentrancyProtectionOnRefund` | Atacante malicioso intentando reentrar en `refund()` es detenido por `ReentrancyGuard` (`Reentrancy()`); fondos de terceros intactos | `PASS` |
| `test_RejectDirectEthTransferAndUnknownSelector` | Envíos directos de ETH sin calldata y llamadas a selectores desconocidos revierten (sin `receive()` ni `fallback()`) | `PASS` |
| `test_AuditEventsStrictPrivacyNoBusinessMetadata` | Auditoría exacta de `Vm.Log[]`: solo 3 tipos de evento (`Locked`, `Claimed`, `Refunded`) con tamaños exactos de `topics` y `data` (128, 32 y 0 bytes) — cero `dealId` ni **Verificador** (`CONT-HTLC-004`) | `PASS` |
| `testFuzz_LockNativeAndClaim` | Fuzzing de 256 corridas sobre `(preimage, amount, duration, salt)` | `PASS` (256 runs) |
| `testFuzz_LockERC20AndRefund` | Fuzzing de 256 corridas sobre `lockERC20` + `refund` tras vencimiento | `PASS` (256 runs) |
| `testFuzz_WrongPreimageAlwaysReverts` | Fuzzing de 256 corridas verificando rechazo de cualquier `wrongPreimage != preimage` | `PASS` (256 runs) |

#### Suite de invariantes `CambalacheHTLCInvariantTest` (3 invariantes verificados sobre 64 corridas, 2 048 llamadas, 0 reverts)

```text
CambalacheHTLCInvariantTest invariants:
[PASS] invariant_ERC20BalanceConservation
[PASS] invariant_LockLifecycleIntegrity
[PASS] invariant_NativeBalanceConservation
CambalacheHTLCInvariantTest invariants (runs: 64, calls: 2048, reverts: 0)

| Contract    | Selector   | Calls | Reverts | Discards |
|-------------|------------|-------|---------|----------|
| HTLCHandler | claim      | 404   | 0       | 0        |
| HTLCHandler | lockERC20  | 429   | 0       | 0        |
| HTLCHandler | lockNative | 408   | 0       | 0        |
| HTLCHandler | refund     | 414   | 0       | 0        |
| HTLCHandler | warpTime   | 393   | 0       | 0        |
```

### ABI limpio exportado

Se generó `lab/contracts/htlc-evm/src/evm/abi/CambalacheHTLC.json` vía:

```bash
forge inspect --use solc CambalacheHTLC abi --json > abi/CambalacheHTLC.json
```

Contiene exclusivamente las 6 funciones públicas (`claim`, `computeLockId`, `getLock`, `lockERC20`, `lockNative`, `refund`), los 3 eventos (`Claimed`, `Locked`, `Refunded`) y los 16 errores personalizados.

---

## 2. Suite automatizada y linting del adaptador Rust (`cambalache-htlc`)

Comandos ejecutados desde `lab/contracts/htlc-evm/src/rust/`:

```bash
cargo test
cargo clippy --all-targets -- -D warnings
```

### Resultado: **9 pruebas aprobadas, 0 fallidas; 0 advertencias de `clippy`**

```text
running 9 tests
test tests::lock_status_conversion_covers_all_variants ... ok
test tests::compute_evm_lock_id_matches_solidity_abi_encode_sha256 ... ok
test tests::parses_and_formats_bytes32_roundtrip ... ok
test tests::rejects_invalid_bytes32_lengths_and_chars ... ok
test tests::on_chain_lock_json_contains_no_private_business_fields ... ok
test tests::rejects_invalid_evm_address ... ok
test tests::rejects_invalid_rpc_url ... ok
test tests::adapter_reads_erc20_lock_and_rejects_undeployed_contract ... ok
test tests::adapter_reads_native_lock_and_timestamp_from_rpc ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

- `compute_evm_lock_id_matches_solidity_abi_encode_sha256` valida paridad bit a bit entre la codificación ABI + SHA-256 en Rust (`alloy::sol_types` + `sha2`) y los `lockId` reales producidos por `CambalacheHTLC.sol` en Anvil tanto para ETH nativo como para ERC-20.
- `#![forbid(unsafe_code)]` activo a nivel de crate (`Cargo.toml`).

---

## 3. Prueba manual integral en `anvil` efímero (`CAMB-LAB-004`)

Se levantó una instancia efímera local de `anvil` (`127.0.0.1:8545`, `chainId = 31337`), se ejecutaron los flujos reales completos y se apagó `anvil` al finalizar.

### 3.1 Despliegue con `Deploy.s.sol`

```bash
MOCK_MINT_TO=0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266 \
MOCK_MINT_AMOUNT=10000000000 \
forge script script/Deploy.s.sol:DeployScript \
  --use solc --rpc-url http://127.0.0.1:8545 \
  --broadcast --unlocked \
  --sender 0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266 -vv
```

Salida relevante:

```text
htlc: contract CambalacheHTLC 0x5FbDB2315678afecb367f032d93F642f64180aa3
mockToken: contract MockERC20 0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512
MockERC20 minteado a: 0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266
MockERC20 monto (unidades minimas): 10000000000
ONCHAIN EXECUTION COMPLETE & SUCCESSFUL.
```

### 3.2 Consulta de reloj de cadena con el binario Rust `htlc-reader`

```bash
htlc-reader timestamp \
  --rpc http://127.0.0.1:8545 \
  --contract 0x5FbDB2315678afecb367f032d93F642f64180aa3
```

```json
{
  "chain": {
    "kind": "evm",
    "chain_id": 31337
  },
  "contract": "0x5FbDB2315678afecb367f032d93F642f64180aa3",
  "current_block_timestamp": 1796856828
}
```

### 3.3 Flujo A — ETH nativo: `lockNative` + lectura `htlc-reader` + `claim`

- **Bloqueo (`lockNative` de `1 ETH`, `timelock = 1796857128`):**
  - `lockId`: `0x839bb218cbca4527d3405a812613949f57ed25a4dc63b3ae9b5d1f539e33270c`
  - `txHash`: `0x0ee804c046975e436af7a53a59dcd97c70e1f0c3e0e6b71686110d31f2084eef` (`status: 0x1`)
- **Lectura con `htlc-reader lock` antes de `claim`:**

```json
{
  "chain": { "kind": "evm", "chain_id": 31337 },
  "contract": "0x5FbDB2315678afecb367f032d93F642f64180aa3",
  "current_block_timestamp": 1796856828,
  "claimable_now": true,
  "refundable_now": false,
  "lock": {
    "lock_id": "0x839bb218cbca4527d3405a812613949f57ed25a4dc63b3ae9b5d1f539e33270c",
    "sender": "0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266",
    "recipient": "0x70997970C51812dc3A010C7d01b50e0d17dc79C8",
    "token": null,
    "amount_wei": "1000000000000000000",
    "hashlock": "0x02d449a31fbb267c8f352e9968a79e3e5fc95c1bbeaa502fd6454ebde5a4bedc",
    "timelock_unix": 1796857128,
    "status": "LOCKED"
  }
}
```

- **Cobro (`claim(lockId, preimage)` desde la cuenta `recipient`):**
  - `txHash`: `0xdf57e2dd4256e065f43d7ba504c7a770548059444a9db60b9bc1374cd313769e` (`status: 0x1`)
  - Saldo ETH del destinatario: `10000000000000000000000` wei -> `10000999971526360994825` wei (`+1 ETH` menos gas).
- **Lectura con `htlc-reader lock` tras `claim`:** `status: "CLAIMED"`, `claimable_now: false`, `refundable_now: false`.

### 3.4 Flujo B — ERC-20 (`MockERC20`): `lockERC20` + avance de reloj + recuperación autónoma con `Recover.s.sol` (`CAMB-PRIN-001`, `CAMB-PRIN-003`)

- **Bloqueo (`approve` + `lockERC20` de `250 tUSDC` = `250000000`, `timelock = 1796857128`):**
  - `lockId`: `0xb98ca28c966b084ae20757b953ff7e62fd8728e262782730be34d42ceb5dc0fb`
  - `txHash` (`lockERC20`): `0xe70f95c7719509aee6859e6af7c3dbc732a8341e8f74856502f4340eac01cac8` (`status: 0x1`)
- **Lectura con `htlc-reader lock` antes de vencimiento:** `status: "LOCKED"`, `token: "0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512"`, `amount_wei: "250000000"`, `claimable_now: true`, `refundable_now: false`.
- **Avance de tiempo en cadena:**

```bash
cast rpc evm_increaseTime 360 --rpc-url http://127.0.0.1:8545
cast rpc evm_mine --rpc-url http://127.0.0.1:8545
```

- **Lectura con `htlc-reader lock` tras vencimiento:** `current_block_timestamp: 1796857190` (`>= timelock_unix 1796857128`), `claimable_now: false`, `refundable_now: true`.
- **Recuperación directa sin servidor Cambalache (`Recover.s.sol`):**

```bash
HTLC_ADDRESS=0x5FbDB2315678afecb367f032d93F642f64180aa3 \
LOCK_ID=0xb98ca28c966b084ae20757b953ff7e62fd8728e262782730be34d42ceb5dc0fb \
RECOVER_ACTION=refund \
forge script script/Recover.s.sol:RecoverScript \
  --use solc --rpc-url http://127.0.0.1:8545 \
  --broadcast --unlocked \
  --sender 0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266 -vv
```

Salida relevante:

```text
Recuperacion directa sobre CambalacheHTLC: 0x5FbDB2315678afecb367f032d93F642f64180aa3
Sender: 0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266
Recipient: 0x70997970C51812dc3A010C7d01b50e0d17dc79C8
Monto (wei / unidades minimas): 250000000
Timelock (unix): 1796857128
Refund ejecutado correctamente.
ONCHAIN EXECUTION COMPLETE & SUCCESSFUL.
```

- **Verificación final tras `refund`:**
  - Saldo `MockERC20` del remitente: `10000000000` antes -> `10000000000` después (recuperación íntegra del 100 %).
  - `htlc-reader lock`: `status: "REFUNDED"`, `claimable_now: false`, `refundable_now: false`.
  - Instancia efímera de `anvil` detenida limpiamente al finalizar la prueba.

---

## 4. Veredicto

Todos los criterios automatizados y manuales definidos en `law/contracts/htlc-evm.md` (`CONT-HTLC-001`..`004`), `law/contracts/chain-adapter.md` (`CONT-ADAPT-001`..`002`) y `law/cambalache/lab.md` (`CAMB-LAB-004`) pasaron sin errores. La PoC queda lista en estado **`verificado`** pendiente de revisión y aprobación explícita del usuario antes de cualquier integración (`CAMB-LAB-005`).
