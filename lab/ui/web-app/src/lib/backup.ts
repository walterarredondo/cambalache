import { getAddress } from "viem";
import type { DealLeg, DealRecord, DealRecoveryBackup } from "../types/cambalache";

const FORBIDDEN_BACKUP_KEYS = new Set([
  "preimage",
  "preimagea",
  "preimageb",
  "privatekey",
  "privkey",
  "mnemonic",
  "seed",
  "secret",
  "share",
  "shares",
  "xssshare",
  "counterpartypreimage",
  "counterpartysecret",
]);

/**
 * Construye el respaldo local del depósito (`UI-REC-001`) con exactamente los campos
 * públicos necesarios para recuperar fondos sin servidor. Jamás incluye claves privadas
 * ni secretos de ninguna parte.
 */
export function buildRecoveryBackup(params: {
  deal: DealRecord;
  leg: DealLeg;
  exportedAt?: string;
}): DealRecoveryBackup {
  if (!params.leg.lockId || !params.leg.hashlock) {
    throw new Error(
      "El depósito todavía no cuenta con comprobante confirmado para respaldar."
    );
  }

  return {
    schemaVersion: 1,
    dealId: params.deal.id,
    dealTitle: params.deal.title,
    exportedAt: params.exportedAt ?? new Date().toISOString(),
    chainId: params.deal.chainId,
    rpcUrl: params.deal.rpcUrl,
    htlcContractAddress: getAddress(params.deal.htlcContractAddress),
    lockId: params.leg.lockId.toLowerCase() as `0x${string}`,
    hashlock: params.leg.hashlock.toLowerCase() as `0x${string}`,
    timelock: params.leg.timelockUnix,
    sender: getAddress(params.leg.sender),
    recipient: getAddress(params.leg.recipient),
    token: getAddress(params.leg.token),
    amount: params.leg.amountWei,
  };
}

export function getRecoveryBackupFilename(dealId: string): string {
  const safeId = dealId.replace(/[^a-zA-Z0-9_-]/g, "-");
  return `respaldo-trato-${safeId}.json`;
}

export function serializeRecoveryBackup(backup: DealRecoveryBackup): string {
  return JSON.stringify(backup, null, 2);
}

/**
 * Valida que un objeto JSON de respaldo cumple `UI-REC-001` y no contiene
 * campos secretos o claves privadas.
 */
export function parseRecoveryBackup(rawJson: string): DealRecoveryBackup {
  let parsed: unknown;
  try {
    parsed = JSON.parse(rawJson);
  } catch {
    throw new Error("El archivo no es un JSON válido de respaldo.");
  }

  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
    throw new Error("El archivo de respaldo tiene una estructura inválida.");
  }

  const record = parsed as Record<string, unknown>;
  for (const key of Object.keys(record)) {
    if (FORBIDDEN_BACKUP_KEYS.has(key.toLowerCase())) {
      throw new Error(
        "El archivo contiene campos sensibles no permitidos en un respaldo público."
      );
    }
  }

  const requiredStrings = [
    "rpcUrl",
    "htlcContractAddress",
    "lockId",
    "hashlock",
    "sender",
    "recipient",
    "token",
    "amount",
  ] as const;

  for (const field of requiredStrings) {
    if (typeof record[field] !== "string" || record[field].trim().length === 0) {
      throw new Error(`Falta el campo obligatorio "${field}" en el archivo de respaldo.`);
    }
  }

  const chainId = Number(record.chainId);
  const timelock = Number(record.timelock);
  if (!Number.isSafeInteger(chainId) || chainId <= 0) {
    throw new Error("El identificador de red del respaldo no es válido.");
  }
  if (!Number.isSafeInteger(timelock) || timelock <= 0) {
    throw new Error("El plazo límite del respaldo no es válido.");
  }

  const lockId = String(record.lockId).toLowerCase();
  const hashlock = String(record.hashlock).toLowerCase();
  if (!/^0x[0-9a-f]{64}$/.test(lockId) || !/^0x[0-9a-f]{64}$/.test(hashlock)) {
    throw new Error("El código del depósito o compromiso en el respaldo no tiene formato válido.");
  }

  return {
    schemaVersion: 1,
    dealId: typeof record.dealId === "string" ? record.dealId : "respaldo-manual",
    dealTitle:
      typeof record.dealTitle === "string"
        ? record.dealTitle
        : "Depósito protegido",
    exportedAt:
      typeof record.exportedAt === "string"
        ? record.exportedAt
        : new Date().toISOString(),
    chainId,
    rpcUrl: String(record.rpcUrl),
    htlcContractAddress: getAddress(String(record.htlcContractAddress)),
    lockId: lockId as `0x${string}`,
    hashlock: hashlock as `0x${string}`,
    timelock,
    sender: getAddress(String(record.sender)),
    recipient: getAddress(String(record.recipient)),
    token: getAddress(String(record.token)),
    amount: String(record.amount),
  };
}

export function triggerRecoveryBackupDownload(backup: DealRecoveryBackup): void {
  const filename = getRecoveryBackupFilename(backup.dealId);
  const json = serializeRecoveryBackup(backup);
  const blob = new Blob([json], { type: "application/json;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.style.display = "none";
  document.body.appendChild(anchor);
  anchor.click();
  document.body.removeChild(anchor);
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}
