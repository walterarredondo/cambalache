import { getAddress, stringToHex, toHex } from "viem";
import {
  BaseWalletAdapter,
  parseChainIdValue,
  type SendTxRequest,
} from "./base-adapter";
import {
  DEFAULT_OPTIONAL_EVM_CHAINS,
  EVM_CHAIN_PRESETS,
  WALLETCONNECT_EIP155_EVENTS,
  WALLETCONNECT_EIP155_METHODS,
  buildTangemDeepLink,
} from "./constants";
import { buildVerdictTypedDataJson } from "./eip712";
import {
  WalletAdapterError,
  WalletCancelledError,
  WalletChainMismatchError,
  WalletUserRejectedError,
  isUserRejectionError,
} from "./errors";
import type {
  PublicClientFactory,
  VerdictTypedData,
  WalletConnectOptions,
  WalletConnectProviderLike,
  WalletOperationOptions,
} from "./types";

export interface TangemAppMetadata {
  name: string;
  description: string;
  url: string;
  icons: string[];
}

export interface TangemProviderInitOptions {
  projectId: string;
  chainId: number;
  optionalChains: number[];
  methods: readonly string[];
  events: readonly string[];
  rpcMap: Record<string, string>;
  showQrModal: false;
  metadata: TangemAppMetadata;
}

export type TangemProviderFactory = (
  initOpts: TangemProviderInitOptions
) => Promise<WalletConnectProviderLike>;

export interface TangemWalletConnectAdapterConfig {
  projectId?: string;
  optionalChains?: readonly number[];
  timeoutMs?: number;
  metadata?: TangemAppMetadata;
  providerFactory?: TangemProviderFactory;
  publicClientFactory?: PublicClientFactory;
}

function defaultAppMetadata(): TangemAppMetadata {
  const origin =
    typeof globalThis !== "undefined" &&
    "location" in globalThis &&
    globalThis.location &&
    typeof globalThis.location.origin === "string" &&
    globalThis.location.origin.startsWith("http")
      ? globalThis.location.origin
      : "https://cambalache.local";

  return {
    name: "Cambalache",
    description: "Trueque privado sin custodia con verificación binaria",
    url: origin,
    icons: [],
  };
}

async function defaultWalletConnectProviderFactory(
  initOpts: TangemProviderInitOptions
): Promise<WalletConnectProviderLike> {
  const { EthereumProvider } = await import("@walletconnect/ethereum-provider");
  const provider = await EthereumProvider.init({
    projectId: initOpts.projectId,
    chains: [initOpts.chainId],
    ...(initOpts.optionalChains.length > 0
      ? { optionalChains: initOpts.optionalChains as [number, ...number[]] }
      : {}),
    methods: [...initOpts.methods],
    optionalMethods: [...initOpts.methods],
    events: [...initOpts.events],
    optionalEvents: [...initOpts.events],
    rpcMap: initOpts.rpcMap,
    showQrModal: false,
    metadata: initOpts.metadata,
  });

  return provider as unknown as WalletConnectProviderLike;
}

function buildRpcMap(
  primaryChainId: number,
  primaryRpcUrl: string,
  optionalChains: number[]
): Record<string, string> {
  const rpcMap: Record<string, string> = {
    [String(primaryChainId)]: primaryRpcUrl,
  };
  for (const chainId of optionalChains) {
    if (rpcMap[String(chainId)]) {
      continue;
    }
    const preset = EVM_CHAIN_PRESETS.find((item) => item.chainId === chainId);
    if (preset) {
      rpcMap[String(chainId)] = preset.rpcUrl;
    }
  }
  return rpcMap;
}

function clearWalletConnectBrowserStorage(): void {
  try {
    if (typeof globalThis === "undefined" || !("localStorage" in globalThis)) {
      return;
    }
    const storage = globalThis.localStorage;
    const keysToDelete: string[] = [];
    for (let i = 0; i < storage.length; i += 1) {
      const key = storage.key(i);
      if (
        key &&
        (key.startsWith("wc@2:") ||
          key.startsWith("walletconnect") ||
          key.startsWith("W3M_"))
      ) {
        keysToDelete.push(key);
      }
    }
    for (const key of keysToDelete) {
      storage.removeItem(key);
    }
  } catch {
    // En entornos sin almacenamiento persistente o restringidos ignoramos silenciosamente.
  }
}

export class TangemWalletConnectAdapter extends BaseWalletAdapter {
  readonly kind = "tangem_wc" as const;

  private readonly config: TangemWalletConnectAdapterConfig;
  private provider: WalletConnectProviderLike | undefined;
  private detachListeners: (() => void) | undefined;

  constructor(config: TangemWalletConnectAdapterConfig = {}) {
    super({
      timeoutMs: config.timeoutMs,
      publicClientFactory: config.publicClientFactory,
    });
    this.config = config;
  }

  async connect(opts: WalletConnectOptions): Promise<{
    address: `0x${string}`;
    chainId: number;
  }> {
    const projectId = (
      opts.walletConnectProjectId ??
      this.config.projectId ??
      ""
    ).trim();

    if (!projectId) {
      throw new WalletAdapterError(
        "MISSING_PROJECT_ID",
        "Falta configurar el identificador de proyecto de WalletConnect para conectar Tangem Wallet.",
        "WALLETCONNECT_PROJECT_ID is empty"
      );
    }

    if (!Number.isSafeInteger(opts.chainId) || opts.chainId <= 0) {
      throw new WalletAdapterError(
        "INVALID_PARAMETERS",
        "La red indicada para conectar Tangem Wallet no es válida.",
        `chainId=${String(opts.chainId)}`
      );
    }

    if (this.provider) {
      await this.disconnect();
    }
    this.lastTerminationError = undefined;

    const baseOptional =
      this.config.optionalChains ?? DEFAULT_OPTIONAL_EVM_CHAINS;
    const optionalChains = Array.from(
      new Set(baseOptional.filter((id) => id !== opts.chainId))
    );

    const rpcMap = buildRpcMap(opts.chainId, opts.rpcUrl, optionalChains);

    this.setState({
      status: "connecting",
      provider: this.kind,
    });

    const factory =
      this.config.providerFactory ?? defaultWalletConnectProviderFactory;

    const provider = await factory({
      projectId,
      chainId: opts.chainId,
      optionalChains,
      methods: WALLETCONNECT_EIP155_METHODS,
      events: WALLETCONNECT_EIP155_EVENTS,
      rpcMap,
      showQrModal: false,
      metadata: this.config.metadata ?? defaultAppMetadata(),
    });

    this.provider = provider;
    this.attachProviderListeners(provider);

    try {
      if (!provider.session) {
        await this.connectWithAbortSupport(provider, opts, optionalChains);
      }

      const accounts =
        provider.accounts && provider.accounts.length > 0
          ? provider.accounts
          : await provider.request<string[]>({ method: "eth_accounts" });

      const firstAccount = accounts?.[0];
      if (!firstAccount) {
        throw new WalletAdapterError(
          "NOT_CONNECTED",
          "Tangem Wallet no devolvió ninguna cuenta activa."
        );
      }

      const rawChainId = await provider.request<string | number>({
        method: "eth_chainId",
      });
      const activeChainId = parseChainIdValue(
        rawChainId ?? provider.chainId ?? opts.chainId
      );

      const address = getAddress(firstAccount);
      this.connectedAddress = address;
      this.connectedChainId = activeChainId;
      this.connectedRpcUrl = opts.rpcUrl;

      this.setState({
        status: "connected",
        address,
        chainId: activeChainId,
        provider: this.kind,
      });

      return { address, chainId: activeChainId };
    } catch (err) {
      this.detachProviderListeners();
      this.provider = undefined;
      this.clearConnectionState();

      if (err instanceof WalletAdapterError) {
        throw err;
      }
      if (isUserRejectionError(err)) {
        throw new WalletUserRejectedError(err);
      }
      throw new WalletAdapterError(
        "RPC_ERROR",
        "No se pudo completar la conexión con Tangem Wallet.",
        err instanceof Error ? err.message : String(err),
        err
      );
    }
  }

  private async connectWithAbortSupport(
    provider: WalletConnectProviderLike,
    opts: WalletConnectOptions,
    optionalChains: number[]
  ): Promise<void> {
    const rpcMapNum: Record<number, string> = {
      [opts.chainId]: opts.rpcUrl,
    };
    for (const id of optionalChains) {
      const preset = EVM_CHAIN_PRESETS.find((item) => item.chainId === id);
      if (preset) {
        rpcMapNum[id] = preset.rpcUrl;
      }
    }

    const connectPayload = {
      chains: [opts.chainId],
      ...(optionalChains.length > 0 ? { optionalChains } : {}),
      rpcMap: rpcMapNum,
    };

    const signal = opts.signal;
    if (!signal) {
      await provider.connect(connectPayload);
      return;
    }

    if (signal.aborted) {
      throw new WalletCancelledError("Cancelaste la conexión con Tangem Wallet.");
    }

    await new Promise<void>((resolve, reject) => {
      const onAbort = () => {
        reject(
          new WalletCancelledError("Cancelaste la conexión con Tangem Wallet.")
        );
      };
      signal.addEventListener("abort", onAbort, { once: true });

      provider
        .connect(connectPayload)
        .then(
          () => {
            signal.removeEventListener("abort", onAbort);
            resolve();
          },
          (err) => {
            signal.removeEventListener("abort", onAbort);
            reject(err);
          }
        );
    });
  }

  private attachProviderListeners(provider: WalletConnectProviderLike): void {
    this.detachProviderListeners();

    const onDisplayUri = (uriArg: unknown) => {
      if (typeof uriArg !== "string" || !uriArg.startsWith("wc:")) {
        return;
      }
      this.setState({
        status: "connecting",
        provider: this.kind,
        qrUri: uriArg,
        tangemDeepLink: buildTangemDeepLink(uriArg),
      });
    };

    const onAccountsChanged = (accountsArg: unknown) => {
      const accounts = Array.isArray(accountsArg) ? accountsArg : [];
      const first = accounts[0];
      if (typeof first !== "string" || first.length === 0) {
        this.handleSessionTerminated(
          "SESSION_DELETED",
          "La billetera cerró el acceso a la cuenta conectada."
        );
        return;
      }
      try {
        this.connectedAddress = getAddress(first);
        if (this.state.status === "connected") {
          this.restoreConnectedStateIfStillConnected();
        }
      } catch {
        this.handleSessionTerminated(
          "SESSION_DELETED",
          "La dirección recibida desde la billetera no es válida."
        );
      }
    };

    const onChainChanged = (chainArg: unknown) => {
      try {
        const nextChainId = parseChainIdValue(chainArg);
        this.connectedChainId = nextChainId;
        if (this.state.status === "connected") {
          this.restoreConnectedStateIfStillConnected();
        }
      } catch {
        // Ignoramos eventos malformados sin tirar la app.
      }
    };

    const onDisconnect = () => {
      this.handleSessionTerminated(
        "SESSION_DELETED",
        "La conexión con Tangem Wallet se cerró."
      );
    };

    const onSessionDelete = () => {
      this.handleSessionTerminated(
        "SESSION_DELETED",
        "La sesión en Tangem Wallet fue cerrada desde el teléfono."
      );
    };

    const onSessionExpire = () => {
      this.handleSessionTerminated(
        "SESSION_EXPIRED",
        "La sesión con Tangem Wallet venció. Vuelve a escanear el código para reconectar."
      );
    };

    const subscribe = (
      target:
        | {
            on?(event: string, listener: (...args: unknown[]) => void): void;
            removeListener?(
              event: string,
              listener: (...args: unknown[]) => void
            ): void;
            off?(event: string, listener: (...args: unknown[]) => void): void;
          }
        | undefined,
      event: string,
      listener: (...args: unknown[]) => void
    ): (() => void) => {
      if (!target?.on) {
        return () => {};
      }
      target.on(event, listener);
      return () => {
        if (target.removeListener) {
          target.removeListener(event, listener);
        } else if (target.off) {
          target.off(event, listener);
        }
      };
    };

    const cleanups = [
      subscribe(provider, "display_uri", onDisplayUri),
      subscribe(provider, "accountsChanged", onAccountsChanged),
      subscribe(provider, "chainChanged", onChainChanged),
      subscribe(provider, "disconnect", onDisconnect),
      subscribe(provider, "session_delete", onSessionDelete),
      subscribe(provider, "session_expire", onSessionExpire),
      subscribe(provider.signer?.client, "session_expire", onSessionExpire),
      subscribe(provider.signer?.client, "session_delete", onSessionDelete),
    ];

    this.detachListeners = () => {
      for (const cleanup of cleanups) {
        cleanup();
      }
    };
  }

  private detachProviderListeners(): void {
    if (this.detachListeners) {
      this.detachListeners();
      this.detachListeners = undefined;
    }
  }

  private handleSessionTerminated(
    code: "SESSION_DELETED" | "SESSION_EXPIRED",
    humanMessage: string
  ): void {
    this.detachProviderListeners();
    this.provider = undefined;
    this.clearConnectionState(new WalletAdapterError(code, humanMessage));
  }

  async disconnect(): Promise<void> {
    const provider = this.provider;
    this.detachProviderListeners();
    this.provider = undefined;
    this.clearConnectionState();

    if (provider) {
      try {
        await provider.disconnect();
      } catch {
        // Si la sesión ya había expirado o cerrado en el teléfono, la limpieza local basta.
      }
    }
  }

  /**
   * Limpia completamente la sesión activa, pairings residuales y caché de transporte
   * de WalletConnect v2 para destrabar reconexiones móviles (WALL-TANGEM-002).
   */
  async resetSession(): Promise<void> {
    const provider = this.provider;
    const pairing = provider?.signer?.client?.pairing;

    await this.disconnect();

    if (pairing?.getAll && pairing?.delete) {
      try {
        const pairings = pairing.getAll();
        for (const item of pairings) {
          await pairing.delete(item.topic, {
            code: 6000,
            message: "Sesión reiniciada por el usuario",
          });
        }
      } catch {
        // Continuamos con limpieza local de storage aunque el relay ya no reconozca el pairing.
      }
    }

    clearWalletConnectBrowserStorage();
  }

  protected override async resolveLiveChainId(): Promise<number> {
    this.requireConnected();
    if (!this.provider) {
      throw new WalletAdapterError(
        "NOT_CONNECTED",
        "No hay una sesión activa de Tangem Wallet."
      );
    }
    const raw = await this.provider.request<string | number>({
      method: "eth_chainId",
    });
    return parseChainIdValue(raw);
  }

  async ensureChain(
    chainId: number,
    opts?: WalletOperationOptions
  ): Promise<void> {
    this.requireConnected();
    const provider = this.provider;
    if (!provider) {
      throw new WalletAdapterError(
        "NOT_CONNECTED",
        "No hay una sesión activa de Tangem Wallet."
      );
    }

    const currentChainId = await this.resolveLiveChainId();
    if (currentChainId === chainId) {
      this.connectedChainId = currentChainId;
      this.restoreConnectedStateIfStillConnected();
      return;
    }

    try {
      await this.runWithInteraction(
        {
          humanPrompt:
            "Revisa la app de Tangem en tu teléfono y confirma el cambio de red",
          opts,
        },
        async () => {
          await provider.request({
            method: "wallet_switchEthereumChain",
            params: [{ chainId: toHex(chainId) }],
          });
        }
      );

      const updatedChainId = await this.resolveLiveChainId();
      this.connectedChainId = updatedChainId;
      if (updatedChainId !== chainId) {
        throw new WalletChainMismatchError(chainId, updatedChainId);
      }
    } finally {
      this.restoreConnectedStateIfStillConnected();
    }
  }

  async signSiweMessage(
    message: string,
    opts?: WalletOperationOptions
  ): Promise<`0x${string}`> {
    if (!message || message.trim().length === 0) {
      throw new WalletAdapterError(
        "INVALID_PARAMETERS",
        "El mensaje de acceso no puede estar vacío."
      );
    }

    const { address, chainId } = this.requireConnected();
    const provider = this.provider;
    if (!provider) {
      throw new WalletAdapterError(
        "NOT_CONNECTED",
        "No hay una sesión activa de Tangem Wallet."
      );
    }

    // Validación estricta de chainId activo antes de firmar (WALL-TANGEM-001).
    await this.assertStrictChain(chainId);

    const siweChainMatch = message.match(/^Chain ID:\s*(\d+)\s*$/m);
    if (siweChainMatch?.[1]) {
      const siweChainId = Number.parseInt(siweChainMatch[1], 10);
      if (siweChainId !== chainId) {
        throw new WalletChainMismatchError(siweChainId, chainId);
      }
    }

    const checksumAddress = getAddress(address);
    const hexMessage = stringToHex(message);

    try {
      const signature = await this.runWithInteraction(
        {
          humanPrompt: this.getDefaultPrompt("signSiwe"),
          opts,
        },
        () =>
          provider.request<`0x${string}`>({
            method: "personal_sign",
            params: [hexMessage, checksumAddress],
          })
      );

      if (typeof signature !== "string" || !signature.startsWith("0x")) {
        throw new WalletAdapterError(
          "RPC_ERROR",
          "La firma recibida desde Tangem Wallet no tiene un formato válido."
        );
      }

      return signature;
    } finally {
      this.restoreConnectedStateIfStillConnected();
    }
  }

  async signVerdict(
    payload: VerdictTypedData,
    opts?: WalletOperationOptions
  ): Promise<`0x${string}`> {
    const { address } = this.requireConnected();
    const provider = this.provider;
    if (!provider) {
      throw new WalletAdapterError(
        "NOT_CONNECTED",
        "No hay una sesión activa de Tangem Wallet."
      );
    }

    // WALL-TANGEM-003: serialización estricta antes de enviar a Tangem.
    const serializedJson = buildVerdictTypedDataJson(payload);

    // WALL-TANGEM-001: validar estrictamente que chainId activo coincide con el dominio.
    await this.assertStrictChain(payload.domain.chainId);

    const checksumAddress = getAddress(address);

    try {
      const signature = await this.runWithInteraction(
        {
          humanPrompt: this.getDefaultPrompt("signVerdict"),
          opts,
        },
        () =>
          provider.request<`0x${string}`>({
            method: "eth_signTypedData_v4",
            params: [checksumAddress, serializedJson],
          })
      );

      if (typeof signature !== "string" || !signature.startsWith("0x")) {
        throw new WalletAdapterError(
          "RPC_ERROR",
          "La firma de decisión recibida desde Tangem Wallet no es válida."
        );
      }

      return signature;
    } finally {
      this.restoreConnectedStateIfStillConnected();
    }
  }

  protected async sendTransaction(
    tx: SendTxRequest,
    _signal: AbortSignal
  ): Promise<`0x${string}`> {
    const provider = this.provider;
    if (!provider) {
      throw new WalletAdapterError(
        "NOT_CONNECTED",
        "No hay una sesión activa de Tangem Wallet."
      );
    }

    const txObject: Record<string, string> = {
      from: getAddress(tx.from),
      to: getAddress(tx.to),
      data: tx.data,
    };
    if (tx.value !== undefined && tx.value > 0n) {
      txObject.value = toHex(tx.value);
    }

    const txHash = await provider.request<`0x${string}`>({
      method: "eth_sendTransaction",
      params: [txObject],
    });

    if (typeof txHash !== "string" || !txHash.startsWith("0x")) {
      throw new WalletAdapterError(
        "RPC_ERROR",
        "No se recibió un identificador de transacción válido desde Tangem Wallet."
      );
    }

    return txHash;
  }
}
