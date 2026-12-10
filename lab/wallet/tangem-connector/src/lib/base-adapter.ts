import {
  createPublicClient,
  encodeFunctionData,
  getAddress,
  http,
  zeroAddress,
  type Hex,
} from "viem";
import { CAMBALACHE_HTLC_ABI, ERC20_ABI } from "./abi";
import { HUMAN_NFC_PROMPTS, normalizeNfcTimeoutMs } from "./constants";
import {
  WalletAdapterError,
  WalletCancelledError,
  WalletChainMismatchError,
  WalletTimeoutError,
  WalletUserRejectedError,
  isUserRejectionError,
} from "./errors";
import {
  assertBytes32,
  assertNonZeroAddress,
  assertNonZeroBytes32,
  assertPositiveAmount,
  assertUint64,
  verifyLockedReceipt,
} from "./htlc";
import type {
  ClaimParams,
  LockERC20Params,
  LockNativeParams,
  PublicClientFactory,
  PublicClientLike,
  ReceiptLike,
  RefundParams,
  WalletAdapter,
  WalletConnectOptions,
  WalletInteractionState,
  WalletOperationOptions,
  WalletProviderKind,
  VerdictTypedData,
} from "./types";

export function parseChainIdValue(value: unknown): number {
  if (typeof value === "number" && Number.isSafeInteger(value) && value > 0) {
    return value;
  }
  if (typeof value === "bigint" && value > 0n) {
    return Number(value);
  }
  if (typeof value === "string") {
    const trimmed = value.trim();
    if (trimmed.startsWith("eip155:")) {
      const parsed = Number.parseInt(trimmed.slice("eip155:".length), 10);
      if (Number.isSafeInteger(parsed) && parsed > 0) {
        return parsed;
      }
    }
    if (trimmed.startsWith("0x") || trimmed.startsWith("0X")) {
      const parsed = Number.parseInt(trimmed, 16);
      if (Number.isSafeInteger(parsed) && parsed > 0) {
        return parsed;
      }
    }
    const parsed = Number.parseInt(trimmed, 10);
    if (Number.isSafeInteger(parsed) && parsed > 0) {
      return parsed;
    }
  }
  throw new WalletAdapterError(
    "RPC_ERROR",
    "No se pudo interpretar el identificador de la red activa.",
    `chainId=${String(value)}`
  );
}

export function createDefaultPublicClient(target: {
  chainId: number;
  rpcUrl: string;
}): PublicClientLike {
  const client = createPublicClient({
    transport: http(target.rpcUrl),
  });
  return {
    readContract: (args) =>
      client.readContract({
        address: args.address,
        abi: args.abi as never,
        functionName: args.functionName as never,
        args: args.args as never,
      }),
    waitForTransactionReceipt: async (args) => {
      const receipt = await client.waitForTransactionReceipt({
        hash: args.hash,
        timeout: args.timeout,
      });
      return {
        status: receipt.status,
        transactionHash: receipt.transactionHash,
        logs: receipt.logs,
      } satisfies ReceiptLike;
    },
    getChainId: () => client.getChainId(),
  };
}

export interface SendTxRequest {
  from: `0x${string}`;
  to: `0x${string}`;
  data: Hex;
  value?: bigint;
  chainId: number;
  rpcUrl: string;
}

export abstract class BaseWalletAdapter implements WalletAdapter {
  abstract readonly kind: WalletProviderKind;

  protected state: WalletInteractionState = { status: "disconnected" };
  protected connectedAddress: `0x${string}` | undefined;
  protected connectedChainId: number | undefined;
  protected connectedRpcUrl: string | undefined;
  protected readonly listeners = new Set<
    (state: WalletInteractionState) => void
  >();
  protected readonly defaultTimeoutMs: number;
  protected readonly publicClientFactory: PublicClientFactory;
  protected activeAbortController: AbortController | undefined;
  protected lastTerminationError: WalletAdapterError | undefined;

  constructor(opts?: {
    timeoutMs?: number;
    publicClientFactory?: PublicClientFactory;
  }) {
    this.defaultTimeoutMs = normalizeNfcTimeoutMs(opts?.timeoutMs);
    this.publicClientFactory =
      opts?.publicClientFactory ?? createDefaultPublicClient;
  }

  getState(): WalletInteractionState {
    return this.state;
  }

  subscribe(listener: (state: WalletInteractionState) => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  cancelPending(): void {
    if (this.activeAbortController && !this.activeAbortController.signal.aborted) {
      this.activeAbortController.abort(new WalletCancelledError());
    }
  }

  protected setState(next: WalletInteractionState): void {
    this.state = next;
    for (const listener of [...this.listeners]) {
      try {
        listener(next);
      } catch {
        // Aislamos errores de suscriptores de UI para no romper la máquina de estados.
      }
    }
  }

  protected restoreConnectedStateIfStillConnected(): void {
    if (this.connectedAddress && this.connectedChainId !== undefined) {
      this.setState({
        status: "connected",
        address: this.connectedAddress,
        chainId: this.connectedChainId,
        provider: this.kind,
      });
    } else if (this.state.status !== "disconnected") {
      this.setState({ status: "disconnected" });
    }
  }

  protected clearConnectionState(abortReason?: WalletAdapterError): void {
    this.connectedAddress = undefined;
    this.connectedChainId = undefined;
    this.connectedRpcUrl = undefined;
    this.lastTerminationError = abortReason;
    if (this.activeAbortController && !this.activeAbortController.signal.aborted) {
      this.activeAbortController.abort(
        abortReason ?? new WalletCancelledError("La sesión con la billetera se cerró.")
      );
    }
    this.activeAbortController = undefined;
    this.setState({ status: "disconnected" });
  }

  protected requireConnected(): {
    address: `0x${string}`;
    chainId: number;
  } {
    if (!this.connectedAddress || this.connectedChainId === undefined) {
      throw new WalletAdapterError(
        "NOT_CONNECTED",
        "Primero conecta tu billetera antes de continuar."
      );
    }
    return {
      address: this.connectedAddress,
      chainId: this.connectedChainId,
    };
  }

  protected async resolveLiveChainId(): Promise<number> {
    const { chainId } = this.requireConnected();
    return chainId;
  }

  protected async assertStrictChain(expectedChainId: number): Promise<void> {
    this.requireConnected();
    const liveChainId = await this.resolveLiveChainId();
    if (liveChainId !== expectedChainId) {
      this.connectedChainId = liveChainId;
      this.restoreConnectedStateIfStillConnected();
      throw new WalletChainMismatchError(expectedChainId, liveChainId);
    }
  }

  protected getDefaultPrompt(
    action: keyof typeof HUMAN_NFC_PROMPTS
  ): string {
    if (this.kind === "tangem_wc") {
      return HUMAN_NFC_PROMPTS[action];
    }
    switch (action) {
      case "approveErc20Step1":
        return "Paso 1 de 2: Revisa tu billetera y confirma la autorización del monto exacto";
      case "lockErc20Step2":
        return "Paso 2 de 2: Revisa tu billetera y confirma la protección de tus fondos";
      case "signSiwe":
        return "Revisa tu billetera y confirma tu acceso";
      case "signVerdict":
        return "Revisa tu billetera y confirma tu decisión";
      case "lockNative":
        return "Revisa tu billetera y confirma la protección de tus fondos";
      case "claim":
        return "Revisa tu billetera y confirma tu cobro";
      case "refund":
        return "Revisa tu billetera y confirma la recuperación de tus fondos";
      default:
        return "Revisa tu billetera para confirmar";
    }
  }

  protected shouldEmitAwaitingTap(): boolean {
    return this.kind !== "dev_anvil";
  }

  protected async runWithInteraction<T>(
    args: {
      humanPrompt: string;
      step?: { current: number; total: number };
      opts?: WalletOperationOptions;
      emitAwaiting?: boolean;
    },
    operation: (signal: AbortSignal) => Promise<T>
  ): Promise<T> {
    if (!this.connectedAddress || this.connectedChainId === undefined) {
      throw (
        this.lastTerminationError ??
        new WalletAdapterError(
          "NOT_CONNECTED",
          "La sesión con tu billetera ya no está activa."
        )
      );
    }

    const timeoutMs = normalizeNfcTimeoutMs(
      args.opts?.timeoutMs ?? this.defaultTimeoutMs
    );
    const controller = new AbortController();
    this.activeAbortController = controller;

    const toAbortError = (reason: unknown): WalletAdapterError => {
      if (reason instanceof WalletAdapterError) {
        return reason;
      }
      return new WalletCancelledError();
    };

    const externalSignal = args.opts?.signal;
    const onExternalAbort = () => {
      controller.abort(toAbortError(externalSignal?.reason));
    };

    if (externalSignal) {
      if (externalSignal.aborted) {
        this.activeAbortController = undefined;
        throw toAbortError(externalSignal.reason);
      }
      externalSignal.addEventListener("abort", onExternalAbort, { once: true });
    }

    const shouldEmit = args.emitAwaiting ?? this.shouldEmitAwaitingTap();
    if (shouldEmit) {
      this.setState({
        status: "awaiting_nfc_tap",
        provider: this.kind,
        humanPrompt: args.opts?.humanPrompt ?? args.humanPrompt,
        ...(args.step ? { step: args.step } : {}),
        startedAtMs: Date.now(),
        timeoutMs,
      });
    }

    let timer: ReturnType<typeof setTimeout> | undefined;

    try {
      const result = await new Promise<T>((resolve, reject) => {
        const onAbort = () => {
          reject(toAbortError(controller.signal.reason));
        };

        controller.signal.addEventListener("abort", onAbort, { once: true });

        timer = setTimeout(() => {
          const timeoutErr = new WalletTimeoutError(timeoutMs);
          controller.abort(timeoutErr);
          reject(timeoutErr);
        }, timeoutMs);

        Promise.resolve()
          .then(() => operation(controller.signal))
          .then(
            (value) => {
              if (!controller.signal.aborted) {
                resolve(value);
              }
            },
            (err: unknown) => {
              if (!controller.signal.aborted) {
                if (isUserRejectionError(err)) {
                  reject(new WalletUserRejectedError(err));
                } else if (err instanceof WalletAdapterError) {
                  reject(err);
                } else {
                  reject(
                    new WalletAdapterError(
                      "RPC_ERROR",
                      "Ocurrió un error al comunicarse con tu billetera.",
                      err instanceof Error ? err.message : String(err),
                      err
                    )
                  );
                }
              }
            }
          );
      });

      return result;
    } finally {
      if (timer !== undefined) {
        clearTimeout(timer);
      }
      if (externalSignal) {
        externalSignal.removeEventListener("abort", onExternalAbort);
      }
      if (this.activeAbortController === controller) {
        this.activeAbortController = undefined;
      }
    }
  }

  protected abstract sendTransaction(
    tx: SendTxRequest,
    signal: AbortSignal
  ): Promise<`0x${string}`>;

  abstract connect(opts: WalletConnectOptions): Promise<{
    address: `0x${string}`;
    chainId: number;
  }>;
  abstract disconnect(): Promise<void>;
  abstract ensureChain(chainId: number): Promise<void>;
  abstract signSiweMessage(
    message: string,
    opts?: WalletOperationOptions
  ): Promise<`0x${string}`>;
  abstract signVerdict(
    payload: VerdictTypedData,
    opts?: WalletOperationOptions
  ): Promise<`0x${string}`>;

  async lockNative(
    params: LockNativeParams,
    opts?: WalletOperationOptions
  ): Promise<{ txHash: `0x${string}`; lockId: `0x${string}` }> {
    const contractAddress = assertNonZeroAddress(
      params.contractAddress,
      "contrato"
    );
    const recipient = assertNonZeroAddress(params.recipient, "destinatario");
    const hashlock = assertNonZeroBytes32(params.hashlock, "compromiso");
    const timelock = assertUint64(params.timelock, "plazo");
    const salt = assertBytes32(params.salt, "salt");
    const amountWei = assertPositiveAmount(params.amountWei, "monto");

    const { address: sender } = this.requireConnected();
    await this.assertStrictChain(params.chainId);

    const data = encodeFunctionData({
      abi: CAMBALACHE_HTLC_ABI,
      functionName: "lockNative",
      args: [recipient, hashlock, timelock, salt],
    });

    try {
      const txHash = await this.runWithInteraction(
        {
          humanPrompt: this.getDefaultPrompt("lockNative"),
          opts,
        },
        (signal) =>
          this.sendTransaction(
            {
              from: sender,
              to: contractAddress,
              data,
              value: amountWei,
              chainId: params.chainId,
              rpcUrl: params.rpcUrl,
            },
            signal
          )
      );

      this.setState({ status: "broadcasting", txHash });

      const publicClient = this.publicClientFactory({
        chainId: params.chainId,
        rpcUrl: params.rpcUrl,
      });
      const receipt = await publicClient.waitForTransactionReceipt({
        hash: txHash,
      });

      const verified = verifyLockedReceipt(receipt, {
        chainId: params.chainId,
        contractAddress,
        sender,
        recipient,
        token: zeroAddress,
        amount: amountWei,
        hashlock,
        timelock,
        salt,
      });

      return { txHash, lockId: verified.lockId };
    } finally {
      this.restoreConnectedStateIfStillConnected();
    }
  }

  async lockERC20(
    params: LockERC20Params,
    opts?: WalletOperationOptions
  ): Promise<{
    approveTxHash?: `0x${string}`;
    txHash: `0x${string}`;
    lockId: `0x${string}`;
  }> {
    const contractAddress = assertNonZeroAddress(
      params.contractAddress,
      "contrato"
    );
    const recipient = assertNonZeroAddress(params.recipient, "destinatario");
    const token = assertNonZeroAddress(params.token, "token");
    const amount = assertPositiveAmount(params.amount, "monto");
    const hashlock = assertNonZeroBytes32(params.hashlock, "compromiso");
    const timelock = assertUint64(params.timelock, "plazo");
    const salt = assertBytes32(params.salt, "salt");

    const { address: sender } = this.requireConnected();
    await this.assertStrictChain(params.chainId);

    const publicClient = this.publicClientFactory({
      chainId: params.chainId,
      rpcUrl: params.rpcUrl,
    });

    const rawAllowance = await publicClient.readContract({
      address: token,
      abi: ERC20_ABI,
      functionName: "allowance",
      args: [sender, contractAddress],
    });
    const currentAllowance =
      typeof rawAllowance === "bigint"
        ? rawAllowance
        : BigInt(String(rawAllowance));

    let approveTxHash: `0x${string}` | undefined;

    try {
      if (currentAllowance < amount) {
        // WALL-TANGEM-002: aprobar SIEMPRE el monto exacto, nunca MaxUint256.
        const approveData = encodeFunctionData({
          abi: ERC20_ABI,
          functionName: "approve",
          args: [contractAddress, amount],
        });

        approveTxHash = await this.runWithInteraction(
          {
            humanPrompt: this.getDefaultPrompt("approveErc20Step1"),
            step: { current: 1, total: 2 },
            opts,
          },
          (signal) =>
            this.sendTransaction(
              {
                from: sender,
                to: token,
                data: approveData,
                value: 0n,
                chainId: params.chainId,
                rpcUrl: params.rpcUrl,
              },
              signal
            )
        );

        this.setState({ status: "broadcasting", txHash: approveTxHash });

        const approveReceipt = await publicClient.waitForTransactionReceipt({
          hash: approveTxHash,
        });
        if (approveReceipt.status !== "success") {
          throw new WalletAdapterError(
            "TX_REVERTED",
            "La autorización del token fue revertida en la cadena.",
            `approveTxHash=${approveTxHash}`
          );
        }

        // Volvemos a verificar la red antes del segundo toque NFC.
        await this.assertStrictChain(params.chainId);
      }

      const lockData = encodeFunctionData({
        abi: CAMBALACHE_HTLC_ABI,
        functionName: "lockERC20",
        args: [recipient, token, amount, hashlock, timelock, salt],
      });

      const txHash = await this.runWithInteraction(
        {
          humanPrompt:
            approveTxHash !== undefined
              ? this.getDefaultPrompt("lockErc20Step2")
              : this.getDefaultPrompt("lockNative"),
          ...(approveTxHash !== undefined
            ? { step: { current: 2, total: 2 } }
            : {}),
          opts,
        },
        (signal) =>
          this.sendTransaction(
            {
              from: sender,
              to: contractAddress,
              data: lockData,
              value: 0n,
              chainId: params.chainId,
              rpcUrl: params.rpcUrl,
            },
            signal
          )
      );

      this.setState({ status: "broadcasting", txHash });

      const receipt = await publicClient.waitForTransactionReceipt({
        hash: txHash,
      });

      const verified = verifyLockedReceipt(receipt, {
        chainId: params.chainId,
        contractAddress,
        sender,
        recipient,
        token,
        amount,
        hashlock,
        timelock,
        salt,
      });

      return approveTxHash !== undefined
        ? { approveTxHash, txHash, lockId: verified.lockId }
        : { txHash, lockId: verified.lockId };
    } finally {
      this.restoreConnectedStateIfStillConnected();
    }
  }

  async claim(
    params: ClaimParams,
    opts?: WalletOperationOptions
  ): Promise<{ txHash: `0x${string}` }> {
    const contractAddress = assertNonZeroAddress(
      params.contractAddress,
      "contrato"
    );
    const lockId = assertBytes32(params.lockId, "lockId");
    const preimage = assertBytes32(params.preimage, "autorización");

    const { address: sender } = this.requireConnected();
    await this.assertStrictChain(params.chainId);

    const data = encodeFunctionData({
      abi: CAMBALACHE_HTLC_ABI,
      functionName: "claim",
      args: [lockId, preimage],
    });

    try {
      const txHash = await this.runWithInteraction(
        {
          humanPrompt: this.getDefaultPrompt("claim"),
          opts,
        },
        (signal) =>
          this.sendTransaction(
            {
              from: sender,
              to: contractAddress,
              data,
              value: 0n,
              chainId: params.chainId,
              rpcUrl: params.rpcUrl,
            },
            signal
          )
      );

      this.setState({ status: "broadcasting", txHash });

      const publicClient = this.publicClientFactory({
        chainId: params.chainId,
        rpcUrl: params.rpcUrl,
      });
      const receipt = await publicClient.waitForTransactionReceipt({
        hash: txHash,
      });
      if (receipt.status !== "success") {
        throw new WalletAdapterError(
          "TX_REVERTED",
          "El cobro fue revertido por la cadena.",
          `txHash=${txHash}`
        );
      }

      return { txHash };
    } finally {
      this.restoreConnectedStateIfStillConnected();
    }
  }

  async refund(
    params: RefundParams,
    opts?: WalletOperationOptions
  ): Promise<{ txHash: `0x${string}` }> {
    const contractAddress = assertNonZeroAddress(
      params.contractAddress,
      "contrato"
    );
    const lockId = assertBytes32(params.lockId, "lockId");

    const { address: sender } = this.requireConnected();
    await this.assertStrictChain(params.chainId);

    const data = encodeFunctionData({
      abi: CAMBALACHE_HTLC_ABI,
      functionName: "refund",
      args: [lockId],
    });

    try {
      const txHash = await this.runWithInteraction(
        {
          humanPrompt: this.getDefaultPrompt("refund"),
          opts,
        },
        (signal) =>
          this.sendTransaction(
            {
              from: sender,
              to: contractAddress,
              data,
              value: 0n,
              chainId: params.chainId,
              rpcUrl: params.rpcUrl,
            },
            signal
          )
      );

      this.setState({ status: "broadcasting", txHash });

      const publicClient = this.publicClientFactory({
        chainId: params.chainId,
        rpcUrl: params.rpcUrl,
      });
      const receipt = await publicClient.waitForTransactionReceipt({
        hash: txHash,
      });
      if (receipt.status !== "success") {
        throw new WalletAdapterError(
          "TX_REVERTED",
          "La recuperación de fondos fue revertida por la cadena. Verifica si el plazo ya venció.",
          `txHash=${txHash}`
        );
      }

      return { txHash };
    } finally {
      this.restoreConnectedStateIfStillConnected();
    }
  }

  protected normalizeAddress(addr: string): `0x${string}` {
    return getAddress(addr);
  }
}
