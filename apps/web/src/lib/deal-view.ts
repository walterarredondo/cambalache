import type { DealLeg, DealRecord, DealState, SettlementMode } from "../types/cambalache";
import { formatAssetAmount } from "./human-copy";

/**
 * Vista orientada a la persona usuaria de un trato: quién es, qué le toca hacer
 * y a quién se está esperando. Todo en lenguaje cotidiano (`CAMB-PRIN-007`).
 */

export type DealRole = "partyA" | "partyB" | "verifier" | "none";

export function getMyRole(deal: DealRecord, address?: string | null): DealRole {
  const me = (address ?? "").toLowerCase();
  if (!me) return "none";
  if (deal.partyA.toLowerCase() === me) return "partyA";
  if (deal.partyB.toLowerCase() === me) return "partyB";
  if (deal.verifier.toLowerCase() === me) return "verifier";
  return "none";
}

/** Nombre del rol de cada parte según el tipo de trato. */
export function getRoleNames(mode: SettlementMode): { a: string; b: string } {
  switch (mode) {
    case "pago_con_garantia":
      return { a: "Comprador", b: "Vendedor" };
    case "garantia_mutua":
      return { a: "Cliente", b: "Proveedor" };
    case "intercambio":
      return { a: "Parte que propone", b: "Contraparte" };
  }
}

export function getRoleLabel(deal: DealRecord, role: DealRole): string {
  const names = getRoleNames(deal.settlementMode);
  switch (role) {
    case "partyA":
      return names.a;
    case "partyB":
      return names.b;
    case "verifier":
      return "Verificador";
    case "none":
      return "";
  }
}

/** Qué representa cada depósito para personas no técnicas. */
export function describeLeg(deal: DealRecord, key: "A" | "B"): string {
  switch (deal.settlementMode) {
    case "pago_con_garantia":
      return key === "A" ? "Pago" : "Garantía de entrega";
    case "garantia_mutua":
      return key === "A" ? "Garantía del cliente" : "Garantía del proveedor";
    case "intercambio":
      return key === "A" ? `Aporte de ${deal.partyAAlias}` : `Aporte de ${deal.partyBAlias}`;
  }
}

/** Qué pasa con cada depósito si el Verificador aprueba. */
export function describeLegOutcome(deal: DealRecord, key: "A" | "B"): string {
  const leg = key === "A" ? deal.legA : deal.legB;
  const recipientIsSender = leg.recipient.toLowerCase() === leg.sender.toLowerCase();
  const recipientName =
    leg.recipient.toLowerCase() === deal.partyA.toLowerCase()
      ? deal.partyAAlias
      : deal.partyBAlias;
  if (recipientIsSender) {
    return `Si se aprueba, vuelve a ${recipientName}`;
  }
  return `Si se aprueba, lo recibe ${recipientName}`;
}

export function legAmountLabel(leg: DealLeg): string {
  return formatAssetAmount(leg.amountWei, leg.tokenDecimals, leg.tokenSymbol);
}

/** Suma montos de la misma moneda: «0.6 ETH» en lugar de «0.5 ETH + 0.1 ETH». */
export function sumLegAmounts(legs: readonly DealLeg[]): string {
  const totals = new Map<string, { amount: bigint; decimals: number; symbol: string }>();
  for (const leg of legs) {
    const key = leg.token.toLowerCase();
    const prev = totals.get(key);
    totals.set(key, {
      amount: (prev?.amount ?? 0n) + BigInt(leg.amountWei),
      decimals: leg.tokenDecimals,
      symbol: leg.tokenSymbol,
    });
  }
  return [...totals.values()]
    .map((t) => formatAssetAmount(t.amount, t.decimals, t.symbol))
    .join(" + ");
}

/** Depósitos que debe hacer la persona actual (es quien envía el dinero). */
export function getMyFundingLegs(
  deal: DealRecord,
  address?: string | null
): Array<{ key: "A" | "B"; leg: DealLeg }> {
  const me = (address ?? "").toLowerCase();
  if (!me) return [];
  const out: Array<{ key: "A" | "B"; leg: DealLeg }> = [];
  if (deal.legA.sender.toLowerCase() === me) out.push({ key: "A", leg: deal.legA });
  if (deal.legB.sender.toLowerCase() === me) out.push({ key: "B", leg: deal.legB });
  return out;
}

/** Depósitos que la persona actual cobra si el trato se aprueba. */
export function getMyClaimLegs(
  deal: DealRecord,
  address?: string | null
): Array<{ key: "A" | "B"; leg: DealLeg }> {
  const me = (address ?? "").toLowerCase();
  if (!me) return [];
  const out: Array<{ key: "A" | "B"; leg: DealLeg }> = [];
  if (deal.legA.recipient.toLowerCase() === me) out.push({ key: "A", leg: deal.legA });
  if (deal.legB.recipient.toLowerCase() === me) out.push({ key: "B", leg: deal.legB });
  return out;
}

/**
 * Piernas cuyo secreto debe preparar esta persona en su navegador (tabla 4.1).
 * El navegador genera el secreto, lo divide y lo cifra para cada nodo temporal.
 */
export function getLegsToPrepare(deal: DealRecord, address?: string | null): Array<"A" | "B"> {
  const role = getMyRole(deal, address);
  let legs: Array<"A" | "B"> = [];
  switch (deal.settlementMode) {
    case "pago_con_garantia":
      legs = role === "partyA" ? ["A", "B"] : [];
      break;
    case "intercambio":
      legs = role === "partyA" ? ["A"] : role === "partyB" ? ["B"] : [];
      break;
    case "garantia_mutua":
      legs = role === "partyA" ? ["B"] : role === "partyB" ? ["A"] : [];
      break;
  }
  return legs.filter((key) =>
    key === "A" ? !deal.legA.sharesSubmitted : !deal.legB.sharesSubmitted
  );
}

/** Persona(s) que todavía deben preparar el trato. */
function pendingPreparers(deal: DealRecord): string[] {
  const missing: string[] = [];
  const needA = !deal.legA.sharesSubmitted;
  const needB = !deal.legB.sharesSubmitted;
  switch (deal.settlementMode) {
    case "pago_con_garantia":
      if (needA || needB) missing.push(deal.partyAAlias);
      break;
    case "intercambio":
      if (needA) missing.push(deal.partyAAlias);
      if (needB) missing.push(deal.partyBAlias);
      break;
    case "garantia_mutua":
      if (needB) missing.push(deal.partyAAlias);
      if (needA) missing.push(deal.partyBAlias);
      break;
  }
  return missing;
}

function pendingFunders(deal: DealRecord): string[] {
  const names: string[] = [];
  for (const leg of [deal.legA, deal.legB]) {
    if (leg.funded) continue;
    const name =
      leg.sender.toLowerCase() === deal.partyA.toLowerCase()
        ? deal.partyAAlias
        : deal.partyBAlias;
    if (!names.includes(name)) names.push(name);
  }
  return names;
}

function joinNames(names: string[]): string {
  if (names.length <= 1) return names[0] ?? "";
  return `${names.slice(0, -1).join(", ")} y ${names[names.length - 1]}`;
}

export type NextStepKind =
  | "accept"
  | "prepare"
  | "fund"
  | "verify"
  | "claim"
  | "refund"
  | "wait"
  | "done";

export interface NextStep {
  kind: NextStepKind;
  /** Título corto: lo que la persona debe saber en un vistazo. */
  title: string;
  /** Una frase de contexto. */
  detail: string;
  /** Si es `true`, la persona actual tiene una acción pendiente. */
  isMyTurn: boolean;
}

const PREPARE_STATES: DealState[] = ["ACCEPTED", "AHB_READY", "SHARES_PENDING", "MPC_VERIFYING"];

/**
 * Resume en una sola tarjeta qué sigue para la persona que mira el trato.
 */
export function getNextStep(deal: DealRecord, address?: string | null): NextStep {
  const role = getMyRole(deal, address);
  const isParty = role === "partyA" || role === "partyB";

  switch (deal.state) {
    case "DRAFT":
      if (role === "partyB") {
        return {
          kind: "accept",
          title: "Revisa y acepta el trato",
          detail: `${deal.partyAAlias} te propuso este acuerdo. Lee las condiciones y acéptalo para continuar.`,
          isMyTurn: true,
        };
      }
      return {
        kind: "wait",
        title: `Esperando a que ${deal.partyBAlias} acepte`,
        detail: "Comparte el enlace de esta página para que pueda revisarlo.",
        isMyTurn: false,
      };

    case "ACCEPTED":
    case "AHB_READY":
    case "SHARES_PENDING":
    case "MPC_VERIFYING": {
      if (isParty && getLegsToPrepare(deal, address).length > 0) {
        return {
          kind: "prepare",
          title: "Asegura el trato",
          detail:
            "Tu navegador genera las llaves de liberación del trato y las reparte cifradas. Solo te pedirá firmar; no se mueve dinero.",
          isMyTurn: true,
        };
      }
      const missing = pendingPreparers(deal);
      if (missing.length > 0 && deal.state !== "MPC_VERIFYING") {
        return {
          kind: "wait",
          title: `Esperando a que ${joinNames(missing)} asegure el trato`,
          detail: "Es una firma rápida desde su billetera.",
          isMyTurn: false,
        };
      }
      return {
        kind: "wait",
        title: "Comprobando el trato en privado…",
        detail: "Los nodos temporales verifican las llaves sin verlas. Tarda unos segundos.",
        isMyTurn: false,
      };
    }

    case "FUNDING_PENDING": {
      const mine = getMyFundingLegs(deal, address).filter((l) => !l.leg.funded);
      if (mine.length > 0) {
        const amounts = sumLegAmounts(mine.map((l) => l.leg));
        return {
          kind: "fund",
          title: `Deposita ${amounts}`,
          detail:
            "El dinero queda bloqueado en un contrato público que nadie controla. Si el trato no se aprueba, lo recuperas al vencer el plazo.",
          isMyTurn: true,
        };
      }
      return {
        kind: "wait",
        title: `Esperando el depósito de ${joinNames(pendingFunders(deal))}`,
        detail: "Tu depósito ya está protegido.",
        isMyTurn: false,
      };
    }

    case "AWAITING_VERIFIER":
      if (role === "verifier") {
        return {
          kind: "verify",
          title: "Te toca decidir",
          detail: "Revisa la entrega en persona y responde: aprobar o rechazar.",
          isMyTurn: true,
        };
      }
      return {
        kind: "wait",
        title: `Esperando a ${deal.verifierAlias}`,
        detail: "Ambos depósitos están protegidos. Falta la revisión del Verificador.",
        isMyTurn: false,
      };

    case "APPROVED":
    case "RELEASED": {
      const toClaim = getMyClaimLegs(deal, address).filter((l) => !l.leg.claimed);
      if (toClaim.length > 0) {
        const amounts = sumLegAmounts(toClaim.map((l) => l.leg));
        return {
          kind: "claim",
          title: `¡Aprobado! Cobra ${amounts}`,
          detail: "El cobro llega directo a tu billetera.",
          isMyTurn: true,
        };
      }
      return {
        kind: "wait",
        title: "¡Trato aprobado!",
        detail: "Esperando a que se complete el cobro. Después se borra todo sin rastro.",
        isMyTurn: false,
      };
    }

    case "REJECTED":
    case "EXPIRED": {
      const refundable = getMyFundingLegs(deal, address).filter(
        (l) => l.leg.funded && !l.leg.claimed && !l.leg.refunded
      );
      const title =
        deal.state === "REJECTED" ? "El Verificador rechazó el trato" : "El plazo venció sin aprobación";
      if (refundable.length > 0) {
        return {
          kind: "refund",
          title,
          detail: "Recupera tu depósito completo cuando termine el plazo.",
          isMyTurn: true,
        };
      }
      return {
        kind: "done",
        title,
        detail: "Cada persona recupera el 100 % de lo que depositó.",
        isMyTurn: false,
      };
    }

    case "ABORTED":
      return {
        kind: "done",
        title: "Trato cancelado",
        detail: "No se movió dinero.",
        isMyTurn: false,
      };

    case "DELETING_SELF":
      return {
        kind: "wait",
        title: "Borrando todo sin dejar rastro…",
        detail: "La sala privada temporal de este trato se está destruyendo.",
        isMyTurn: false,
      };

    case "DESTROYED": {
      // Rechazado o vencido: la sala se borra, pero cada depósito se sigue recuperando en la red.
      const refundable =
        deal.verdictDecision === 1
          ? []
          : getMyFundingLegs(deal, address).filter(
              (l) => l.leg.funded && !l.leg.claimed && !l.leg.refunded
            );
      if (refundable.length > 0) {
        return {
          kind: "refund",
          title: deal.verdictDecision === 2 ? "El Verificador rechazó el trato" : "El trato se cerró sin aprobación",
          detail: "Recupera tu depósito completo cuando termine el plazo.",
          isMyTurn: true,
        };
      }
      return {
        kind: "done",
        title:
          deal.verdictDecision === 1
            ? "Trato completado"
            : deal.verdictDecision === 2
              ? "Trato rechazado y cerrado"
              : "Trato cerrado",
        detail: "La sala privada temporal se destruyó sin dejar rastro.",
        isMyTurn: false,
      };
    }
  }
}

const REFUND_KEY = "cambalache.refunds";

/** Recuerda en este navegador qué depósitos ya se recuperaron (el servidor no los rastrea). */
export function markLegRefunded(dealId: string, leg: "A" | "B"): void {
  try {
    const all = JSON.parse(localStorage.getItem(REFUND_KEY) ?? "{}") as Record<string, string[]>;
    all[dealId] = [...new Set([...(all[dealId] ?? []), leg])];
    localStorage.setItem(REFUND_KEY, JSON.stringify(all));
  } catch {
    /* almacenamiento no disponible */
  }
}

export function withLocalRefunds(deal: DealRecord): DealRecord {
  try {
    const legs = (JSON.parse(localStorage.getItem(REFUND_KEY) ?? "{}") as Record<string, string[]>)[deal.id];
    if (!legs?.length) return deal;
    return {
      ...deal,
      legA: legs.includes("A") ? { ...deal.legA, refunded: true } : deal.legA,
      legB: legs.includes("B") ? { ...deal.legB, refunded: true } : deal.legB,
    };
  } catch {
    return deal;
  }
}

export function isPreparing(state: DealState): boolean {
  return PREPARE_STATES.includes(state);
}

export const TERMINAL_STATES: ReadonlySet<DealState> = new Set<DealState>([
  "DESTROYED",
  "ABORTED",
]);

/** Etiqueta corta de estado para listas y chips. */
export function getStatusChip(deal: DealRecord): { label: string; tone: "info" | "action" | "success" | "danger" | "muted" } {
  switch (deal.state) {
    case "DRAFT":
      return { label: "Por aceptar", tone: "info" };
    case "ACCEPTED":
    case "AHB_READY":
    case "SHARES_PENDING":
    case "MPC_VERIFYING":
      return { label: "Preparando", tone: "info" };
    case "FUNDING_PENDING":
      return { label: "Depósitos", tone: "info" };
    case "AWAITING_VERIFIER":
      return { label: "En revisión", tone: "info" };
    case "APPROVED":
    case "RELEASED":
      return { label: "Aprobado", tone: "success" };
    case "REJECTED":
      return { label: "Rechazado", tone: "danger" };
    case "EXPIRED":
      return { label: "Plazo vencido", tone: "danger" };
    case "ABORTED":
      return { label: "Cancelado", tone: "muted" };
    case "DELETING_SELF":
      return { label: "Cerrando", tone: "muted" };
    case "DESTROYED":
      return deal.verdictDecision === 1
        ? { label: "Completado", tone: "success" }
        : { label: "Cerrado", tone: "muted" };
  }
}

/** Pasos visibles del progreso (6 etapas, alineadas con `buildDealTimeline`). */
export const PROGRESS_STEPS = [
  "Acuerdo",
  "Preparación",
  "Depósitos",
  "Revisión",
  "Cobro",
  "Sin rastro",
] as const;
