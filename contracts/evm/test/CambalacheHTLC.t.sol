// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

import {TestBase, Vm} from "./TestBase.sol";
import {ICambalacheHTLC} from "../contracts/ICambalacheHTLC.sol";
import {CambalacheHTLC} from "../contracts/CambalacheHTLC.sol";
import {MockERC20} from "../contracts/MockERC20.sol";
import {MockFeeOnTransferERC20} from "../contracts/MockFeeOnTransferERC20.sol";

/// @notice Token ERC-20 estilo USDT que NO retorna bool en transfer / transferFrom.
contract MockNonBoolERC20 {
    mapping(address => uint256) public balanceOf;
    mapping(address => mapping(address => uint256)) public allowance;

    function mint(address to, uint256 amount) external {
        balanceOf[to] += amount;
    }

    function approve(address spender, uint256 amount) external {
        allowance[msg.sender][spender] = amount;
    }

    function transfer(address to, uint256 amount) external {
        require(balanceOf[msg.sender] >= amount, "balance");
        balanceOf[msg.sender] -= amount;
        balanceOf[to] += amount;
    }

    function transferFrom(address from, address to, uint256 amount) external {
        require(allowance[from][msg.sender] >= amount, "allowance");
        require(balanceOf[from] >= amount, "balance");
        allowance[from][msg.sender] -= amount;
        balanceOf[from] -= amount;
        balanceOf[to] += amount;
    }
}

/// @notice Atacante malicioso que intenta reentrar en claim() o refund() al recibir ETH.
contract ReentrantAttacker {
    CambalacheHTLC public immutable htlc;
    bytes32 public targetLockId;
    bytes32 public targetPreimage;
    bool public attackClaim;
    bool public propagateRevert;
    uint256 public reenterAttempts;
    bytes4 public lastErrorSelector;

    constructor(CambalacheHTLC htlc_) {
        htlc = htlc_;
    }

    function configureClaimAttack(bytes32 lockId, bytes32 preimage, bool propagate) external {
        targetLockId = lockId;
        targetPreimage = preimage;
        attackClaim = true;
        propagateRevert = propagate;
        reenterAttempts = 0;
        lastErrorSelector = bytes4(0);
    }

    function configureRefundAttack(bytes32 lockId, bool propagate) external {
        targetLockId = lockId;
        attackClaim = false;
        propagateRevert = propagate;
        reenterAttempts = 0;
        lastErrorSelector = bytes4(0);
    }

    function lockFromOwnBalance(
        address recipient,
        uint256 amount,
        bytes32 hashlock,
        uint64 timelock,
        bytes32 salt
    ) external returns (bytes32) {
        return htlc.lockNative{value: amount}(recipient, hashlock, timelock, salt);
    }

    function executeClaim(bytes32 lockId, bytes32 preimage) external {
        htlc.claim(lockId, preimage);
    }

    function executeRefund(bytes32 lockId) external {
        htlc.refund(lockId);
    }

    receive() external payable {
        if (reenterAttempts < 1) {
            reenterAttempts++;
            if (attackClaim) {
                try htlc.claim(targetLockId, targetPreimage) {
                    revert("reentrancy unexpectedly succeeded");
                } catch (bytes memory reason) {
                    if (reason.length >= 4) {
                        lastErrorSelector = bytes4(reason);
                    }
                    if (propagateRevert) {
                        revert("propagated reentrancy failure");
                    }
                }
            } else {
                try htlc.refund(targetLockId) {
                    revert("reentrancy unexpectedly succeeded");
                } catch (bytes memory reason) {
                    if (reason.length >= 4) {
                        lastErrorSelector = bytes4(reason);
                    }
                    if (propagateRevert) {
                        revert("propagated reentrancy failure");
                    }
                }
            }
        }
    }
}

contract CambalacheHTLCTest is TestBase {
    CambalacheHTLC internal htlc;
    MockERC20 internal usdc;
    MockFeeOnTransferERC20 internal feeToken;
    MockNonBoolERC20 internal usdtLike;

    address internal constant ALICE = address(0xA11CE);
    address internal constant BOB = address(0xB0B);
    address internal constant CHARLIE = address(0xC0C0A);

    uint64 internal constant BASE_TIME = 1_750_000_000;
    uint64 internal constant TIMELOCK_DELTA = 300;
    uint64 internal constant GUARANTEE_EXTRA = 120;

    bytes32 internal constant PREIMAGE_A = keccak256("cambalache-test-preimage-a");
    bytes32 internal constant PREIMAGE_B = keccak256("cambalache-test-preimage-b");
    bytes32 internal constant SALT_1 = keccak256("salt-1");
    bytes32 internal constant SALT_2 = keccak256("salt-2");

    function setUp() public {
        vm.warp(BASE_TIME);
        htlc = new CambalacheHTLC();
        usdc = new MockERC20("TestUSDC", "tUSDC", 6);
        feeToken = new MockFeeOnTransferERC20(100); // 1% comisión
        usdtLike = new MockNonBoolERC20();

        vm.deal(ALICE, 100 ether);
        vm.deal(BOB, 100 ether);
        vm.deal(CHARLIE, 100 ether);

        usdc.mint(ALICE, 1_000_000e6);
        usdc.mint(BOB, 1_000_000e6);
        feeToken.mint(ALICE, 1_000 ether);
        usdtLike.mint(ALICE, 1_000_000e6);
    }

    // -------------------------------------------------------------------------
    // 1. Flujos básicos: ETH nativo y ERC-20 (incluyendo USDT sin retorno bool)
    // -------------------------------------------------------------------------

    function test_LockNativeAndClaim() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;
        uint256 amount = 1.5 ether;

        bytes32 expectedId =
            htlc.computeLockId(ALICE, BOB, address(0), amount, hashlock, timelock, SALT_1);

        vm.prank(ALICE);
        vm.expectEmit(true, true, true, true, address(htlc));
        emit ICambalacheHTLC.Locked(expectedId, ALICE, BOB, address(0), amount, hashlock, timelock);
        bytes32 lockId = htlc.lockNative{value: amount}(BOB, hashlock, timelock, SALT_1);

        assertEq(lockId, expectedId, "lockId debe ser determinista");
        assertEq(address(htlc).balance, amount, "contrato debe retener ETH");

        ICambalacheHTLC.Lock memory lock = htlc.getLock(lockId);
        assertEq(lock.sender, ALICE);
        assertEq(lock.recipient, BOB);
        assertEq(lock.token, address(0));
        assertEq(lock.amount, amount);
        assertEq(lock.hashlock, hashlock);
        assertEq(uint256(lock.timelock), uint256(timelock));
        assertEq(uint256(lock.status), uint256(ICambalacheHTLC.LockStatus.LOCKED));

        uint256 bobBefore = BOB.balance;
        vm.prank(BOB);
        vm.expectEmit(true, false, false, true, address(htlc));
        emit ICambalacheHTLC.Claimed(lockId, PREIMAGE_A);
        htlc.claim(lockId, PREIMAGE_A);

        assertEq(BOB.balance, bobBefore + amount, "BOB debe recibir el 100% del ETH");
        assertEq(address(htlc).balance, 0, "contrato debe quedar en 0");
        assertEq(
            uint256(htlc.getLock(lockId).status), uint256(ICambalacheHTLC.LockStatus.CLAIMED)
        );
    }

    function test_LockERC20AndClaim() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;
        uint256 amount = 250e6;

        vm.startPrank(ALICE);
        usdc.approve(address(htlc), amount);
        bytes32 lockId = htlc.lockERC20(BOB, address(usdc), amount, hashlock, timelock, SALT_1);
        vm.stopPrank();

        assertEq(usdc.balanceOf(address(htlc)), amount, "contrato debe custodiar tUSDC");
        ICambalacheHTLC.Lock memory lock = htlc.getLock(lockId);
        assertEq(lock.token, address(usdc));
        assertEq(uint256(lock.status), uint256(ICambalacheHTLC.LockStatus.LOCKED));

        uint256 bobBefore = usdc.balanceOf(BOB);
        vm.prank(BOB);
        htlc.claim(lockId, PREIMAGE_A);

        assertEq(usdc.balanceOf(BOB), bobBefore + amount, "BOB debe recibir el 100% de tUSDC");
        assertEq(usdc.balanceOf(address(htlc)), 0);
        assertEq(
            uint256(htlc.getLock(lockId).status), uint256(ICambalacheHTLC.LockStatus.CLAIMED)
        );
    }

    function test_LockERC20NonStandardNoBoolReturn() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;
        uint256 amount = 500e6;

        // Claim con token sin retorno bool
        vm.startPrank(ALICE);
        usdtLike.approve(address(htlc), amount * 2);
        bytes32 lockClaim =
            htlc.lockERC20(BOB, address(usdtLike), amount, hashlock, timelock, SALT_1);
        bytes32 lockRefund =
            htlc.lockERC20(BOB, address(usdtLike), amount, hashlock, timelock, SALT_2);
        vm.stopPrank();

        vm.prank(BOB);
        htlc.claim(lockClaim, PREIMAGE_A);
        assertEq(usdtLike.balanceOf(BOB), amount);

        // Refund con token sin retorno bool
        vm.warp(timelock);
        uint256 aliceBefore = usdtLike.balanceOf(ALICE);
        vm.prank(ALICE);
        htlc.refund(lockRefund);
        assertEq(usdtLike.balanceOf(ALICE), aliceBefore + amount);
    }

    // -------------------------------------------------------------------------
    // 2. Tres modalidades de trueque (CONT-HTLC-002)
    // -------------------------------------------------------------------------

    function test_ModeIntercambio_AtomicTwoWaySwap() public {
        bytes32 hashA = sha256(abi.encodePacked(PREIMAGE_A));
        bytes32 hashB = sha256(abi.encodePacked(PREIMAGE_B));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        // Parte A bloquea ETH para Parte B
        vm.prank(ALICE);
        bytes32 lockA = htlc.lockNative{value: 2 ether}(BOB, hashA, timelock, SALT_1);

        // Parte B bloquea tUSDC para Parte A
        vm.startPrank(BOB);
        usdc.approve(address(htlc), 4_000e6);
        bytes32 lockB = htlc.lockERC20(ALICE, address(usdc), 4_000e6, hashB, timelock, SALT_2);
        vm.stopPrank();

        uint256 aliceUsdcBefore = usdc.balanceOf(ALICE);
        uint256 bobEthBefore = BOB.balance;

        // Liberación simultánea de preimages por AHB tras Verificador aprobado
        vm.prank(BOB);
        htlc.claim(lockA, PREIMAGE_A);

        vm.prank(ALICE);
        htlc.claim(lockB, PREIMAGE_B);

        assertEq(BOB.balance, bobEthBefore + 2 ether);
        assertEq(usdc.balanceOf(ALICE), aliceUsdcBefore + 4_000e6);
        assertEq(address(htlc).balance, 0);
        assertEq(usdc.balanceOf(address(htlc)), 0);
    }

    function test_ModePagoConGarantia_ApproveAndRejectPaths() public {
        bytes32 hashA = sha256(abi.encodePacked(PREIMAGE_A));
        bytes32 hashB = sha256(abi.encodePacked(PREIMAGE_B));
        uint64 timelockA = BASE_TIME + TIMELOCK_DELTA;
        uint64 timelockB = timelockA + GUARANTEE_EXTRA;

        // Camino aprobado: Comprador A bloquea pago -> B; Vendedor B bloquea garantía -> B (recipient == sender)
        vm.prank(ALICE);
        bytes32 lockPay = htlc.lockNative{value: 1 ether}(BOB, hashA, timelockA, SALT_1);

        vm.startPrank(BOB);
        usdc.approve(address(htlc), 200e6);
        bytes32 lockGuarantee =
            htlc.lockERC20(BOB, address(usdc), 200e6, hashB, timelockB, SALT_1);
        vm.stopPrank();

        uint256 bobEthBefore = BOB.balance;
        uint256 bobUsdcBefore = usdc.balanceOf(BOB);

        vm.startPrank(BOB);
        htlc.claim(lockPay, PREIMAGE_A);
        htlc.claim(lockGuarantee, PREIMAGE_B);
        vm.stopPrank();

        assertEq(BOB.balance, bobEthBefore + 1 ether);
        assertEq(usdc.balanceOf(BOB), bobUsdcBefore + 200e6);

        // Camino rechazado / vencimiento: A recupera en T_A; garantía de B queda retenida hasta T_B
        vm.prank(ALICE);
        bytes32 lockPay2 = htlc.lockNative{value: 1 ether}(BOB, hashA, timelockA, SALT_2);

        vm.startPrank(BOB);
        usdc.approve(address(htlc), 200e6);
        bytes32 lockGuarantee2 =
            htlc.lockERC20(BOB, address(usdc), 200e6, hashB, timelockB, SALT_2);
        vm.stopPrank();

        vm.warp(timelockA);
        uint256 aliceEthBefore = ALICE.balance;
        vm.prank(ALICE);
        htlc.refund(lockPay2);
        assertEq(ALICE.balance, aliceEthBefore + 1 ether);

        // Garantía de B aún no vencida en T_A
        vm.prank(BOB);
        vm.expectRevert(ICambalacheHTLC.TimelockNotReached.selector);
        htlc.refund(lockGuarantee2);

        // Al llegar a T_B, B recupera el 100% (CAMB-PRIN-003)
        vm.warp(timelockB);
        uint256 bobUsdcBeforeRefund = usdc.balanceOf(BOB);
        vm.prank(BOB);
        htlc.refund(lockGuarantee2);
        assertEq(usdc.balanceOf(BOB), bobUsdcBeforeRefund + 200e6);
    }

    function test_ModeGarantiaMutua_BothSelfRecipient() public {
        bytes32 hashA = sha256(abi.encodePacked(PREIMAGE_A));
        bytes32 hashB = sha256(abi.encodePacked(PREIMAGE_B));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        // Ambas partes bloquean garantía con recipient == sender
        vm.prank(ALICE);
        bytes32 lockA = htlc.lockNative{value: 0.5 ether}(ALICE, hashA, timelock, SALT_1);

        vm.prank(BOB);
        bytes32 lockB = htlc.lockNative{value: 0.5 ether}(BOB, hashB, timelock, SALT_2);

        uint256 aliceBefore = ALICE.balance;
        uint256 bobBefore = BOB.balance;

        // Tras veredicto aprobado, cada parte desbloquea de inmediato su propia garantía
        vm.prank(ALICE);
        htlc.claim(lockA, PREIMAGE_A);

        vm.prank(BOB);
        htlc.claim(lockB, PREIMAGE_B);

        assertEq(ALICE.balance, aliceBefore + 0.5 ether);
        assertEq(BOB.balance, bobBefore + 0.5 ether);
        assertEq(address(htlc).balance, 0);
    }

    // -------------------------------------------------------------------------
    // 3. Validaciones de entrada y rechazo de tokens fee-on-transfer
    // -------------------------------------------------------------------------

    function test_RejectFeeOnTransferToken() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;
        uint256 amount = 100 ether;

        bytes32 expectedId = htlc.computeLockId(
            ALICE, BOB, address(feeToken), amount, hashlock, timelock, SALT_1
        );

        vm.startPrank(ALICE);
        feeToken.approve(address(htlc), amount);
        vm.expectRevert(ICambalacheHTLC.FeeOnTransferNotSupported.selector);
        htlc.lockERC20(BOB, address(feeToken), amount, hashlock, timelock, SALT_1);
        vm.stopPrank();

        assertEq(uint256(htlc.getLock(expectedId).status), uint256(ICambalacheHTLC.LockStatus.NONE));
        assertEq(feeToken.balanceOf(address(htlc)), 0);
    }

    function test_RejectInvalidLockParams() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        vm.startPrank(ALICE);

        // recipient == address(0)
        vm.expectRevert(ICambalacheHTLC.InvalidRecipient.selector);
        htlc.lockNative{value: 1 ether}(address(0), hashlock, timelock, SALT_1);

        // amount == 0 (native)
        vm.expectRevert(ICambalacheHTLC.InvalidAmount.selector);
        htlc.lockNative{value: 0}(BOB, hashlock, timelock, SALT_1);

        // amount == 0 (ERC-20)
        vm.expectRevert(ICambalacheHTLC.InvalidAmount.selector);
        htlc.lockERC20(BOB, address(usdc), 0, hashlock, timelock, SALT_1);

        // token == address(0) en lockERC20
        vm.expectRevert(ICambalacheHTLC.InvalidToken.selector);
        htlc.lockERC20(BOB, address(0), 100e6, hashlock, timelock, SALT_1);

        // token sin código (EOA) en lockERC20
        vm.expectRevert(ICambalacheHTLC.TokenTransferFailed.selector);
        htlc.lockERC20(BOB, CHARLIE, 100e6, hashlock, timelock, SALT_1);

        // hashlock == bytes32(0)
        vm.expectRevert(ICambalacheHTLC.InvalidHashlock.selector);
        htlc.lockNative{value: 1 ether}(BOB, bytes32(0), timelock, SALT_1);

        // timelock == block.timestamp
        vm.expectRevert(ICambalacheHTLC.InvalidTimelock.selector);
        htlc.lockNative{value: 1 ether}(BOB, hashlock, BASE_TIME, SALT_1);

        // timelock < block.timestamp
        vm.expectRevert(ICambalacheHTLC.InvalidTimelock.selector);
        htlc.lockNative{value: 1 ether}(BOB, hashlock, BASE_TIME - 1, SALT_1);

        // lockId duplicado
        htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_1);
        vm.expectRevert(ICambalacheHTLC.LockAlreadyExists.selector);
        htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_1);

        vm.stopPrank();
    }

    function test_DifferentSaltProducesDistinctLockIds() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        vm.startPrank(ALICE);
        bytes32 id1 = htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_1);
        bytes32 id2 = htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_2);
        vm.stopPrank();

        assertNe(id1, id2, "distinto salt debe producir distinto lockId");
        assertEq(address(htlc).balance, 2 ether);
    }

    // -------------------------------------------------------------------------
    // 4. Seguridad de claim y refund
    // -------------------------------------------------------------------------

    function test_RejectClaimWrongPreimage() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        vm.prank(ALICE);
        bytes32 lockId = htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_1);

        vm.prank(BOB);
        vm.expectRevert(ICambalacheHTLC.InvalidPreimage.selector);
        htlc.claim(lockId, PREIMAGE_B);

        assertEq(uint256(htlc.getLock(lockId).status), uint256(ICambalacheHTLC.LockStatus.LOCKED));
    }

    function test_RejectClaimByThirdPartyOrSender() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        vm.prank(ALICE);
        bytes32 lockId = htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_1);

        // Tercero externo
        vm.prank(CHARLIE);
        vm.expectRevert(ICambalacheHTLC.NotRecipient.selector);
        htlc.claim(lockId, PREIMAGE_A);

        // Remitente cuando sender != recipient
        vm.prank(ALICE);
        vm.expectRevert(ICambalacheHTLC.NotRecipient.selector);
        htlc.claim(lockId, PREIMAGE_A);
    }

    function test_RejectClaimAtOrAfterTimelock() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        vm.prank(ALICE);
        bytes32 lockId = htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_1);

        // Exactamente en timelock: claim prohibido (límite estricto <)
        vm.warp(timelock);
        vm.prank(BOB);
        vm.expectRevert(ICambalacheHTLC.TimelockExpired.selector);
        htlc.claim(lockId, PREIMAGE_A);

        // Después de timelock
        vm.warp(timelock + 10);
        vm.prank(BOB);
        vm.expectRevert(ICambalacheHTLC.TimelockExpired.selector);
        htlc.claim(lockId, PREIMAGE_A);
    }

    function test_RefundAtExactTimelockAndRejectEarlyOrUnauthorized() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        vm.prank(ALICE);
        bytes32 lockId = htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_1);

        // 1 segundo antes del timelock: debe revertir
        vm.warp(timelock - 1);
        vm.prank(ALICE);
        vm.expectRevert(ICambalacheHTLC.TimelockNotReached.selector);
        htlc.refund(lockId);

        // En el timelock, un tercero o recipient no puede reembolsar
        vm.warp(timelock);
        vm.prank(BOB);
        vm.expectRevert(ICambalacheHTLC.NotSender.selector);
        htlc.refund(lockId);

        vm.prank(CHARLIE);
        vm.expectRevert(ICambalacheHTLC.NotSender.selector);
        htlc.refund(lockId);

        // Remitente reembolsa exactamente en block.timestamp == timelock
        uint256 aliceBefore = ALICE.balance;
        vm.prank(ALICE);
        vm.expectEmit(true, false, false, true, address(htlc));
        emit ICambalacheHTLC.Refunded(lockId);
        htlc.refund(lockId);

        assertEq(ALICE.balance, aliceBefore + 1 ether);
        assertEq(
            uint256(htlc.getLock(lockId).status), uint256(ICambalacheHTLC.LockStatus.REFUNDED)
        );

        // Doble refund prohibido
        vm.prank(ALICE);
        vm.expectRevert(ICambalacheHTLC.LockNotActive.selector);
        htlc.refund(lockId);
    }

    function test_RejectDoubleClaimAndRefundAfterClaim() public {
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        vm.prank(ALICE);
        bytes32 lockId = htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_1);

        vm.prank(BOB);
        htlc.claim(lockId, PREIMAGE_A);

        vm.prank(BOB);
        vm.expectRevert(ICambalacheHTLC.LockNotActive.selector);
        htlc.claim(lockId, PREIMAGE_A);

        vm.warp(timelock + 1);
        vm.prank(ALICE);
        vm.expectRevert(ICambalacheHTLC.LockNotActive.selector);
        htlc.refund(lockId);
    }

    // -------------------------------------------------------------------------
    // 5. Protección contra reentrancy y envíos directos de ETH
    // -------------------------------------------------------------------------

    function test_ReentrancyProtectionOnClaim() public {
        ReentrantAttacker attacker = new ReentrantAttacker(htlc);
        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        // Fondo extra de un usuario honesto para comprobar que no puede ser drenado
        vm.prank(ALICE);
        htlc.lockNative{value: 5 ether}(BOB, hashlock, timelock, SALT_2);

        // Bloqueo dirigido al contrato atacante
        vm.prank(ALICE);
        bytes32 lockId = htlc.lockNative{value: 1 ether}(address(attacker), hashlock, timelock, SALT_1);

        // Caso A: el atacante intenta reentrar y absorbe el fallo interno -> ReentrancyGuard lo bloquea
        attacker.configureClaimAttack(lockId, PREIMAGE_A, false);
        attacker.executeClaim(lockId, PREIMAGE_A);

        assertEq(attacker.reenterAttempts(), 1, "debe haber intentado reentrar");
        assertEq(
            bytes32(attacker.lastErrorSelector()),
            bytes32(ICambalacheHTLC.Reentrancy.selector),
            "el reingreso debe revertir con Reentrancy()"
        );
        assertEq(address(attacker).balance, 1 ether, "atacante solo recibe su monto exacto");
        assertEq(address(htlc).balance, 5 ether, "fondos de otros bloqueos permanecen intactos");

        // Caso B: si el receptor revierte en receive(), el claim revierte de forma atómica con NativeTransferFailed
        vm.prank(ALICE);
        bytes32 lockId2 = htlc.lockNative{value: 1 ether}(address(attacker), hashlock, timelock, keccak256("salt-prop"));
        attacker.configureClaimAttack(lockId2, PREIMAGE_A, true);
        vm.expectRevert(ICambalacheHTLC.NativeTransferFailed.selector);
        attacker.executeClaim(lockId2, PREIMAGE_A);
        assertEq(uint256(htlc.getLock(lockId2).status), uint256(ICambalacheHTLC.LockStatus.LOCKED));
    }

    function test_ReentrancyProtectionOnRefund() public {
        ReentrantAttacker attacker = new ReentrantAttacker(htlc);
        vm.deal(address(attacker), 1 ether);

        bytes32 hashlock = sha256(abi.encodePacked(PREIMAGE_A));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        // Fondo de otro usuario honesto
        vm.prank(ALICE);
        htlc.lockNative{value: 5 ether}(BOB, hashlock, timelock, SALT_2);

        // Atacante bloquea 1 ETH de su propio saldo como sender (saldo pasa a 0)
        bytes32 lockId =
            attacker.lockFromOwnBalance(BOB, 1 ether, hashlock, timelock, SALT_1);
        assertEq(address(attacker).balance, 0);

        vm.warp(timelock);
        attacker.configureRefundAttack(lockId, false);
        attacker.executeRefund(lockId);

        assertEq(attacker.reenterAttempts(), 1, "debe haber intentado reentrar en refund");
        assertEq(
            bytes32(attacker.lastErrorSelector()),
            bytes32(ICambalacheHTLC.Reentrancy.selector),
            "el reingreso en refund debe revertir con Reentrancy()"
        );
        assertEq(address(attacker).balance, 1 ether, "atacante recupera solo 1 ETH");
        assertEq(address(htlc).balance, 5 ether, "fondos de terceros intactos");
    }

    function test_RejectDirectEthTransferAndUnknownSelector() public {
        // Sin receive(): envío directo debe fallar
        vm.prank(ALICE);
        (bool okDirect,) = address(htlc).call{value: 1 ether}("");
        assertFalse(okDirect, "envio directo de ETH debe revertir (sin receive)");

        // Sin fallback(): llamada a selector inexistente debe fallar
        vm.prank(ALICE);
        (bool okFallback,) =
            address(htlc).call{value: 1 ether}(abi.encodeWithSignature("unknownFunction()"));
        assertFalse(okFallback, "llamada a selector desconocido debe revertir (sin fallback)");

        assertEq(address(htlc).balance, 0);
    }

    // -------------------------------------------------------------------------
    // 6. Auditoría de privacidad en eventos (CAMB-PRIN-004, CONT-HTLC-004)
    // -------------------------------------------------------------------------

    function test_AuditEventsStrictPrivacyNoBusinessMetadata() public {
        bytes32 hashA = sha256(abi.encodePacked(PREIMAGE_A));
        bytes32 hashB = sha256(abi.encodePacked(PREIMAGE_B));
        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;

        bytes32 lockedSig =
            keccak256("Locked(bytes32,address,address,address,uint256,bytes32,uint64)");
        bytes32 claimedSig = keccak256("Claimed(bytes32,bytes32)");
        bytes32 refundedSig = keccak256("Refunded(bytes32)");

        vm.recordLogs();

        vm.prank(ALICE);
        bytes32 lockA = htlc.lockNative{value: 1 ether}(BOB, hashA, timelock, SALT_1);

        vm.prank(BOB);
        htlc.claim(lockA, PREIMAGE_A);

        vm.prank(ALICE);
        bytes32 lockB = htlc.lockNative{value: 1 ether}(BOB, hashB, timelock, SALT_2);

        vm.warp(timelock);
        vm.prank(ALICE);
        htlc.refund(lockB);

        Vm.Log[] memory logs = vm.getRecordedLogs();
        assertEq(logs.length, 4, "solo deben emitirse 4 eventos exactos");

        // Evento 0: Locked
        assertEq(logs[0].emitter, address(htlc));
        assertEq(logs[0].topics.length, 4, "Locked debe tener exactamente 4 topics");
        assertEq(logs[0].topics[0], lockedSig);
        assertEq(logs[0].topics[1], lockA);
        assertEq(logs[0].data.length, 128, "Locked data: solo (token, amount, hashlock, timelock)");

        // Evento 1: Claimed
        assertEq(logs[1].emitter, address(htlc));
        assertEq(logs[1].topics.length, 2, "Claimed debe tener exactamente 2 topics");
        assertEq(logs[1].topics[0], claimedSig);
        assertEq(logs[1].topics[1], lockA);
        assertEq(logs[1].data.length, 32, "Claimed data: solo (preimage)");

        // Evento 2: Locked (segundo bloqueo)
        assertEq(logs[2].topics[0], lockedSig);
        assertEq(logs[2].data.length, 128);

        // Evento 3: Refunded
        assertEq(logs[3].emitter, address(htlc));
        assertEq(logs[3].topics.length, 2, "Refunded debe tener exactamente 2 topics");
        assertEq(logs[3].topics[0], refundedSig);
        assertEq(logs[3].topics[1], lockB);
        assertEq(logs[3].data.length, 0, "Refunded data debe ser vacio (0 bytes)");
    }

    // -------------------------------------------------------------------------
    // 7. Pruebas Fuzz de preimages, montos, timelocks y salts (CONT-ADAPT-002)
    // -------------------------------------------------------------------------

    function testFuzz_LockNativeAndClaim(
        bytes32 preimage,
        uint96 rawAmount,
        uint32 rawDuration,
        bytes32 salt
    ) public {
        uint256 amount = bound(uint256(rawAmount), 1, 50 ether);
        uint64 duration = uint64(bound(uint256(rawDuration), 1, 365 days));
        bytes32 hashlock = sha256(abi.encodePacked(preimage));
        vm.assume(hashlock != bytes32(0));

        uint64 timelock = uint64(block.timestamp) + duration;
        vm.deal(ALICE, amount);

        uint256 bobBefore = BOB.balance;
        vm.prank(ALICE);
        bytes32 lockId = htlc.lockNative{value: amount}(BOB, hashlock, timelock, salt);

        assertEq(address(htlc).balance, amount);

        vm.prank(BOB);
        htlc.claim(lockId, preimage);

        assertEq(BOB.balance, bobBefore + amount);
        assertEq(address(htlc).balance, 0);
        assertEq(
            uint256(htlc.getLock(lockId).status), uint256(ICambalacheHTLC.LockStatus.CLAIMED)
        );
    }

    function testFuzz_LockERC20AndRefund(
        bytes32 preimage,
        uint96 rawAmount,
        uint32 rawDuration,
        uint32 rawExtraWait,
        bytes32 salt
    ) public {
        uint256 amount = bound(uint256(rawAmount), 1, 500_000e6);
        uint64 duration = uint64(bound(uint256(rawDuration), 1, 365 days));
        uint64 extraWait = uint64(bound(uint256(rawExtraWait), 0, 30 days));
        bytes32 hashlock = sha256(abi.encodePacked(preimage));
        vm.assume(hashlock != bytes32(0));

        uint64 timelock = uint64(block.timestamp) + duration;
        uint256 aliceBefore = usdc.balanceOf(ALICE);

        vm.startPrank(ALICE);
        usdc.approve(address(htlc), amount);
        bytes32 lockId = htlc.lockERC20(BOB, address(usdc), amount, hashlock, timelock, salt);
        vm.stopPrank();

        assertEq(usdc.balanceOf(address(htlc)), amount);

        vm.warp(uint256(timelock) + uint256(extraWait));
        vm.prank(ALICE);
        htlc.refund(lockId);

        assertEq(usdc.balanceOf(ALICE), aliceBefore);
        assertEq(usdc.balanceOf(address(htlc)), 0);
        assertEq(
            uint256(htlc.getLock(lockId).status), uint256(ICambalacheHTLC.LockStatus.REFUNDED)
        );
    }

    function testFuzz_WrongPreimageAlwaysReverts(bytes32 preimage, bytes32 wrongPreimage) public {
        vm.assume(preimage != wrongPreimage);
        bytes32 hashlock = sha256(abi.encodePacked(preimage));
        vm.assume(hashlock != bytes32(0));
        vm.assume(sha256(abi.encodePacked(wrongPreimage)) != hashlock);

        uint64 timelock = BASE_TIME + TIMELOCK_DELTA;
        vm.prank(ALICE);
        bytes32 lockId = htlc.lockNative{value: 1 ether}(BOB, hashlock, timelock, SALT_1);

        vm.prank(BOB);
        vm.expectRevert(ICambalacheHTLC.InvalidPreimage.selector);
        htlc.claim(lockId, wrongPreimage);
    }
}
