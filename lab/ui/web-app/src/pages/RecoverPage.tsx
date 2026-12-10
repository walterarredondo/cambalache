import {
  ANVIL_CHAIN_ID,
  CAMBALACHE_HTLC_ABI,
  DevAnvilAdapter,
  EVM_CHAIN_PRESETS,
  InjectedEip1193Adapter,
  OnChainLockStatus,
  TangemWalletConnectAdapter,
  type OnChainLock,
  type WalletAdapter,
  type WalletInteractionState,
} from "@cambalache/wallet";
import React, { useEffect, useRef, useState } from "react";
import {
  createPublicClient,
  defineChain,
  getAddress,
  http,
  isAddress,
  zeroAddress,
} from "viem";
import { AppShell } from "../components/AppShell";
import { NfcTapBanner } from "../components/NfcTapBanner";
import { QrCodeSvg } from "../components/QrCodeSvg";
import { parseRecoveryBackup } from "../lib/backup";
import {
  formatAssetAmount,
  formatCountdownSeconds,
  sanitizeHumanError,
  shortenAddress,
} from "../lib/human-copy";

export interface OnChainLockSnapshot {
  lock: OnChainLock;
  chainTimestampSec: number;
}

export type OnChainLockReader = (params: {
  chainId: number;
  rpcUrl: string;
  contractAddress: `0x${string}`;
  lockId: `0x${string}`;
}) => Promise<OnChainLockSnapshot>;

export interface RecoverPageProps {
  /** Inyección opcional para pruebas headless sin red externa. */
  lockReader?: OnChainLockReader;
  /** Adaptador inyectable opcional para pruebas automatizadas. */
  walletAdapterOverride?: WalletAdapter;
}

/**
 * Consulta directamente el estado del depósito en `CambalacheHTLC.sol` vía `viem` RPC,
 * sin realizar ninguna petición al servidor Cambalache (`UI-REC-002`).
 */
export async function defaultOnChainLockReader(params: {
  chainId: number;
  rpcUrl: string;
  contractAddress: `0x${string}`;
  lockId: `0x${string}`;
}): Promise<OnChainLockSnapshot> {
  const customChain = defineChain({
    id: params.chainId,
    name: `Red ${params.chainId}`,
    nativeCurrency: { name: "Ether", symbol: "ETH", decimals: 18 },
    rpcUrls: { default: { http: [params.rpcUrl] } },
  });

  const client = createPublicClient({
    chain: customChain,
    transport: http(params.rpcUrl),
  });

  const [rawLock, latestBlock] = await Promise.all([
    client.readContract({
      address: getAddress(params.contractAddress),
      abi: CAMBALACHE_HTLC_ABI,
      functionName: "getLock",
      args: [params.lockId],
    }),
    client.getBlock(),
  ]);

  const tuple = rawLock as {
    sender: `0x${string}`;
    recipient: `0x${string}`;
    token: `0x${string}`;
    amount: bigint;
    hashlock: `0x${string}`;
    timelock: bigint;
    status: number;
  };

  return {
    lock: {
      sender: getAddress(tuple.sender),
      recipient: getAddress(tuple.recipient),
      token: getAddress(tuple.token),
      amount: BigInt(tuple.amount),
      hashlock: tuple.hashlock.toLowerCase() as `0x${string}`,
      timelock: BigInt(tuple.timelock),
      status: Number(tuple.status) as OnChainLockStatus,
    },
    chainTimestampSec: Number(latestBlock.timestamp),
  };
}

function getLockStatusHumanLabel(status: OnChainLockStatus): string {
  switch (status) {
    case OnChainLockStatus.NONE:
      return "Depósito no encontrado";
    case OnChainLockStatus.LOCKED:
      return "Fondos protegidos (activos)";
    case OnChainLockStatus.CLAIMED:
      return "Cobro completado";
    case OnChainLockStatus.REFUNDED:
      return "Fondos recuperados";
  }
}

/**
 * Herramienta autónoma de recuperación sin servidor (`/recuperar`).
 * Cumple estrictamente `UI-REC-001`, `UI-REC-002`, `CAMB-PRIN-001`, `CAMB-PRIN-003` y `UI-LANG-001`:
 * NO importa el cliente API ni realiza llamadas a `/api/v1/*`.
 */
export function RecoverPage({
  lockReader = defaultOnChainLockReader,
  walletAdapterOverride,
}: RecoverPageProps = {}): React.ReactElement {
  const [chainId, setChainId] = useState<number>(8453);
  const [rpcUrl, setRpcUrl] = useState<string>("https://mainnet.base.org");
  const [contractAddress, setContractAddress] = useState<string>("");
  const [lockId, setLockId] = useState<string>("");
  const [dealTitle, setDealTitle] = useState<string>("");
  const [tangemProjectId, setTangemProjectId] = useState<string>(
    (import.meta.env.VITE_WALLETCONNECT_PROJECT_ID ?? "").trim()
  );

  const [snapshot, setSnapshot] = useState<OnChainLockSnapshot | null>(null);
  const [claimCode, setClaimCode] = useState<string>("");
  const [showClaimPanel, setShowClaimPanel] = useState<boolean>(false);

  const [adapter, setAdapter] = useState<WalletAdapter | null>(
    walletAdapterOverride ?? null
  );
  const [walletState, setWalletState] = useState<WalletInteractionState>(
    walletAdapterOverride?.getState() ?? { status: "disconnected" }
  );

  const [loadingQuery, setLoadingQuery] = useState<boolean>(false);
  const [busyTx, setBusyTx] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [successMsg, setSuccessMsg] = useState<string | null>(null);
  const [txHash, setTxHash] = useState<string | null>(null);
  const [nowSec, setNowSec] = useState<number>(() =>
    Math.floor(Date.now() / 1000)
  );

  const unsubRef = useRef<(() => void) | null>(null);
  const abortRef = useRef<AbortController | null>(null);

  useEffect(() => {
    const id = window.setInterval(() => {
      setNowSec(Math.floor(Date.now() / 1000));
    }, 1000);
    return () => window.clearInterval(id);
  }, []);

  useEffect(() => {
    if (walletAdapterOverride) {
      setAdapter(walletAdapterOverride);
      setWalletState(walletAdapterOverride.getState());
      const unsub = walletAdapterOverride.subscribe((next) =>
        setWalletState(next)
      );
      return unsub;
    }
    return () => {
      if (unsubRef.current) {
        unsubRef.current();
      }
    };
  }, [walletAdapterOverride]);

  const attachAdapter = (next: WalletAdapter) => {
    if (unsubRef.current) {
      unsubRef.current();
    }
    setAdapter(next);
    setWalletState(next.getState());
    unsubRef.current = next.subscribe((state) => setWalletState(state));
  };

  const handleChainPresetChange = (nextChainId: number) => {
    setChainId(nextChainId);
    const preset = EVM_CHAIN_PRESETS.find((c) => c.chainId === nextChainId);
    if (preset) {
      setRpcUrl(preset.rpcUrl);
    }
  };

  const handleUploadBackup = async (
    event: React.ChangeEvent<HTMLInputElement>
  ) => {
    setError(null);
    setSuccessMsg(null);
    const file = event.target.files?.[0];
    if (!file) return;

    try {
      const content = await file.text();
      const backup = parseRecoveryBackup(content);
      setChainId(backup.chainId);
      setRpcUrl(backup.rpcUrl);
      setContractAddress(backup.htlcContractAddress);
      setLockId(backup.lockId);
      setDealTitle(backup.dealTitle);
      setSuccessMsg(
        `Respaldo cargado: «${backup.dealTitle}». Ahora puedes consultar el estado directamente en la red.`
      );
    } catch (err) {
      setError(
        sanitizeHumanError(
          err,
          "No se pudo leer el archivo de respaldo seleccionado."
        )
      );
    }
  };

  const queryOnChain = async (options?: { preserveNotice?: boolean }) => {
    setError(null);
    if (!options?.preserveNotice) {
      setSuccessMsg(null);
    }

    if (!rpcUrl.trim().startsWith("http")) {
      setError("Ingresa una dirección de conexión de red válida (http o https).");
      return;
    }
    if (!isAddress(contractAddress.trim())) {
      setError("La dirección del contrato de respaldo no es válida.");
      return;
    }
    if (!/^0x[0-9a-fA-F]{64}$/.test(lockId.trim())) {
      setError("El código del depósito debe comenzar con 0x y tener 64 caracteres.");
      return;
    }

    setLoadingQuery(true);
    try {
      const result = await lockReader({
        chainId,
        rpcUrl: rpcUrl.trim(),
        contractAddress: getAddress(contractAddress.trim()),
        lockId: lockId.trim().toLowerCase() as `0x${string}`,
      });
      setSnapshot(result);
    } catch (err) {
      setError(
        sanitizeHumanError(
          err,
          "No se pudo consultar el depósito en la red indicada. Verifica el enlace de red y los datos."
        )
      );
    } finally {
      setLoadingQuery(false);
    }
  };

  const handleQueryOnChain = async (event?: React.FormEvent) => {
    event?.preventDefault();
    await queryOnChain({ preserveNotice: false });
  };

  const handleConnectTangem = async () => {
    setError(null);
    setSuccessMsg(null);
    try {
      const next = new TangemWalletConnectAdapter({
        projectId: tangemProjectId.trim(),
      });
      attachAdapter(next);
      const controller = new AbortController();
      abortRef.current = controller;
      await next.connect({
        chainId,
        rpcUrl: rpcUrl.trim(),
        walletConnectProjectId: tangemProjectId.trim(),
        signal: controller.signal,
      });
    } catch (err) {
      setError(
        sanitizeHumanError(
          err,
          "No se pudo conectar Tangem Wallet. Verifica el identificador de conexión y la red elegida."
        )
      );
    } finally {
      abortRef.current = null;
    }
  };

  const handleConnectBrowser = async () => {
    setError(null);
    setSuccessMsg(null);
    try {
      const next = new InjectedEip1193Adapter();
      attachAdapter(next);
      await next.connect({
        chainId,
        rpcUrl: rpcUrl.trim(),
      });
      await next.ensureChain(chainId);
    } catch (err) {
      setError(
        sanitizeHumanError(err, "No se pudo conectar la billetera del navegador.")
      );
    }
  };

  const handleConnectLocalTest = async () => {
    setError(null);
    setSuccessMsg(null);
    try {
      const next = new DevAnvilAdapter({
        devWalletsEnabled: true,
        accountIndex: 0,
      });
      attachAdapter(next);
      await next.connect({
        chainId: ANVIL_CHAIN_ID,
        rpcUrl: rpcUrl.trim(),
      });
    } catch (err) {
      setError(
        sanitizeHumanError(err, "La cuenta local de prueba solo opera en red 31337.")
      );
    }
  };

  const handleCancelPending = () => {
    abortRef.current?.abort();
    abortRef.current = null;
    adapter?.cancelPending?.();
  };

  const handleRefund = async () => {
    if (!adapter || walletState.status !== "connected") {
      setError("Primero conecta la billetera con la que protegiste estos fondos.");
      return;
    }
    setError(null);
    setSuccessMsg(null);
    setTxHash(null);
    setBusyTx(true);

    try {
      const res = await adapter.refund({
        contractAddress: getAddress(contractAddress.trim()),
        chainId,
        rpcUrl: rpcUrl.trim(),
        lockId: lockId.trim().toLowerCase() as `0x${string}`,
      });
      setTxHash(res.txHash);
      setSuccessMsg(
        "¡Fondos recuperados! La devolución quedó confirmada directamente en la red."
      );
      await queryOnChain({ preserveNotice: true });
    } catch (err) {
      setError(
        sanitizeHumanError(
          err,
          "No se pudo completar la recuperación. Comprueba que el plazo ya venció y que usas la billetera remitente."
        )
      );
    } finally {
      setBusyTx(false);
    }
  };

  const handleClaim = async () => {
    if (!adapter || walletState.status !== "connected") {
      setError("Primero conecta la billetera destinataria.");
      return;
    }
    if (!/^0x[0-9a-fA-F]{64}$/.test(claimCode.trim())) {
      setError(
        "El código de liberación debe comenzar con 0x y tener 64 caracteres."
      );
      return;
    }
    setError(null);
    setSuccessMsg(null);
    setTxHash(null);
    setBusyTx(true);

    try {
      const res = await adapter.claim({
        contractAddress: getAddress(contractAddress.trim()),
        chainId,
        rpcUrl: rpcUrl.trim(),
        lockId: lockId.trim().toLowerCase() as `0x${string}`,
        preimage: claimCode.trim().toLowerCase() as `0x${string}`,
      });
      setTxHash(res.txHash);
      setSuccessMsg(
        "¡Cobro completado! Los fondos se transfirieron directamente a tu billetera."
      );
      await queryOnChain({ preserveNotice: true });
    } catch (err) {
      setError(
        sanitizeHumanError(
          err,
          "No se pudo completar el cobro. Verifica el código de liberación y la billetera destinataria."
        )
      );
    } finally {
      setBusyTx(false);
    }
  };

  const effectiveNow = snapshot
    ? Math.max(nowSec, snapshot.chainTimestampSec)
    : nowSec;
  const remainingSec = snapshot
    ? Math.max(0, Number(snapshot.lock.timelock) - effectiveNow)
    : 0;
  const isLocked = snapshot?.lock.status === OnChainLockStatus.LOCKED;
  const refundReady = isLocked && remainingSec === 0;
  const isNative = snapshot?.lock.token.toLowerCase() === zeroAddress;

  return (
    <AppShell standaloneOffline={true}>
      <div className="page-stack" data-testid="recover-page">
        <section className="page-header">
          <span className="pill pill-green">100 % independiente del servidor</span>
          <h1>Recuperar fondos sin servidor</h1>
          <p className="lead">
            Si nuestros servidores desaparecen, tu dinero sigue a salvo. Esta
            herramienta se conecta directamente a la red pública y nunca llama al
            servidor de Cambalache.
          </p>
        </section>

        <NfcTapBanner walletState={walletState} onCancel={handleCancelPending} />

        {error && (
          <div className="alert alert-error" role="alert">
            <p>{error}</p>
          </div>
        )}
        {successMsg && (
          <div className="alert alert-success" role="status">
            <p>{successMsg}</p>
            {txHash && (
              <p className="mono-small">Comprobante de operación: {txHash}</p>
            )}
          </div>
        )}

        {/* Paso 1: Cargar archivo de respaldo o ingresar datos manuales */}
        <section className="card">
          <h2>1. Carga tu archivo de respaldo o ingresa los datos del depósito</h2>

          <div className="upload-box">
            <label htmlFor="backup-file-input" className="field-label">
              Subir archivo respaldo-trato.json
            </label>
            <input
              id="backup-file-input"
              type="file"
              accept=".json,application/json"
              onChange={(e) => void handleUploadBackup(e)}
            />
            {dealTitle && (
              <p className="muted-small">
                Trato cargado: <strong>{dealTitle}</strong>
              </p>
            )}
          </div>

          <form onSubmit={(e) => void handleQueryOnChain(e)} className="form-stack">
            <div className="two-col-grid">
              <div className="field-group">
                <label htmlFor="recover-chain" className="field-label">
                  Red pública
                </label>
                <select
                  id="recover-chain"
                  className="select-input"
                  value={chainId}
                  onChange={(e) =>
                    handleChainPresetChange(Number(e.target.value))
                  }
                >
                  {EVM_CHAIN_PRESETS.map((preset) => (
                    <option key={preset.chainId} value={preset.chainId}>
                      {preset.name} ({preset.chainId})
                    </option>
                  ))}
                </select>
              </div>

              <div className="field-group">
                <label htmlFor="recover-rpc" className="field-label">
                  Enlace de conexión a la red (RPC)
                </label>
                <input
                  id="recover-rpc"
                  type="url"
                  className="text-input mono"
                  placeholder="https://mainnet.base.org"
                  value={rpcUrl}
                  onChange={(e) => setRpcUrl(e.target.value)}
                />
              </div>
            </div>

            <div className="two-col-grid">
              <div className="field-group">
                <label htmlFor="recover-contract" className="field-label">
                  Dirección del contrato de respaldo
                </label>
                <input
                  id="recover-contract"
                  type="text"
                  className="text-input mono"
                  placeholder="0x..."
                  value={contractAddress}
                  onChange={(e) => setContractAddress(e.target.value)}
                />
              </div>

              <div className="field-group">
                <label htmlFor="recover-lock-id" className="field-label">
                  Código del depósito
                </label>
                <input
                  id="recover-lock-id"
                  type="text"
                  className="text-input mono"
                  placeholder="0x..."
                  value={lockId}
                  onChange={(e) => setLockId(e.target.value)}
                />
              </div>
            </div>

            <div className="button-row">
              <button
                type="submit"
                className="btn btn-primary"
                disabled={loadingQuery}
              >
                {loadingQuery
                  ? "Consultando la red..."
                  : "Consultar depósito en la red"}
              </button>
            </div>
          </form>
        </section>

        {/* Paso 2: Estado real leído directamente desde la cadena */}
        {snapshot && (
          <section className="card" data-testid="onchain-lock-result">
            <div className="section-head">
              <h2>2. Estado real del depósito en la red</h2>
              <span
                className={`pill ${
                  isLocked ? "pill-green" : "pill-neutral"
                }`}
              >
                {getLockStatusHumanLabel(snapshot.lock.status)}
              </span>
            </div>

            <div className="verify-meta-grid">
              <div>
                <span className="meta-label">Quien protegió los fondos</span>
                <strong className="mono-small">
                  {shortenAddress(snapshot.lock.sender)}
                </strong>
              </div>
              <div>
                <span className="meta-label">Destinatario al aprobarse</span>
                <strong className="mono-small">
                  {shortenAddress(snapshot.lock.recipient)}
                </strong>
              </div>
              <div>
                <span className="meta-label">Monto protegido</span>
                <strong>
                  {formatAssetAmount(
                    snapshot.lock.amount,
                    isNative ? 18 : 6,
                    isNative ? "ETH" : "TOKEN"
                  )}
                </strong>
              </div>
              <div>
                <span className="meta-label">Cuenta regresiva del plazo</span>
                <strong data-testid="recover-countdown">
                  {formatCountdownSeconds(remainingSec)}
                </strong>
              </div>
            </div>
          </section>
        )}

        {/* Paso 3: Conectar Tangem Wallet o billetera de navegador y recuperar / cobrar */}
        <section className="card">
          <h2>3. Conecta tu billetera y ejecuta la acción</h2>

          <div className="field-group">
            <label htmlFor="recover-tangem-id" className="field-label-sm">
              Identificador de conexión para Tangem Wallet (si usarás tarjeta
              física)
            </label>
            <input
              id="recover-tangem-id"
              type="text"
              className="text-input"
              placeholder="Pega tu identificador de proyecto para conectar Tangem"
              value={tangemProjectId}
              onChange={(e) => setTangemProjectId(e.target.value)}
            />
          </div>

          <div className="button-row">
            <button
              type="button"
              className="btn btn-primary"
              onClick={() => void handleConnectTangem()}
            >
              Conectar Tangem Wallet (tarjeta física)
            </button>
            <button
              type="button"
              className="btn btn-secondary"
              onClick={() => void handleConnectBrowser()}
            >
              Conectar billetera del navegador
            </button>
            {chainId === ANVIL_CHAIN_ID && (
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => void handleConnectLocalTest()}
              >
                Usar cuenta de pruebas local
              </button>
            )}
          </div>

          {walletState.status === "connecting" &&
            walletState.provider === "tangem_wc" && (
              <div className="tangem-qr-panel">
                <p>
                  Abre la app de Tangem en tu teléfono, escanea el código y
                  acerca tu tarjeta para conectar.
                </p>
                {walletState.qrUri && <QrCodeSvg value={walletState.qrUri} />}
                {walletState.tangemDeepLink && (
                  <a
                    href={walletState.tangemDeepLink}
                    className="btn btn-primary btn-sm"
                  >
                    Abrir en la app de Tangem (móvil)
                  </a>
                )}
              </div>
            )}

          {walletState.status === "connected" && (
            <p className="success-text">
              Billetera conectada:{" "}
              <strong className="mono-small">{walletState.address}</strong> (red{" "}
              {walletState.chainId})
            </p>
          )}

          <div className="recover-actions-box">
            <button
              type="button"
              className="btn btn-primary"
              disabled={busyTx || !refundReady}
              onClick={() => void handleRefund()}
            >
              Recuperar mis fondos ahora
            </button>
            <button
              type="button"
              className="btn btn-secondary"
              onClick={() => setShowClaimPanel((prev) => !prev)}
            >
              {showClaimPanel
                ? "Ocultar opción de cobro"
                : "Tengo mi código de liberación (Completar cobro)"}
            </button>
          </div>

          {!refundReady && isLocked && (
            <p className="muted-small">
              El botón de recuperación se habilitará automáticamente en cuanto
              termine la cuenta regresiva del plazo ({formatCountdownSeconds(remainingSec)}).
            </p>
          )}

          {showClaimPanel && (
            <div className="claim-panel">
              <div className="field-group">
                <label htmlFor="recover-claim-code" className="field-label">
                  Código de liberación recibido tras aprobación
                </label>
                <input
                  id="recover-claim-code"
                  type="text"
                  className="text-input mono"
                  placeholder="0x..."
                  value={claimCode}
                  onChange={(e) => setClaimCode(e.target.value)}
                />
              </div>
              <button
                type="button"
                className="btn btn-approve"
                disabled={busyTx || !isLocked}
                onClick={() => void handleClaim()}
              >
                Completar cobro
              </button>
            </div>
          )}
        </section>
      </div>
    </AppShell>
  );
}
