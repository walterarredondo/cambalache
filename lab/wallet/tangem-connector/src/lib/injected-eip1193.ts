import { getAddress, stringToHex, toHex } from "viem";
import {
  BaseWalletAdapter,
  parseChainIdValue,
  type SendTxRequest,
} from "./base-adapter";
import { buildVerdictTypedDataJson } from "./eip712";
import {
  WalletAdapterError,
  WalletChainMismatchError,
  WalletUserRejectedError,
  isUserRejectionError,
} from "./errors";
import type {
  Eip1193ProviderLike,
  PublicClientFactory,
  VerdictTypedData,
  WalletConnectOptions,
  WalletOperationOptions,
} from "./types";

export interface InjectedEip1193AdapterConfig {
  provider?: Eip1193ProviderLike;
  publicClientFactory?: PublicClientFactory;
  timeoutMs?: number;
}

function resolveBrowserEthereumProvider(): Eip1193ProviderLike | undefined {
  if (typeof globalThis === "undefined") {
    return undefined;
  }
  const maybeWindow = globalThis as unknown as {
    ethereum?: Eip1193ProviderLike;
  };
  return maybeWindow.ethereum;
}

export class InjectedEip1193Adapter extends BaseWalletAdapter {
  readonly kind = "injected_eip1193" as const;

  private readonly injectedProvider: Eip1193ProviderLike | undefined;
  private activeProvider: Eip1193ProviderLike | undefined;
  private detachListeners: (() => void) | undefined;

  constructor(config: InjectedEip1193AdapterConfig = {}) {
    super({
      timeoutMs: config.timeoutMs,
      publicClientFactory: config.publicClientFactory,
    });
    this.injectedProvider = config.provider;
  }

  private getProvider(): Eip1193ProviderLike {
    const provider =
      this.activeProvider ??
      this.injectedProvider ??
      resolveBrowserEthereumProvider();
    if (!provider) {
      throw new WalletAdapterError(
        "PROVIDER_UNAVAILABLE",
        "No se detectó ninguna billetera instalada en este navegador (como MetaMask o Rabby)."
      );
    }
    return provider;
  }

  async connect(opts: WalletConnectOptions): Promise<{
    address: `0x${string}`;
    chainId: number;
  }> {
    const provider = this.getProvider();
    this.activeProvider = provider;

    this.setState({
      status: "connecting",
      provider: this.kind,
    });

    try {
      const accounts = await provider.request<string[]>({
        method: "eth_requestAccounts",
      });
      const firstAccount = accounts?.[0];
      if (!firstAccount) {
        throw new WalletAdapterError(
          "NOT_CONNECTED",
          "La billetera del navegador no autorizó ninguna cuenta."
        );
      }

      const rawChainId = await provider.request<string | number>({
        method: "eth_chainId",
      });
      const activeChainId = parseChainIdValue(rawChainId);
      const address = getAddress(firstAccount);

      this.connectedAddress = address;
      this.connectedChainId = activeChainId;
      this.connectedRpcUrl = opts.rpcUrl;
      this.attachListeners(provider);

      this.setState({
        status: "connected",
        address,
        chainId: activeChainId,
        provider: this.kind,
      });

      return { address, chainId: activeChainId };
    } catch (err) {
      this.detachProviderListeners();
      this.activeProvider = undefined;
      this.clearConnectionState();
      if (err instanceof WalletAdapterError) {
        throw err;
      }
      if (isUserRejectionError(err)) {
        throw new WalletUserRejectedError(err);
      }
      throw new WalletAdapterError(
        "RPC_ERROR",
        "No se pudo conectar la billetera del navegador.",
        err instanceof Error ? err.message : String(err),
        err
      );
    }
  }

  private attachListeners(provider: Eip1193ProviderLike): void {
    this.detachProviderListeners();
    if (!provider.on) {
      return;
    }

    const onAccountsChanged = (accountsArg: unknown) => {
      const accounts = Array.isArray(accountsArg) ? accountsArg : [];
      const first = accounts[0];
      if (typeof first !== "string" || first.length === 0) {
        this.detachProviderListeners();
        this.activeProvider = undefined;
        this.clearConnectionState();
        return;
      }
      this.connectedAddress = getAddress(first);
      if (this.state.status === "connected") {
        this.restoreConnectedStateIfStillConnected();
      }
    };

    const onChainChanged = (chainArg: unknown) => {
      try {
        this.connectedChainId = parseChainIdValue(chainArg);
        if (this.state.status === "connected") {
          this.restoreConnectedStateIfStillConnected();
        }
      } catch {
        // Ignoramos notificaciones con formato inesperado.
      }
    };

    const onDisconnect = () => {
      this.detachProviderListeners();
      this.activeProvider = undefined;
      this.clearConnectionState();
    };

    provider.on("accountsChanged", onAccountsChanged);
    provider.on("chainChanged", onChainChanged);
    provider.on("disconnect", onDisconnect);

    this.detachListeners = () => {
      const remove =
        provider.removeListener?.bind(provider) ?? provider.off?.bind(provider);
      if (remove) {
        remove("accountsChanged", onAccountsChanged);
        remove("chainChanged", onChainChanged);
        remove("disconnect", onDisconnect);
      }
    };
  }

  private detachProviderListeners(): void {
    if (this.detachListeners) {
      this.detachListeners();
      this.detachListeners = undefined;
    }
  }

  async disconnect(): Promise<void> {
    this.detachProviderListeners();
    this.activeProvider = undefined;
    this.clearConnectionState();
  }

  protected override async resolveLiveChainId(): Promise<number> {
    this.requireConnected();
    const provider = this.getProvider();
    const raw = await provider.request<string | number>({
      method: "eth_chainId",
    });
    return parseChainIdValue(raw);
  }

  async ensureChain(
    chainId: number,
    opts?: WalletOperationOptions
  ): Promise<void> {
    this.requireConnected();
    const provider = this.getProvider();
    const current = await this.resolveLiveChainId();
    if (current === chainId) {
      this.connectedChainId = current;
      this.restoreConnectedStateIfStillConnected();
      return;
    }

    try {
      await this.runWithInteraction(
        {
          humanPrompt:
            "Revisa tu billetera del navegador y confirma el cambio de red",
          opts,
        },
        async () => {
          await provider.request({
            method: "wallet_switchEthereumChain",
            params: [{ chainId: toHex(chainId) }],
          });
        }
      );

      const updated = await this.resolveLiveChainId();
      this.connectedChainId = updated;
      if (updated !== chainId) {
        throw new WalletChainMismatchError(chainId, updated);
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
    const provider = this.getProvider();
    await this.assertStrictChain(chainId);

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
          "La firma recibida no tiene un formato válido."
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
    const provider = this.getProvider();
    const serializedJson = buildVerdictTypedDataJson(payload);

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
          "La firma de decisión recibida no tiene un formato válido."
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
    const provider = this.getProvider();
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
        "No se recibió un identificador de transacción válido."
      );
    }
    return txHash;
  }
}
