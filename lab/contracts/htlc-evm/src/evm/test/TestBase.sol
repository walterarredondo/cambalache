// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

/// @notice Interfaz mínima de cheatcodes de Foundry (sin dependencias externas frágiles).
interface Vm {
    struct Log {
        bytes32[] topics;
        bytes data;
        address emitter;
    }

    function warp(uint256 newTimestamp) external;
    function prank(address msgSender) external;
    function startPrank(address msgSender) external;
    function stopPrank() external;
    function deal(address account, uint256 newBalance) external;
    function expectRevert() external;
    function expectRevert(bytes4 revertData) external;
    function expectRevert(bytes calldata revertData) external;
    function expectEmit(
        bool checkTopic1,
        bool checkTopic2,
        bool checkTopic3,
        bool checkData,
        address emitter
    ) external;
    function recordLogs() external;
    function getRecordedLogs() external returns (Log[] memory logs);
    function assume(bool condition) external pure;
}

/// @notice Base mínima de pruebas unitarias, fuzz e invariantes para Foundry.
abstract contract TestBase {
    Vm internal constant vm = Vm(address(uint160(uint256(keccak256("hevm cheat code")))));

    address[] private _targetedContracts;

    function targetContract(address newTargetedContract) internal {
        _targetedContracts.push(newTargetedContract);
    }

    function targetContracts() public view returns (address[] memory) {
        return _targetedContracts;
    }

    function assertTrue(bool condition, string memory err) internal pure {
        if (!condition) revert(err);
    }

    function assertTrue(bool condition) internal pure {
        if (!condition) revert("assertion failed: expected true");
    }

    function assertFalse(bool condition, string memory err) internal pure {
        if (condition) revert(err);
    }

    function assertEq(uint256 a, uint256 b, string memory err) internal pure {
        if (a != b) revert(err);
    }

    function assertEq(uint256 a, uint256 b) internal pure {
        if (a != b) revert("assertion failed: uint256 mismatch");
    }

    function assertEq(address a, address b, string memory err) internal pure {
        if (a != b) revert(err);
    }

    function assertEq(address a, address b) internal pure {
        if (a != b) revert("assertion failed: address mismatch");
    }

    function assertEq(bytes32 a, bytes32 b, string memory err) internal pure {
        if (a != b) revert(err);
    }

    function assertEq(bytes32 a, bytes32 b) internal pure {
        if (a != b) revert("assertion failed: bytes32 mismatch");
    }

    function assertNe(bytes32 a, bytes32 b, string memory err) internal pure {
        if (a == b) revert(err);
    }

    function assertGe(uint256 a, uint256 b, string memory err) internal pure {
        if (a < b) revert(err);
    }

    function bound(uint256 x, uint256 min, uint256 max) internal pure returns (uint256) {
        require(min <= max, "bound: min > max");
        if (x >= min && x <= max) return x;
        uint256 size = max - min + 1;
        return min + (x % size);
    }
}
