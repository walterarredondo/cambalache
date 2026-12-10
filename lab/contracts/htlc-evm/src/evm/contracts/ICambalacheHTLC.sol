// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

/// @title ICambalacheHTLC
/// @notice Interfaz normativa del contrato HTLC sin custodia de Cambalache.
/// @dev Cumple CONT-HTLC-001..004 y CAMB-PRIN-001..004.
interface ICambalacheHTLC {
    enum LockStatus {
        NONE,
        LOCKED,
        CLAIMED,
        REFUNDED
    }

    struct Lock {
        address sender;
        address recipient;
        address token; // address(0) para ETH nativo; dirección ERC-20 en caso contrario
        uint256 amount;
        bytes32 hashlock; // sha256(abi.encodePacked(preimage))
        uint64 timelock; // Unix timestamp en segundos
        LockStatus status;
    }

    // Privacidad estricta on-chain (CAMB-PRIN-004, CONT-HTLC-004):
    // CERO campos de negocio, dealId ni dirección del Verificador.
    event Locked(
        bytes32 indexed lockId,
        address indexed sender,
        address indexed recipient,
        address token,
        uint256 amount,
        bytes32 hashlock,
        uint64 timelock
    );

    event Claimed(bytes32 indexed lockId, bytes32 preimage);
    event Refunded(bytes32 indexed lockId);

    error InvalidRecipient();
    error InvalidToken();
    error InvalidAmount();
    error InvalidHashlock();
    error InvalidTimelock();
    error LockAlreadyExists();
    error LockNotActive();
    error NotRecipient();
    error NotSender();
    error InvalidPreimage();
    error TimelockExpired();
    error TimelockNotReached();
    error NativeTransferFailed();
    error TokenTransferFailed();
    error FeeOnTransferNotSupported();
    error Reentrancy();

    /// @notice Bloquea ETH nativo bajo un compromiso SHA-256 y un timelock finito.
    function lockNative(
        address recipient,
        bytes32 hashlock,
        uint64 timelock,
        bytes32 salt
    ) external payable returns (bytes32 lockId);

    /// @notice Bloquea tokens ERC-20 (requiere approve previo; rechaza tokens fee-on-transfer).
    function lockERC20(
        address recipient,
        address token,
        uint256 amount,
        bytes32 hashlock,
        uint64 timelock,
        bytes32 salt
    ) external returns (bytes32 lockId);

    /// @notice Libera el 100% de los fondos al recipient al presentar el preimage correcto antes del timelock.
    function claim(bytes32 lockId, bytes32 preimage) external;

    /// @notice Devuelve el 100% de los fondos al sender al cumplirse block.timestamp >= timelock.
    function refund(bytes32 lockId) external;

    /// @notice Consulta de solo lectura de un bloqueo por su lockId.
    function getLock(bytes32 lockId) external view returns (Lock memory);

    /// @notice Calcula de forma determinista el lockId para un conjunto de parámetros en esta cadena y contrato.
    function computeLockId(
        address sender,
        address recipient,
        address token,
        uint256 amount,
        bytes32 hashlock,
        uint64 timelock,
        bytes32 salt
    ) external view returns (bytes32);
}
