import {
  bytesToHex,
  encodeAbiParameters,
  getAddress,
  hexToBytes,
  parseEventLogs,
  sha256,
  zeroAddress,
  type Hex,
} from "viem";
import { CAMBALACHE_HTLC_ABI } from "./abi";
import { LockIdMismatchError, WalletAdapterError } from "./errors";
import type { ReceiptLike } from "./types";

const BYTES32_REGEX = /^0x[0-9a-fA-F]{64}$/;
const ZERO_BYTES32 =
  "0x0000000000000000000000000000000000000000000000000000000000000000" as const;
const MAX_UINT64 = 0xffff_ffff_ffff_ffffn;

export interface ComputeLockIdParams {
  chainId: number | bigint;
  contractAddress: `0x${string}`;
  sender: `0x${string}`;
  recipient: `0x${string}`;
  /** zeroAddress para lockNative; dirección ERC-20 para lockERC20 */
  token: `0x${string}`;
  amount: bigint;
  hashlock: `0x${string}`;
  timelock: bigint;
  salt: `0x${string}`;
}

export function assertBytes32(value: string, fieldName: string): `0x${string}` {
  if (!BYTES32_REGEX.test(value)) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      `El campo ${fieldName} no tiene un formato válido.`,
      `expected 32-byte hex for ${fieldName}`
    );
  }
  return value.toLowerCase() as `0x${string}`;
}

export function assertNonZeroBytes32(
  value: string,
  fieldName: string
): `0x${string}` {
  const normalized = assertBytes32(value, fieldName);
  if (normalized === ZERO_BYTES32) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      `El campo ${fieldName} no puede estar vacío.`,
      `zero bytes32 for ${fieldName}`
    );
  }
  return normalized;
}

export function assertNonZeroAddress(
  value: string,
  fieldName: string
): `0x${string}` {
  let checksum: `0x${string}`;
  try {
    checksum = getAddress(value);
  } catch (err) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      `La dirección indicada en ${fieldName} no es válida.`,
      `invalid address for ${fieldName}`,
      err
    );
  }
  if (checksum === zeroAddress) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      `La dirección indicada en ${fieldName} no puede ser cero.`,
      `zero address for ${fieldName}`
    );
  }
  return checksum;
}

export function assertPositiveAmount(amount: bigint, fieldName = "monto"): bigint {
  if (amount <= 0n) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      `El ${fieldName} debe ser mayor que cero.`,
      `${fieldName} <= 0`
    );
  }
  return amount;
}

export function assertUint64(value: bigint, fieldName: string): bigint {
  if (value < 0n || value > MAX_UINT64) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      `El valor de ${fieldName} está fuera del rango permitido.`,
      `${fieldName} out of uint64 bounds`
    );
  }
  return value;
}

/**
 * Calcula sha256(abi.encodePacked(preimage)) exactamente igual que CambalacheHTLC.sol.
 */
export function computeHashlock(preimage: `0x${string}`): `0x${string}` {
  const normalized = assertBytes32(preimage, "preimage");
  return sha256(normalized);
}

/**
 * Codifica los parámetros exactamente igual que Solidity:
 * abi.encode(block.chainid, address(this), msg.sender, recipient, token, amount, hashlock, timelock, salt)
 */
export function encodeLockIdPreimage(params: ComputeLockIdParams): Hex {
  const chainId = BigInt(params.chainId);
  if (chainId <= 0n) {
    throw new WalletAdapterError(
      "INVALID_PARAMETERS",
      "El identificador de red debe ser positivo.",
      `chainId=${chainId.toString()}`
    );
  }
  const contractAddress = assertNonZeroAddress(
    params.contractAddress,
    "contrato"
  );
  const sender = assertNonZeroAddress(params.sender, "remitente");
  const recipient = assertNonZeroAddress(params.recipient, "destinatario");
  const token = getAddress(params.token);
  const amount = assertPositiveAmount(params.amount, "monto");
  const hashlock = assertNonZeroBytes32(params.hashlock, "compromiso");
  const timelock = assertUint64(params.timelock, "plazo");
  const salt = assertBytes32(params.salt, "salt");

  return encodeAbiParameters(
    [
      { name: "chainId", type: "uint256" },
      { name: "contractAddress", type: "address" },
      { name: "sender", type: "address" },
      { name: "recipient", type: "address" },
      { name: "token", type: "address" },
      { name: "amount", type: "uint256" },
      { name: "hashlock", type: "bytes32" },
      { name: "timelock", type: "uint64" },
      { name: "salt", type: "bytes32" },
    ],
    [
      chainId,
      contractAddress,
      sender,
      recipient,
      token,
      amount,
      hashlock,
      timelock,
      salt,
    ]
  );
}

/**
 * Cálculo determinista de lockId con SHA-256 (WALL-ADAPT-002):
 * sha256(abi.encode(chainId, contractAddress, sender, recipient, token, amount, hashlock, timelock, salt))
 */
export function computeLockId(params: ComputeLockIdParams): `0x${string}` {
  const encoded = encodeLockIdPreimage(params);
  return sha256(encoded);
}

/**
 * Variante asíncrona respaldada por Web Crypto SubtleCrypto SHA-256 para entornos
 * que requieran verificación independiente con la primitiva nativa del navegador/runtime.
 */
export async function computeLockIdWebCrypto(
  params: ComputeLockIdParams
): Promise<`0x${string}`> {
  const encoded = encodeLockIdPreimage(params);
  const rawBytes = hexToBytes(encoded);
  const copy = new Uint8Array(rawBytes.byteLength);
  copy.set(rawBytes);
  const digest = await globalThis.crypto.subtle.digest("SHA-256", copy);
  return bytesToHex(new Uint8Array(digest));
}

export interface DecodedLockedEvent {
  lockId: `0x${string}`;
  sender: `0x${string}`;
  recipient: `0x${string}`;
  token: `0x${string}`;
  amount: bigint;
  hashlock: `0x${string}`;
  timelock: bigint;
}

export function extractLockedEvent(
  receipt: ReceiptLike,
  contractAddress: `0x${string}`
): DecodedLockedEvent {
  if (receipt.status !== "success") {
    throw new WalletAdapterError(
      "TX_REVERTED",
      "La transacción fue revertida por la cadena. Tus fondos no fueron movidos.",
      `txHash=${receipt.transactionHash}`
    );
  }

  const normalizedContract = getAddress(contractAddress).toLowerCase();
  const matchingLogs = receipt.logs.filter(
    (log) => log.address.toLowerCase() === normalizedContract
  );

  const parsed = parseEventLogs({
    abi: CAMBALACHE_HTLC_ABI,
    eventName: "Locked",
    logs: matchingLogs as Parameters<typeof parseEventLogs>[0]["logs"],
    strict: true,
  });

  const first = parsed[0];
  if (!first) {
    throw new WalletAdapterError(
      "LOCK_EVENT_MISSING",
      "La transacción se confirmó, pero no se encontró el comprobante del depósito esperado.",
      `txHash=${receipt.transactionHash}`
    );
  }

  return {
    lockId: first.args.lockId.toLowerCase() as `0x${string}`,
    sender: getAddress(first.args.sender),
    recipient: getAddress(first.args.recipient),
    token: getAddress(first.args.token),
    amount: first.args.amount,
    hashlock: first.args.hashlock.toLowerCase() as `0x${string}`,
    timelock: first.args.timelock,
  };
}

/**
 * Extrae el evento `Locked` del recibo on-chain y verifica que `lockId` y los campos
 * coincidan exactamente con el SHA-256 determinista esperado (WALL-ADAPT-002).
 */
export function verifyLockedReceipt(
  receipt: ReceiptLike,
  expected: ComputeLockIdParams
): DecodedLockedEvent {
  const event = extractLockedEvent(receipt, expected.contractAddress);
  const expectedLockId = computeLockId(expected).toLowerCase() as `0x${string}`;

  if (event.lockId !== expectedLockId) {
    throw new LockIdMismatchError(expectedLockId, event.lockId);
  }

  const expectedSender = getAddress(expected.sender);
  const expectedRecipient = getAddress(expected.recipient);
  const expectedToken = getAddress(expected.token);
  const expectedHashlock = expected.hashlock.toLowerCase();

  if (
    event.sender !== expectedSender ||
    event.recipient !== expectedRecipient ||
    event.token !== expectedToken ||
    event.amount !== expected.amount ||
    event.hashlock !== expectedHashlock ||
    event.timelock !== expected.timelock
  ) {
    throw new WalletAdapterError(
      "LOCK_ID_MISMATCH",
      "Los parámetros registrados en la cadena no coinciden con los solicitados.",
      `lockId=${event.lockId}`
    );
  }

  return event;
}
