// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {TestBase} from "./TestBase.sol";
import {ICambalacheHTLC} from "../contracts/ICambalacheHTLC.sol";
import {CambalacheHTLC} from "../contracts/CambalacheHTLC.sol";
import {MockERC20} from "../contracts/MockERC20.sol";

/// @notice Handler con estado para pruebas de invariante de conservación total de fondos (CONT-ADAPT-002).
contract HTLCHandler is TestBase {
    CambalacheHTLC public immutable htlc;
    MockERC20 public immutable token;

    address[4] internal actors;
    bytes32[] public lockIds;
    mapping(bytes32 => bytes32) public preimages;
    mapping(bytes32 => bool) public isNative;
    mapping(bytes32 => ICambalacheHTLC.LockStatus) public expectedStatus;

    uint256 public ghostNativeLocked;
    uint256 public ghostTokenLocked;
    uint256 public saltNonce;

    constructor(CambalacheHTLC htlc_, MockERC20 token_) {
        htlc = htlc_;
        token = token_;
        actors[0] = address(0x1001);
        actors[1] = address(0x1002);
        actors[2] = address(0x1003);
        actors[3] = address(0x1004);

        for (uint256 i = 0; i < actors.length; i++) {
            vm.deal(actors[i], 1_000 ether);
            token.mint(actors[i], 10_000_000e6);
        }
    }

    function lockIdsCount() external view returns (uint256) {
        return lockIds.length;
    }

    function lockNative(
        uint8 senderIdx,
        uint8 recipientIdx,
        uint96 rawAmount,
        bytes32 preimage,
        uint32 rawDuration
    ) external {
        address sender = actors[senderIdx % actors.length];
        address recipient = actors[recipientIdx % actors.length];
        uint256 amount = bound(uint256(rawAmount), 1, 5 ether);
        uint64 duration = uint64(bound(uint256(rawDuration), 10, 7 days));

        bytes32 hashlock = sha256(abi.encodePacked(preimage));
        if (hashlock == bytes32(0)) return;
        if (sender.balance < amount) return;

        uint64 timelock = uint64(block.timestamp) + duration;
        bytes32 salt = keccak256(abi.encodePacked("inv-native", saltNonce++));

        vm.prank(sender);
        bytes32 lockId = htlc.lockNative{value: amount}(recipient, hashlock, timelock, salt);

        lockIds.push(lockId);
        preimages[lockId] = preimage;
        isNative[lockId] = true;
        expectedStatus[lockId] = ICambalacheHTLC.LockStatus.LOCKED;
        ghostNativeLocked += amount;
    }

    function lockERC20(
        uint8 senderIdx,
        uint8 recipientIdx,
        uint96 rawAmount,
        bytes32 preimage,
        uint32 rawDuration
    ) external {
        address sender = actors[senderIdx % actors.length];
        address recipient = actors[recipientIdx % actors.length];
        uint256 amount = bound(uint256(rawAmount), 1, 100_000e6);
        uint64 duration = uint64(bound(uint256(rawDuration), 10, 7 days));

        bytes32 hashlock = sha256(abi.encodePacked(preimage));
        if (hashlock == bytes32(0)) return;
        if (token.balanceOf(sender) < amount) return;

        uint64 timelock = uint64(block.timestamp) + duration;
        bytes32 salt = keccak256(abi.encodePacked("inv-erc20", saltNonce++));

        vm.startPrank(sender);
        token.approve(address(htlc), amount);
        bytes32 lockId = htlc.lockERC20(recipient, address(token), amount, hashlock, timelock, salt);
        vm.stopPrank();

        lockIds.push(lockId);
        preimages[lockId] = preimage;
        isNative[lockId] = false;
        expectedStatus[lockId] = ICambalacheHTLC.LockStatus.LOCKED;
        ghostTokenLocked += amount;
    }

    function claim(uint256 lockIndexSeed) external {
        if (lockIds.length == 0) return;
        bytes32 lockId = lockIds[lockIndexSeed % lockIds.length];
        ICambalacheHTLC.Lock memory lock = htlc.getLock(lockId);
        if (lock.status != ICambalacheHTLC.LockStatus.LOCKED) return;
        if (block.timestamp >= uint256(lock.timelock)) return;

        vm.prank(lock.recipient);
        htlc.claim(lockId, preimages[lockId]);

        expectedStatus[lockId] = ICambalacheHTLC.LockStatus.CLAIMED;
        if (isNative[lockId]) {
            ghostNativeLocked -= lock.amount;
        } else {
            ghostTokenLocked -= lock.amount;
        }
    }

    function refund(uint256 lockIndexSeed) external {
        if (lockIds.length == 0) return;
        bytes32 lockId = lockIds[lockIndexSeed % lockIds.length];
        ICambalacheHTLC.Lock memory lock = htlc.getLock(lockId);
        if (lock.status != ICambalacheHTLC.LockStatus.LOCKED) return;
        if (block.timestamp < uint256(lock.timelock)) return;

        vm.prank(lock.sender);
        htlc.refund(lockId);

        expectedStatus[lockId] = ICambalacheHTLC.LockStatus.REFUNDED;
        if (isNative[lockId]) {
            ghostNativeLocked -= lock.amount;
        } else {
            ghostTokenLocked -= lock.amount;
        }
    }

    function warpTime(uint32 deltaSeed) external {
        uint256 delta = bound(uint256(deltaSeed), 1, 2 days);
        vm.warp(block.timestamp + delta);
    }
}

contract CambalacheHTLCInvariantTest is TestBase {
    CambalacheHTLC internal htlc;
    MockERC20 internal token;
    HTLCHandler internal handler;

    function setUp() public {
        vm.warp(1_750_000_000);
        htlc = new CambalacheHTLC();
        token = new MockERC20("TestUSDC", "tUSDC", 6);
        handler = new HTLCHandler(htlc, token);
        targetContract(address(handler));
    }

    /// @notice El balance nativo del contrato siempre coincide exactamente con la suma de bloqueos nativos LOCKED.
    function invariant_NativeBalanceConservation() public view {
        assertEq(
            address(htlc).balance,
            handler.ghostNativeLocked(),
            "invariante violada: balance ETH != suma de bloqueos nativos activos"
        );
    }

    /// @notice El balance ERC-20 del contrato siempre es >= (y en flujo limpio ==) la suma de bloqueos ERC-20 LOCKED.
    function invariant_ERC20BalanceConservation() public view {
        assertGe(
            token.balanceOf(address(htlc)),
            handler.ghostTokenLocked(),
            "invariante violada: balance ERC-20 < suma de bloqueos activos"
        );
        assertEq(
            token.balanceOf(address(htlc)),
            handler.ghostTokenLocked(),
            "invariante violada: balance ERC-20 != suma de bloqueos ERC-20 activos"
        );
    }

    /// @notice Todo bloqueo registrado mantiene coherencia exacta entre estado esperado y estado on-chain.
    function invariant_LockLifecycleIntegrity() public view {
        uint256 count = handler.lockIdsCount();
        uint256 recomputedNative = 0;
        uint256 recomputedToken = 0;

        for (uint256 i = 0; i < count; i++) {
            bytes32 lockId = handler.lockIds(i);
            ICambalacheHTLC.Lock memory lock = htlc.getLock(lockId);
            assertEq(
                uint256(lock.status),
                uint256(handler.expectedStatus(lockId)),
                "estado on-chain inconsistente con transicion"
            );

            if (lock.status == ICambalacheHTLC.LockStatus.LOCKED) {
                if (lock.token == address(0)) {
                    recomputedNative += lock.amount;
                } else {
                    recomputedToken += lock.amount;
                }
            }
        }

        assertEq(recomputedNative, handler.ghostNativeLocked(), "suma nativa recalculada diverge");
        assertEq(recomputedToken, handler.ghostTokenLocked(), "suma ERC-20 recalculada diverge");
    }
}
