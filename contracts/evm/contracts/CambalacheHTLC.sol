// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {ICambalacheHTLC} from "./ICambalacheHTLC.sol";

interface IERC20Minimal {
    function balanceOf(address account) external view returns (uint256);
    function transfer(address to, uint256 value) external returns (bool);
    function transferFrom(address from, address to, uint256 value) external returns (bool);
}

/// @title CambalacheHTLC
/// @notice Contrato HTLC inmutable y sin custodia para ETH nativo y tokens ERC-20.
/// @dev Sin owner, sin admin, sin pause, sin upgradeability, sin receive() ni fallback() (CONT-HTLC-001).
///      Usa el precompilado SHA-256 (0x02) (CONT-HTLC-002), Checks-Effects-Interactions y ReentrancyGuard
///      (CONT-HTLC-003), y no almacena ni emite metadatos de negocio ni del Verificador (CONT-HTLC-004).
contract CambalacheHTLC is ICambalacheHTLC {
    uint256 private constant _NOT_ENTERED = 1;
    uint256 private constant _ENTERED = 2;

    uint256 private _reentrancyStatus = _NOT_ENTERED;
    mapping(bytes32 => Lock) private _locks;

    modifier nonReentrant() {
        if (_reentrancyStatus == _ENTERED) revert Reentrancy();
        _reentrancyStatus = _ENTERED;
        _;
        _reentrancyStatus = _NOT_ENTERED;
    }

    /// @inheritdoc ICambalacheHTLC
    function computeLockId(
        address sender,
        address recipient,
        address token,
        uint256 amount,
        bytes32 hashlock,
        uint64 timelock,
        bytes32 salt
    ) public view override returns (bytes32) {
        return sha256(
            abi.encode(
                block.chainid,
                address(this),
                sender,
                recipient,
                token,
                amount,
                hashlock,
                timelock,
                salt
            )
        );
    }

    /// @inheritdoc ICambalacheHTLC
    function lockNative(
        address recipient,
        bytes32 hashlock,
        uint64 timelock,
        bytes32 salt
    ) external payable override nonReentrant returns (bytes32 lockId) {
        uint256 amount = msg.value;
        _validateLockParams(recipient, amount, hashlock, timelock);

        lockId = computeLockId(msg.sender, recipient, address(0), amount, hashlock, timelock, salt);
        if (_locks[lockId].status != LockStatus.NONE) revert LockAlreadyExists();

        _locks[lockId] = Lock({
            sender: msg.sender,
            recipient: recipient,
            token: address(0),
            amount: amount,
            hashlock: hashlock,
            timelock: timelock,
            status: LockStatus.LOCKED
        });

        emit Locked(lockId, msg.sender, recipient, address(0), amount, hashlock, timelock);
    }

    /// @inheritdoc ICambalacheHTLC
    function lockERC20(
        address recipient,
        address token,
        uint256 amount,
        bytes32 hashlock,
        uint64 timelock,
        bytes32 salt
    ) external override nonReentrant returns (bytes32 lockId) {
        if (token == address(0)) revert InvalidToken();
        _validateLockParams(recipient, amount, hashlock, timelock);

        lockId = computeLockId(msg.sender, recipient, token, amount, hashlock, timelock, salt);
        if (_locks[lockId].status != LockStatus.NONE) revert LockAlreadyExists();

        uint256 balanceBefore = _balanceOf(token, address(this));
        _safeTransferFrom(token, msg.sender, address(this), amount);
        uint256 balanceAfter = _balanceOf(token, address(this));

        if (balanceAfter < balanceBefore || balanceAfter - balanceBefore != amount) {
            revert FeeOnTransferNotSupported();
        }

        _locks[lockId] = Lock({
            sender: msg.sender,
            recipient: recipient,
            token: token,
            amount: amount,
            hashlock: hashlock,
            timelock: timelock,
            status: LockStatus.LOCKED
        });

        emit Locked(lockId, msg.sender, recipient, token, amount, hashlock, timelock);
    }

    /// @inheritdoc ICambalacheHTLC
    function claim(bytes32 lockId, bytes32 preimage) external override nonReentrant {
        Lock storage lock = _locks[lockId];

        // Checks
        if (lock.status != LockStatus.LOCKED) revert LockNotActive();
        if (msg.sender != lock.recipient) revert NotRecipient();
        if (block.timestamp >= uint256(lock.timelock)) revert TimelockExpired();
        if (sha256(abi.encodePacked(preimage)) != lock.hashlock) revert InvalidPreimage();

        // Effects (antes de toda interacción externa — CONT-HTLC-003)
        lock.status = LockStatus.CLAIMED;
        address token = lock.token;
        address recipient = lock.recipient;
        uint256 amount = lock.amount;

        emit Claimed(lockId, preimage);

        // Interactions
        _payout(token, recipient, amount);
    }

    /// @inheritdoc ICambalacheHTLC
    function refund(bytes32 lockId) external override nonReentrant {
        Lock storage lock = _locks[lockId];

        // Checks
        if (lock.status != LockStatus.LOCKED) revert LockNotActive();
        if (msg.sender != lock.sender) revert NotSender();
        if (block.timestamp < uint256(lock.timelock)) revert TimelockNotReached();

        // Effects (antes de toda interacción externa — CONT-HTLC-003)
        lock.status = LockStatus.REFUNDED;
        address token = lock.token;
        address sender = lock.sender;
        uint256 amount = lock.amount;

        emit Refunded(lockId);

        // Interactions
        _payout(token, sender, amount);
    }

    /// @inheritdoc ICambalacheHTLC
    function getLock(bytes32 lockId) external view override returns (Lock memory) {
        return _locks[lockId];
    }

    function _validateLockParams(
        address recipient,
        uint256 amount,
        bytes32 hashlock,
        uint64 timelock
    ) private view {
        if (recipient == address(0)) revert InvalidRecipient();
        if (amount == 0) revert InvalidAmount();
        if (hashlock == bytes32(0)) revert InvalidHashlock();
        if (uint256(timelock) <= block.timestamp) revert InvalidTimelock();
    }

    function _payout(address token, address to, uint256 amount) private {
        if (token == address(0)) {
            (bool sent,) = to.call{value: amount}("");
            if (!sent) revert NativeTransferFailed();
        } else {
            _safeTransfer(token, to, amount);
        }
    }

    function _balanceOf(address token, address account) private view returns (uint256) {
        if (token.code.length == 0) revert TokenTransferFailed();
        (bool ok, bytes memory data) = token.staticcall(
            abi.encodeWithSelector(IERC20Minimal.balanceOf.selector, account)
        );
        if (!ok || data.length < 32) revert TokenTransferFailed();
        return abi.decode(data, (uint256));
    }

    /// @dev Compatible con tokens ERC-20 estándar y con tokens que no retornan bool (p. ej. USDT).
    function _safeTransferFrom(address token, address from, address to, uint256 value) private {
        if (token.code.length == 0) revert TokenTransferFailed();
        (bool ok, bytes memory data) = token.call(
            abi.encodeWithSelector(IERC20Minimal.transferFrom.selector, from, to, value)
        );
        if (!ok) revert TokenTransferFailed();
        if (data.length != 0) {
            if (data.length != 32 || !abi.decode(data, (bool))) revert TokenTransferFailed();
        }
    }

    /// @dev Compatible con tokens ERC-20 estándar y con tokens que no retornan bool (p. ej. USDT).
    function _safeTransfer(address token, address to, uint256 value) private {
        if (token.code.length == 0) revert TokenTransferFailed();
        (bool ok, bytes memory data) = token.call(
            abi.encodeWithSelector(IERC20Minimal.transfer.selector, to, value)
        );
        if (!ok) revert TokenTransferFailed();
        if (data.length != 0) {
            if (data.length != 32 || !abi.decode(data, (bool))) revert TokenTransferFailed();
        }
    }
}
