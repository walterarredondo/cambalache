import { useEffect, useMemo, useRef, useState } from "react";
import QRCode from "qrcode";
import {
  bytesToHex,
  formatEther,
  getAddress,
  parseEther,
  verifyMessage,
} from "viem";
import {
  ANVIL_CHAIN_ID,
  ANVIL_DEV_ROLES,
  CAMBALACHE_HTLC_ABI,
  DevAnvilAdapter,
  EVM_CHAIN_PRESETS,
  InjectedEip1193Adapter,
  TangemWalletConnectAdapter,
  WalletAdapterError,
  buildVerdictTypedDataJson,
  computeDealCommitment,
  computeHashlock,
  createDefaultPublicClient,
  verifyVerdictSignature,
  type DevAnvilAccountIndex,
  type VerdictTypedData,
  type WalletAdapter,
  type WalletInteractionState,
} from "../lib";

interface LogEntry {
  at: string;
  level: "info" | "ok" | "error";
  text: string;
}

function randomBytes32(): `0x${string}` {
  const bytes = new Uint8Array(32);
  globalThis.crypto.getRandomValues(bytes);
  return bytesToHex(bytes);
}

function formatError(err: unknown): string {
  if (err instanceof WalletAdapterError) {
    return err.humanMessage;
  }
  if (err instanceof Error) {
    return err.message;
  }
  return String(err);
}

function buildSiweMessage(address: `0x${string}`, chainId: number): string {
  const domain =
    typeof window !== "undefined" && window.location.host
      ? window.location.host
      : "cambalache.local";
  const origin =
    typeof window !== "undefined" && window.location.origin
      ? window.location.origin
      : "https://cambalache.local";
  const nonce = randomBytes32().slice(2, 18);
  const now = new Date();
  const expires = new Date(now.getTime() + 5 * 60 * 1000);

  return [
    `${domain} wants you to sign in with your Ethereum account:`,
    address,
    "",
    "Inicia sesión en Cambalache. Esta firma solo comprueba tu identidad y no mueve dinero ni tiene costo.",
    "",
    `URI: ${origin}`,
    "Version: 1",
    `Chain ID: ${chainId}`,
    `Nonce: ${nonce}`,
    `Issued At: ${now.toISOString()}`,
    `Expiration Time: ${expires.toISOString()}`,
  ].join("\n");
}

const DEFAULT_SAMPLE_CONTRACT =
  "0x1111111111111111111111111111111111111111" as const;

export function App() {
  const envProjectId =
    (import.meta.env.VITE_WALLETCONNECT_PROJECT_ID as string | undefined) ?? "";
  const envChainId = Number(import.meta.env.VITE_DEFAULT_CHAIN_ID ?? 8453);
  const envRpcUrl =
    (import.meta.env.VITE_DEFAULT_RPC_URL as string | undefined) ??
    EVM_CHAIN_PRESETS.find((c) => c.chainId === envChainId)?.rpcUrl ??
    "https://mainnet.base.org";
  const envContract =
    (import.meta.env.VITE_HTLC_CONTRACT_ADDRESS as string | undefined) ?? "";
  const envDevWallets =
    String(import.meta.env.VITE_CAMBALACHE_DEV_WALLETS ?? "false") === "true";

  const [projectId, setProjectId] = useState(envProjectId);
  const [chainId, setChainId] = useState<number>(
    Number.isFinite(envChainId) && envChainId > 0 ? envChainId : 8453
  );
  const [rpcUrl, setRpcUrl] = useState(envRpcUrl);
  const [devWalletsEnabled, setDevWalletsEnabled] = useState(envDevWallets);
  const [anvilAccountIndex, setAnvilAccountIndex] =
    useState<DevAnvilAccountIndex>(0);

  const [adapter, setAdapter] = useState<WalletAdapter | null>(null);
  const [walletState, setWalletState] = useState<WalletInteractionState>({
    status: "disconnected",
  });
  const [qrSvg, setQrSvg] = useState<string>("");
  const [remainingSeconds, setRemainingSeconds] = useState<number>(0);
  const [bannerError, setBannerError] = useState<string>("");
  const [logs, setLogs] = useState<LogEntry[]>([]);

  // Resultados de pruebas sin costo ($0 gas)
  const [siweResult, setSiweResult] = useState<{
    valid: boolean;
    message: string;
    signature: `0x${string}`;
  } | null>(null);

  const [verdictContract, setVerdictContract] = useState<string>(
    envContract || DEFAULT_SAMPLE_CONTRACT
  );
  const [verdictResult, setVerdictResult] = useState<{
    valid: boolean;
    decision: 1 | 2;
    signature: `0x${string}`;
    serializedJson: string;
  } | null>(null);

  // Parámetros para pruebas on-chain de depósito protegido
  const [contractAddress, setContractAddress] = useState<string>(envContract);
  const [recipientAddress, setRecipientAddress] = useState<string>("");
  const [nativeAmountEth, setNativeAmountEth] = useState<string>("0.0001");
  const [timelockSeconds, setTimelockSeconds] = useState<string>("180");
  const [ephemeralSecret, setEphemeralSecret] = useState<`0x${string}`>(() =>
    randomBytes32()
  );
  const [ephemeralSalt, setEphemeralSalt] = useState<`0x${string}`>(() =>
    randomBytes32()
  );

  // ERC-20
  const [tokenAddress, setTokenAddress] = useState<string>("");
  const [tokenAmountRaw, setTokenAmountRaw] = useState<string>("100000");

  // Resultados on-chain (auto-completan claim y refund)
  const [lastLockId, setLastLockId] = useState<string>("");
  const [lastTxSummary, setLastTxSummary] = useState<string>("");
  const [lockQueryResult, setLockQueryResult] = useState<string>("");

  const connectAbortRef = useRef<AbortController | null>(null);

  const computedHashlock = useMemo(() => {
    try {
      return computeHashlock(ephemeralSecret);
    } catch {
      return "0x" as `0x${string}`;
    }
  }, [ephemeralSecret]);

  const currentPreset = useMemo(
    () => EVM_CHAIN_PRESETS.find((c) => c.chainId === chainId),
    [chainId]
  );

  const connectedInfo =
    walletState.status === "connected" ? walletState : null;

  const pushLog = (level: LogEntry["level"], text: string) => {
    const at = new Date().toLocaleTimeString();
    setLogs((prev) => [{ at, level, text }, ...prev].slice(0, 40));
  };

  // Suscripción al estado del adaptador activo
  useEffect(() => {
    if (!adapter) {
      setWalletState({ status: "disconnected" });
      return;
    }
    setWalletState(adapter.getState());
    const unsubscribe = adapter.subscribe((next) => {
      setWalletState(next);
    });
    return () => {
      unsubscribe();
    };
  }, [adapter]);

  // Renderizado de QR SVG cada vez que llega una URI de WalletConnect v2
  useEffect(() => {
    if (walletState.status !== "connecting" || !walletState.qrUri) {
      setQrSvg("");
      return;
    }
    let cancelled = false;
    QRCode.toString(walletState.qrUri, {
      type: "svg",
      margin: 1,
      width: 220,
      errorCorrectionLevel: "M",
    })
      .then((svg) => {
        if (!cancelled) {
          setQrSvg(svg);
        }
      })
      .catch(() => {
        if (!cancelled) {
          setQrSvg("");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [walletState]);

  // Cuenta regresiva en vivo de 180 s durante awaiting_nfc_tap
  useEffect(() => {
    if (walletState.status !== "awaiting_nfc_tap") {
      setRemainingSeconds(0);
      return;
    }
    const update = () => {
      const elapsed = Date.now() - walletState.startedAtMs;
      const left = Math.max(
        0,
        Math.ceil((walletState.timeoutMs - elapsed) / 1000)
      );
      setRemainingSeconds(left);
    };
    update();
    const interval = setInterval(update, 500);
    return () => clearInterval(interval);
  }, [walletState]);

  const handlePresetChange = (nextChainId: number) => {
    setChainId(nextChainId);
    const preset = EVM_CHAIN_PRESETS.find((c) => c.chainId === nextChainId);
    if (preset) {
      setRpcUrl(preset.rpcUrl);
    }
  };

  const handleConnectTangem = async () => {
    setBannerError("");
    setSiweResult(null);
    setVerdictResult(null);

    if (chainId === ANVIL_CHAIN_ID) {
      setBannerError(
        "La app comercial de Tangem Wallet solo soporta redes principales (como Base 8453 o Polygon 137) y no permite conectar Anvil local."
      );
      return;
    }

    const nextAdapter = new TangemWalletConnectAdapter({
      projectId: projectId.trim(),
    });
    setAdapter(nextAdapter);

    const abortController = new AbortController();
    connectAbortRef.current = abortController;

    try {
      pushLog(
        "info",
        `Iniciando conexión con Tangem Wallet en red ${chainId}...`
      );
      const result = await nextAdapter.connect({
        chainId,
        rpcUrl,
        walletConnectProjectId: projectId.trim(),
        signal: abortController.signal,
      });
      if (!recipientAddress) {
        setRecipientAddress(result.address);
      }
      pushLog(
        "ok",
        `Tangem Wallet conectada: ${result.address} (red ${result.chainId})`
      );
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Error al conectar Tangem Wallet: ${msg}`);
    } finally {
      connectAbortRef.current = null;
    }
  };

  const handleConnectInjected = async () => {
    setBannerError("");
    setSiweResult(null);
    setVerdictResult(null);

    const nextAdapter = new InjectedEip1193Adapter();
    setAdapter(nextAdapter);

    try {
      pushLog("info", "Conectando billetera del navegador...");
      const result = await nextAdapter.connect({ chainId, rpcUrl });
      if (!recipientAddress) {
        setRecipientAddress(result.address);
      }
      pushLog(
        "ok",
        `Billetera del navegador conectada: ${result.address} (red ${result.chainId})`
      );
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Error al conectar billetera del navegador: ${msg}`);
    }
  };

  const handleConnectDevAnvil = async () => {
    setBannerError("");
    setSiweResult(null);
    setVerdictResult(null);

    const nextAdapter = new DevAnvilAdapter({
      devWalletsEnabled,
      accountIndex: anvilAccountIndex,
    });
    setAdapter(nextAdapter);

    try {
      const result = await nextAdapter.connect({ chainId, rpcUrl });
      if (!recipientAddress) {
        setRecipientAddress(result.address);
      }
      pushLog(
        "ok",
        `Cuenta local de prueba conectada: ${result.address} (red ${result.chainId})`
      );
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Error en cuenta local de prueba: ${msg}`);
    }
  };

  const handleDisconnect = async () => {
    setBannerError("");
    connectAbortRef.current?.abort();
    if (adapter) {
      await adapter.disconnect();
    }
    setAdapter(null);
    pushLog("info", "Sesión cerrada.");
  };

  const handleResetSession = async () => {
    setBannerError("");
    connectAbortRef.current?.abort();
    if (adapter?.resetSession) {
      await adapter.resetSession();
    } else if (adapter) {
      await adapter.disconnect();
    } else {
      const cleaner = new TangemWalletConnectAdapter();
      await cleaner.resetSession();
    }
    setAdapter(null);
    setQrSvg("");
    pushLog(
      "info",
      "Sesión y caché de emparejamiento reiniciados limpiamente."
    );
  };

  const handleEnsureChain = async () => {
    if (!adapter) return;
    setBannerError("");
    try {
      await adapter.ensureChain(chainId);
      pushLog("ok", `Red confirmada en ${chainId}.`);
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Cambio de red fallido: ${msg}`);
    }
  };

  const handleSignSiwe = async () => {
    if (!adapter || !connectedInfo) return;
    setBannerError("");
    setSiweResult(null);
    try {
      const message = buildSiweMessage(
        connectedInfo.address,
        connectedInfo.chainId
      );
      pushLog("info", "Solicitando firma de acceso sin costo...");
      const signature = await adapter.signSiweMessage(message);
      const valid = await verifyMessage({
        address: connectedInfo.address,
        message,
        signature,
      });
      setSiweResult({ valid, message, signature });
      pushLog("ok", `Firma de acceso verificada: SIGNATURE_VALID=${String(valid)}`);
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Firma de acceso cancelada o fallida: ${msg}`);
    }
  };

  const handleSignVerdict = async (decision: 1 | 2) => {
    if (!adapter || !connectedInfo) return;
    setBannerError("");
    setVerdictResult(null);
    try {
      const verifyingContract = getAddress(
        (verdictContract || contractAddress || DEFAULT_SAMPLE_CONTRACT).trim()
      );
      const nowSec = BigInt(Math.floor(Date.now() / 1000));
      const hashlockA = computeHashlock(ephemeralSecret);
      const hashlockB = computeHashlock(ephemeralSalt);
      const dealCommitment = computeDealCommitment({
        dealId: `demo-trato-${nowSec.toString()}`,
        hashlockA,
        hashlockB,
        partyA: connectedInfo.address,
        partyB: connectedInfo.address,
        verifier: connectedInfo.address,
      });

      const payload: VerdictTypedData = {
        domain: {
          name: "CambalacheAHB",
          version: "1",
          chainId: connectedInfo.chainId,
          verifyingContract,
        },
        message: {
          dealCommitment,
          hashlockA,
          hashlockB,
          decision,
          issuedAt: nowSec,
          expiresAt: nowSec + 3600n,
        },
      };

      const serializedJson = buildVerdictTypedDataJson(payload);
      pushLog(
        "info",
        `Solicitando firma de decisión del Verificador (${decision === 1 ? "aprobado" : "rechazado"})...`
      );
      const signature = await adapter.signVerdict(payload);
      const valid = await verifyVerdictSignature({
        address: connectedInfo.address,
        payload,
        signature,
      });
      setVerdictResult({ valid, decision, signature, serializedJson });
      pushLog(
        "ok",
        `Firma del Verificador verificada: VERDICT_SIGNATURE_VALID=${String(valid)}`
      );
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Firma de decisión fallida: ${msg}`);
    }
  };

  const handleLockNative = async () => {
    if (!adapter || !connectedInfo) return;
    setBannerError("");
    setLastTxSummary("");
    try {
      const targetContract = getAddress(contractAddress.trim());
      const targetRecipient = getAddress(
        (recipientAddress || connectedInfo.address).trim()
      );
      const amountWei = parseEther(nativeAmountEth.trim());
      const durationSec = BigInt(
        Math.max(60, Number.parseInt(timelockSeconds, 10) || 180)
      );
      const timelock = BigInt(Math.floor(Date.now() / 1000)) + durationSec;

      pushLog(
        "info",
        `Enviando depósito protegido de ${formatEther(amountWei)} ${currentPreset?.nativeSymbol ?? "ETH"}...`
      );
      const res = await adapter.lockNative({
        contractAddress: targetContract,
        chainId,
        rpcUrl,
        recipient: targetRecipient,
        hashlock: computedHashlock,
        timelock,
        salt: ephemeralSalt,
        amountWei,
      });
      setLastLockId(res.lockId);
      setLastTxSummary(
        `Depósito confirmado y verificado. txHash=${res.txHash} | lockId=${res.lockId}`
      );
      pushLog("ok", `Depósito nativo verificado: lockId=${res.lockId}`);
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Depósito nativo fallido: ${msg}`);
    }
  };

  const handleLockERC20 = async () => {
    if (!adapter || !connectedInfo) return;
    setBannerError("");
    setLastTxSummary("");
    try {
      const targetContract = getAddress(contractAddress.trim());
      const targetRecipient = getAddress(
        (recipientAddress || connectedInfo.address).trim()
      );
      const targetToken = getAddress(tokenAddress.trim());
      const amount = BigInt(tokenAmountRaw.trim());
      const durationSec = BigInt(
        Math.max(60, Number.parseInt(timelockSeconds, 10) || 180)
      );
      const timelock = BigInt(Math.floor(Date.now() / 1000)) + durationSec;

      pushLog(
        "info",
        "Iniciando depósito protegido con token ERC-20 (flujo seguro de 2 pasos si falta autorización)..."
      );
      const res = await adapter.lockERC20({
        contractAddress: targetContract,
        chainId,
        rpcUrl,
        recipient: targetRecipient,
        token: targetToken,
        amount,
        hashlock: computedHashlock,
        timelock,
        salt: ephemeralSalt,
      });
      setLastLockId(res.lockId);
      setLastTxSummary(
        `${res.approveTxHash ? `Paso 1 approve=${res.approveTxHash} | ` : ""}Paso 2 lock=${res.txHash} | lockId=${res.lockId}`
      );
      pushLog("ok", `Depósito ERC-20 verificado: lockId=${res.lockId}`);
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Depósito ERC-20 fallido: ${msg}`);
    }
  };

  const handleClaim = async () => {
    if (!adapter || !connectedInfo) return;
    setBannerError("");
    setLastTxSummary("");
    try {
      const targetContract = getAddress(contractAddress.trim());
      const lockId = lastLockId.trim() as `0x${string}`;
      pushLog("info", "Solicitando confirmación para completar el cobro...");
      const res = await adapter.claim({
        contractAddress: targetContract,
        chainId,
        rpcUrl,
        lockId,
        preimage: ephemeralSecret,
      });
      setLastTxSummary(`Cobro confirmado en la cadena: txHash=${res.txHash}`);
      pushLog("ok", `Cobro confirmado: txHash=${res.txHash}`);
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Cobro fallido: ${msg}`);
    }
  };

  const handleRefund = async () => {
    if (!adapter || !connectedInfo) return;
    setBannerError("");
    setLastTxSummary("");
    try {
      const targetContract = getAddress(contractAddress.trim());
      const lockId = lastLockId.trim() as `0x${string}`;
      pushLog(
        "info",
        "Solicitando confirmación para recuperar los fondos tras el vencimiento..."
      );
      const res = await adapter.refund({
        contractAddress: targetContract,
        chainId,
        rpcUrl,
        lockId,
      });
      setLastTxSummary(
        `Recuperación confirmada en la cadena: txHash=${res.txHash}`
      );
      pushLog("ok", `Recuperación confirmada: txHash=${res.txHash}`);
    } catch (err) {
      const msg = formatError(err);
      setBannerError(msg);
      pushLog("error", `Recuperación fallida: ${msg}`);
    }
  };

  const handleInspectLock = async () => {
    setBannerError("");
    setLockQueryResult("");
    try {
      const targetContract = getAddress(contractAddress.trim());
      const lockId = lastLockId.trim() as `0x${string}`;
      const client = createDefaultPublicClient({ chainId, rpcUrl });
      const lock = await client.readContract({
        address: targetContract,
        abi: CAMBALACHE_HTLC_ABI,
        functionName: "getLock",
        args: [lockId],
      });
      setLockQueryResult(
        JSON.stringify(
          lock,
          (_key, value) => (typeof value === "bigint" ? value.toString() : value),
          2
        )
      );
    } catch (err) {
      setBannerError(formatError(err));
    }
  };

  const handleRegenerateCodes = () => {
    setEphemeralSecret(randomBytes32());
    setEphemeralSalt(randomBytes32());
    pushLog("info", "Se generaron nuevos códigos de prueba en memoria volátil.");
  };

  return (
    <main className="page">
      <header className="header">
        <div>
          <h1>Cambalache — Banco aislado de conexión sin custodia</h1>
          <p>
            Entorno independiente para validar la conexión con{" "}
            <strong>Tangem Wallet</strong> (tarjeta física NFC), billeteras del
            navegador y cuentas locales de prueba antes de integrarlo a la
            aplicación principal.
          </p>
        </div>

        <div>
          {walletState.status === "connected" ? (
            <span className="badge connected">
              Conectado · Red {walletState.chainId}
            </span>
          ) : walletState.status === "awaiting_nfc_tap" ||
            walletState.status === "broadcasting" ? (
            <span className="badge waiting">Esperando confirmación</span>
          ) : walletState.status === "connecting" ? (
            <span className="badge waiting">Conectando...</span>
          ) : (
            <span className="badge">Sin conexión</span>
          )}
        </div>
      </header>

      {/* Banner activo de espera NFC (CAMB-PRIN-007 / WALL-TANGEM-002) */}
      {walletState.status === "awaiting_nfc_tap" && (
        <section className="banner nfc" role="status" aria-live="polite">
          <div className="row" style={{ justifyContent: "space-between" }}>
            <div>
              <strong>
                {walletState.step
                  ? `Paso ${walletState.step.current} de ${walletState.step.total} — `
                  : ""}
                {walletState.humanPrompt}
              </strong>
              <div className="small muted" style={{ marginTop: 4 }}>
                Tiempo restante antes de cancelar automáticamente:{" "}
                <strong>{remainingSeconds} s</strong>
              </div>
            </div>
            <button
              type="button"
              className="btn danger"
              onClick={() => adapter?.cancelPending?.()}
            >
              Cancelar espera
            </button>
          </div>
        </section>
      )}

      {walletState.status === "broadcasting" && (
        <section className="banner nfc" role="status" aria-live="polite">
          <strong>
            Confirmación recibida. Esperando registro en la cadena...
          </strong>
          <div className="mono small" style={{ marginTop: 4 }}>
            Transacción: {walletState.txHash}
          </div>
        </section>
      )}

      {bannerError && (
        <section className="banner err" role="alert">
          <strong>Aviso:</strong> {bannerError}
        </section>
      )}

      {/* 1. Conexión de billetera */}
      <section className="card">
        <h2>1. Conectar billetera sin custodia</h2>
        <p className="muted">
          Tus llaves nunca salen de tu tarjeta Tangem ni de tu billetera. Para
          probar con tarjeta física real, elige <strong>Base Mainnet (8453)</strong>{" "}
          o <strong>Polygon Mainnet (137)</strong>.
        </p>

        <div className="grid">
          <div className="field">
            <label htmlFor="chain-select">Red de prueba</label>
            <select
              id="chain-select"
              value={chainId}
              onChange={(e) => handlePresetChange(Number(e.target.value))}
            >
              {EVM_CHAIN_PRESETS.map((preset) => (
                <option key={preset.chainId} value={preset.chainId}>
                  {preset.name} ({preset.chainId})
                  {preset.tangemSupported ? " — Compatible con Tangem" : " — Solo local"}
                </option>
              ))}
            </select>
          </div>

          <div className="field">
            <label htmlFor="rpc-input">URL RPC de lectura pública</label>
            <input
              id="rpc-input"
              type="url"
              value={rpcUrl}
              onChange={(e) => setRpcUrl(e.target.value)}
              placeholder="https://mainnet.base.org"
            />
          </div>

          <div className="field">
            <label htmlFor="wc-project-id">
              Project ID de WalletConnect (solo para Tangem)
            </label>
            <input
              id="wc-project-id"
              type="password"
              value={projectId}
              onChange={(e) => setProjectId(e.target.value)}
              placeholder="Configura VITE_WALLETCONNECT_PROJECT_ID en .env.local"
              autoComplete="off"
            />
          </div>
        </div>

        <div className="row" style={{ marginBottom: 12 }}>
          <button
            type="button"
            className="btn primary"
            onClick={handleConnectTangem}
            disabled={walletState.status === "awaiting_nfc_tap"}
          >
            Conectar Tangem Wallet (tarjeta física)
          </button>

          <button
            type="button"
            className="btn"
            onClick={handleConnectInjected}
            disabled={walletState.status === "awaiting_nfc_tap"}
          >
            Conectar billetera del navegador
          </button>

          <button
            type="button"
            className="btn"
            onClick={handleResetSession}
          >
            Reiniciar conexión
          </button>

          {connectedInfo && (
            <>
              <button
                type="button"
                className="btn"
                onClick={handleEnsureChain}
              >
                Verificar / cambiar a red {chainId}
              </button>
              <button
                type="button"
                className="btn danger"
                onClick={handleDisconnect}
              >
                Desconectar
              </button>
            </>
          )}
        </div>

        {/* Bloque explícito y restringido para pruebas locales con Anvil 31337 */}
        <details>
          <summary>Modo de pruebas local (Anvil 31337)</summary>
          <div style={{ marginTop: 10 }}>
            <label className="checkbox-row">
              <input
                type="checkbox"
                checked={devWalletsEnabled}
                onChange={(e) => setDevWalletsEnabled(e.target.checked)}
              />
              Habilitar cuentas ficticias locales (únicamente en red 31337)
            </label>
            <div className="row">
              <select
                value={anvilAccountIndex}
                onChange={(e) =>
                  setAnvilAccountIndex(
                    Number(e.target.value) as DevAnvilAccountIndex
                  )
                }
                style={{ padding: "8px 10px", borderRadius: 8 }}
              >
                {ANVIL_DEV_ROLES.map((role) => (
                  <option key={role.index} value={role.index}>
                    {role.label}
                  </option>
                ))}
              </select>
              <button
                type="button"
                className="btn"
                disabled={!devWalletsEnabled || chainId !== ANVIL_CHAIN_ID}
                onClick={handleConnectDevAnvil}
              >
                Usar cuenta local de prueba
              </button>
            </div>
          </div>
        </details>

        {/* Estado conectado */}
        {connectedInfo && (
          <div className="result-box valid">
            <div>
              <strong>Billetera activa:</strong>{" "}
              <span className="mono">{connectedInfo.address}</span>
            </div>
            <div className="small muted">
              Proveedor: <strong>{connectedInfo.provider}</strong> · Red activa:{" "}
              <strong>{connectedInfo.chainId}</strong>
              {connectedInfo.chainId !== chainId
                ? ` (diferente a la red seleccionada ${chainId}; pulsa "Verificar / cambiar")`
                : " (coincide con la red objetivo)"}
            </div>
          </div>
        )}

        {/* Panel QR + enlace móvil Tangem */}
        {walletState.status === "connecting" && walletState.qrUri && (
          <div className="qr-panel">
            <div
              className="qr-box"
              aria-label="Código QR para escanear desde Tangem Wallet"
              dangerouslySetInnerHTML={{ __html: qrSvg }}
            />
            <div style={{ flex: 1, minWidth: 240 }}>
              <h3>Escanea con la app de Tangem en tu teléfono</h3>
              <p className="muted small">
                Abre Tangem Wallet, toca el ícono de escaneo de WalletConnect,
                apunta a este código y confirma la conexión con tu tarjeta.
              </p>
              <div className="row" style={{ marginTop: 10 }}>
                {walletState.tangemDeepLink && (
                  <a
                    className="btn primary"
                    href={walletState.tangemDeepLink}
                  >
                    Abrir directamente en Tangem (móvil)
                  </a>
                )}
                <button
                  type="button"
                  className="btn"
                  onClick={() =>
                    navigator.clipboard?.writeText(walletState.qrUri ?? "")
                  }
                >
                  Copiar enlace de conexión
                </button>
              </div>
            </div>
          </div>
        )}
      </section>

      {/* 2 y 3. Pruebas sin costo de gas ($0) */}
      <div className="grid">
        <section className="card">
          <h2>2. Prueba de acceso sin costo ($0 gas)</h2>
          <p className="muted">
            Comprueba tu identidad firmando un mensaje de acceso legible. Esta
            acción no mueve dinero ni paga comisiones de red.
          </p>
          <button
            type="button"
            className="btn primary"
            disabled={!connectedInfo}
            onClick={handleSignSiwe}
          >
            Firmar acceso de prueba
          </button>

          {siweResult && (
            <div
              className={`result-box ${siweResult.valid ? "valid" : "invalid"}`}
            >
              <div>
                <strong>
                  SIGNATURE_VALID = {siweResult.valid ? "true" : "false"}
                </strong>
              </div>
              <div className="mono small" style={{ marginTop: 6 }}>
                Firma: {siweResult.signature.slice(0, 34)}...
              </div>
              <details>
                <summary>Ver mensaje firmado</summary>
                <pre>{siweResult.message}</pre>
              </details>
            </div>
          )}
        </section>

        <section className="card">
          <h2>3. Decisión binaria del Verificador ($0 gas)</h2>
          <p className="muted">
            Valida la firma binaria de quien verifica el trato: únicamente{" "}
            <strong>Aprobado</strong> o <strong>Rechazado</strong>, sin costo
            de gas.
          </p>
          <div className="field">
            <label htmlFor="verdict-contract">
              Dirección de contrato de referencia para el dominio
            </label>
            <input
              id="verdict-contract"
              value={verdictContract}
              onChange={(e) => setVerdictContract(e.target.value)}
              placeholder={DEFAULT_SAMPLE_CONTRACT}
            />
          </div>
          <div className="row">
            <button
              type="button"
              className="btn primary"
              disabled={!connectedInfo}
              onClick={() => handleSignVerdict(1)}
            >
              Aprobar entrega
            </button>
            <button
              type="button"
              className="btn danger"
              disabled={!connectedInfo}
              onClick={() => handleSignVerdict(2)}
            >
              Rechazar trato
            </button>
          </div>

          {verdictResult && (
            <div
              className={`result-box ${verdictResult.valid ? "valid" : "invalid"}`}
            >
              <div>
                <strong>
                  VERDICT_SIGNATURE_VALID ={" "}
                  {verdictResult.valid ? "true" : "false"}
                </strong>{" "}
                ({verdictResult.decision === 1 ? "aprobado" : "rechazado"})
              </div>
              <div className="mono small" style={{ marginTop: 6 }}>
                Firma: {verdictResult.signature.slice(0, 34)}...
              </div>
              <details>
                <summary>Ver objeto JSON enviado a la billetera</summary>
                <pre>{verdictResult.serializedJson}</pre>
              </details>
            </div>
          )}
        </section>
      </div>

      {/* 4. Pruebas on-chain de depósito protegido */}
      <section className="card">
        <h2>4. Pruebas en cadena de depósito protegido</h2>
        <p className="muted">
          Prueba el ciclo completo con montos simbólicos mínimos sobre un
          contrato desplegado y verificado en explorador: proteger fondos,
          completar cobro o recuperar tras vencer el plazo límite.
        </p>

        <div className="grid">
          <div className="field">
            <label htmlFor="htlc-address">Dirección del contrato desplegado</label>
            <input
              id="htlc-address"
              value={contractAddress}
              onChange={(e) => setContractAddress(e.target.value)}
              placeholder="0x..."
            />
          </div>

          <div className="field">
            <label htmlFor="recipient-address">Dirección destinataria</label>
            <input
              id="recipient-address"
              value={recipientAddress}
              onChange={(e) => setRecipientAddress(e.target.value)}
              placeholder="Por defecto tu propia billetera para pruebas"
            />
          </div>

          <div className="field">
            <label htmlFor="native-amount">
              Monto nativo ({currentPreset?.nativeSymbol ?? "ETH"})
            </label>
            <input
              id="native-amount"
              value={nativeAmountEth}
              onChange={(e) => setNativeAmountEth(e.target.value)}
            />
          </div>

          <div className="field">
            <label htmlFor="timelock-secs">Plazo límite (segundos)</label>
            <input
              id="timelock-secs"
              value={timelockSeconds}
              onChange={(e) => setTimelockSeconds(e.target.value)}
            />
          </div>
        </div>

        <div className="row" style={{ marginBottom: 14 }}>
          <button
            type="button"
            className="btn primary"
            disabled={!connectedInfo || !contractAddress.trim()}
            onClick={handleLockNative}
          >
            Proteger moneda nativa
          </button>
          <button
            type="button"
            className="btn"
            onClick={handleRegenerateCodes}
          >
            Generar nuevos códigos de prueba en memoria
          </button>
        </div>

        <details style={{ marginBottom: 14 }}>
          <summary>Prueba opcional con token ERC-20 (flujo de 2 pasos exactos)</summary>
          <div className="grid" style={{ marginTop: 10 }}>
            <div className="field">
              <label htmlFor="erc20-token">Dirección del token ERC-20</label>
              <input
                id="erc20-token"
                value={tokenAddress}
                onChange={(e) => setTokenAddress(e.target.value)}
                placeholder="0x... (ej. USDC en Base o Polygon)"
              />
            </div>
            <div className="field">
              <label htmlFor="erc20-amount">Monto exacto en unidades mínimas</label>
              <input
                id="erc20-amount"
                value={tokenAmountRaw}
                onChange={(e) => setTokenAmountRaw(e.target.value)}
                placeholder="100000 (= 0.10 USDC con 6 decimales)"
              />
            </div>
          </div>
          <button
            type="button"
            className="btn primary"
            disabled={
              !connectedInfo || !contractAddress.trim() || !tokenAddress.trim()
            }
            onClick={handleLockERC20}
          >
            Proteger token ERC-20 (Paso 1 autorizar exacto → Paso 2 proteger)
          </button>
        </details>

        <div className="field">
          <label htmlFor="last-lock-id">Identificador del depósito activo</label>
          <input
            id="last-lock-id"
            value={lastLockId}
            onChange={(e) => setLastLockId(e.target.value)}
            placeholder="Se completa automáticamente tras confirmar un depósito"
          />
        </div>

        <div className="row">
          <button
            type="button"
            className="btn primary"
            disabled={!connectedInfo || !contractAddress.trim() || !lastLockId.trim()}
            onClick={handleClaim}
          >
            Completar cobro
          </button>
          <button
            type="button"
            className="btn"
            disabled={!connectedInfo || !contractAddress.trim() || !lastLockId.trim()}
            onClick={handleRefund}
          >
            Recuperar tras vencimiento
          </button>
          <button
            type="button"
            className="btn"
            disabled={!contractAddress.trim() || !lastLockId.trim()}
            onClick={handleInspectLock}
          >
            Consultar depósito en la cadena
          </button>
        </div>

        {lastTxSummary && (
          <div className="result-box valid mono">{lastTxSummary}</div>
        )}

        {lockQueryResult && <pre>{lockQueryResult}</pre>}

        <details>
          <summary>Datos efímeros de esta pestaña (solo memoria RAM, nunca guardados en disco)</summary>
          <div className="result-box mono small">
            <div>Compromiso SHA-256: {computedHashlock}</div>
            <div>Salt: {ephemeralSalt}</div>
            <div className="muted" style={{ marginTop: 6 }}>
              El código de liberación de prueba permanece únicamente en memoria
              mientras esta pestaña está abierta.
            </div>
          </div>
        </details>
      </section>

      {/* Honestidad técnica explícita (CAMB-PRIN-008 / WALL-TANGEM-004) */}
      <section className="card honesty">
        <h2>Honestidad técnica y límites verificables</h2>
        <ul className="small">
          <li>
            <strong>Solo redes principales en la app comercial de Tangem:</strong>{" "}
            la app oficial de Tangem Wallet soporta exclusivamente mainnets EVM
            (Base 8453, Polygon 137, Arbitrum 42161, Optimism 10, Ethereum 1) y
            no permite añadir Sepolia ni Anvil (31337).
          </li>
          <li>
            <strong>Sin Web NFC directo en navegador:</strong> Tangem no ofrece
            SDK Web NFC para navegadores; el canal oficial es WalletConnect v2
            cifrado extremo a extremo hacia la app móvil Tangem + toque físico
            NFC sobre el chip seguro EAL6+.
          </li>
          <li>
            <strong>Relay cifrado sin custodia:</strong> el identificador de
            proyecto de WalletConnect habilita el transporte cifrado extremo a
            extremo; el relay jamás ve claves privadas ni autorizaciones de
            liberación. Si el servidor de Cambalache desaparece, tus fondos
            siguen recuperables directamente en la cadena.
          </li>
          <li>
            <strong>Frontera post-cuántica:</strong> aunque el chip EAL6+ de
            Tangem protege físicamente la llave contra extracción, las firmas
            EVM <code>secp256k1</code> de Tangem y Ethereum{" "}
            <strong>no</strong> son resistentes a ataques cuánticos (a
            diferencia del cómputo multiparte sobre SHA-256 del protocolo AHB).
          </li>
        </ul>
      </section>

      {/* Bitácora técnica */}
      <section className="card">
        <details open={logs.length > 0}>
          <summary>Bitácora de eventos de prueba ({logs.length})</summary>
          {logs.length === 0 ? (
            <p className="muted small" style={{ marginTop: 8 }}>
              Sin eventos todavía. Conecta una billetera para comenzar.
            </p>
          ) : (
            <pre>
              {logs
                .map((entry) => `[${entry.at}] [${entry.level.toUpperCase()}] ${entry.text}`)
                .join("\n")}
            </pre>
          )}
        </details>
      </section>
    </main>
  );
}
