import {
  decodeFunctionData,
  encodeAbiParameters,
  encodeEventTopics,
  getAddress,
  hexToString,
  keccak256,
  numberToHex,
  stringToHex,
  zeroAddress,
  type Hex,
} from "viem";
import { mnemonicToAccount, type HDAccount } from "viem/accounts";
import {
  ANVIL_DEV_MNEMONIC,
  CAMBALACHE_HTLC_ABI,
  ERC20_ABI,
  OnChainLockStatus,
  computeHashlock,
  computeLockId,
  type DevAnvilAccountIndex,
  type DevAnvilTxSender,
  type Eip1193ProviderLike,
  type Eip1193RequestArgs,
  type OnChainLock,
  type PublicClientFactory,
  type PublicClientLike,
  type ReceiptLike,
  type TangemProviderInitOptions,
  type WalletConnectProviderLike,
} from "../lib";

export interface RecordedTx {
  txHash: `0x${string}`;
  from: `0x${string}`;
  to: `0x${string}`;
  data: Hex;
  value: bigint;
  functionName: string;
  args: readonly unknown[];
}

export class SimulatedHtlcChain {
  chainId: number;
  nowSec: bigint;
  readonly htlcAddress: `0x${string}`;
  readonly tokenAddress: `0x${string}`;
  readonly allowances = new Map<string, bigint>();
  readonly locks = new Map<`0x${string}`, OnChainLock>();
  readonly receipts = new Map<`0x${string}`, ReceiptLike>();
  readonly recordedTxs: RecordedTx[] = [];
  tamperNextLockedEventId = false;
  revertNextApprove = false;
  private txCounter = 0;

  constructor(opts: {
    chainId: number;
    htlcAddress: `0x${string}`;
    tokenAddress: `0x${string}`;
    initialTimestamp?: bigint;
  }) {
    this.chainId = opts.chainId;
    this.htlcAddress = getAddress(opts.htlcAddress);
    this.tokenAddress = getAddress(opts.tokenAddress);
    this.nowSec = opts.initialTimestamp ?? 1_760_000_000n;
  }

  advanceTime(seconds: bigint): void {
    this.nowSec += seconds;
  }

  private allowanceKey(owner: `0x${string}`, spender: `0x${string}`): string {
    return `${getAddress(owner).toLowerCase()}:${getAddress(spender).toLowerCase()}`;
  }

  getAllowance(owner: `0x${string}`, spender: `0x${string}`): bigint {
    return this.allowances.get(this.allowanceKey(owner, spender)) ?? 0n;
  }

  setAllowance(owner: `0x${string}`, spender: `0x${string}`, amount: bigint): void {
    this.allowances.set(this.allowanceKey(owner, spender), amount);
  }

  private nextTxHash(): `0x${string}` {
    this.txCounter += 1;
    return keccak256(stringToHex(`sim-tx-${this.chainId}-${this.txCounter}`));
  }

  executeTransaction(tx: {
    from: `0x${string}`;
    to: `0x${string}`;
    data: Hex;
    value?: bigint;
  }): `0x${string}` {
    const from = getAddress(tx.from);
    const to = getAddress(tx.to);
    const value = tx.value ?? 0n;
    const txHash = this.nextTxHash();

    // 1. Llamadas al token ERC-20 (approve)
    if (to.toLowerCase() === this.tokenAddress.toLowerCase()) {
      const decoded = decodeFunctionData({
        abi: ERC20_ABI,
        data: tx.data,
      });

      this.recordedTxs.push({
        txHash,
        from,
        to,
        data: tx.data,
        value,
        functionName: decoded.functionName,
        args: decoded.args ?? [],
      });

      if (decoded.functionName === "approve") {
        if (this.revertNextApprove) {
          this.revertNextApprove = false;
          this.receipts.set(txHash, {
            status: "reverted",
            transactionHash: txHash,
            logs: [],
          });
          return txHash;
        }
        const [spender, amount] = decoded.args as [`0x${string}`, bigint];
        this.setAllowance(from, spender, amount);
        this.receipts.set(txHash, {
          status: "success",
          transactionHash: txHash,
          logs: [],
        });
        return txHash;
      }

      throw new Error(`Unsupported token method: ${decoded.functionName}`);
    }

    // 2. Llamadas a CambalacheHTLC
    if (to.toLowerCase() === this.htlcAddress.toLowerCase()) {
      const decoded = decodeFunctionData({
        abi: CAMBALACHE_HTLC_ABI,
        data: tx.data,
      });

      this.recordedTxs.push({
        txHash,
        from,
        to,
        data: tx.data,
        value,
        functionName: decoded.functionName,
        args: decoded.args ?? [],
      });

      if (decoded.functionName === "lockNative") {
        const [recipient, hashlock, timelock, salt] = decoded.args as [
          `0x${string}`,
          `0x${string}`,
          bigint,
          `0x${string}`,
        ];
        if (value <= 0n || timelock <= this.nowSec) {
          this.receipts.set(txHash, {
            status: "reverted",
            transactionHash: txHash,
            logs: [],
          });
          return txHash;
        }

        const realLockId = computeLockId({
          chainId: this.chainId,
          contractAddress: this.htlcAddress,
          sender: from,
          recipient,
          token: zeroAddress,
          amount: value,
          hashlock,
          timelock,
          salt,
        });

        const emittedLockId = this.tamperNextLockedEventId
          ? keccak256(realLockId)
          : realLockId;
        this.tamperNextLockedEventId = false;

        this.locks.set(realLockId.toLowerCase() as `0x${string}`, {
          sender: from,
          recipient: getAddress(recipient),
          token: zeroAddress,
          amount: value,
          hashlock: hashlock.toLowerCase() as `0x${string}`,
          timelock,
          status: OnChainLockStatus.LOCKED,
        });

        const topics = encodeEventTopics({
          abi: CAMBALACHE_HTLC_ABI,
          eventName: "Locked",
          args: {
            lockId: emittedLockId,
            sender: from,
            recipient: getAddress(recipient),
          },
        });

        const logData = encodeAbiParameters(
          [
            { name: "token", type: "address" },
            { name: "amount", type: "uint256" },
            { name: "hashlock", type: "bytes32" },
            { name: "timelock", type: "uint64" },
          ],
          [zeroAddress, value, hashlock, timelock]
        );

        this.receipts.set(txHash, {
          status: "success",
          transactionHash: txHash,
          logs: [
            {
              address: this.htlcAddress,
              data: logData,
              topics: topics as [Hex, ...Hex[]],
            },
          ],
        });
        return txHash;
      }

      if (decoded.functionName === "lockERC20") {
        const [recipient, token, amount, hashlock, timelock, salt] =
          decoded.args as [
            `0x${string}`,
            `0x${string}`,
            bigint,
            `0x${string}`,
            bigint,
            `0x${string}`,
          ];

        const allowance = this.getAllowance(from, this.htlcAddress);
        if (allowance < amount || amount <= 0n || timelock <= this.nowSec) {
          this.receipts.set(txHash, {
            status: "reverted",
            transactionHash: txHash,
            logs: [],
          });
          return txHash;
        }

        this.setAllowance(from, this.htlcAddress, allowance - amount);

        const lockId = computeLockId({
          chainId: this.chainId,
          contractAddress: this.htlcAddress,
          sender: from,
          recipient,
          token,
          amount,
          hashlock,
          timelock,
          salt,
        });

        this.locks.set(lockId.toLowerCase() as `0x${string}`, {
          sender: from,
          recipient: getAddress(recipient),
          token: getAddress(token),
          amount,
          hashlock: hashlock.toLowerCase() as `0x${string}`,
          timelock,
          status: OnChainLockStatus.LOCKED,
        });

        const topics = encodeEventTopics({
          abi: CAMBALACHE_HTLC_ABI,
          eventName: "Locked",
          args: {
            lockId,
            sender: from,
            recipient: getAddress(recipient),
          },
        });

        const logData = encodeAbiParameters(
          [
            { name: "token", type: "address" },
            { name: "amount", type: "uint256" },
            { name: "hashlock", type: "bytes32" },
            { name: "timelock", type: "uint64" },
          ],
          [getAddress(token), amount, hashlock, timelock]
        );

        this.receipts.set(txHash, {
          status: "success",
          transactionHash: txHash,
          logs: [
            {
              address: this.htlcAddress,
              data: logData,
              topics: topics as [Hex, ...Hex[]],
            },
          ],
        });
        return txHash;
      }

      if (decoded.functionName === "claim") {
        const [lockId, preimage] = decoded.args as [`0x${string}`, `0x${string}`];
        const key = lockId.toLowerCase() as `0x${string}`;
        const lock = this.locks.get(key);
        const valid =
          lock &&
          lock.status === OnChainLockStatus.LOCKED &&
          lock.recipient.toLowerCase() === from.toLowerCase() &&
          this.nowSec < lock.timelock &&
          computeHashlock(preimage).toLowerCase() === lock.hashlock.toLowerCase();

        if (!valid || !lock) {
          this.receipts.set(txHash, {
            status: "reverted",
            transactionHash: txHash,
            logs: [],
          });
          return txHash;
        }

        lock.status = OnChainLockStatus.CLAIMED;
        const topics = encodeEventTopics({
          abi: CAMBALACHE_HTLC_ABI,
          eventName: "Claimed",
          args: { lockId },
        });
        const logData = encodeAbiParameters(
          [{ name: "preimage", type: "bytes32" }],
          [preimage]
        );
        this.receipts.set(txHash, {
          status: "success",
          transactionHash: txHash,
          logs: [
            {
              address: this.htlcAddress,
              data: logData,
              topics: topics as [Hex, ...Hex[]],
            },
          ],
        });
        return txHash;
      }

      if (decoded.functionName === "refund") {
        const [lockId] = decoded.args as [`0x${string}`];
        const key = lockId.toLowerCase() as `0x${string}`;
        const lock = this.locks.get(key);
        const valid =
          lock &&
          lock.status === OnChainLockStatus.LOCKED &&
          lock.sender.toLowerCase() === from.toLowerCase() &&
          this.nowSec >= lock.timelock;

        if (!valid || !lock) {
          this.receipts.set(txHash, {
            status: "reverted",
            transactionHash: txHash,
            logs: [],
          });
          return txHash;
        }

        lock.status = OnChainLockStatus.REFUNDED;
        const topics = encodeEventTopics({
          abi: CAMBALACHE_HTLC_ABI,
          eventName: "Refunded",
          args: { lockId },
        });
        this.receipts.set(txHash, {
          status: "success",
          transactionHash: txHash,
          logs: [
            {
              address: this.htlcAddress,
              data: "0x",
              topics: topics as [Hex, ...Hex[]],
            },
          ],
        });
        return txHash;
      }
    }

    throw new Error(`Unknown target contract: ${to}`);
  }

  createPublicClientFactory(): PublicClientFactory {
    return (): PublicClientLike => ({
      readContract: async (args) => {
        if (args.functionName === "allowance") {
          const [owner, spender] = args.args as [`0x${string}`, `0x${string}`];
          return this.getAllowance(owner, spender);
        }
        if (args.functionName === "getLock") {
          const [lockId] = args.args as [`0x${string}`];
          return this.locks.get(lockId.toLowerCase() as `0x${string}`);
        }
        throw new Error(`Unsupported readContract: ${args.functionName}`);
      },
      waitForTransactionReceipt: async ({ hash }) => {
        const receipt = this.receipts.get(hash);
        if (!receipt) {
          throw new Error(`Receipt not found for ${hash}`);
        }
        return receipt;
      },
      getChainId: async () => this.chainId,
    });
  }

  createDevTxSender(): DevAnvilTxSender {
    return {
      sendTransaction: async ({ account, to, data, value }) =>
        this.executeTransaction({
          from: account.address,
          to,
          data,
          value,
        }),
    };
  }
}

type Listener = (...args: unknown[]) => void;

class SimpleEmitter {
  private readonly map = new Map<string, Set<Listener>>();

  on(event: string, listener: Listener): void {
    let set = this.map.get(event);
    if (!set) {
      set = new Set();
      this.map.set(event, set);
    }
    set.add(listener);
  }

  off(event: string, listener: Listener): void {
    this.map.get(event)?.delete(listener);
  }

  removeListener(event: string, listener: Listener): void {
    this.off(event, listener);
  }

  emit(event: string, ...args: unknown[]): void {
    const set = this.map.get(event);
    if (!set) return;
    for (const listener of [...set]) {
      listener(...args);
    }
  }
}

export class MockWalletConnectProvider
  implements WalletConnectProviderLike, Eip1193ProviderLike
{
  private readonly emitter = new SimpleEmitter();
  private readonly clientEmitter = new SimpleEmitter();
  readonly account: HDAccount;
  readonly chain: SimulatedHtlcChain;
  readonly initOptions?: TangemProviderInitOptions;
  readonly recordedRequests: Eip1193RequestArgs[] = [];
  readonly deletedPairings: string[] = [];

  accounts: string[] = [];
  chainId: number;
  session:
    | {
        topic?: string;
        expiry?: number;
        namespaces?: Record<string, unknown>;
      }
    | undefined;

  qrUriToEmit =
    "wc:7f6e504bfad60b485450578e05678ed3e8e8c4751d3c6160be17160d63ec90f9@2?relay-protocol=irn&symKey=587d5484ce2a2a6ee3ba1962fdd7e8588e06200c46823bd18fbd67def96ad303";
  hangNextRequest = false;
  rejectNextRequest = false;
  disconnectCalled = false;

  readonly signer: WalletConnectProviderLike["signer"];

  constructor(opts: {
    chain: SimulatedHtlcChain;
    accountIndex?: DevAnvilAccountIndex;
    initOptions?: TangemProviderInitOptions;
    initialChainId?: number;
  }) {
    this.chain = opts.chain;
    this.account = mnemonicToAccount(ANVIL_DEV_MNEMONIC, {
      addressIndex: opts.accountIndex ?? 0,
    });
    this.chainId = opts.initialChainId ?? opts.chain.chainId;
    this.initOptions = opts.initOptions;

    const pairings = [{ topic: "pairing-topic-mock-1" }];
    this.signer = {
      client: {
        on: (event, listener) => this.clientEmitter.on(event, listener),
        off: (event, listener) => this.clientEmitter.off(event, listener),
        removeListener: (event, listener) =>
          this.clientEmitter.removeListener(event, listener),
        pairing: {
          getAll: () => [...pairings],
          delete: async (topic) => {
            this.deletedPairings.push(topic);
          },
        },
      },
    };
  }

  on(event: string, listener: Listener): void {
    this.emitter.on(event, listener);
  }

  off(event: string, listener: Listener): void {
    this.emitter.off(event, listener);
  }

  removeListener(event: string, listener: Listener): void {
    this.emitter.removeListener(event, listener);
  }

  async connect(): Promise<void> {
    this.emitter.emit("display_uri", this.qrUriToEmit);
    await Promise.resolve();
    this.accounts = [this.account.address];
    this.session = {
      topic: "session-topic-mock-1",
      expiry: Math.floor(Date.now() / 1000) + 86_400,
    };
  }

  async disconnect(): Promise<void> {
    this.disconnectCalled = true;
    this.session = undefined;
    this.accounts = [];
  }

  simulateSessionDelete(): void {
    this.session = undefined;
    this.accounts = [];
    this.emitter.emit("session_delete", { topic: "session-topic-mock-1" });
  }

  simulateSessionExpire(): void {
    this.session = undefined;
    this.accounts = [];
    this.clientEmitter.emit("session_expire", { topic: "session-topic-mock-1" });
  }

  simulateDisconnect(): void {
    this.session = undefined;
    this.accounts = [];
    this.emitter.emit("disconnect", { code: 6000, message: "Disconnected" });
  }

  simulateChainChanged(nextChainId: number): void {
    this.chainId = nextChainId;
    this.emitter.emit("chainChanged", numberToHex(nextChainId));
  }

  simulateAccountsChanged(nextAccounts: string[]): void {
    this.accounts = [...nextAccounts];
    this.emitter.emit("accountsChanged", nextAccounts);
  }

  async request<T = unknown>(args: Eip1193RequestArgs): Promise<T> {
    this.recordedRequests.push(args);

    if (
      args.method === "personal_sign" ||
      args.method === "eth_signTypedData_v4" ||
      args.method === "eth_sendTransaction" ||
      args.method === "wallet_switchEthereumChain"
    ) {
      if (this.hangNextRequest) {
        this.hangNextRequest = false;
        return new Promise<T>(() => {
          // Simula tarjeta NFC esperando indefinidamente hasta timeout o cancelación.
        });
      }
      if (this.rejectNextRequest) {
        this.rejectNextRequest = false;
        const err = new Error("User rejected the request.") as Error & {
          code: number;
        };
        err.code = 4001;
        throw err;
      }
    }

    switch (args.method) {
      case "eth_requestAccounts": {
        this.accounts = [this.account.address];
        return [...this.accounts] as unknown as T;
      }
      case "eth_accounts": {
        return [...this.accounts] as unknown as T;
      }
      case "eth_chainId": {
        return numberToHex(this.chainId) as unknown as T;
      }
      case "wallet_switchEthereumChain": {
        const [{ chainId: hexChainId }] = args.params as [{ chainId: Hex }];
        const nextId = Number.parseInt(hexChainId, 16);
        this.chainId = nextId;
        this.emitter.emit("chainChanged", hexChainId);
        return null as unknown as T;
      }
      case "personal_sign": {
        const [hexMsg, signerAddr] = args.params as [Hex, string];
        if (
          getAddress(signerAddr).toLowerCase() !==
          this.account.address.toLowerCase()
        ) {
          throw new Error("Signer mismatch in personal_sign");
        }
        const plain = hexToString(hexMsg);
        const signature = await this.account.signMessage({ message: plain });
        return signature as unknown as T;
      }
      case "eth_signTypedData_v4": {
        const [signerAddr, jsonStr] = args.params as [string, string];
        if (
          getAddress(signerAddr).toLowerCase() !==
          this.account.address.toLowerCase()
        ) {
          throw new Error("Signer mismatch in eth_signTypedData_v4");
        }
        const parsed = JSON.parse(jsonStr) as {
          types: {
            EIP712Domain?: Array<{ name: string; type: string }>;
            Verdict: Array<{ name: string; type: string }>;
          };
          primaryType: "Verdict";
          domain: {
            name: string;
            version: string;
            chainId: number;
            verifyingContract: `0x${string}`;
          };
          message: {
            dealCommitment: `0x${string}`;
            hashlockA: `0x${string}`;
            hashlockB: `0x${string}`;
            decision: number;
            issuedAt: string;
            expiresAt: string;
          };
        };

        if (!parsed.types.EIP712Domain || !parsed.types.Verdict) {
          throw new Error("Missing EIP712Domain or Verdict in types");
        }

        const signature = await this.account.signTypedData({
          domain: parsed.domain,
          types: { Verdict: parsed.types.Verdict },
          primaryType: parsed.primaryType,
          message: {
            dealCommitment: parsed.message.dealCommitment,
            hashlockA: parsed.message.hashlockA,
            hashlockB: parsed.message.hashlockB,
            decision: parsed.message.decision,
            issuedAt: BigInt(parsed.message.issuedAt),
            expiresAt: BigInt(parsed.message.expiresAt),
          },
        });
        return signature as unknown as T;
      }
      case "eth_sendTransaction": {
        const [txObj] = args.params as [
          {
            from: `0x${string}`;
            to: `0x${string}`;
            data: Hex;
            value?: Hex;
          },
        ];
        const value = txObj.value ? BigInt(txObj.value) : 0n;
        const txHash = this.chain.executeTransaction({
          from: txObj.from,
          to: txObj.to,
          data: txObj.data,
          value,
        });
        return txHash as unknown as T;
      }
      default:
        throw new Error(`Unsupported RPC method in mock: ${args.method}`);
    }
  }
}
