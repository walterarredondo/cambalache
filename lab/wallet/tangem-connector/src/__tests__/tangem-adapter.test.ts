import { afterEach, describe, expect, it, vi } from "vitest";
import { maxUint256, verifyMessage, zeroAddress } from "viem";
import {
  DEFAULT_NFC_TIMEOUT_MS,
  FORBIDDEN_UI_JARGON_REGEX,
  LockIdMismatchError,
  OnChainLockStatus,
  TangemWalletConnectAdapter,
  WALLETCONNECT_EIP155_EVENTS,
  WALLETCONNECT_EIP155_METHODS,
  WalletAdapterError,
  WalletCancelledError,
  WalletChainMismatchError,
  WalletTimeoutError,
  WalletUserRejectedError,
  computeDealCommitment,
  computeHashlock,
  computeLockId,
  verifyVerdictSignature,
  type TangemProviderInitOptions,
  type VerdictTypedData,
  type WalletInteractionState,
} from "../lib";
import {
  MockWalletConnectProvider,
  SimulatedHtlcChain,
} from "./mock-wc-provider";

const HTLC_ADDR = "0x1111111111111111111111111111111111111111" as const;
const TOKEN_ADDR = "0x2222222222222222222222222222222222222222" as const;
const RPC_URL = "http://127.0.0.1:8545";
const CHAIN_ID = 8453;
const PROJECT_ID = "test-wc-project-id-headless";
const PREIMAGE =
  "0x111122223333444455556666777788889999aaaabbbbccccddddeeeeffff0001" as const;
const SALT_A =
  "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" as const;
const SALT_B =
  "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" as const;

function setupTangemTest(opts?: {
  accountIndex?: 0 | 1 | 2;
  initialChainId?: number;
  timeoutMs?: number;
}) {
  const chain = new SimulatedHtlcChain({
    chainId: CHAIN_ID,
    htlcAddress: HTLC_ADDR,
    tokenAddress: TOKEN_ADDR,
  });

  let mockProvider!: MockWalletConnectProvider;
  let capturedInitOpts!: TangemProviderInitOptions;

  const adapter = new TangemWalletConnectAdapter({
    timeoutMs: opts?.timeoutMs,
    providerFactory: async (initOpts) => {
      capturedInitOpts = initOpts;
      mockProvider = new MockWalletConnectProvider({
        chain,
        accountIndex: opts?.accountIndex ?? 0,
        initOptions: initOpts,
        initialChainId: opts?.initialChainId ?? CHAIN_ID,
      });
      return mockProvider;
    },
    publicClientFactory: chain.createPublicClientFactory(),
  });

  const states: WalletInteractionState[] = [];
  adapter.subscribe((state) => states.push(state));

  return {
    chain,
    adapter,
    states,
    getMockProvider: () => mockProvider,
    getInitOpts: () => capturedInitOpts,
  };
}

afterEach(() => {
  vi.useRealTimers();
});

describe("TangemWalletConnectAdapter — protocolo WalletConnect v2, NFC y HTLC", () => {
  it("rechaza conectar si falta WALLETCONNECT_PROJECT_ID", async () => {
    const adapter = new TangemWalletConnectAdapter();
    await expect(
      adapter.connect({ chainId: CHAIN_ID, rpcUrl: RPC_URL })
    ).rejects.toMatchObject({ code: "MISSING_PROJECT_ID" });
  });

  it("conecta exponiendo qrUri y tangemDeepLink, solicita namespaces exactos y optionalChains (WALL-TANGEM-001)", async () => {
    const { adapter, states, getInitOpts } = setupTangemTest();
    const res = await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });

    expect(res.chainId).toBe(CHAIN_ID);
    expect(res.address).toBe("0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266");

    const initOpts = getInitOpts();
    expect(initOpts.chainId).toBe(CHAIN_ID);
    expect(initOpts.optionalChains).toContain(137);
    expect(initOpts.optionalChains).not.toContain(CHAIN_ID);
    expect(initOpts.methods).toEqual(WALLETCONNECT_EIP155_METHODS);
    expect(initOpts.events).toEqual(WALLETCONNECT_EIP155_EVENTS);
    expect(initOpts.showQrModal).toBe(false);

    const connectingWithQr = states.find(
      (s): s is Extract<WalletInteractionState, { status: "connecting" }> =>
        s.status === "connecting" && Boolean(s.qrUri)
    );
    expect(connectingWithQr).toBeDefined();
    expect(connectingWithQr?.qrUri?.startsWith("wc:")).toBe(true);
    expect(connectingWithQr?.tangemDeepLink).toBe(
      `tangem://wc?uri=${encodeURIComponent(connectingWithQr!.qrUri!)}`
    );
    expect(adapter.getState()).toEqual({
      status: "connected",
      address: res.address,
      chainId: CHAIN_ID,
      provider: "tangem_wc",
    });
  });

  it("firma SIWE (personal_sign) emitiendo awaiting_nfc_tap en lenguaje humano y verifica con viem.verifyMessage", async () => {
    const { adapter, states } = setupTangemTest();
    const { address } = await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });

    const siweMsg = [
      "cambalache.local wants you to sign in with your Ethereum account:",
      address,
      "",
      "Inicia sesión en Cambalache. Esta firma solo comprueba tu identidad y no mueve dinero ni tiene costo.",
      "",
      "URI: https://cambalache.local",
      "Version: 1",
      `Chain ID: ${CHAIN_ID}`,
      "Nonce: 1234567890abcdef",
    ].join("\n");

    const signature = await adapter.signSiweMessage(siweMsg);
    const valid = await verifyMessage({ address, message: siweMsg, signature });
    expect(valid).toBe(true);

    const awaiting = states.find(
      (s): s is Extract<WalletInteractionState, { status: "awaiting_nfc_tap" }> =>
        s.status === "awaiting_nfc_tap"
    );
    expect(awaiting).toBeDefined();
    expect(awaiting!.timeoutMs).toBeGreaterThanOrEqual(DEFAULT_NFC_TIMEOUT_MS);
    expect(FORBIDDEN_UI_JARGON_REGEX.test(awaiting!.humanPrompt)).toBe(false);
    expect(adapter.getState().status).toBe("connected");
  });

  it("firma Verdict EIP-712 (aprobado y rechazado) con serialización estricta y verifica con viem.verifyTypedData", async () => {
    const { adapter, getMockProvider } = setupTangemTest({ accountIndex: 2 });
    const { address } = await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });

    const hashlockA = computeHashlock(PREIMAGE);
    const hashlockB = computeHashlock(SALT_A);
    const dealCommitment = computeDealCommitment({
      dealId: "trato-tangem-1",
      hashlockA,
      hashlockB,
      partyA: "0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266",
      partyB: "0x70997970C51812dc3A010C7d01b50e0d17dc79C8",
      verifier: address,
    });

    for (const decision of [1, 2] as const) {
      const payload: VerdictTypedData = {
        domain: {
          name: "CambalacheAHB",
          version: "1",
          chainId: CHAIN_ID,
          verifyingContract: HTLC_ADDR,
        },
        message: {
          dealCommitment,
          hashlockA,
          hashlockB,
          decision,
          issuedAt: 1_760_000_000n,
          expiresAt: 1_760_003_600n,
        },
      };

      const sig = await adapter.signVerdict(payload);
      const valid = await verifyVerdictSignature({
        address,
        payload,
        signature: sig,
      });
      expect(valid).toBe(true);
    }

    const typedReq = getMockProvider().recordedRequests.find(
      (r) => r.method === "eth_signTypedData_v4"
    );
    expect(typedReq).toBeDefined();
    const [reqAddress, reqJson] = typedReq!.params as [string, string];
    expect(reqAddress).toBe(address);
    const parsed = JSON.parse(reqJson) as {
      types: { EIP712Domain: unknown[]; Verdict: unknown[] };
    };
    expect(parsed.types.EIP712Domain).toBeDefined();
    expect(parsed.types.Verdict).toBeDefined();
  });

  it("ejecuta lockNative, verifica lockId determinista, claim y refund tras timelock", async () => {
    const { adapter, chain } = setupTangemTest({ accountIndex: 0 });
    const { address } = await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });

    const hashlock = computeHashlock(PREIMAGE);
    const timelock = chain.nowSec + 180n;
    const amountWei = 100_000_000_000_000n;

    // 1. lockNative + claim (recipient == sender para prueba de garantía / ciclo propio)
    const lock1 = await adapter.lockNative({
      contractAddress: HTLC_ADDR,
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      recipient: address,
      hashlock,
      timelock,
      salt: SALT_A,
      amountWei,
    });

    const expectedLockId1 = computeLockId({
      chainId: CHAIN_ID,
      contractAddress: HTLC_ADDR,
      sender: address,
      recipient: address,
      token: zeroAddress,
      amount: amountWei,
      hashlock,
      timelock,
      salt: SALT_A,
    });
    expect(lock1.lockId).toBe(expectedLockId1);
    expect(chain.locks.get(lock1.lockId)?.status).toBe(OnChainLockStatus.LOCKED);

    await adapter.claim({
      contractAddress: HTLC_ADDR,
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      lockId: lock1.lockId,
      preimage: PREIMAGE,
    });
    expect(chain.locks.get(lock1.lockId)?.status).toBe(OnChainLockStatus.CLAIMED);

    // 2. Segundo lockNative + avance de reloj + refund (CAMB-PRIN-003)
    const lock2 = await adapter.lockNative({
      contractAddress: HTLC_ADDR,
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      recipient: address,
      hashlock,
      timelock,
      salt: SALT_B,
      amountWei,
    });
    chain.advanceTime(181n);
    await adapter.refund({
      contractAddress: HTLC_ADDR,
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      lockId: lock2.lockId,
    });
    expect(chain.locks.get(lock2.lockId)?.status).toBe(
      OnChainLockStatus.REFUNDED
    );
  });

  it("falla con LockIdMismatchError si el evento Locked on-chain no coincide con computeLockId (WALL-ADAPT-002)", async () => {
    const { adapter, chain } = setupTangemTest();
    const { address } = await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });

    chain.tamperNextLockedEventId = true;
    await expect(
      adapter.lockNative({
        contractAddress: HTLC_ADDR,
        chainId: CHAIN_ID,
        rpcUrl: RPC_URL,
        recipient: address,
        hashlock: computeHashlock(PREIMAGE),
        timelock: chain.nowSec + 180n,
        salt: SALT_A,
        amountWei: 1000n,
      })
    ).rejects.toThrow(LockIdMismatchError);
  });

  it("lockERC20 ejecuta flujo secuencial en 2 pasos (approve monto exacto -> lockERC20) y omite approve si allowance alcanza (WALL-TANGEM-002)", async () => {
    const { adapter, chain, states } = setupTangemTest();
    const { address } = await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });

    const exactAmount = 250_000n;
    const hashlock = computeHashlock(PREIMAGE);
    const timelock = chain.nowSec + 300n;

    // Caso 1: allowance = 0 -> debe ejecutar Paso 1 (approve exactAmount) y Paso 2 (lockERC20)
    const res1 = await adapter.lockERC20({
      contractAddress: HTLC_ADDR,
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      recipient: address,
      token: TOKEN_ADDR,
      amount: exactAmount,
      hashlock,
      timelock,
      salt: SALT_A,
    });

    expect(res1.approveTxHash).toBeDefined();
    expect(res1.txHash).toBeDefined();
    expect(res1.lockId).toBe(
      computeLockId({
        chainId: CHAIN_ID,
        contractAddress: HTLC_ADDR,
        sender: address,
        recipient: address,
        token: TOKEN_ADDR,
        amount: exactAmount,
        hashlock,
        timelock,
        salt: SALT_A,
      })
    );

    // Verificar orden exacto y monto exacto en approve (nunca MaxUint256)
    expect(chain.recordedTxs.map((t) => t.functionName)).toEqual([
      "approve",
      "lockERC20",
    ]);
    const approveArgs = chain.recordedTxs[0]!.args as [`0x${string}`, bigint];
    expect(approveArgs[0]).toBe(HTLC_ADDR);
    expect(approveArgs[1]).toBe(exactAmount);
    expect(approveArgs[1]).not.toBe(maxUint256);

    // Verificar emisión de pasos 1/2 y 2/2 sin jerga prohibida
    const nfcStates = states.filter(
      (s): s is Extract<WalletInteractionState, { status: "awaiting_nfc_tap" }> =>
        s.status === "awaiting_nfc_tap"
    );
    expect(nfcStates.map((s) => s.step)).toEqual([
      { current: 1, total: 2 },
      { current: 2, total: 2 },
    ]);
    for (const s of nfcStates) {
      expect(FORBIDDEN_UI_JARGON_REGEX.test(s.humanPrompt)).toBe(false);
    }

    // Caso 2: allowance suficiente -> salta approve y ejecuta solo lockERC20
    chain.setAllowance(address, HTLC_ADDR, exactAmount);
    const res2 = await adapter.lockERC20({
      contractAddress: HTLC_ADDR,
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      recipient: address,
      token: TOKEN_ADDR,
      amount: exactAmount,
      hashlock,
      timelock,
      salt: SALT_B,
    });
    expect(res2.approveTxHash).toBeUndefined();
    expect(chain.recordedTxs.map((t) => t.functionName)).toEqual([
      "approve",
      "lockERC20",
      "lockERC20",
    ]);
  });

  it("impone timeout mínimo de 180_000 ms y cancela limpiamente al vencer o vía AbortController", async () => {
    vi.useFakeTimers();
    const { adapter, getMockProvider, states } = setupTangemTest({
      timeoutMs: 5_000, // menor al mínimo: debe fijarse al menos en 180_000 ms
    });

    await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });

    // 1. Timeout automático exacto a 180_000 ms
    getMockProvider().hangNextRequest = true;
    const timeoutPromise = adapter.signSiweMessage("Acceso prueba timeout");
    const caughtTimeout = timeoutPromise.catch((err) => err);

    await vi.advanceTimersByTimeAsync(179_999);
    expect(adapter.getState().status).toBe("awaiting_nfc_tap");
    const awaiting = [...states]
      .reverse()
      .find(
        (
          s
        ): s is Extract<WalletInteractionState, { status: "awaiting_nfc_tap" }> =>
          s.status === "awaiting_nfc_tap"
      );
    expect(awaiting?.timeoutMs).toBe(180_000);

    await vi.advanceTimersByTimeAsync(2);
    const err = await caughtTimeout;
    expect(err).toBeInstanceOf(WalletTimeoutError);
    expect(adapter.getState().status).toBe("connected");

    // 2. Cancelación inmediata mediante AbortController
    getMockProvider().hangNextRequest = true;
    const ac = new AbortController();
    const cancelPromise = adapter
      .signSiweMessage("Acceso prueba abort", { signal: ac.signal })
      .catch((e) => e);
    ac.abort();
    const cancelErr = await cancelPromise;
    expect(cancelErr).toBeInstanceOf(WalletCancelledError);
    expect(adapter.getState().status).toBe("connected");
  });

  it("maneja rechazo de usuario (4001), chainId equivocado, ensureChain, session_delete, session_expire y resetSession()", async () => {
    const { adapter, chain, getMockProvider } = setupTangemTest();
    const { address } = await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });

    // 1. Rechazo explícito en app Tangem
    getMockProvider().rejectNextRequest = true;
    await expect(adapter.signSiweMessage("Mensaje rechazado")).rejects.toThrow(
      WalletUserRejectedError
    );
    expect(adapter.getState().status).toBe("connected");

    // 2. Cambio inesperado de chainId -> operación sobre CHAIN_ID falla con WalletChainMismatchError
    getMockProvider().simulateChainChanged(137);
    expect(adapter.getState()).toMatchObject({
      status: "connected",
      chainId: 137,
    });

    await expect(
      adapter.lockNative({
        contractAddress: HTLC_ADDR,
        chainId: CHAIN_ID,
        rpcUrl: RPC_URL,
        recipient: address,
        hashlock: computeHashlock(PREIMAGE),
        timelock: chain.nowSec + 180n,
        salt: SALT_A,
        amountWei: 1000n,
      })
    ).rejects.toThrow(WalletChainMismatchError);

    // ensureChain regresa a Base 8453
    await adapter.ensureChain(CHAIN_ID);
    expect(adapter.getState()).toMatchObject({
      status: "connected",
      chainId: CHAIN_ID,
    });

    // 3. session_delete mientras está esperando toque NFC (awaiting_nfc_tap) aborta de inmediato y pasa a disconnected
    getMockProvider().hangNextRequest = true;
    const reachedAwaiting = new Promise<void>((resolve) => {
      const unsub = adapter.subscribe((s) => {
        if (s.status === "awaiting_nfc_tap") {
          unsub();
          resolve();
        }
      });
    });
    const pendingDelete = adapter
      .signSiweMessage("Esperando toque mientras se borra sesión")
      .catch((e) => e);
    await reachedAwaiting;
    getMockProvider().simulateSessionDelete();
    const deleteErr = await pendingDelete;
    expect(deleteErr).toBeInstanceOf(WalletAdapterError);
    expect((deleteErr as WalletAdapterError).code).toBe("SESSION_DELETED");
    expect(adapter.getState()).toEqual({ status: "disconnected" });

    // 4. Reconexión, accountsChanged y session_expire
    await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });
    getMockProvider().simulateAccountsChanged([
      "0x70997970C51812dc3A010C7d01b50e0d17dc79C8",
    ]);
    expect(adapter.getState()).toMatchObject({
      status: "connected",
      address: "0x70997970C51812dc3A010C7d01b50e0d17dc79C8",
    });
    getMockProvider().simulateSessionExpire();
    expect(adapter.getState()).toEqual({ status: "disconnected" });

    // 5. Reconexión, cancelPending() y disconnect del proveedor
    await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });
    getMockProvider().hangNextRequest = true;
    const awaitingCancel = new Promise<void>((resolve) => {
      const unsub = adapter.subscribe((s) => {
        if (s.status === "awaiting_nfc_tap") {
          unsub();
          resolve();
        }
      });
    });
    const pendingCancel = adapter
      .signSiweMessage("Cancelación manual desde botón")
      .catch((e) => e);
    await awaitingCancel;
    adapter.cancelPending();
    expect(await pendingCancel).toBeInstanceOf(WalletCancelledError);
    expect(adapter.getState().status).toBe("connected");

    getMockProvider().simulateDisconnect();
    expect(adapter.getState()).toEqual({ status: "disconnected" });

    // 6. Reconexión y resetSession() borra pairings y desconecta limpiamente
    await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      walletConnectProjectId: PROJECT_ID,
    });
    const providerBeforeReset = getMockProvider();
    await adapter.resetSession();
    expect(providerBeforeReset.disconnectCalled).toBe(true);
    expect(providerBeforeReset.deletedPairings).toEqual([
      "pairing-topic-mock-1",
    ]);
    expect(adapter.getState()).toEqual({ status: "disconnected" });
  });
});
