export type WalletAdapterErrorCode =
  | "NOT_CONNECTED"
  | "CHAIN_MISMATCH"
  | "USER_REJECTED"
  | "TIMEOUT"
  | "CANCELLED"
  | "SESSION_EXPIRED"
  | "SESSION_DELETED"
  | "MISSING_PROJECT_ID"
  | "PROVIDER_UNAVAILABLE"
  | "DEV_WALLET_FORBIDDEN"
  | "INVALID_PARAMETERS"
  | "TX_REVERTED"
  | "LOCK_EVENT_MISSING"
  | "LOCK_ID_MISMATCH"
  | "RPC_ERROR";

export class WalletAdapterError extends Error {
  readonly code: WalletAdapterErrorCode;
  readonly humanMessage: string;
  readonly cause?: unknown;

  constructor(
    code: WalletAdapterErrorCode,
    humanMessage: string,
    technicalDetail?: string,
    cause?: unknown
  ) {
    super(technicalDetail ? `${humanMessage} (${technicalDetail})` : humanMessage);
    this.name = "WalletAdapterError";
    this.code = code;
    this.humanMessage = humanMessage;
    this.cause = cause;
  }
}

export class WalletTimeoutError extends WalletAdapterError {
  readonly timeoutMs: number;

  constructor(timeoutMs: number) {
    const seconds = Math.round(timeoutMs / 1000);
    super(
      "TIMEOUT",
      `Se agotó el tiempo de espera (${seconds} s) sin confirmación en tu billetera. Puedes intentarlo de nuevo.`,
      `timeout=${timeoutMs}ms`
    );
    this.name = "WalletTimeoutError";
    this.timeoutMs = timeoutMs;
  }
}

export class WalletCancelledError extends WalletAdapterError {
  constructor(message = "Cancelaste la espera antes de confirmar en tu billetera.") {
    super("CANCELLED", message);
    this.name = "WalletCancelledError";
  }
}

export class WalletUserRejectedError extends WalletAdapterError {
  constructor(cause?: unknown) {
    super(
      "USER_REJECTED",
      "Rechazaste la solicitud desde tu billetera. Ningún fondo fue movido.",
      undefined,
      cause
    );
    this.name = "WalletUserRejectedError";
  }
}

export class WalletChainMismatchError extends WalletAdapterError {
  readonly expectedChainId: number;
  readonly actualChainId: number;

  constructor(expectedChainId: number, actualChainId: number) {
    super(
      "CHAIN_MISMATCH",
      `Tu billetera está conectada a una red distinta (red ${actualChainId}). Cambia a la red esperada (${expectedChainId}) e inténtalo de nuevo.`,
      `expected=${expectedChainId}, actual=${actualChainId}`
    );
    this.name = "WalletChainMismatchError";
    this.expectedChainId = expectedChainId;
    this.actualChainId = actualChainId;
  }
}

export class LockIdMismatchError extends WalletAdapterError {
  readonly expectedLockId: `0x${string}`;
  readonly actualLockId: `0x${string}`;

  constructor(expectedLockId: `0x${string}`, actualLockId: `0x${string}`) {
    super(
      "LOCK_ID_MISMATCH",
      "El depósito confirmado en la cadena no coincide con los parámetros acordados.",
      `expected=${expectedLockId}, actual=${actualLockId}`
    );
    this.name = "LockIdMismatchError";
    this.expectedLockId = expectedLockId;
    this.actualLockId = actualLockId;
  }
}

export function isUserRejectionError(error: unknown): boolean {
  if (error instanceof WalletUserRejectedError) {
    return true;
  }
  if (!error || typeof error !== "object") {
    return false;
  }
  const maybe = error as {
    code?: number | string;
    message?: string;
    shortMessage?: string;
    cause?: unknown;
  };
  if (
    maybe.code === 4001 ||
    maybe.code === "4001" ||
    maybe.code === 5000 ||
    maybe.code === "ACTION_REJECTED"
  ) {
    return true;
  }
  const msg = `${maybe.message ?? ""} ${maybe.shortMessage ?? ""}`.toLowerCase();
  if (
    msg.includes("user rejected") ||
    msg.includes("user denied") ||
    msg.includes("rejected by user") ||
    msg.includes("cancelled by user") ||
    msg.includes("canceled by user") ||
    msg.includes("request rejected")
  ) {
    return true;
  }
  if (maybe.cause && maybe.cause !== error) {
    return isUserRejectionError(maybe.cause);
  }
  return false;
}
