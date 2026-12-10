import { describe, expect, it } from "vitest";
import { encodeAbiParameters, encodeEventTopics, zeroAddress, type Hex } from "viem";
import { mnemonicToAccount } from "viem/accounts";
import {
  ANVIL_DEV_MNEMONIC,
  CAMBALACHE_HTLC_ABI,
  FORBIDDEN_UI_JARGON_REGEX,
  HUMAN_NFC_PROMPTS,
  LockIdMismatchError,
  WalletAdapterError,
  buildVerdictTypedDataJson,
  computeDealCommitment,
  computeHashlock,
  computeLockId,
  computeLockIdWebCrypto,
  toViemVerdictTypedData,
  verifyLockedReceipt,
  verifyVerdictSignature,
  type VerdictTypedData,
} from "../lib";

const HTLC_ADDR = "0x1111111111111111111111111111111111111111" as const;
const TOKEN_ADDR = "0x2222222222222222222222222222222222222222" as const;
const SENDER = "0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266" as const;
const RECIPIENT = "0x70997970C51812dc3A010C7d01b50e0d17dc79C8" as const;
const PREIMAGE =
  "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" as const;
const SALT =
  "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" as const;

describe("HTLC deterministic computeLockId y verificación de recibos (WALL-ADAPT-002)", () => {
  it("computeLockId coincide byte a byte con Web Crypto SHA-256 para lockNative y lockERC20", async () => {
    const hashlock = computeHashlock(PREIMAGE);
    const nativeParams = {
      chainId: 8453,
      contractAddress: HTLC_ADDR,
      sender: SENDER,
      recipient: RECIPIENT,
      token: zeroAddress,
      amount: 1_000_000_000_000_000n,
      hashlock,
      timelock: 1_760_000_600n,
      salt: SALT,
    };

    const syncId = computeLockId(nativeParams);
    const webCryptoId = await computeLockIdWebCrypto(nativeParams);
    expect(syncId).toBe(webCryptoId);
    expect(syncId).toMatch(/^0x[0-9a-f]{64}$/);

    const erc20Params = {
      ...nativeParams,
      token: TOKEN_ADDR,
      amount: 500_000n,
    };
    const syncErc20 = computeLockId(erc20Params);
    const webCryptoErc20 = await computeLockIdWebCrypto(erc20Params);
    expect(syncErc20).toBe(webCryptoErc20);
    expect(syncErc20).not.toBe(syncId);
  });

  it("cualquier cambio en un parámetro altera el lockId determinista", () => {
    const hashlock = computeHashlock(PREIMAGE);
    const base = {
      chainId: 8453,
      contractAddress: HTLC_ADDR,
      sender: SENDER,
      recipient: RECIPIENT,
      token: zeroAddress,
      amount: 1000n,
      hashlock,
      timelock: 1_760_000_600n,
      salt: SALT,
    };
    const idBase = computeLockId(base);
    expect(computeLockId({ ...base, chainId: 137 })).not.toBe(idBase);
    expect(computeLockId({ ...base, amount: 1001n })).not.toBe(idBase);
    expect(computeLockId({ ...base, timelock: 1_760_000_601n })).not.toBe(idBase);
  });

  it("verifyLockedReceipt rechaza un evento Locked con lockId alterado", () => {
    const hashlock = computeHashlock(PREIMAGE);
    const expected = {
      chainId: 8453,
      contractAddress: HTLC_ADDR,
      sender: SENDER,
      recipient: RECIPIENT,
      token: zeroAddress,
      amount: 1000n,
      hashlock,
      timelock: 1_760_000_600n,
      salt: SALT,
    };

    const wrongLockId =
      "0xdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeefdeadbeef" as const;
    const topics = encodeEventTopics({
      abi: CAMBALACHE_HTLC_ABI,
      eventName: "Locked",
      args: {
        lockId: wrongLockId,
        sender: SENDER,
        recipient: RECIPIENT,
      },
    });
    const data = encodeAbiParameters(
      [
        { name: "token", type: "address" },
        { name: "amount", type: "uint256" },
        { name: "hashlock", type: "bytes32" },
        { name: "timelock", type: "uint64" },
      ],
      [zeroAddress, 1000n, hashlock, 1_760_000_600n]
    );

    expect(() =>
      verifyLockedReceipt(
        {
          status: "success",
          transactionHash:
            "0x1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef",
          logs: [
            {
              address: HTLC_ADDR,
              data,
              topics: topics as [Hex, ...Hex[]],
            },
          ],
        },
        expected
      )
    ).toThrow(LockIdMismatchError);
  });
});

describe("Serialización EIP-712 estricta de Verdict (WALL-TANGEM-003 y CAMB-PRIN-005)", () => {
  const hashlockA = computeHashlock(PREIMAGE);
  const hashlockB = computeHashlock(SALT);
  const dealCommitment = computeDealCommitment({
    dealId: "deal-001",
    hashlockA,
    hashlockB,
    partyA: SENDER,
    partyB: RECIPIENT,
    verifier: "0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC",
  });

  it("serializa types.EIP712Domain + types.Verdict sin BigInt crudos y soporta uint64 grandes", async () => {
    const payload: VerdictTypedData = {
      domain: {
        name: "CambalacheAHB",
        version: "1",
        chainId: 8453,
        verifyingContract: HTLC_ADDR.toLowerCase() as `0x${string}`,
      },
      message: {
        dealCommitment,
        hashlockA,
        hashlockB,
        decision: 1,
        issuedAt: 1_760_000_000n,
        expiresAt: 18_446_744_073_709_551_614n, // > Number.MAX_SAFE_INTEGER, válido en uint64
      },
    };

    const json = buildVerdictTypedDataJson(payload);
    const parsed = JSON.parse(json) as {
      types: { EIP712Domain: unknown[]; Verdict: unknown[] };
      primaryType: string;
      domain: { verifyingContract: string; chainId: number };
      message: { issuedAt: string; expiresAt: string; decision: number };
    };

    expect(parsed.primaryType).toBe("Verdict");
    expect(parsed.types.EIP712Domain).toHaveLength(4);
    expect(parsed.types.Verdict).toHaveLength(6);
    expect(parsed.domain.verifyingContract).toBe(HTLC_ADDR);
    expect(typeof parsed.message.issuedAt).toBe("string");
    expect(parsed.message.expiresAt).toBe("18446744073709551614");

    // Verificación criptográfica real con viem
    const verifierAccount = mnemonicToAccount(ANVIL_DEV_MNEMONIC, {
      addressIndex: 2,
    });
    const sig = await verifierAccount.signTypedData(
      toViemVerdictTypedData(payload)
    );
    const valid = await verifyVerdictSignature({
      address: verifierAccount.address,
      payload,
      signature: sig,
    });
    expect(valid).toBe(true);
  });

  it("rechaza cualquier decisión fuera de {1, 2} (CAMB-PRIN-005)", () => {
    const invalidPayload: VerdictTypedData = {
      domain: {
        name: "CambalacheAHB",
        version: "1",
        chainId: 8453,
        verifyingContract: HTLC_ADDR,
      },
      message: {
        dealCommitment,
        hashlockA,
        hashlockB,
        decision: 3 as unknown as 1 | 2,
        issuedAt: 1_760_000_000n,
        expiresAt: 1_760_003_600n,
      },
    };

    expect(() => buildVerdictTypedDataJson(invalidPayload)).toThrow(
      WalletAdapterError
    );
  });
});

describe("Mensajes humanos de confirmación NFC libres de jerga prohibida (CAMB-PRIN-007)", () => {
  it("todos los mensajes predeterminados evitan jerga criptográfica prohibida", () => {
    for (const [key, prompt] of Object.entries(HUMAN_NFC_PROMPTS)) {
      expect(
        FORBIDDEN_UI_JARGON_REGEX.test(prompt),
        `El mensaje "${key}" contiene jerga prohibida: ${prompt}`
      ).toBe(false);
    }
    expect(HUMAN_NFC_PROMPTS.default).toBe(
      "Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar"
    );
  });
});
