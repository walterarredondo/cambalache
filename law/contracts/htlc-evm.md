# Contrato HTLC en EVM (`CambalacheHTLC.sol`)

**ID:** `LAW-CONTRACTS-HTLC`  
Volver a [law/contracts/index.md](./index.md).

---

## CONT-HTLC-001 — Inmutabilidad y cero custodia por construcción
- **ID:** `CONT-HTLC-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`CambalacheHTLC.sol` (Solidity `^0.8.24`) carece de `owner`, `admin`, pausa, funciones privilegiadas y proxies actualizables, y rechaza envíos directos fuera de `lockNative` (sin `receive()` ni `fallback()`). Soporta ETH nativo (`lockNative`) y ERC-20 (`lockERC20`, rechazando tokens *fee-on-transfer* mediante verificación de delta de balance).

**Razón:** Garantiza en cadena pública que ni el equipo ni ningún operador puede mover o congelar fondos (`CAMB-PRIN-001`).

---

## CONT-HTLC-002 — Compromiso SHA-256, `lockId` determinista y modalidades de trueque
- **ID:** `CONT-HTLC-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cada bloqueo calcula `lockId = sha256(abi.encode(block.chainid, address(this), msg.sender, recipient, token, amount, hashlock, timelock, salt))`, exige `recipient != address(0)`, `amount > 0`, `hashlock != bytes32(0)` y `timelock > block.timestamp`, y permite `recipient == msg.sender` para sustentar `pago_con_garantia` y `garantia_mutua` además de `intercambio`. `claim(lockId, preimage)` exige `msg.sender == lock.recipient`, `block.timestamp < lock.timelock` y `sha256(abi.encodePacked(preimage)) == lock.hashlock`.

**Razón:** Un solo contrato mínimo cubre trueque de bienes, servicios y activos sin front-running y en sintonía con el precompilado SHA-256 (`TERM-HTLC`, `CAMB-PRIN-002`).

---

## CONT-HTLC-003 — Salida garantizada por `timelock` y protección anti-reentrancy
- **ID:** `CONT-HTLC-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`refund(lockId)` devuelve el 100% de los fondos exclusivamente a `lock.sender` cuando `lock.status == LOCKED` y `block.timestamp >= lock.timelock`. Tanto `claim` como `refund` aplican el patrón *Checks-Effects-Interactions* y `ReentrancyGuard`.

**Razón:** Ningún fallo del servidor o del **Verificador** puede dejar fondos atrapados (`CAMB-PRIN-003`).

---

## CONT-HTLC-004 — Privacidad estricta en almacenamiento y eventos on-chain
- **ID:** `CONT-HTLC-004`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El almacenamiento y los eventos (`Locked`, `Claimed`, `Refunded`) de `CambalacheHTLC.sol` contienen únicamente `(lockId, sender, recipient, token, amount, hashlock, timelock, preimage)`. Queda prohibido incluir `dealId`, descripciones de bienes/servicios, condiciones del trato o la dirección del **Verificador**.

**Razón:** Cumplimiento estricto de `CAMB-PRIN-004`.
