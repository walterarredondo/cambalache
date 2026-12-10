export type DealKind = "bien" | "servicio" | "activo_por_activo";

export type SettlementMode = "pago_con_garantia" | "garantia_mutua" | "intercambio";

export type DealState =
  | "DRAFT"
  | "ACCEPTED"
  | "AHB_READY"
  | "SHARES_PENDING"
  | "MPC_VERIFYING"
  | "FUNDING_PENDING"
  | "AWAITING_VERIFIER"
  | "APPROVED"
  | "RELEASED"
  | "REJECTED"
  | "EXPIRED"
  | "ABORTED"
  | "DELETING_SELF"
  | "DESTROYED";

export type EphemeralNodeStatus = "pending" | "active" | "wiping" | "destroyed";

export interface EphemeralNodeInfo {
  partyId: 0 | 1 | 2;
  label: string;
  containerId: string;
  x25519Pubkey: string;
  ed25519Pubkey: string;
  status: EphemeralNodeStatus;
  mpcVerified: boolean;
}

export interface SupportedTokenConfig {
  symbol: string;
  name: string;
  address: `0x${string}`; // zeroAddress para moneda nativa
  decimals: number;
  isNative: boolean;
}

export interface ServerPublicConfig {
  appName: string;
  chainId: number;
  chainName: string;
  rpcPublicUrl: string;
  htlcContractAddress: `0x${string}`;
  supportedTokens: SupportedTokenConfig[];
  walletConnectProjectId?: string;
  tangemEnabled: boolean;
  devWalletsEnabled: boolean;
  explorerUrl?: string;
  version: string;
}

export interface AuthenticatedUser {
  address: `0x${string}`;
  displayName: string;
  createdAt: string;
}

export interface AuthNonceResponse {
  nonce: string;
  domain: string;
  uri: string;
  chainId: number;
  statement: string;
}

export interface DealLeg {
  token: `0x${string}`;
  tokenSymbol: string;
  tokenDecimals: number;
  amountWei: string;
  sender: `0x${string}`;
  recipient: `0x${string}`;
  timelockUnix: number;
  hashlock?: `0x${string}`;
  lockId?: `0x${string}`;
  txHash?: `0x${string}`;
  claimTxHash?: `0x${string}`;
  refundTxHash?: `0x${string}`;
  sharesSubmitted: boolean;
  funded: boolean;
  claimed: boolean;
  refunded: boolean;
}

export interface DealRecord {
  id: string;
  kind: DealKind;
  settlementMode: SettlementMode;
  title: string;
  description: string;
  verificationCondition: string;
  partyA: `0x${string}`;
  partyAAlias: string;
  partyB: `0x${string}`;
  partyBAlias: string;
  verifier: `0x${string}`;
  verifierAlias: string;
  chainId: number;
  rpcUrl: string;
  htlcContractAddress: `0x${string}`;
  legA: DealLeg;
  legB: DealLeg;
  timelockDurationSecs: number;
  guaranteeExtraSecs: number;
  state: DealState;
  verdictDecision?: 1 | 2;
  mpcVerified: boolean;
  nodes: EphemeralNodeInfo[];
  createdAt: string;
  updatedAt: string;
  destroyedAt?: string;
}

export interface CreateDealRequest {
  kind: DealKind;
  settlementMode: SettlementMode;
  title: string;
  description: string;
  verificationCondition: string;
  partyBAddress: `0x${string}`;
  partyBAlias?: string;
  verifierAddress: `0x${string}`;
  verifierAlias?: string;
  legA: {
    token: `0x${string}`;
    amountWei: string;
  };
  legB: {
    token: `0x${string}`;
    amountWei: string;
  };
  timelockDurationSecs: number;
  guaranteeExtraSecs?: number;
}

export interface SubmitShareRequest {
  leg: "A" | "B";
  hashlockHex: `0x${string}`;
  senderAddress: `0x${string}`;
  senderSignatureEip191: `0x${string}`;
  e2eeEphemeralPubkey: string;
  nonce: string;
  ciphertext: string;
}

export interface RegisterHtlcRequest {
  leg: "A" | "B";
  lockId: `0x${string}`;
  txHash: `0x${string}`;
}

export interface SubmitVerdictRequest {
  decision: 1 | 2;
  issuedAt: number;
  expiresAt: number;
  signature: `0x${string}`;
}

export interface ReleasedShareItem {
  partyId: number;
  totalParties: number;
  shareHex: string;
}

export interface DealReleaseResponse {
  dealId: string;
  legAShares?: ReleasedShareItem[];
  legBShares?: ReleasedShareItem[];
}

export interface DealSseEvent {
  type:
    | "DEAL_UPDATED"
    | "MPC_VERIFIED"
    | "HTLCS_LOCKED"
    | "RELEASED"
    | "REJECTED"
    | "EXPIRED"
    | "AHB_NODE_SELF_DESTRUCTING"
    | "AHB_CLUSTER_DESTROYED";
  dealId: string;
  timestamp: string;
  partyId?: 0 | 1 | 2;
  deal?: DealRecord;
}

/**
 * Formato oficial de respaldo local (`UI-REC-001`):
 * Jamás incluye claves privadas ni `preimages` de ninguna parte.
 */
export interface DealRecoveryBackup {
  schemaVersion: 1;
  dealId: string;
  dealTitle: string;
  exportedAt: string;
  chainId: number;
  rpcUrl: string;
  htlcContractAddress: `0x${string}`;
  lockId: `0x${string}`;
  hashlock: `0x${string}`;
  timelock: number;
  sender: `0x${string}`;
  recipient: `0x${string}`;
  token: `0x${string}`;
  amount: string;
}
