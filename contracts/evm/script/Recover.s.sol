// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {ScriptBase, Console} from "./ScriptBase.sol";
import {ICambalacheHTLC} from "../contracts/ICambalacheHTLC.sol";

/// @title RecoverScript
/// @notice Herramienta independiente para reclamar (`claim`) o reembolsar (`refund`) un bloqueo HTLC
///         directamente contra el RPC EVM sin depender del servidor Cambalache (CAMB-PRIN-001, CAMB-PRIN-003, CONT-ADAPT-002).
/// @dev Variables de entorno requeridas:
///      - HTLC_ADDRESS: dirección del contrato CambalacheHTLC desplegado
///      - LOCK_ID: identificador bytes32 (0x...) del bloqueo
///      Variables opcionales:
///      - RECOVER_ACTION: "refund" (por defecto) o "claim"
///      - PREIMAGE: secreto bytes32 (0x...), obligatorio solo si RECOVER_ACTION="claim"
contract RecoverScript is ScriptBase {
    function run() external {
        address htlcAddress = vm.envAddress("HTLC_ADDRESS");
        bytes32 lockId = vm.envBytes32("LOCK_ID");
        string memory action = vm.envOr("RECOVER_ACTION", string("refund"));

        ICambalacheHTLC htlc = ICambalacheHTLC(htlcAddress);
        ICambalacheHTLC.Lock memory lock = htlc.getLock(lockId);

        require(lock.status == ICambalacheHTLC.LockStatus.LOCKED, "El bloqueo no esta activo (LOCKED)");

        Console.log("Recuperacion directa sobre CambalacheHTLC:", htlcAddress);
        Console.log("LockId:");
        Console.logBytes32(lockId);
        Console.log("Sender:", lock.sender);
        Console.log("Recipient:", lock.recipient);
        Console.log("Monto (wei / unidades minimas):", lock.amount);
        Console.log("Timelock (unix):", uint256(lock.timelock));

        bytes32 actionHash = keccak256(bytes(action));

        if (actionHash == keccak256(bytes("refund"))) {
            require(
                block.timestamp >= uint256(lock.timelock),
                "Timelock aun no alcanzado; espera al vencimiento para ejecutar refund"
            );
            vm.startBroadcast();
            htlc.refund(lockId);
            vm.stopBroadcast();
            Console.log("Refund ejecutado correctamente.");
        } else if (actionHash == keccak256(bytes("claim"))) {
            bytes32 preimage = vm.envBytes32("PREIMAGE");
            require(block.timestamp < uint256(lock.timelock), "Timelock vencido; claim ya no permitido");
            require(sha256(abi.encodePacked(preimage)) == lock.hashlock, "Preimage no coincide con hashlock");
            vm.startBroadcast();
            htlc.claim(lockId, preimage);
            vm.stopBroadcast();
            Console.log("Claim ejecutado correctamente.");
        } else {
            revert("RECOVER_ACTION invalida: usar 'refund' o 'claim'");
        }
    }
}
