# LAB-CONTRACTS-HTLC-EVM — Contrato HTLC inmutable en EVM y adaptador de lectura Rust

- **ID:** `LAB-CONTRACTS-HTLC-EVM`
- **Estado:** `integrado`
- **Ley:** `CAMB-PRIN-001`, `CAMB-PRIN-002`, `CAMB-PRIN-003`, `CAMB-PRIN-004`, `CAMB-PRIN-008`, `CONT-HTLC-001`, `CONT-HTLC-002`, `CONT-HTLC-003`, `CONT-HTLC-004`, `CONT-ADAPT-001`, `CONT-ADAPT-002`
- **Destino:** `contracts/evm/` y `crates/cambalache-htlc/`

> Estados válidos: `borrador` | `activo` | `verificado` | `aceptado` | `integrado` | `abandonado`.

## Objetivo

Validar de forma aislada el módulo `contracts` de **Cambalache**:

1. El contrato inteligente **HTLC** inmutable y sin custodia `CambalacheHTLC.sol` (Solidity `^0.8.24`) sobre EVM con soporte para ETH nativo (`lockNative`) y tokens ERC-20 (`lockERC20`), compromiso **SHA-256** (`TERM-HTLC`), reembolso garantizado por `timelock`, protección anti-reentrancy, privacidad estricta en cadena (`CONT-HTLC-004`) y cobertura de las tres modalidades de trueque (`intercambio`, `pago_con_garantia`, `garantia_mutua`).
2. Los scripts reproducibles de despliegue (`Deploy.s.sol`) y recuperación independiente sin servidor (`Recover.s.sol`), más `MockERC20.sol` exclusivo para desarrollo local (`CONT-ADAPT-002`).
3. El crate Rust `cambalache-htlc` de solo lectura que expone `ChainKind`, `OnChainLockStatus`, `OnChainLock`, el trait agnóstico `HtlcReader`, la implementación EVM con `alloy` (`EvmHtlcAdapter`) y el binario CLI `htlc-reader` (`CONT-ADAPT-001`).

## Enfoque

### Estructura de la PoC (`CAMB-LAB-001`)

- `src/evm/`: proyecto Foundry autocontenido (cero submódulos git externos):
  - `foundry.toml`: configuración de compilación (`solc` `^0.8.24`, fuzzing e invariantes).
  - `contracts/ICambalacheHTLC.sol`: interfaz pública, estructuras, eventos y errores personalizados.
  - `contracts/CambalacheHTLC.sol`: implementación inmutable sin `owner`, `admin`, `pause`, `upgradeability`, `receive()` ni `fallback()`, con `ReentrancyGuard` y helper `SafeTransfer` compatible con tokens ERC-20 sin retorno `bool`.
  - `contracts/MockERC20.sol`: token ERC-20 de prueba (`TestUSDC`, 6 decimales) para desarrollo local en Anvil.
  - `contracts/MockFeeOnTransferERC20.sol`: token con comisión en transferencia usado **exclusivamente en pruebas** para verificar el rechazo de tokens *fee-on-transfer* (`CONT-HTLC-001`).
  - `abi/CambalacheHTLC.json`: ABI JSON limpio exportado para consumo de `wallet` y `ahb`.
  - `test/CambalacheHTLC.t.sol`: pruebas unitarias, de modalidades, seguridad, privacidad de eventos y fuzzing.
  - `test/CambalacheHTLC.invariant.t.sol`: pruebas de invariante con estado sobre conservación total de fondos.
  - `script/Deploy.s.sol` y `script/Recover.s.sol`: scripts Foundry de despliegue y recuperación autónoma.
- `src/rust/`: crate Rust `cambalache-htlc` con `alloy` (solo lectura RPC, cero firmas de transacciones) y binario `htlc-reader`.
- `evidencia/pruebas-manuales.md`: registro reproducible de pruebas automatizadas y manuales ejecutadas contra un nodo `anvil` efímero.

### Entorno reproducible (`CAMB-BUILD-002`, `CAMB-BUILD-004`)

El shell raíz `nix develop .#contracts` provee Rust, Foundry (`forge`, `anvil`, `cast`) y `solc` (junto con las herramientas de Solana para v2). Para ejecutar únicamente la parte EVM de forma rápida sin descargar herramientas de Solana, también puede utilizarse `nix shell nixpkgs#foundry nixpkgs#solc`.

### Honestidad técnica (`CAMB-PRIN-008`)

- La verificación del `preimage` dentro de `CambalacheHTLC.sol` utiliza el precompilado estándar EVM `SHA-256` (`0x02`), consistente con el **MPC de SHA-256** del **AHB**.
- Las firmas de autorización de transacciones en cadenas EVM (`secp256k1` / ECDSA) **no** son resistentes a ataques cuánticos.
- El contrato rechaza tokens *fee-on-transfer* mediante verificación exacta del delta de balance (`balanceAfter - balanceBefore == amount`) y no soporta tokens *rebasing*.

## Plan de pruebas manuales

1. **Pruebas automatizadas de Solidity (Foundry):**
   ```bash
   cd lab/contracts/htlc-evm/src/evm
   forge test -vvv
   ```
   Criterio de éxito: todas las pruebas unitarias, de modalidades, de privacidad de eventos, de anti-reentrancy, de fuzzing e invariantes pasan en verde.
2. **Pruebas automatizadas y linting del adaptador Rust:**
   ```bash
   cd lab/contracts/htlc-evm/src/rust
   cargo test
   cargo clippy --all-targets -- -D warnings
   ```
   Criterio de éxito: todas las pruebas unitarias y contra RPC simulado pasan y `clippy` reporta 0 advertencias.
3. **Prueba manual integral contra `anvil` efímero (`CAMB-LAB-004`):**
   1. Levantar `anvil` local en `http://127.0.0.1:8545` (cuentas desechables estándar de desarrollo local).
   2. Desplegar `CambalacheHTLC` y `MockERC20` mediante `forge script script/Deploy.s.sol:DeployScript --rpc-url http://127.0.0.1:8545 --broadcast`.
   3. Ejecutar un bloqueo `lockNative` con `cast send`, inspeccionar el estado `LOCKED` con `htlc-reader lock` y completar `claim(lockId, preimage)`, verificando transición a `CLAIMED` y transferencia íntegra de ETH.
   4. Ejecutar un segundo bloqueo (`lockNative` o `lockERC20`), avanzar el tiempo de cadena con `cast rpc evm_increaseTime 300 && cast rpc evm_mine` y recuperar el 100 % de los fondos con `forge script script/Recover.s.sol:RecoverScript --broadcast` sin depender de ningún servidor (`CAMB-PRIN-001`, `CAMB-PRIN-003`).
   5. Consultar ambos bloqueos y `current_block_timestamp` con el binario Rust `htlc-reader` contra `http://127.0.0.1:8545` y apagar el proceso `anvil`.

## Evidencia

- [evidencia/pruebas-manuales.md](./evidencia/pruebas-manuales.md)

## Notas de estado

- `2026-12-09`: creada estructura inicial y desarrollo en estado `activo`.
- `2026-12-09`: verificada en estado `verificado` tras aprobar 22 pruebas Foundry (18 unitarias/seguridad/privacidad + 3 fuzz + 3 invariantes con 2 048 llamadas), 9 pruebas Rust + `clippy` limpio y flujo manual completo sobre `anvil` efímero (ver [evidencia/pruebas-manuales.md](./evidencia/pruebas-manuales.md)).
- `2026-12-09`: `integrado` a pedido del usuario («integrar en una aplicación funcional»). Destino: `contracts/evm/` y `crates/cambalache-htlc/`. Pruebas posintegración: despliegue en Anvil, depósitos, cobro y reembolso reales desde la app integrada; pruebas del crate en el workspace. Carpeta congelada (`CAMB-LAB-006`).
