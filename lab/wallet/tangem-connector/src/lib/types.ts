import type { Hex, Log, TransactionReceipt } from "viem";

export type WalletProviderKind = "tangem_wc" | "injected_eip1193" | "dev_anvil";

export type WalletInteractionState =
  | { status: "disconnected" }
  | {
      status: "connecting";
      provider: WalletProviderKind;
      qrUri?: string;
      tangemDeepLink?: string;
    }
  | {
      status: "connected";
      address: `0x${string}`;
      chainId: number;
      provider: WalletProviderKind;
    }
  | {
      status: "awaiting_nfc_tap";
      provider: WalletProviderKind;
      humanPrompt: string;
      step?: { current: number; total: number };
      startedAtMs: number;
      timeoutMs: number;
    }
  | { status: "broadcasting"; txHash: `0x${string}` };

export interface HtlcTarget {
  contractAddress: `0x${string}`;
  chainId: number;
  rpcUrl: string;
}

export interface VerdictTypedData {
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
    issuedAt: bigint;
    expiresAt: bigint;
  };
}

export interface WalletConnectOptions {
  chainId: number;
  rpcUrl: string;
  walletConnectProjectId?: string;
  signal?: AbortSignal;
}

export interface WalletOperationOptions {
  signal?: AbortSignal;
  timeoutMs?: number;
  humanPrompt?: string;
}

export interface LockNativeParams extends HtlcTarget {
  recipient: `0x${string}`;
  hashlock: `0x${string}`;
  timelock: bigint;
  salt: `0x${string}`;
  amountWei: bigint;
}

export interface LockERC20Params extends HtlcTarget {
  recipient: `0x${string}`;
  token: `0x${string}`;
  amount: bigint;
  hashlock: `0x${string}`;
  timelock: bigint;
  salt: `0x${string}`;
}

export interface ClaimParams extends HtlcTarget {
  lockId: `0x${string}`;
  preimage: `0x${string}`;
}

export interface RefundParams extends HtlcTarget {
  lockId: `0x${string}`;
}

export interface WalletAdapter {
  readonly kind: WalletProviderKind;
  getState(): WalletInteractionState;
  subscribe(listener: (state: WalletInteractionState) => void): () => void;
  connect(opts: WalletConnectOptions): Promise<{
    address: `0x${string}`;
    chainId: number;
  }>;
  disconnect(): Promise<void>;
  ensureChain(chainId: number): Promise<void>;

  // 1. Autenticación SIWE (personal_sign)
  signSiweMessage(
    message: string,
    opts?: WalletOperationOptions
  ): Promise<`0x${string}`>;

  // 2. Firma binaria del Verificador (eth_signTypedData_v4)
  signVerdict(
    payload: VerdictTypedData,
    opts?: WalletOperationOptions
  ): Promise<`0x${string}`>;

  // 3. Operaciones on-chain sobre CambalacheHTLC.sol (eth_sendTransaction)
  lockNative(
    params: LockNativeParams,
    opts?: WalletOperationOptions
  ): Promise<{ txHash: `0x${string}`; lockId: `0x${string}` }>;

  lockERC20(
    params: LockERC20Params,
    opts?: WalletOperationOptions
  ): Promise<{
    approveTxHash?: `0x${string}`;
    txHash: `0x${string}`;
    lockId: `0x${string}`;
  }>;

  claim(
    params: ClaimParams,
    opts?: WalletOperationOptions
  ): Promise<{ txHash: `0x${string}` }>;

  refund(
    params: RefundParams,
    opts?: WalletOperationOptions
  ): Promise<{ txHash: `0x${string}` }>;

  resetSession?(): Promise<void>;
  cancelPending?(): void;
}

export interface Eip1193RequestArgs {
  method: string;
  params?: readonly unknown[] | Record<string, unknown>;
}

export interface Eip1193ProviderLike {
  request<T = unknown>(args: Eip1193RequestArgs): Promise<T>;
  on?(event: string, listener: (...args: unknown[]) => void): void;
  removeListener?(event: string, listener: (...args: unknown[]) => void): void;
  off?(event: string, listener: (...args: unknown[]) => void): void;
}

export interface WalletConnectProviderLike extends Eip1193ProviderLike {
  connect(opts?: {
    chains?: number[];
    optionalChains?: number[];
    rpcMap?: Record<string, string> | Record<number, string>;
    pairingTopic?: string;
  }): Promise<void>;
  disconnect(): Promise<void>;
  accounts?: string[];
  chainId?: number;
  session?: {
    topic?: string;
    expiry?: number;
    namespaces?: Record<string, unknown>;
  };
  signer?: {
    client?: {
      on?(event: string, listener: (...args: unknown[]) => void): void;
      off?(event: string, listener: (...args: unknown[]) => void): void;
      removeListener?(event: string, listener: (...args: unknown[]) => void): void;
      pairing?: {
        getAll?: (filter?: { active?: boolean }) => Array<{ topic: string }>;
        delete?: (topic: string, reason: { code: number; message: string }) => Promise<void>;
      };
    };
  };
}

export interface ReceiptLike {
  status: "success" | "reverted" | TransactionReceipt["status"];
  transactionHash: Hex;
  logs: readonly Pick<Log, "address" | "data" | "topics">[];
}

export interface PublicClientLike {
  readContract(args: {
    address: `0x${string}`;
    abi: readonly unknown[];
    functionName: string;
    args?: readonly unknown[];
  }): Promise<unknown>;
  waitForTransactionReceipt(args: {
    hash: `0x${string}`;
    timeout?: number;
  }): Promise<ReceiptLike>;
  getChainId?(): Promise<number>;
}

export type PublicClientFactory = (target: {
  chainId: number;
  rpcUrl: string;
}) => PublicClientLike;

export enum OnChainLockStatus {
  NONE = 0,
  LOCKED = 1,
  CLAIMED = 2,
  REFUNDED = 3,
}

export interface OnChainLock {
  sender: `0x${string}`;
  recipient: `0x${string}`;
  token: `0x${string}`;
  amount: bigint;
  hashlock: `0x${string}`;
  timelock: bigint;
  status: OnChainLockStatus;
}
