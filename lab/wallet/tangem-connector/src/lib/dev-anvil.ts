import {
  createWalletClient,
  defineChain,
  getAddress,
  http,
  type Hex,
} from "viem";
import { mnemonicToAccount, type HDAccount } from "viem/accounts";
import { BaseWalletAdapter, type SendTxRequest } from "./base-adapter";
import { ANVIL_CHAIN_ID, ANVIL_DEV_MNEMONIC } from "./constants";
import { toViemVerdictTypedData } from "./eip712";
import { WalletAdapterError } from "./errors";
import type {
  PublicClientFactory,
  VerdictTypedData,
  WalletConnectOptions,
  WalletOperationOptions,
} from "./types";

export type DevAnvilAccountIndex = 0 | 1 | 2;

export interface DevAnvilTxSender {
  sendTransaction(args: {
    account: HDAccount;
    to: `0x${string}`;
    data: Hex;
    value?: bigint;
    rpcUrl: string;
  }): Promise<`0x${string}`>;
}

export interface DevAnvilAdapterConfig {
  /** Bandera explícita CAMBALACHE_DEV_WALLETS=true requerida por WALL-ADAPT-001. */
  devWalletsEnabled: boolean;
  accountIndex?: DevAnvilAccountIndex;
  publicClientFactory?: PublicClientFactory;
  txSender?: DevAnvilTxSender;
  timeoutMs?: number;
}

const ANVIL_LOCAL_CHAIN = defineChain({
  id: ANVIL_CHAIN_ID,
  name: "Anvil Local",
  nativeCurrency: { name: "Ether", symbol: "ETH", decimals: 18 },
  rpcUrls: {
    default: { http: ["http://127.0.0.1:8545"] },
  },
});

export function getAnvilDevAccount(index: DevAnvilAccountIndex): HDAccount {
  return mnemonicToAccount(ANVIL_DEV_MNEMONIC, { addressIndex: index });
}

const defaultDevTxSender: DevAnvilTxSender = {
  async sendTransaction({ account, to, data, value, rpcUrl }) {
    const client = createWalletClient({
      account,
      chain: ANVIL_LOCAL_CHAIN,
      transport: http(rpcUrl),
    });
    return client.sendTransaction({
      account,
      chain: ANVIL_LOCAL_CHAIN,
      to,
      data,
      value: value ?? 0n,
    });
  },
};

export class DevAnvilAdapter extends BaseWalletAdapter {
  readonly kind = "dev_anvil" as const;

  private readonly devWalletsEnabled: boolean;
  private readonly txSender: DevAnvilTxSender;
  private accountIndex: DevAnvilAccountIndex;
  private account: HDAccount | undefined;

  constructor(config: DevAnvilAdapterConfig) {
    super({
      timeoutMs: config.timeoutMs,
      publicClientFactory: config.publicClientFactory,
    });
    this.devWalletsEnabled = config.devWalletsEnabled === true;
    this.accountIndex = config.accountIndex ?? 0;
    this.txSender = config.txSender ?? defaultDevTxSender;
  }

  private assertDevWalletAllowed(chainId: number): void {
    if (!this.devWalletsEnabled) {
      throw new WalletAdapterError(
        "DEV_WALLET_FORBIDDEN",
        "Las billeteras locales de prueba están deshabilitadas en esta configuración.",
        "CAMBALACHE_DEV_WALLETS !== true"
      );
    }
    if (chainId !== ANVIL_CHAIN_ID) {
      throw new WalletAdapterError(
        "DEV_WALLET_FORBIDDEN",
        `Las billeteras locales de prueba solo funcionan en Anvil local (red ${ANVIL_CHAIN_ID}).`,
        `chainId=${chainId}`
      );
    }
  }

  setAccountIndex(index: DevAnvilAccountIndex): void {
    this.accountIndex = index;
    if (this.account && this.connectedChainId === ANVIL_CHAIN_ID) {
      this.account = getAnvilDevAccount(index);
      this.connectedAddress = getAddress(this.account.address);
      this.restoreConnectedStateIfStillConnected();
    }
  }

  getAccountIndex(): DevAnvilAccountIndex {
    return this.accountIndex;
  }

  async connect(opts: WalletConnectOptions): Promise<{
    address: `0x${string}`;
    chainId: number;
  }> {
    this.assertDevWalletAllowed(opts.chainId);

    this.setState({
      status: "connecting",
      provider: this.kind,
    });

    const account = getAnvilDevAccount(this.accountIndex);
    const address = getAddress(account.address);

    this.account = account;
    this.connectedAddress = address;
    this.connectedChainId = ANVIL_CHAIN_ID;
    this.connectedRpcUrl = opts.rpcUrl;

    this.setState({
      status: "connected",
      address,
      chainId: ANVIL_CHAIN_ID,
      provider: this.kind,
    });

    return { address, chainId: ANVIL_CHAIN_ID };
  }

  async disconnect(): Promise<void> {
    this.account = undefined;
    this.clearConnectionState();
  }

  async ensureChain(chainId: number): Promise<void> {
    this.assertDevWalletAllowed(chainId);
    this.requireConnected();
  }

  protected override async assertStrictChain(expectedChainId: number): Promise<void> {
    this.assertDevWalletAllowed(expectedChainId);
    await super.assertStrictChain(expectedChainId);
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
    const { chainId } = this.requireConnected();
    this.assertDevWalletAllowed(chainId);
    const account = this.account;
    if (!account) {
      throw new WalletAdapterError(
        "NOT_CONNECTED",
        "Primero conecta una cuenta local de prueba."
      );
    }

    try {
      return await this.runWithInteraction(
        {
          humanPrompt: this.getDefaultPrompt("signSiwe"),
          opts,
          emitAwaiting: false,
        },
        () => account.signMessage({ message })
      );
    } finally {
      this.restoreConnectedStateIfStillConnected();
    }
  }

  async signVerdict(
    payload: VerdictTypedData,
    opts?: WalletOperationOptions
  ): Promise<`0x${string}`> {
    this.requireConnected();
    this.assertDevWalletAllowed(payload.domain.chainId);
    const account = this.account;
    if (!account) {
      throw new WalletAdapterError(
        "NOT_CONNECTED",
        "Primero conecta una cuenta local de prueba."
      );
    }

    const viemTypedData = toViemVerdictTypedData(payload);

    try {
      return await this.runWithInteraction(
        {
          humanPrompt: this.getDefaultPrompt("signVerdict"),
          opts,
          emitAwaiting: false,
        },
        () => account.signTypedData(viemTypedData)
      );
    } finally {
      this.restoreConnectedStateIfStillConnected();
    }
  }

  protected async sendTransaction(
    tx: SendTxRequest,
    _signal: AbortSignal
  ): Promise<`0x${string}`> {
    this.assertDevWalletAllowed(tx.chainId);
    const account = this.account;
    if (!account) {
      throw new WalletAdapterError(
        "NOT_CONNECTED",
        "Primero conecta una cuenta local de prueba."
      );
    }

    return this.txSender.sendTransaction({
      account,
      to: tx.to,
      data: tx.data,
      value: tx.value,
      rpcUrl: tx.rpcUrl,
    });
  }
}
