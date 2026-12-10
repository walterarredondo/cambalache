import { FORBIDDEN_UI_JARGON_REGEX } from "@cambalache/wallet";
import { formatUnits, zeroAddress } from "viem";
import type {
  DealKind,
  DealRecord,
  DealState,
  EphemeralNodeStatus,
  SettlementMode,
} from "../types/cambalache";

export interface TimelineStepDescriptor {
  id: string;
  title: string;
  description: string;
  status: "done" | "current" | "pending";
}

export interface DurationPreset {
  label: string;
  seconds: number;
  description: string;
}

export const HUMAN_DURATION_PRESETS: readonly DurationPreset[] = [
  {
    label: "3 min (prueba)",
    seconds: 180,
    description: "Ideal para probar el flujo completo o la recuperación al vencer.",
  },
  {
    label: "2 horas",
    seconds: 7200,
    description: "Recomendado para entregas presenciales el mismo día.",
  },
  {
    label: "24 horas",
    seconds: 86400,
    description: "Tiempo holgado para revisiones de bienes o servicios.",
  },
  {
    label: "3 días",
    seconds: 259200,
    description: "Para trabajos o entregas que requieren varios días.",
  },
] as const;

export function mapDealKindToDefaultMode(kind: DealKind): SettlementMode {
  switch (kind) {
    case "bien":
      return "pago_con_garantia";
    case "servicio":
      return "garantia_mutua";
    case "activo_por_activo":
      return "intercambio";
  }
}

export function getDealKindLabel(kind: DealKind): string {
  switch (kind) {
    case "bien":
      return "Un bien";
    case "servicio":
      return "Un servicio";
    case "activo_por_activo":
      return "Intercambio directo de activos";
  }
}

export function getSettlementModeHumanLabel(mode: SettlementMode): string {
  switch (mode) {
    case "pago_con_garantia":
      return "Pago protegido con garantía de entrega";
    case "garantia_mutua":
      return "Garantía mutua de cumplimiento";
    case "intercambio":
      return "Intercambio directo simultáneo";
  }
}

export function getLegRoleLabels(mode: SettlementMode): {
  legALabel: string;
  legBLabel: string;
} {
  switch (mode) {
    case "pago_con_garantia":
      return {
        legALabel: "Pago acordado (Comprador)",
        legBLabel: "Garantía de cumplimiento (Vendedor)",
      };
    case "garantia_mutua":
      return {
        legALabel: "Tu garantía de compromiso",
        legBLabel: "Garantía de la otra parte",
      };
    case "intercambio":
      return {
        legALabel: "Activo que entregas",
        legBLabel: "Activo que recibes",
      };
  }
}

/**
 * Traducción obligatoria en lenguaje cotidiano (CAMB-PRIN-007, UI-LANG-001).
 */
export function getDealHumanStatus(deal: DealRecord): string {
  switch (deal.state) {
    case "DRAFT":
      return `Esperando a que ${deal.partyBAlias} acepte el acuerdo`;
    case "ACCEPTED":
      return "Acuerdo aceptado. Preparando cámara privada del trato";
    case "AHB_READY":
      return "Cámara privada lista para proteger los acuerdos";
    case "SHARES_PENDING":
      return "Preparando la verificación privada automática entre nodos temporales";
    case "MPC_VERIFYING":
      return "Verificación privada automática entre nodos temporales en curso";
    case "FUNDING_PENDING":
      return "Protegiendo los fondos en depósito protegido";
    case "AWAITING_VERIFIER":
      return `Esperando a ${deal.verifierAlias}`;
    case "APPROVED":
    case "RELEASED":
      return "¡Trato aprobado! Ya puedes completar tu cobro";
    case "REJECTED":
      return "El verificador rechazó el trato. Recuperarás lo tuyo al vencer el plazo";
    case "EXPIRED":
      return "El plazo límite venció sin aprobación. Puedes recuperar tus fondos";
    case "ABORTED":
      return "Trato cancelado antes de completarse";
    case "DELETING_SELF":
      return "Borrando infraestructura temporal... sin rastro";
    case "DESTROYED":
      if (deal.verdictDecision === 1) {
        return "Trato completado y cámara privada destruida sin rastro";
      }
      if (deal.verdictDecision === 2) {
        return "Trato rechazado y cámara privada destruida sin rastro";
      }
      return "Trato cerrado y cámara privada destruida sin rastro";
  }
}

export function getEphemeralNodeStatusLabel(status: EphemeralNodeStatus): string {
  switch (status) {
    case "pending":
      return "En espera";
    case "active":
      return "Activo";
    case "wiping":
      return "Borrando memoria";
    case "destroyed":
      return "Destruido y eliminado";
  }
}

function getTimelineStepIndex(state: DealState): number {
  switch (state) {
    case "DRAFT":
    case "ACCEPTED":
      return 0;
    case "AHB_READY":
    case "SHARES_PENDING":
    case "MPC_VERIFYING":
      return 1;
    case "FUNDING_PENDING":
      return 2;
    case "AWAITING_VERIFIER":
      return 3;
    case "APPROVED":
    case "RELEASED":
    case "REJECTED":
    case "EXPIRED":
    case "ABORTED":
      return 4;
    case "DELETING_SELF":
    case "DESTROYED":
      return 5;
  }
}

/**
 * Línea de tiempo cotidiana de 6 pasos para `/tratos/:id`.
 */
export function buildDealTimeline(deal: DealRecord): TimelineStepDescriptor[] {
  const activeIdx = getTimelineStepIndex(deal.state);
  const allDone = deal.state === "DESTROYED";

  const definitions: Array<{ id: string; title: string; description: string }> = [
    {
      id: "agreement",
      title: "Acuerdo entre las partes",
      description: `${deal.partyAAlias} y ${deal.partyBAlias} confirman los términos del trato.`,
    },
    {
      id: "chamber",
      title: "Preparando cámara privada del trato",
      description:
        "Verificación privada automática entre nodos temporales que se destruirán al terminar.",
    },
    {
      id: "funding",
      title: "Protegiendo los fondos",
      description:
        "Cada parte asegura su depósito protegido directamente desde su billetera, sin intermediarios.",
    },
    {
      id: "verifier",
      title: "Esperando al verificador",
      description: `Esperando a ${deal.verifierAlias} para revisar la condición acordada.`,
    },
    {
      id: "closing",
      title: "Cierre del trato",
      description:
        deal.verdictDecision === 1
          ? "¡Trato aprobado! Ya puedes completar tu cobro."
          : deal.verdictDecision === 2
            ? "El verificador rechazó el trato. Recuperarás lo tuyo al vencer el plazo."
            : "Si se aprueba se liberan ambas partes a la vez; si no, cada persona recupera lo suyo al vencer el plazo.",
    },
    {
      id: "vanish",
      title: "Sin rastro al terminar",
      description:
        deal.state === "DESTROYED"
          ? "Infraestructura temporal destruida y eliminada por completo."
          : "Borrando infraestructura temporal... sin rastro al concluir el trato.",
    },
  ];

  return definitions.map((step, index) => {
    let status: "done" | "current" | "pending";
    if (allDone || index < activeIdx) {
      status = "done";
    } else if (index === activeIdx) {
      status = "current";
    } else {
      status = "pending";
    }
    return {
      ...step,
      status,
    };
  });
}

export function shortenAddress(address: string): string {
  if (!address || address.length < 12) {
    return address;
  }
  return `${address.slice(0, 6)}...${address.slice(-4)}`;
}

export function formatAssetAmount(
  amountWei: string | bigint,
  decimals: number,
  symbol: string
): string {
  try {
    const value = typeof amountWei === "bigint" ? amountWei : BigInt(amountWei);
    const formatted = formatUnits(value, decimals);
    const [whole, frac] = formatted.split(".");
    if (!frac) {
      return `${whole} ${symbol}`;
    }
    const trimmed = frac.slice(0, 6).replace(/0+$/, "");
    return trimmed ? `${whole}.${trimmed} ${symbol}` : `${whole} ${symbol}`;
  } catch {
    return `0 ${symbol}`;
  }
}

export function formatCountdownSeconds(remainingSeconds: number): string {
  if (remainingSeconds <= 0) {
    return "Plazo cumplido";
  }
  const days = Math.floor(remainingSeconds / 86400);
  const hours = Math.floor((remainingSeconds % 86400) / 3600);
  const mins = Math.floor((remainingSeconds % 3600) / 60);
  const secs = Math.floor(remainingSeconds % 60);

  const parts: string[] = [];
  if (days > 0) parts.push(`${days} d`);
  if (hours > 0) parts.push(`${hours} h`);
  if (mins > 0) parts.push(`${mins} min`);
  if (days === 0 && hours === 0) parts.push(`${secs} s`);
  return parts.join(" ");
}

export function isNativeAsset(tokenAddress: string): boolean {
  return tokenAddress.toLowerCase() === zeroAddress;
}

/**
 * Construye el mensaje EIP-4361 (SIWE) en español cotidiano según sección 5.5.
 */
export function buildSiweMessage(params: {
  domain: string;
  address: `0x${string}`;
  statement: string;
  uri: string;
  chainId: number;
  nonce: string;
  issuedAt?: string;
  expirationTime?: string;
}): string {
  const issuedAt = params.issuedAt ?? new Date().toISOString();
  const expirationTime =
    params.expirationTime ?? new Date(Date.now() + 5 * 60 * 1000).toISOString();

  return [
    `${params.domain} te solicita iniciar sesión con tu cuenta:`,
    params.address,
    "",
    params.statement,
    "",
    `URI: ${params.uri}`,
    `Version: 1`,
    `Chain ID: ${params.chainId}`,
    `Nonce: ${params.nonce}`,
    `Issued At: ${issuedAt}`,
    `Expiration Time: ${expirationTime}`,
  ].join("\n");
}

/**
 * Garantiza que ningún mensaje de error proveniente de red o billetera introduzca
 * jerga técnica prohibida en pantallas principales (`CAMB-PRIN-007`, `UI-LANG-001`).
 */
export function sanitizeHumanError(err: unknown, fallback: string): string {
  if (
    typeof err === "object" &&
    err !== null &&
    "humanMessage" in err &&
    typeof (err as { humanMessage?: unknown }).humanMessage === "string"
  ) {
    const candidate = (err as { humanMessage: string }).humanMessage;
    if (!FORBIDDEN_UI_JARGON_REGEX.test(candidate)) {
      return candidate;
    }
  }

  if (err instanceof Error && err.message) {
    if (!FORBIDDEN_UI_JARGON_REGEX.test(err.message) && err.message.length <= 220) {
      return err.message;
    }
  }

  return fallback;
}
