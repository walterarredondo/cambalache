import {
  concatHex,
  getAddress,
  hashTypedData,
  sha256,
  stringToHex,
  verifyTypedData,
} from "viem";
import { WalletAdapterError } from "./errors";
import { assertBytes32, assertNonZeroAddress, assertUint64 } from "./htlc";
import type { VerdictTypedData } from "./types";

export const EIP712_DOMAIN_TYPES = [
  { name: "name", type: "string" },
  { name: "version", type: "string" },
  { name: "chainId", type: "uint256" },
  { name: "verifyingContract", type: "address" },
] as const;

export const VERDICT_TYPES = [
  { name: "dealCommitment", type: "bytes32" },
  { name: "hashlockA", type: "bytes32" },
  { name: "hashlockB", type: "bytes32" },
  { name: "decision", type: "uint8" },
  { name: "issuedAt", type: "uint64" },
  { name: "expiresAt", type: "uint64" },
] as const;

export interface SerializedVerdictTypedData {
  types: {
    EIP712Domain: typeof EIP712_DOMAIN_TYPES;
    Verdict: typeof VERDICT_TYPES;
  };
  primaryType: "Verdict";
  domain: {
    name: "CambalacheAHB";
    version: "1";
    chainId: number;
    verifyingContract: `0x${string}`;
  };
  message: {
    dealCommitment: `0x${string}`;
    hashlockA: `0x${string}`;
    hashlockB: `0x${string}`;
    decision: 1 | 2;
    issuedAt: string;
    expiresAt: string;
  };
}

export function validateVerdictTypedData(
  payload: VerdictTypedData
): VerdictTypedData {
  if (payload.domain.name !== "CambalacheAHB") {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      "El dominio de verificación no corresponde a Cambalache.",
      `domain.name=${String(payload.domain.name)}`
    );
  }
  if (payload.domain.version !== "1") {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      "La versión del formato de verificación no es compatible.",
      `domain.version=${String(payload.domain.version)}`
    );
  }
  if (!Number.isSafeInteger(payload.domain.chainId) || payload.domain.chainId <= 0) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      "La red indicada para la firma no es válida.",
      `domain.chainId=${String(payload.domain.chainId)}`
    );
  }

  const verifyingContract = assertNonZeroAddress(
    payload.domain.verifyingContract,
    "verifyingContract"
  );
  const dealCommitment = assertBytes32(
    payload.message.dealCommitment,
    "dealCommitment"
  );
  const hashlockA = assertBytes32(payload.message.hashlockA, "hashlockA");
  const hashlockB = assertBytes32(payload.message.hashlockB, "hashlockB");

  // CAMB-PRIN-005: decisión estrictamente binaria (1 = aprobado, 2 = rechazado)
  if (payload.message.decision !== 1 && payload.message.decision !== 2) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      "La decisión del verificador debe ser únicamente aprobado o rechazado.",
      `decision=${String(payload.message.decision)}`
    );
  }

  const issuedAt = assertUint64(payload.message.issuedAt, "issuedAt");
  const expiresAt = assertUint64(payload.message.expiresAt, "expiresAt");
  if (expiresAt <= issuedAt) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      "La fecha de expiración de la firma debe ser posterior a la de emisión.",
      `issuedAt=${issuedAt.toString()}, expiresAt=${expiresAt.toString()}`
    );
  }

  return {
    domain: {
      name: "CambalacheAHB",
      version: "1",
      chainId: payload.domain.chainId,
      verifyingContract,
    },
    message: {
      dealCommitment,
      hashlockA,
      hashlockB,
      decision: payload.message.decision,
      issuedAt,
      expiresAt,
    },
  };
}

/**
 * Construye el objeto EIP-712 estricto para `eth_signTypedData_v4` (WALL-TANGEM-003):
 * declara explícitamente `types.EIP712Domain` y `types.Verdict`, usa dirección EIP-55
 * y convierte campos `uint64` (`bigint`) a cadenas decimales JSON seguras.
 */
export function buildVerdictTypedDataObject(
  payload: VerdictTypedData
): SerializedVerdictTypedData {
  const validated = validateVerdictTypedData(payload);
  return {
    types: {
      EIP712Domain: EIP712_DOMAIN_TYPES,
      Verdict: VERDICT_TYPES,
    },
    primaryType: "Verdict",
    domain: {
      name: validated.domain.name,
      version: validated.domain.version,
      chainId: validated.domain.chainId,
      verifyingContract: getAddress(validated.domain.verifyingContract),
    },
    message: {
      dealCommitment: validated.message.dealCommitment,
      hashlockA: validated.message.hashlockA,
      hashlockB: validated.message.hashlockB,
      decision: validated.message.decision,
      issuedAt: validated.message.issuedAt.toString(10),
      expiresAt: validated.message.expiresAt.toString(10),
    },
  };
}

/**
 * Serializa estrictamente a JSON el payload EIP-712 `Verdict` sin valores BigInt crudos (WALL-TANGEM-003).
 */
export function buildVerdictTypedDataJson(payload: VerdictTypedData): string {
  return JSON.stringify(buildVerdictTypedDataObject(payload));
}

/**
 * Convierte `VerdictTypedData` al formato tipado nativo de `viem` (`signTypedData` / `verifyTypedData`).
 */
export function toViemVerdictTypedData(payload: VerdictTypedData) {
  const validated = validateVerdictTypedData(payload);
  return {
    domain: {
      name: validated.domain.name,
      version: validated.domain.version,
      chainId: validated.domain.chainId,
      verifyingContract: validated.domain.verifyingContract,
    },
    types: {
      Verdict: VERDICT_TYPES,
    },
    primaryType: "Verdict" as const,
    message: {
      dealCommitment: validated.message.dealCommitment,
      hashlockA: validated.message.hashlockA,
      hashlockB: validated.message.hashlockB,
      decision: validated.message.decision,
      issuedAt: validated.message.issuedAt,
      expiresAt: validated.message.expiresAt,
    },
  };
}

export function hashVerdictTypedData(payload: VerdictTypedData): `0x${string}` {
  return hashTypedData(toViemVerdictTypedData(payload));
}

export async function verifyVerdictSignature(params: {
  address: `0x${string}`;
  payload: VerdictTypedData;
  signature: `0x${string}`;
}): Promise<boolean> {
  const viemTypedData = toViemVerdictTypedData(params.payload);
  return verifyTypedData({
    address: getAddress(params.address),
    ...viemTypedData,
    signature: params.signature,
  });
}

/**
 * Calcula el `dealCommitment` según sección 5.4:
 * sha256("cambalache-verdict-v1" || deal_id_bytes || hashlock_a || hashlock_b || party_a || party_b || verifier)
 */
export function computeDealCommitment(params: {
  dealId: string;
  hashlockA: `0x${string}`;
  hashlockB: `0x${string}`;
  partyA: `0x${string}`;
  partyB: `0x${string}`;
  verifier: `0x${string}`;
}): `0x${string}` {
  const prefixHex = stringToHex("cambalache-verdict-v1");
  const dealIdHex = stringToHex(params.dealId);
  const hashlockA = assertBytes32(params.hashlockA, "hashlockA");
  const hashlockB = assertBytes32(params.hashlockB, "hashlockB");
  const partyA = assertNonZeroAddress(params.partyA, "partyA");
  const partyB = assertNonZeroAddress(params.partyB, "partyB");
  const verifier = assertNonZeroAddress(params.verifier, "verifier");

  return sha256(
    concatHex([
      prefixHex,
      dealIdHex,
      hashlockA,
      hashlockB,
      partyA,
      partyB,
      verifier,
    ])
  );
}
