import { describe, expect, it } from "vitest";
import { verifyMessage } from "viem";
import {
  InjectedEip1193Adapter,
  OnChainLockStatus,
  WalletChainMismatchError,
  computeDealCommitment,
  computeHashlock,
  verifyVerdictSignature,
  type VerdictTypedData,
} from "../lib";
import {
  MockWalletConnectProvider,
  SimulatedHtlcChain,
} from "./mock-wc-provider";

const HTLC_ADDR = "0x1111111111111111111111111111111111111111" as const;
const TOKEN_ADDR = "0x2222222222222222222222222222222222222222" as const;
const CHAIN_ID = 137;
const RPC_URL = "http://127.0.0.1:8545";
const PREIMAGE =
  "0x22223333444455556666777788889999aaaabbbbccccddddeeeeffff00001111" as const;
const SALT =
  "0xcccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc" as const;

describe("InjectedEip1193Adapter (MetaMask / Rabby)", () => {
  it("informa PROVIDER_UNAVAILABLE si no existe window.ethereum", async () => {
    const adapter = new InjectedEip1193Adapter();
    await expect(
      adapter.connect({ chainId: CHAIN_ID, rpcUrl: RPC_URL })
    ).rejects.toMatchObject({ code: "PROVIDER_UNAVAILABLE" });
  });

  it("conecta, cambia de red, firma SIWE/Verdict y ejecuta lockERC20 + claim", async () => {
    const chain = new SimulatedHtlcChain({
      chainId: CHAIN_ID,
      htlcAddress: HTLC_ADDR,
      tokenAddress: TOKEN_ADDR,
    });
    const mockEth = new MockWalletConnectProvider({
      chain,
      accountIndex: 1,
      initialChainId: 1,
    });

    const adapter = new InjectedEip1193Adapter({
      provider: mockEth,
      publicClientFactory: chain.createPublicClientFactory(),
    });

    const connected = await adapter.connect({
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
    });
    expect(connected.chainId).toBe(1);
    expect(connected.address).toBe("0x70997970C51812dc3A010C7d01b50e0d17dc79C8");

    // Bloquea operación si sigue en red 1
    await expect(
      adapter.lockNative({
        contractAddress: HTLC_ADDR,
        chainId: CHAIN_ID,
        rpcUrl: RPC_URL,
        recipient: connected.address,
        hashlock: computeHashlock(PREIMAGE),
        timelock: chain.nowSec + 180n,
        salt: SALT,
        amountWei: 1000n,
      })
    ).rejects.toThrow(WalletChainMismatchError);

    // Cambia a red 137 vía ensureChain
    await adapter.ensureChain(CHAIN_ID);
    expect(adapter.getState()).toMatchObject({
      status: "connected",
      chainId: CHAIN_ID,
    });

    // SIWE
    const siwe = "Inicia sesión en Cambalache (prueba EIP-1193)";
    const siweSig = await adapter.signSiweMessage(siwe);
    expect(
      await verifyMessage({
        address: connected.address,
        message: siwe,
        signature: siweSig,
      })
    ).toBe(true);

    // Verdict EIP-712
    const hashlock = computeHashlock(PREIMAGE);
    const verdict: VerdictTypedData = {
      domain: {
        name: "CambalacheAHB",
        version: "1",
        chainId: CHAIN_ID,
        verifyingContract: HTLC_ADDR,
      },
      message: {
        dealCommitment: computeDealCommitment({
          dealId: "trato-injected-1",
          hashlockA: hashlock,
          hashlockB: hashlock,
          partyA: connected.address,
          partyB: connected.address,
          verifier: connected.address,
        }),
        hashlockA: hashlock,
        hashlockB: hashlock,
        decision: 1,
        issuedAt: 1_760_000_000n,
        expiresAt: 1_760_003_600n,
      },
    };
    const verdictSig = await adapter.signVerdict(verdict);
    expect(
      await verifyVerdictSignature({
        address: connected.address,
        payload: verdict,
        signature: verdictSig,
      })
    ).toBe(true);

    // lockERC20 (2 pasos exactos) + claim
    const locked = await adapter.lockERC20({
      contractAddress: HTLC_ADDR,
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      recipient: connected.address,
      token: TOKEN_ADDR,
      amount: 50_000n,
      hashlock,
      timelock: chain.nowSec + 300n,
      salt: SALT,
    });
    expect(locked.approveTxHash).toBeDefined();
    expect(chain.locks.get(locked.lockId)?.status).toBe(
      OnChainLockStatus.LOCKED
    );

    await adapter.claim({
      contractAddress: HTLC_ADDR,
      chainId: CHAIN_ID,
      rpcUrl: RPC_URL,
      lockId: locked.lockId,
      preimage: PREIMAGE,
    });
    expect(chain.locks.get(locked.lockId)?.status).toBe(
      OnChainLockStatus.CLAIMED
    );

    await adapter.disconnect();
    expect(adapter.getState()).toEqual({ status: "disconnected" });
  });
});
