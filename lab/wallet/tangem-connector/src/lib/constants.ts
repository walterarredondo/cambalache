export const DEFAULT_NFC_TIMEOUT_MS = 180_000;
export const MIN_NFC_TIMEOUT_MS = 180_000;

export const WALLETCONNECT_EIP155_METHODS = [
  "eth_sendTransaction",
  "personal_sign",
  "eth_signTypedData_v4",
  "wallet_switchEthereumChain",
] as const;

export const WALLETCONNECT_EIP155_EVENTS = [
  "chainChanged",
  "accountsChanged",
] as const;

export const DEFAULT_OPTIONAL_EVM_CHAINS = [8453, 137, 1, 42161, 10] as const;

export const ANVIL_CHAIN_ID = 31337;

/**
 * Mnemonic estándar de pruebas locales de Foundry / Anvil (solo para cuentas ficticias
 * en chainId 31337 con CAMBALACHE_DEV_WALLETS=true; jamás usar con fondos reales).
 */
export const ANVIL_DEV_MNEMONIC =
  "test test test test test test test test test test test junk";

export const ANVIL_DEV_ROLES = [
  { index: 0, label: "Ana (Compradora — Anvil #0)" },
  { index: 1, label: "Beto (Vendedor — Anvil #1)" },
  { index: 2, label: "Carlos (Verificador — Anvil #2)" },
] as const;

export const HUMAN_NFC_PROMPTS = {
  default:
    "Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar",
  signSiwe:
    "Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar tu acceso",
  signVerdict:
    "Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar tu decisión",
  approveErc20Step1:
    "Paso 1 de 2: Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para autorizar el monto exacto",
  lockNative:
    "Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar la protección de tus fondos",
  lockErc20Step2:
    "Paso 2 de 2: Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar la protección de tus fondos",
  claim:
    "Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar tu cobro",
  refund:
    "Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar la recuperación de tus fondos",
} as const;

/**
 * Expresión regular normativa (CAMB-PRIN-007) de jerga criptográfica prohibida
 * en mensajes humanos de las vistas principales.
 */
export const FORBIDDEN_UI_JARGON_REGEX =
  /\b(preimage|hashlock|htlc|timelock|beaver|xss|mpc|eip-712|bytes32|keccak|sha-256|personal_sign|eth_sendtransaction|caip-10|apdu)\b/i;

export interface EvmChainPreset {
  chainId: number;
  name: string;
  rpcUrl: string;
  nativeSymbol: string;
  explorerUrl?: string;
  tangemSupported: boolean;
}

export const EVM_CHAIN_PRESETS: readonly EvmChainPreset[] = [
  {
    chainId: 8453,
    name: "Base Mainnet",
    rpcUrl: "https://mainnet.base.org",
    nativeSymbol: "ETH",
    explorerUrl: "https://basescan.org",
    tangemSupported: true,
  },
  {
    chainId: 137,
    name: "Polygon Mainnet",
    rpcUrl: "https://polygon-rpc.com",
    nativeSymbol: "POL",
    explorerUrl: "https://polygonscan.com",
    tangemSupported: true,
  },
  {
    chainId: 42161,
    name: "Arbitrum One",
    rpcUrl: "https://arb1.arbitrum.io/rpc",
    nativeSymbol: "ETH",
    explorerUrl: "https://arbiscan.io",
    tangemSupported: true,
  },
  {
    chainId: 10,
    name: "Optimism Mainnet",
    rpcUrl: "https://mainnet.optimism.io",
    nativeSymbol: "ETH",
    explorerUrl: "https://optimistic.etherscan.io",
    tangemSupported: true,
  },
  {
    chainId: 1,
    name: "Ethereum Mainnet",
    rpcUrl: "https://eth.llamarpc.com",
    nativeSymbol: "ETH",
    explorerUrl: "https://etherscan.io",
    tangemSupported: true,
  },
  {
    chainId: ANVIL_CHAIN_ID,
    name: "Anvil Local (solo pruebas)",
    rpcUrl: "http://127.0.0.1:8545",
    nativeSymbol: "ETH",
    tangemSupported: false,
  },
] as const;

export function buildTangemDeepLink(wcUri: string): string {
  return `tangem://wc?uri=${encodeURIComponent(wcUri)}`;
}

export function normalizeNfcTimeoutMs(timeoutMs?: number): number {
  if (timeoutMs === undefined || !Number.isFinite(timeoutMs)) {
    return DEFAULT_NFC_TIMEOUT_MS;
  }
  return Math.max(MIN_NFC_TIMEOUT_MS, Math.floor(timeoutMs));
}
