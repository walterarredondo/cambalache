import {
  ANVIL_CHAIN_ID,
  computeDealCommitment,
  getAnvilDevAccount,
  verifyVerdictSignature,
} from "@cambalache/wallet";
import { getAddress, verifyMessage, zeroAddress } from "viem";
import {
  bytesToHexPlain,
  computeSha256Hex,
  decryptShareEnvelope,
  generateX25519Keypair,
  reconstructXss,
  wipeBytes,
  type XssShare,
} from "../crypto/local-secrets";
import type {
  AuthNonceResponse,
  AuthenticatedUser,
  CreateDealRequest,
  DealKind,
  DealLeg,
  DealRecord,
  DealReleaseResponse,
  DealSseEvent,
  EphemeralNodeInfo,
  RegisterHtlcRequest,
  ServerPublicConfig,
  SettlementMode,
  SubmitShareRequest,
  SubmitVerdictRequest,
} from "../types/cambalache";

export interface CambalacheApiClient {
  readonly mode: "http" | "demo";
  getConfig(): Promise<ServerPublicConfig>;
  requestNonce(): Promise<AuthNonceResponse>;
  verifySiwe(payload: {
    message: string;
    signature: `0x${string}`;
  }): Promise<AuthenticatedUser>;
  getMe(): Promise<AuthenticatedUser | null>;
  updateProfile(displayName: string): Promise<AuthenticatedUser>;
  logout(): Promise<void>;
  listDeals(): Promise<DealRecord[]>;
  getDeal(dealId: string): Promise<DealRecord>;
  createDeal(payload: CreateDealRequest): Promise<DealRecord>;
  acceptDeal(dealId: string): Promise<DealRecord>;
  cancelDeal(dealId: string): Promise<DealRecord>;
  submitEncryptedShare(
    dealId: string,
    partyId: 0 | 1 | 2,
    payload: SubmitShareRequest
  ): Promise<DealRecord>;
  registerHtlc(dealId: string, payload: RegisterHtlcRequest): Promise<DealRecord>;
  submitVerdict(
    dealId: string,
    payload: SubmitVerdictRequest
  ): Promise<DealRecord>;
  getReleaseShares(dealId: string): Promise<DealReleaseResponse>;
  ackRelease(
    dealId: string,
    payload: { leg: "A" | "B"; txHash?: `0x${string}`; signature?: `0x${string}` }
  ): Promise<DealRecord>;
  subscribeDealEvents(
    dealId: string,
    listener: (event: DealSseEvent) => void
  ): () => void;
}

export class ApiRequestError extends Error {
  readonly status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = "ApiRequestError";
    this.status = status;
  }
}

/**
 * Cliente HTTP + SSE conforme a sección 5.5 (`cambalache-server`).
 * Nunca envía secretos en claro al servidor (`UI-FLOW-001`).
 */
export class HttpCambalacheApiClient implements CambalacheApiClient {
  readonly mode = "http" as const;
  private readonly baseUrl: string;

  constructor(baseUrl = "") {
    this.baseUrl = baseUrl.replace(/\/+$/, "");
  }

  private url(path: string): string {
    return `${this.baseUrl}${path}`;
  }

  private async requestJson<T>(
    path: string,
    init: RequestInit = {}
  ): Promise<T> {
    const response = await fetch(this.url(path), {
      ...init,
      credentials: "include",
      headers: {
        "Content-Type": "application/json",
        ...(init.headers ?? {}),
      },
    });

    if (!response.ok) {
      let msg = `No se pudo completar la operación (código ${response.status}).`;
      try {
        const body = (await response.json()) as { error?: string; message?: string };
        if (typeof body.error === "string" && body.error.trim().length > 0) {
          msg = body.error;
        } else if (typeof body.message === "string" && body.message.trim().length > 0) {
          msg = body.message;
        }
      } catch {
        // Sin cuerpo JSON.
      }
      throw new ApiRequestError(response.status, msg);
    }

    if (response.status === 204) {
      return undefined as T;
    }

    return (await response.json()) as T;
  }

  getConfig(): Promise<ServerPublicConfig> {
    return this.requestJson<ServerPublicConfig>("/api/v1/config", {
      method: "GET",
    });
  }

  requestNonce(): Promise<AuthNonceResponse> {
    return this.requestJson<AuthNonceResponse>("/api/v1/auth/nonce", {
      method: "POST",
      body: JSON.stringify({}),
    });
  }

  verifySiwe(payload: {
    message: string;
    signature: `0x${string}`;
  }): Promise<AuthenticatedUser> {
    return this.requestJson<AuthenticatedUser>("/api/v1/auth/verify", {
      method: "POST",
      body: JSON.stringify(payload),
    });
  }

  async getMe(): Promise<AuthenticatedUser | null> {
    try {
      return await this.requestJson<AuthenticatedUser>("/api/v1/auth/me", {
        method: "GET",
      });
    } catch (err) {
      if (err instanceof ApiRequestError && err.status === 401) {
        return null;
      }
      throw err;
    }
  }

  updateProfile(displayName: string): Promise<AuthenticatedUser> {
    return this.requestJson<AuthenticatedUser>("/api/v1/auth/profile", {
      method: "PATCH",
      body: JSON.stringify({ displayName }),
    });
  }

  async logout(): Promise<void> {
    await this.requestJson<void>("/api/v1/auth/logout", {
      method: "POST",
      body: JSON.stringify({}),
    });
  }

  listDeals(): Promise<DealRecord[]> {
    return this.requestJson<DealRecord[]>("/api/v1/deals", { method: "GET" });
  }

  getDeal(dealId: string): Promise<DealRecord> {
    return this.requestJson<DealRecord>(
      `/api/v1/deals/${encodeURIComponent(dealId)}`,
      { method: "GET" }
    );
  }

  createDeal(payload: CreateDealRequest): Promise<DealRecord> {
    return this.requestJson<DealRecord>("/api/v1/deals", {
      method: "POST",
      body: JSON.stringify(payload),
    });
  }

  acceptDeal(dealId: string): Promise<DealRecord> {
    return this.requestJson<DealRecord>(
      `/api/v1/deals/${encodeURIComponent(dealId)}/accept`,
      { method: "POST", body: JSON.stringify({}) }
    );
  }

  cancelDeal(dealId: string): Promise<DealRecord> {
    return this.requestJson<DealRecord>(
      `/api/v1/deals/${encodeURIComponent(dealId)}/cancel`,
      { method: "POST", body: JSON.stringify({}) }
    );
  }

  submitEncryptedShare(
    dealId: string,
    partyId: 0 | 1 | 2,
    payload: SubmitShareRequest
  ): Promise<DealRecord> {
    return this.requestJson<DealRecord>(
      `/api/v1/deals/${encodeURIComponent(dealId)}/ahb/node/${partyId}/shares`,
      {
        method: "POST",
        body: JSON.stringify(payload),
      }
    );
  }

  registerHtlc(
    dealId: string,
    payload: RegisterHtlcRequest
  ): Promise<DealRecord> {
    return this.requestJson<DealRecord>(
      `/api/v1/deals/${encodeURIComponent(dealId)}/htlcs`,
      {
        method: "POST",
        body: JSON.stringify(payload),
      }
    );
  }

  submitVerdict(
    dealId: string,
    payload: SubmitVerdictRequest
  ): Promise<DealRecord> {
    return this.requestJson<DealRecord>(
      `/api/v1/deals/${encodeURIComponent(dealId)}/verdict`,
      {
        method: "POST",
        body: JSON.stringify(payload),
      }
    );
  }

  getReleaseShares(dealId: string): Promise<DealReleaseResponse> {
    return this.requestJson<DealReleaseResponse>(
      `/api/v1/deals/${encodeURIComponent(dealId)}/release`,
      { method: "GET" }
    );
  }

  ackRelease(
    dealId: string,
    payload: { leg: "A" | "B"; txHash?: `0x${string}`; signature?: `0x${string}` }
  ): Promise<DealRecord> {
    return this.requestJson<DealRecord>(
      `/api/v1/deals/${encodeURIComponent(dealId)}/ack-release`,
      {
        method: "POST",
        body: JSON.stringify(payload),
      }
    );
  }

  subscribeDealEvents(
    dealId: string,
    listener: (event: DealSseEvent) => void
  ): () => void {
    if (typeof EventSource === "undefined") {
      return () => {};
    }

    const source = new EventSource(
      this.url(`/api/v1/deals/${encodeURIComponent(dealId)}/events`),
      { withCredentials: true }
    );

    const handleMessage = (ev: MessageEvent<string>) => {
      try {
        const parsed = JSON.parse(ev.data) as DealSseEvent;
        listener(parsed);
      } catch {
        // Evento malformado ignorado.
      }
    };

    const eventTypes: DealSseEvent["type"][] = [
      "DEAL_UPDATED",
      "MPC_VERIFIED",
      "HTLCS_LOCKED",
      "RELEASED",
      "REJECTED",
      "EXPIRED",
      "AHB_NODE_SELF_DESTRUCTING",
      "AHB_CLUSTER_DESTROYED",
    ];

    source.addEventListener("message", handleMessage);
    for (const type of eventTypes) {
      source.addEventListener(type, handleMessage as EventListener);
    }

    return () => {
      source.removeEventListener("message", handleMessage);
      for (const type of eventTypes) {
        source.removeEventListener(type, handleMessage as EventListener);
      }
      source.close();
    };
  }
}

interface DemoNodeRamState {
  partyId: 0 | 1 | 2;
  x25519PrivateKey: Uint8Array;
  x25519PublicKeyHex: string;
  ed25519PublicKeyHex: string;
  shareLegA?: Uint8Array;
  shareLegB?: Uint8Array;
}

const DEMO_HTLC_CONTRACT =
  "0x5FbDB2315678afecb367f032d93F642f64180aa3" as const;
const DEMO_USDC_CONTRACT =
  "0xe7f1725E7734CE288F8367e1Bb143E90bb3F0512" as const;

export const DEMO_DEV_ADDRESSES = {
  ana: getAddress(getAnvilDevAccount(0).address),
  beto: getAddress(getAnvilDevAccount(1).address),
  carlos: getAddress(getAnvilDevAccount(2).address),
} as const;

function cloneDeal(deal: DealRecord): DealRecord {
  return {
    ...deal,
    legA: { ...deal.legA },
    legB: { ...deal.legB },
    nodes: deal.nodes.map((node) => ({ ...node })),
  };
}

function makeShortId(dealId: string): string {
  return dealId.replace(/[^a-zA-Z0-9]/g, "").slice(-6).toLowerCase() || "demo01";
}

function createEphemeralDemoCluster(dealId: string): {
  nodes: EphemeralNodeInfo[];
  ramNodes: DemoNodeRamState[];
} {
  const shortId = makeShortId(dealId);
  const nodes: EphemeralNodeInfo[] = [];
  const ramNodes: DemoNodeRamState[] = [];

  for (const partyId of [0, 1, 2] as const) {
    const kp = generateX25519Keypair();
    const fakeEd = bytesToHexPlain(kp.publicKey).split("").reverse().join("");
    ramNodes.push({
      partyId,
      x25519PrivateKey: kp.privateKey,
      x25519PublicKeyHex: kp.publicKeyHex,
      ed25519PublicKeyHex: fakeEd,
    });
    nodes.push({
      partyId,
      label: `Nodo temporal ${partyId + 1}`,
      containerId: `cambalache-ahb-${shortId}-n${partyId}`,
      x25519Pubkey: kp.publicKeyHex,
      ed25519Pubkey: fakeEd,
      status: "active",
      mpcVerified: false,
    });
  }

  return { nodes, ramNodes };
}

function makeDefaultDemoConfig(overrides: Partial<ServerPublicConfig> = {}): ServerPublicConfig {
  return {
    appName: "Cambalache",
    chainId: ANVIL_CHAIN_ID,
    chainName: "Anvil Local (demostración)",
    rpcPublicUrl: "http://127.0.0.1:8545",
    htlcContractAddress: DEMO_HTLC_CONTRACT,
    supportedTokens: [
      {
        symbol: "ETH",
        name: "Ether",
        address: zeroAddress,
        decimals: 18,
        isNative: true,
      },
      {
        symbol: "tUSDC",
        name: "USDC de prueba",
        address: DEMO_USDC_CONTRACT,
        decimals: 6,
        isNative: false,
      },
    ],
    walletConnectProjectId: overrides.walletConnectProjectId,
    tangemEnabled: true,
    devWalletsEnabled: true,
    explorerUrl: "https://basescan.org",
    version: "0.1.0-lab",
    ...overrides,
  };
}

function buildLegAddresses(params: {
  mode: SettlementMode;
  partyA: `0x${string}`;
  partyB: `0x${string}`;
}): {
  legASender: `0x${string}`;
  legARecipient: `0x${string}`;
  legBSender: `0x${string}`;
  legBRecipient: `0x${string}`;
} {
  switch (params.mode) {
    case "intercambio":
      return {
        legASender: params.partyA,
        legARecipient: params.partyB,
        legBSender: params.partyB,
        legBRecipient: params.partyA,
      };
    case "pago_con_garantia":
      return {
        legASender: params.partyA,
        legARecipient: params.partyB,
        legBSender: params.partyB,
        legBRecipient: params.partyB,
      };
    case "garantia_mutua":
      return {
        legASender: params.partyA,
        legARecipient: params.partyA,
        legBSender: params.partyB,
        legBRecipient: params.partyB,
      };
  }
}

export interface DemoApiClientOptions {
  config?: Partial<ServerPublicConfig>;
  initialUser?: AuthenticatedUser | null;
  seedInitialDeals?: boolean;
  destructionStepDelayMs?: number;
}

/**
 * Cliente en memoria para probar la PoC aislada `lab/ui/web-app/` sin servidor levantado:
 * mantiene REAL la criptografía local XSS/E2EE (`X25519 + HKDF-SHA256 + ChaCha20-Poly1305`),
 * la verificación de firmas SIWE y EIP-712 (`viem`), y la destrucción secuencial `delete(self)`
 * de los 3 nodos temporales emitida por SSE.
 */
export class DemoCambalacheApiClient implements CambalacheApiClient {
  readonly mode = "demo" as const;

  private readonly config: ServerPublicConfig;
  private readonly destructionStepDelayMs: number;
  private readonly users = new Map<string, AuthenticatedUser>();
  private readonly nonces = new Set<string>();
  private readonly deals = new Map<string, DealRecord>();
  private readonly nodeRam = new Map<string, DemoNodeRamState[]>();
  private readonly sseListeners = new Map<string, Set<(event: DealSseEvent) => void>>();
  private currentUser: AuthenticatedUser | null;
  private dealCounter = 100;

  constructor(options: DemoApiClientOptions = {}) {
    this.config = makeDefaultDemoConfig(options.config);
    this.destructionStepDelayMs = options.destructionStepDelayMs ?? 280;

    const now = new Date().toISOString();
    this.users.set(DEMO_DEV_ADDRESSES.ana.toLowerCase(), {
      address: DEMO_DEV_ADDRESSES.ana,
      displayName: "Ana (Compradora)",
      createdAt: now,
    });
    this.users.set(DEMO_DEV_ADDRESSES.beto.toLowerCase(), {
      address: DEMO_DEV_ADDRESSES.beto,
      displayName: "Beto (Vendedor)",
      createdAt: now,
    });
    this.users.set(DEMO_DEV_ADDRESSES.carlos.toLowerCase(), {
      address: DEMO_DEV_ADDRESSES.carlos,
      displayName: "Carlos (Verificador)",
      createdAt: now,
    });

    this.currentUser = options.initialUser ?? null;

    if (options.seedInitialDeals !== false) {
      this.seedDemoDeals();
    }
  }

  private seedDemoDeals(): void {
    const nowSec = Math.floor(Date.now() / 1000);
    const nowIso = new Date().toISOString();

    // Ejemplo 1: Un bien — Automóvil sedán revisado por Taller Mecánico Central (en espera de verificador)
    const deal1Id = "trato-auto-01";
    const cluster1 = createEphemeralDemoCluster(deal1Id);
    for (const node of cluster1.nodes) {
      node.mpcVerified = true;
    }
    this.nodeRam.set(deal1Id, cluster1.ramNodes);
    const sampleHashA =
      "0x6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b" as const;
    const sampleHashB =
      "0xd4735e3a265e16eee03f59718b9b5d03019c07d8b6c51f90da3a666eec13ab35" as const;
    const sampleLockA =
      "0x1111111111111111111111111111111111111111111111111111111111111111" as const;
    const sampleLockB =
      "0x2222222222222222222222222222222222222222222222222222222222222222" as const;

    this.deals.set(deal1Id, {
      id: deal1Id,
      kind: "bien",
      settlementMode: "pago_con_garantia",
      title: "Automóvil sedán revisado por Taller Mecánico Central",
      description:
        "Entrega de automóvil sedán modelo 2021 con servicio reciente, factura original y dos juegos de llaves.",
      verificationCondition:
        "El taller mecánico confirmó revisión satisfactoria del motor y frenos, y se entregaron llaves y documentación en regla.",
      partyA: DEMO_DEV_ADDRESSES.ana,
      partyAAlias: "Ana (Compradora)",
      partyB: DEMO_DEV_ADDRESSES.beto,
      partyBAlias: "Beto (Vendedor)",
      verifier: DEMO_DEV_ADDRESSES.carlos,
      verifierAlias: "Carlos (Verificador)",
      chainId: this.config.chainId,
      rpcUrl: this.config.rpcPublicUrl,
      htlcContractAddress: this.config.htlcContractAddress,
      legA: {
        token: zeroAddress,
        tokenSymbol: "ETH",
        tokenDecimals: 18,
        amountWei: "1500000000000000000",
        sender: DEMO_DEV_ADDRESSES.ana,
        recipient: DEMO_DEV_ADDRESSES.beto,
        timelockUnix: nowSec + 7200,
        hashlock: sampleHashA,
        lockId: sampleLockA,
        txHash:
          "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        sharesSubmitted: true,
        funded: true,
        claimed: false,
        refunded: false,
      },
      legB: {
        token: zeroAddress,
        tokenSymbol: "ETH",
        tokenDecimals: 18,
        amountWei: "200000000000000000",
        sender: DEMO_DEV_ADDRESSES.beto,
        recipient: DEMO_DEV_ADDRESSES.beto,
        timelockUnix: nowSec + 7320,
        hashlock: sampleHashB,
        lockId: sampleLockB,
        txHash:
          "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
        sharesSubmitted: true,
        funded: true,
        claimed: false,
        refunded: false,
      },
      timelockDurationSecs: 7200,
      guaranteeExtraSecs: 120,
      state: "AWAITING_VERIFIER",
      mpcVerified: true,
      nodes: cluster1.nodes,
      createdAt: nowIso,
      updatedAt: nowIso,
    });

    // Ejemplo 2: Un servicio — Diseño e instalación de sitio web (listo para proteger fondos)
    const deal2Id = "trato-web-02";
    const cluster2 = createEphemeralDemoCluster(deal2Id);
    this.nodeRam.set(deal2Id, cluster2.ramNodes);

    this.deals.set(deal2Id, {
      id: deal2Id,
      kind: "servicio",
      settlementMode: "garantia_mutua",
      title: "Diseño e instalación de sitio web",
      description:
        "Diseño visual responsivo, publicación en dominio propio y capacitación básica para actualizar catálogo.",
      verificationCondition:
        "El sitio web está publicado en línea con todas las secciones acordadas y formulario de contacto funcionando.",
      partyA: DEMO_DEV_ADDRESSES.ana,
      partyAAlias: "Ana (Compradora)",
      partyB: DEMO_DEV_ADDRESSES.beto,
      partyBAlias: "Beto (Vendedor)",
      verifier: DEMO_DEV_ADDRESSES.carlos,
      verifierAlias: "Carlos (Verificador)",
      chainId: this.config.chainId,
      rpcUrl: this.config.rpcPublicUrl,
      htlcContractAddress: this.config.htlcContractAddress,
      legA: {
        token: zeroAddress,
        tokenSymbol: "ETH",
        tokenDecimals: 18,
        amountWei: "300000000000000000",
        sender: DEMO_DEV_ADDRESSES.ana,
        recipient: DEMO_DEV_ADDRESSES.ana,
        timelockUnix: nowSec + 86400,
        sharesSubmitted: false,
        funded: false,
        claimed: false,
        refunded: false,
      },
      legB: {
        token: zeroAddress,
        tokenSymbol: "ETH",
        tokenDecimals: 18,
        amountWei: "300000000000000000",
        sender: DEMO_DEV_ADDRESSES.beto,
        recipient: DEMO_DEV_ADDRESSES.beto,
        timelockUnix: nowSec + 86400,
        sharesSubmitted: false,
        funded: false,
        claimed: false,
        refunded: false,
      },
      timelockDurationSecs: 86400,
      guaranteeExtraSecs: 0,
      state: "AHB_READY",
      mpcVerified: false,
      nodes: cluster2.nodes,
      createdAt: nowIso,
      updatedAt: nowIso,
    });

    // Ejemplo 3: Trato ya completado y destruido sin rastro (Bicicleta de ruta revisada por taller)
    const deal3Id = "trato-bici-03";
    const cluster3 = createEphemeralDemoCluster(deal3Id);
    for (const node of cluster3.nodes) {
      node.mpcVerified = true;
      node.status = "destroyed";
    }
    this.deals.set(deal3Id, {
      id: deal3Id,
      kind: "bien",
      settlementMode: "pago_con_garantia",
      title: "Bicicleta de ruta revisada por taller",
      description:
        "Bicicleta de ruta talla M cuadro de aluminio con revisión de transmisión y frenos.",
      verificationCondition:
        "El taller local comprobó frenos, cambios y número de serie sin daños estructurales.",
      partyA: DEMO_DEV_ADDRESSES.ana,
      partyAAlias: "Ana (Compradora)",
      partyB: DEMO_DEV_ADDRESSES.beto,
      partyBAlias: "Beto (Vendedor)",
      verifier: DEMO_DEV_ADDRESSES.carlos,
      verifierAlias: "Carlos (Verificador)",
      chainId: this.config.chainId,
      rpcUrl: this.config.rpcPublicUrl,
      htlcContractAddress: this.config.htlcContractAddress,
      legA: {
        token: zeroAddress,
        tokenSymbol: "ETH",
        tokenDecimals: 18,
        amountWei: "450000000000000000",
        sender: DEMO_DEV_ADDRESSES.ana,
        recipient: DEMO_DEV_ADDRESSES.beto,
        timelockUnix: nowSec - 600,
        hashlock: sampleHashA,
        lockId:
          "0x3333333333333333333333333333333333333333333333333333333333333333",
        txHash:
          "0xcccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc",
        claimTxHash:
          "0xdddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
        sharesSubmitted: true,
        funded: true,
        claimed: true,
        refunded: false,
      },
      legB: {
        token: zeroAddress,
        tokenSymbol: "ETH",
        tokenDecimals: 18,
        amountWei: "100000000000000000",
        sender: DEMO_DEV_ADDRESSES.beto,
        recipient: DEMO_DEV_ADDRESSES.beto,
        timelockUnix: nowSec - 480,
        hashlock: sampleHashB,
        lockId:
          "0x4444444444444444444444444444444444444444444444444444444444444444",
        txHash:
          "0xeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee",
        claimTxHash:
          "0xffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
        sharesSubmitted: true,
        funded: true,
        claimed: true,
        refunded: false,
      },
      timelockDurationSecs: 180,
      guaranteeExtraSecs: 120,
      state: "DESTROYED",
      verdictDecision: 1,
      mpcVerified: true,
      nodes: cluster3.nodes,
      createdAt: nowIso,
      updatedAt: nowIso,
      destroyedAt: nowIso,
    });
  }

  /** Útil en tests para inyectar un trato en un estado arbitrario. */
  seedCustomDeal(deal: DealRecord): void {
    this.deals.set(deal.id, cloneDeal(deal));
    if (!this.nodeRam.has(deal.id)) {
      const cluster = createEphemeralDemoCluster(deal.id);
      this.nodeRam.set(deal.id, cluster.ramNodes);
    }
  }

  /** Útil en tests y demo para emitir un evento SSE en vivo hacia suscriptores. */
  emitSseEvent(event: DealSseEvent): void {
    const listeners = this.sseListeners.get(event.dealId);
    if (!listeners) {
      return;
    }
    for (const listener of listeners) {
      listener(event);
    }
  }

  private emitDealUpdate(
    deal: DealRecord,
    type: DealSseEvent["type"] = "DEAL_UPDATED",
    partyId?: 0 | 1 | 2
  ): void {
    this.emitSseEvent({
      type,
      dealId: deal.id,
      timestamp: new Date().toISOString(),
      partyId,
      deal: cloneDeal(deal),
    });
  }

  private requireAuth(): AuthenticatedUser {
    if (!this.currentUser) {
      throw new ApiRequestError(401, "Debes iniciar sesión con tu billetera para continuar.");
    }
    return this.currentUser;
  }

  private requireDealAccess(dealId: string): DealRecord {
    const user = this.requireAuth();
    const deal = this.deals.get(dealId);
    if (!deal) {
      throw new ApiRequestError(404, "No encontramos este trato.");
    }
    const addr = user.address.toLowerCase();
    if (
      deal.partyA.toLowerCase() !== addr &&
      deal.partyB.toLowerCase() !== addr &&
      deal.verifier.toLowerCase() !== addr
    ) {
      throw new ApiRequestError(404, "No encontramos este trato.");
    }
    return deal;
  }

  async getConfig(): Promise<ServerPublicConfig> {
    return {
      ...this.config,
      supportedTokens: this.config.supportedTokens.map((t) => ({ ...t })),
    };
  }

  async requestNonce(): Promise<AuthNonceResponse> {
    const buf = new Uint8Array(16);
    globalThis.crypto.getRandomValues(buf);
    const nonce = bytesToHexPlain(buf);
    this.nonces.add(nonce);

    const origin =
      typeof window !== "undefined" && window.location?.origin
        ? window.location.origin
        : "http://localhost:5176";
    const domain =
      typeof window !== "undefined" && window.location?.host
        ? window.location.host
        : "localhost";

    return {
      nonce,
      domain,
      uri: origin,
      chainId: this.config.chainId,
      statement:
        "Inicia sesión en Cambalache. Esta firma solo comprueba tu identidad y no mueve dinero ni tiene costo.",
    };
  }

  async verifySiwe(payload: {
    message: string;
    signature: `0x${string}`;
  }): Promise<AuthenticatedUser> {
    const nonceMatch = payload.message.match(/^Nonce:\s*([a-fA-F0-9]+)\s*$/m);
    const nonce = nonceMatch?.[1];
    if (!nonce || !this.nonces.has(nonce)) {
      throw new ApiRequestError(
        401,
        "El código de verificación ya venció o fue utilizado. Intenta de nuevo."
      );
    }

    const addressMatch = payload.message.match(/^(0x[a-fA-F0-9]{40})$/m);
    const rawAddr = addressMatch?.[1];
    if (!rawAddr) {
      throw new ApiRequestError(400, "No pudimos identificar la dirección de tu billetera.");
    }

    const address = getAddress(rawAddr);
    const valid = await verifyMessage({
      address,
      message: payload.message,
      signature: payload.signature,
    });
    if (!valid) {
      throw new ApiRequestError(401, "La firma de acceso no coincide con tu billetera.");
    }

    this.nonces.delete(nonce);

    const existing = this.users.get(address.toLowerCase());
    if (existing) {
      this.currentUser = { ...existing };
      return { ...existing };
    }

    const created: AuthenticatedUser = {
      address,
      displayName: `Usuario ${address.slice(2, 6)}`,
      createdAt: new Date().toISOString(),
    };
    this.users.set(address.toLowerCase(), created);
    this.currentUser = { ...created };
    return { ...created };
  }

  async getMe(): Promise<AuthenticatedUser | null> {
    return this.currentUser ? { ...this.currentUser } : null;
  }

  async updateProfile(displayName: string): Promise<AuthenticatedUser> {
    const user = this.requireAuth();
    const trimmed = displayName.trim().slice(0, 40);
    if (!trimmed) {
      throw new ApiRequestError(400, "Escribe un nombre o alias visible.");
    }
    const updated: AuthenticatedUser = {
      ...user,
      displayName: trimmed,
    };
    this.users.set(user.address.toLowerCase(), updated);
    this.currentUser = { ...updated };

    // Actualiza el alias en tratos donde participa este usuario
    const lower = user.address.toLowerCase();
    for (const deal of this.deals.values()) {
      if (deal.partyA.toLowerCase() === lower) deal.partyAAlias = trimmed;
      if (deal.partyB.toLowerCase() === lower) deal.partyBAlias = trimmed;
      if (deal.verifier.toLowerCase() === lower) deal.verifierAlias = trimmed;
    }

    return { ...updated };
  }

  async logout(): Promise<void> {
    this.currentUser = null;
  }

  async listDeals(): Promise<DealRecord[]> {
    const user = this.requireAuth();
    const lower = user.address.toLowerCase();
    return Array.from(this.deals.values())
      .filter(
        (deal) =>
          deal.partyA.toLowerCase() === lower ||
          deal.partyB.toLowerCase() === lower ||
          deal.verifier.toLowerCase() === lower
      )
      .sort((a, b) => b.createdAt.localeCompare(a.createdAt))
      .map(cloneDeal);
  }

  async getDeal(dealId: string): Promise<DealRecord> {
    return cloneDeal(this.requireDealAccess(dealId));
  }

  async createDeal(payload: CreateDealRequest): Promise<DealRecord> {
    const user = this.requireAuth();
    const partyA = getAddress(user.address);
    const partyB = getAddress(payload.partyBAddress);
    const verifier = getAddress(payload.verifierAddress);

    if (
      partyA.toLowerCase() === partyB.toLowerCase() ||
      partyA.toLowerCase() === verifier.toLowerCase() ||
      partyB.toLowerCase() === verifier.toLowerCase()
    ) {
      throw new ApiRequestError(
        400,
        "Comprador, vendedor y verificador deben usar tres billeteras distintas."
      );
    }

    const tokenAInfo =
      this.config.supportedTokens.find(
        (t) => t.address.toLowerCase() === payload.legA.token.toLowerCase()
      ) ?? this.config.supportedTokens[0]!;
    const tokenBInfo =
      this.config.supportedTokens.find(
        (t) => t.address.toLowerCase() === payload.legB.token.toLowerCase()
      ) ?? this.config.supportedTokens[0]!;

    const nowSec = Math.floor(Date.now() / 1000);
    const guaranteeExtra =
      payload.settlementMode === "pago_con_garantia"
        ? payload.guaranteeExtraSecs ?? 120
        : 0;

    const legAddrs = buildLegAddresses({
      mode: payload.settlementMode,
      partyA,
      partyB,
    });

    this.dealCounter += 1;
    const dealId = `trato-${this.dealCounter}`;
    const nowIso = new Date().toISOString();

    const partyBUser = this.users.get(partyB.toLowerCase());
    const verifierUser = this.users.get(verifier.toLowerCase());

    const shortId = makeShortId(dealId);
    const pendingNodes: EphemeralNodeInfo[] = ([0, 1, 2] as const).map(
      (partyId) => ({
        partyId,
        label: `Nodo temporal ${partyId + 1}`,
        containerId: `cambalache-ahb-${shortId}-n${partyId}`,
        x25519Pubkey: "",
        ed25519Pubkey: "",
        status: "pending",
        mpcVerified: false,
      })
    );

    const deal: DealRecord = {
      id: dealId,
      kind: payload.kind as DealKind,
      settlementMode: payload.settlementMode,
      title: payload.title.trim(),
      description: payload.description.trim(),
      verificationCondition: payload.verificationCondition.trim(),
      partyA,
      partyAAlias: user.displayName,
      partyB,
      partyBAlias:
        payload.partyBAlias?.trim() ||
        partyBUser?.displayName ||
        `Contraparte ${partyB.slice(2, 6)}`,
      verifier,
      verifierAlias:
        payload.verifierAlias?.trim() ||
        verifierUser?.displayName ||
        `Verificador ${verifier.slice(2, 6)}`,
      chainId: this.config.chainId,
      rpcUrl: this.config.rpcPublicUrl,
      htlcContractAddress: this.config.htlcContractAddress,
      legA: {
        token: tokenAInfo.address,
        tokenSymbol: tokenAInfo.symbol,
        tokenDecimals: tokenAInfo.decimals,
        amountWei: payload.legA.amountWei,
        sender: legAddrs.legASender,
        recipient: legAddrs.legARecipient,
        timelockUnix: nowSec + payload.timelockDurationSecs,
        sharesSubmitted: false,
        funded: false,
        claimed: false,
        refunded: false,
      },
      legB: {
        token: tokenBInfo.address,
        tokenSymbol: tokenBInfo.symbol,
        tokenDecimals: tokenBInfo.decimals,
        amountWei: payload.legB.amountWei,
        sender: legAddrs.legBSender,
        recipient: legAddrs.legBRecipient,
        timelockUnix: nowSec + payload.timelockDurationSecs + guaranteeExtra,
        sharesSubmitted: false,
        funded: false,
        claimed: false,
        refunded: false,
      },
      timelockDurationSecs: payload.timelockDurationSecs,
      guaranteeExtraSecs: guaranteeExtra,
      state: "DRAFT",
      mpcVerified: false,
      nodes: pendingNodes,
      createdAt: nowIso,
      updatedAt: nowIso,
    };

    this.deals.set(dealId, deal);
    return cloneDeal(deal);
  }

  async acceptDeal(dealId: string): Promise<DealRecord> {
    const deal = this.requireDealAccess(dealId);
    const user = this.requireAuth();
    if (deal.partyB.toLowerCase() !== user.address.toLowerCase()) {
      throw new ApiRequestError(
        403,
        "Solo la contraparte invitada puede aceptar este trato."
      );
    }
    if (deal.state !== "DRAFT") {
      throw new ApiRequestError(400, "Este trato ya fue aceptado.");
    }

    const cluster = createEphemeralDemoCluster(deal.id);
    this.nodeRam.set(deal.id, cluster.ramNodes);
    deal.nodes = cluster.nodes;
    deal.state = "AHB_READY";
    deal.updatedAt = new Date().toISOString();
    this.emitDealUpdate(deal, "DEAL_UPDATED");
    return cloneDeal(deal);
  }

  async cancelDeal(dealId: string): Promise<DealRecord> {
    const deal = this.requireDealAccess(dealId);
    if (
      deal.state === "AWAITING_VERIFIER" ||
      deal.state === "APPROVED" ||
      deal.state === "RELEASED" ||
      deal.state === "DESTROYED"
    ) {
      throw new ApiRequestError(
        400,
        "No se puede cancelar cuando los depósitos ya están activos."
      );
    }
    deal.state = "ABORTED";
    deal.updatedAt = new Date().toISOString();
    this.emitDealUpdate(deal, "DEAL_UPDATED");
    void this.runDestructionSequence(deal.id);
    return cloneDeal(deal);
  }

  async submitEncryptedShare(
    dealId: string,
    partyId: 0 | 1 | 2,
    payload: SubmitShareRequest
  ): Promise<DealRecord> {
    const deal = this.requireDealAccess(dealId);
    const ramNodes = this.nodeRam.get(dealId);
    const ramNode = ramNodes?.find((n) => n.partyId === partyId);
    if (!ramNode) {
      throw new ApiRequestError(
        400,
        "La cámara temporal aún no está lista para recibir sobres cifrados."
      );
    }

    // Descifrado E2EE real en la RAM aislada del nodo destino (X25519 + HKDF-SHA256 + ChaCha20-Poly1305)
    const decryptedShare = decryptShareEnvelope({
      envelope: {
        e2eeEphemeralPubkey: payload.e2eeEphemeralPubkey,
        nonce: payload.nonce,
        ciphertext: payload.ciphertext,
      },
      nodeX25519Privkey: ramNode.x25519PrivateKey,
      dealId,
      partyId,
      encoding: "hex",
    });

    const targetLeg: DealLeg = payload.leg === "A" ? deal.legA : deal.legB;
    targetLeg.hashlock = payload.hashlockHex.toLowerCase() as `0x${string}`;

    if (payload.leg === "A") {
      ramNode.shareLegA = decryptedShare;
    } else {
      ramNode.shareLegB = decryptedShare;
    }

    deal.state = "SHARES_PENDING";

    const allA = ramNodes!.every((n) => n.shareLegA !== undefined);
    const allB = ramNodes!.every((n) => n.shareLegB !== undefined);
    if (allA) deal.legA.sharesSubmitted = true;
    if (allB) deal.legB.sharesSubmitted = true;

    if (allA && allB && deal.legA.hashlock && deal.legB.hashlock) {
      deal.state = "MPC_VERIFYING";
      this.emitDealUpdate(deal, "DEAL_UPDATED");

      // Verifica coincidencia SHA-256 sobre los 3 fragmentos XSS descifrados en cada nodo
      const sharesA: XssShare[] = ramNodes!.map((n) => ({
        partyId: n.partyId,
        totalParties: 3,
        bytes: n.shareLegA!,
      }));
      const sharesB: XssShare[] = ramNodes!.map((n) => ({
        partyId: n.partyId,
        totalParties: 3,
        bytes: n.shareLegB!,
      }));

      const reconA = reconstructXss(sharesA);
      const reconB = reconstructXss(sharesB);
      const digestA = computeSha256Hex(reconA).toLowerCase();
      const digestB = computeSha256Hex(reconB).toLowerCase();
      wipeBytes(reconA);
      wipeBytes(reconB);

      if (
        digestA !== deal.legA.hashlock.toLowerCase() ||
        digestB !== deal.legB.hashlock.toLowerCase()
      ) {
        deal.state = "ABORTED";
        deal.updatedAt = new Date().toISOString();
        this.emitDealUpdate(deal, "DEAL_UPDATED");
        void this.runDestructionSequence(deal.id);
        throw new ApiRequestError(
          400,
          "La verificación privada automática detectó una inconsistencia y canceló el trato."
        );
      }

      deal.mpcVerified = true;
      for (const node of deal.nodes) {
        node.mpcVerified = true;
      }
      deal.state = "FUNDING_PENDING";
      deal.updatedAt = new Date().toISOString();
      this.emitDealUpdate(deal, "MPC_VERIFIED");
      return cloneDeal(deal);
    }

    deal.updatedAt = new Date().toISOString();
    this.emitDealUpdate(deal, "DEAL_UPDATED");
    return cloneDeal(deal);
  }

  async registerHtlc(
    dealId: string,
    payload: RegisterHtlcRequest
  ): Promise<DealRecord> {
    const deal = this.requireDealAccess(dealId);
    const leg = payload.leg === "A" ? deal.legA : deal.legB;
    leg.lockId = payload.lockId.toLowerCase() as `0x${string}`;
    leg.txHash = payload.txHash.toLowerCase() as `0x${string}`;
    leg.funded = true;

    if (deal.legA.funded && deal.legB.funded) {
      deal.state = "AWAITING_VERIFIER";
      deal.updatedAt = new Date().toISOString();
      this.emitDealUpdate(deal, "HTLCS_LOCKED");
    } else {
      deal.updatedAt = new Date().toISOString();
      this.emitDealUpdate(deal, "DEAL_UPDATED");
    }

    return cloneDeal(deal);
  }

  async submitVerdict(
    dealId: string,
    payload: SubmitVerdictRequest
  ): Promise<DealRecord> {
    const deal = this.requireDealAccess(dealId);
    const user = this.requireAuth();
    if (deal.verifier.toLowerCase() !== user.address.toLowerCase()) {
      throw new ApiRequestError(
        403,
        "Solo la persona verificadora designada puede firmar esta decisión."
      );
    }
    if (payload.decision !== 1 && payload.decision !== 2) {
      throw new ApiRequestError(
        400,
        "La decisión solo puede ser Aprobar entrega o Rechazar trato."
      );
    }
    if (!deal.legA.hashlock || !deal.legB.hashlock) {
      throw new ApiRequestError(400, "Los depósitos todavía no están listos para revisión.");
    }

    const dealCommitment = computeDealCommitment({
      dealId: deal.id,
      hashlockA: deal.legA.hashlock,
      hashlockB: deal.legB.hashlock,
      partyA: deal.partyA,
      partyB: deal.partyB,
      verifier: deal.verifier,
    });

    const isValid = await verifyVerdictSignature({
      address: deal.verifier,
      payload: {
        domain: {
          name: "CambalacheAHB",
          version: "1",
          chainId: deal.chainId,
          verifyingContract: deal.htlcContractAddress,
        },
        message: {
          dealCommitment,
          hashlockA: deal.legA.hashlock,
          hashlockB: deal.legB.hashlock,
          decision: payload.decision,
          issuedAt: BigInt(payload.issuedAt),
          expiresAt: BigInt(payload.expiresAt),
        },
      },
      signature: payload.signature,
    });

    if (!isValid) {
      throw new ApiRequestError(
        401,
        "La firma de la decisión no corresponde a la billetera verificadora."
      );
    }

    deal.verdictDecision = payload.decision;
    if (payload.decision === 1) {
      deal.state = "RELEASED";
      deal.updatedAt = new Date().toISOString();
      this.emitDealUpdate(deal, "RELEASED");
    } else {
      deal.state = "REJECTED";
      deal.updatedAt = new Date().toISOString();
      this.emitDealUpdate(deal, "REJECTED");
      void this.runDestructionSequence(deal.id);
    }

    return cloneDeal(deal);
  }

  async getReleaseShares(dealId: string): Promise<DealReleaseResponse> {
    const deal = this.requireDealAccess(dealId);
    if (deal.state !== "RELEASED" && deal.state !== "APPROVED") {
      throw new ApiRequestError(
        400,
        "La liberación todavía no está disponible para este trato."
      );
    }
    const ramNodes = this.nodeRam.get(dealId) ?? [];
    return {
      dealId,
      legAShares: ramNodes
        .filter((n) => n.shareLegA !== undefined)
        .map((n) => ({
          partyId: n.partyId,
          totalParties: 3,
          shareHex: bytesToHexPlain(n.shareLegA!),
        })),
      legBShares: ramNodes
        .filter((n) => n.shareLegB !== undefined)
        .map((n) => ({
          partyId: n.partyId,
          totalParties: 3,
          shareHex: bytesToHexPlain(n.shareLegB!),
        })),
    };
  }

  async ackRelease(
    dealId: string,
    payload: { leg: "A" | "B"; txHash?: `0x${string}`; signature?: `0x${string}` }
  ): Promise<DealRecord> {
    const deal = this.requireDealAccess(dealId);
    if (payload.leg === "A") {
      deal.legA.claimed = true;
      deal.legA.claimTxHash = payload.txHash;
    } else {
      deal.legB.claimed = true;
      deal.legB.claimTxHash = payload.txHash;
    }
    deal.updatedAt = new Date().toISOString();
    this.emitDealUpdate(deal, "DEAL_UPDATED");

    if (deal.legA.claimed && deal.legB.claimed) {
      void this.runDestructionSequence(deal.id);
    }

    return cloneDeal(deal);
  }

  /**
   * Ejecuta y transmite por SSE la secuencia real en vivo de `delete(self)` (`CAMB-PRIN-006`):
   * `active` -> `wiping` (zeroiza RAM del nodo) -> `destroyed` para cada uno de los 3 nodos.
   */
  async runDestructionSequence(
    dealId: string,
    stepDelayMs = this.destructionStepDelayMs
  ): Promise<DealRecord | null> {
    const deal = this.deals.get(dealId);
    if (!deal) {
      return null;
    }
    const ramNodes = this.nodeRam.get(dealId) ?? [];

    deal.state = "DELETING_SELF";
    deal.updatedAt = new Date().toISOString();
    this.emitDealUpdate(deal, "DEAL_UPDATED");

    const wait = (ms: number) =>
      ms > 0 ? new Promise<void>((resolve) => setTimeout(resolve, ms)) : Promise.resolve();

    for (const node of deal.nodes) {
      node.status = "wiping";
      deal.updatedAt = new Date().toISOString();
      this.emitDealUpdate(deal, "AHB_NODE_SELF_DESTRUCTING", node.partyId);

      // Borrado explícito de memoria RAM del nodo simulado
      const ram = ramNodes.find((r) => r.partyId === node.partyId);
      if (ram) {
        wipeBytes(ram.x25519PrivateKey);
        wipeBytes(ram.shareLegA);
        wipeBytes(ram.shareLegB);
        ram.shareLegA = undefined;
        ram.shareLegB = undefined;
      }

      await wait(stepDelayMs);

      node.status = "destroyed";
      deal.updatedAt = new Date().toISOString();
      this.emitDealUpdate(deal, "DEAL_UPDATED", node.partyId);
      await wait(Math.floor(stepDelayMs / 2));
    }

    this.nodeRam.delete(dealId);
    deal.state = "DESTROYED";
    deal.destroyedAt = new Date().toISOString();
    deal.updatedAt = deal.destroyedAt;
    this.emitDealUpdate(deal, "AHB_CLUSTER_DESTROYED");

    return cloneDeal(deal);
  }

  subscribeDealEvents(
    dealId: string,
    listener: (event: DealSseEvent) => void
  ): () => void {
    let set = this.sseListeners.get(dealId);
    if (!set) {
      set = new Set();
      this.sseListeners.set(dealId, set);
    }
    set.add(listener);
    return () => {
      set?.delete(listener);
      if (set && set.size === 0) {
        this.sseListeners.delete(dealId);
      }
    };
  }
}
