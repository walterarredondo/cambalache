import { describe, expect, it } from "vitest";
import { verifyMessage } from "viem";
import {
  ANVIL_CHAIN_ID,
  DevAnvilAdapter,
  OnChainLockStatus,
  computeDealCommitment,
  computeHashlock,
  verifyVerdictSignature,
  type VerdictTypedData,
} from "../lib";
import { SimulatedHtlcChain } from "./mock-wc-provider";

const HTLC_ADDR = "0x1111111111111111111111111111111111111111" as const;
const TOKEN_ADDR = "0x2222222222222222222222222222222222222222" as const;
const RPC_URL = "http://127.0.0.1:8545";
const PREIMAGE =
  "0x9999888877776666555544443333222211110000aaaabbbbccccddddeeeeffff" as const;
const SALT =
  "0xdddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd" as const;

describe("DevAnvilAdapter — restricción estricta a chainId 31337 y bandera devWalletsEnabled (WALL-ADAPT-001)", () => {
  it("rechaza conectar si devWalletsEnabled !== true incluso en 31337", async () => {
    const adapter = new DevAnvilAdapter({ devWalletsEnabled: false });
    await expect(
      adapter.connect({ chainId: ANVIL_CHAIN_ID, rpcUrl: RPC_URL })
    ).rejects.toMatchObject({ code: "DEV_WALLET_FORBIDDEN" });
  });

  it("rechaza cualquier chainId !== 31337 incluso con devWalletsEnabled === true", async () => {
    const adapter = new DevAnvilAdapter({ devWalletsEnabled: true });

    for (const forbiddenChain of [1, 10, 137, 8453, 42161, 11155111]) {
      await expect(
        adapter.connect({ chainId: forbiddenChain, rpcUrl: RPC_URL })
      ).rejects.toMatchObject({ code: "DEV_WALLET_FORBIDDEN" });
    }
  });

  it("opera en chainId 31337 con cuentas Anvil #0, #1 y #2 para SIWE, Verdict y HTLC", async () => {
    const chain = new SimulatedHtlcChain({
      chainId: ANVIL_CHAIN_ID,
      htlcAddress: HTLC_ADDR,
      tokenAddress: TOKEN_ADDR,
    });

    const adapter = new DevAnvilAdapter({
      devWalletsEnabled: true,
      accountIndex: 0,
      publicClientFactory: chain.createPublicClientFactory(),
      txSender: chain.createDevTxSender(),
    });

    const acc0 = await adapter.connect({
      chainId: ANVIL_CHAIN_ID,
      rpcUrl: RPC_URL,
    });
    expect(acc0.address).toBe("0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266");

    adapter.setAccountIndex(1);
    expect(adapter.getState()).toMatchObject({
      status: "connected",
      address: "0x70997970C51812dc3A010C7d01b50e0d17dc79C8",
    });

    adapter.setAccountIndex(2);
    const verifierAddr = "0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC" as const;
    expect(adapter.getState()).toMatchObject({
      status: "connected",
      address: verifierAddr,
    });

    // SIWE real con cuenta #2
    const siwe = "Acceso local Anvil Verificador";
    const siweSig = await adapter.signSiweMessage(siwe);
    expect(
      await verifyMessage({
        address: verifierAddr,
        message: siwe,
        signature: siweSig,
      })
    ).toBe(true);

    // Verdict EIP-712 real en 31337
    const hashlock = computeHashlock(PREIMAGE);
    const verdict: VerdictTypedData = {
      domain: {
        name: "CambalacheAHB",
        version: "1",
        chainId: ANVIL_CHAIN_ID,
        verifyingContract: HTLC_ADDR,
      },
      message: {
        dealCommitment: computeDealCommitment({
          dealId: "trato-anvil-1",
          hashlockA: hashlock,
          hashlockB: hashlock,
          partyA: "0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266",
          partyB: "0x70997970C51812dc3A010C7d01b50e0d17dc79C8",
          verifier: verifierAddr,
        }),
        hashlockA: hashlock,
        hashlockB: hashlock,
        decision: 2,
        issuedAt: 1_760_000_000n,
        expiresAt: 1_760_003_600n,
      },
    };
    const verdictSig = await adapter.signVerdict(verdict);
    expect(
      await verifyVerdictSignature({
        address: verifierAddr,
        payload: verdict,
        signature: verdictSig,
      })
    ).toBe(true);

    // Rechaza Verdict o lockNative en cadena distinta de 31337
    await expect(
      adapter.signVerdict({
        ...verdict,
        domain: { ...verdict.domain, chainId: 8453 },
      })
    ).rejects.toMatchObject({ code: "DEV_WALLET_FORBIDDEN" });

    // Ejecuta lockNative + refund en 31337
    adapter.setAccountIndex(0);
    const locked = await adapter.lockNative({
      contractAddress: HTLC_ADDR,
      chainId: ANVIL_CHAIN_ID,
      rpcUrl: RPC_URL,
      recipient: "0x70997970C51812dc3A010C7d01b50e0d17dc79C8",
      hashlock,
      timelock: chain.nowSec + 180n,
      salt: SALT,
      amountWei: 1_000_000_000_000_000n,
    });
    expect(chain.locks.get(locked.lockId)?.status).toBe(
      OnChainLockStatus.LOCKED
    );

    chain.advanceTime(200n);
    await adapter.refund({
      contractAddress: HTLC_ADDR,
      chainId: ANVIL_CHAIN_ID,
      rpcUrl: RPC_URL,
      lockId: locked.lockId,
    });
    expect(chain.locks.get(locked.lockId)?.status).toBe(
      OnChainLockStatus.REFUNDED
    );
  });
});
