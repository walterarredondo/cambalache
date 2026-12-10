import {
  ANVIL_CHAIN_ID,
  DevAnvilAdapter,
  InjectedEip1193Adapter,
  TangemWalletConnectAdapter,
  buildTangemDeepLink,
  type DevAnvilAccountIndex,
  type WalletAdapter,
  type WalletInteractionState,
} from "@cambalache/wallet";
import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  DemoCambalacheApiClient,
  HttpCambalacheApiClient,
  type CambalacheApiClient,
} from "../api/client";
import { buildSiweMessage, sanitizeHumanError } from "../lib/human-copy";
import type {
  AuthenticatedUser,
  ServerPublicConfig,
} from "../types/cambalache";

export interface AppContextValue {
  api: CambalacheApiClient;
  config: ServerPublicConfig | null;
  user: AuthenticatedUser | null;
  walletAdapter: WalletAdapter | null;
  walletState: WalletInteractionState;
  loadingConfig: boolean;
  authBusy: boolean;
  authError: string | null;
  demoMode: boolean;
  clearAuthError(): void;
  setPreviewWalletState(state: WalletInteractionState | null): void;
  loginWithDevPersona(
    index: DevAnvilAccountIndex,
    customAlias?: string
  ): Promise<AuthenticatedUser>;
  loginWithBrowserWallet(customAlias?: string): Promise<AuthenticatedUser>;
  loginWithTangem(options?: {
    projectIdOverride?: string;
    customAlias?: string;
    simulateOfflineQr?: boolean;
  }): Promise<AuthenticatedUser | null>;
  resetTangemSession(): Promise<void>;
  cancelWalletAction(): void;
  updateDisplayName(alias: string): Promise<AuthenticatedUser>;
  logout(): Promise<void>;
}

const AppContext = createContext<AppContextValue | null>(null);

export interface AppProviderProps {
  children: React.ReactNode;
  apiClient?: CambalacheApiClient;
  initialConfig?: ServerPublicConfig;
  initialUser?: AuthenticatedUser | null;
  initialWalletAdapter?: WalletAdapter | null;
  initialWalletState?: WalletInteractionState;
  skipAutoBootstrap?: boolean;
}

function createDefaultApiClient(): CambalacheApiClient {
  const apiBase = (import.meta.env.VITE_API_BASE_URL ?? "").trim();
  const demoFlag = (import.meta.env.VITE_DEMO_MODE ?? "true").trim().toLowerCase();

  if (apiBase.length > 0 && demoFlag !== "true") {
    return new HttpCambalacheApiClient(apiBase);
  }
  return new DemoCambalacheApiClient({
    config: {
      walletConnectProjectId:
        (import.meta.env.VITE_WALLETCONNECT_PROJECT_ID ?? "").trim() || undefined,
    },
  });
}

export function AppProvider({
  children,
  apiClient,
  initialConfig,
  initialUser,
  initialWalletAdapter,
  initialWalletState,
  skipAutoBootstrap = false,
}: AppProviderProps): React.ReactElement {
  const [api] = useState<CambalacheApiClient>(
    () => apiClient ?? createDefaultApiClient()
  );
  const [config, setConfig] = useState<ServerPublicConfig | null>(
    initialConfig ?? null
  );
  const [user, setUser] = useState<AuthenticatedUser | null>(
    initialUser ?? null
  );
  const [walletAdapter, setWalletAdapter] = useState<WalletAdapter | null>(
    initialWalletAdapter ?? null
  );
  const [liveWalletState, setLiveWalletState] = useState<WalletInteractionState>(
    initialWalletState ??
      initialWalletAdapter?.getState() ?? { status: "disconnected" }
  );
  const [previewWalletState, setPreviewWalletState] =
    useState<WalletInteractionState | null>(null);
  const [loadingConfig, setLoadingConfig] = useState<boolean>(
    !initialConfig && !skipAutoBootstrap
  );
  const [authBusy, setAuthBusy] = useState<boolean>(false);
  const [authError, setAuthError] = useState<string | null>(null);

  const connectAbortRef = useRef<AbortController | null>(null);
  const unsubscribeWalletRef = useRef<(() => void) | null>(null);

  const attachAdapter = useCallback((adapter: WalletAdapter | null) => {
    if (unsubscribeWalletRef.current) {
      unsubscribeWalletRef.current();
      unsubscribeWalletRef.current = null;
    }
    setWalletAdapter(adapter);
    if (!adapter) {
      setLiveWalletState({ status: "disconnected" });
      return;
    }
    setLiveWalletState(adapter.getState());
    unsubscribeWalletRef.current = adapter.subscribe((next) => {
      setLiveWalletState(next);
    });
  }, []);

  useEffect(() => {
    if (initialWalletAdapter) {
      unsubscribeWalletRef.current = initialWalletAdapter.subscribe((next) => {
        setLiveWalletState(next);
      });
    }
    return () => {
      if (unsubscribeWalletRef.current) {
        unsubscribeWalletRef.current();
      }
    };
  }, [initialWalletAdapter]);

  useEffect(() => {
    if (skipAutoBootstrap) {
      return;
    }
    let cancelled = false;

    async function bootstrap() {
      try {
        const cfg = initialConfig ?? (await api.getConfig());
        if (cancelled) return;
        setConfig(cfg);

        if (initialUser === undefined) {
          const me = await api.getMe();
          if (!cancelled) {
            setUser(me);
          }
        }
      } catch {
        // En entorno aislado sin backend, mantener config nula o degradar con mensaje humano.
      } finally {
        if (!cancelled) {
          setLoadingConfig(false);
        }
      }
    }

    void bootstrap();
    return () => {
      cancelled = true;
    };
  }, [api, initialConfig, initialUser, skipAutoBootstrap]);

  const completeSiweLogin = useCallback(
    async (
      adapter: WalletAdapter,
      address: `0x${string}`,
      customAlias?: string
    ): Promise<AuthenticatedUser> => {
      const nonceInfo = await api.requestNonce();
      const siweMessage = buildSiweMessage({
        domain: nonceInfo.domain,
        address,
        statement: nonceInfo.statement,
        uri: nonceInfo.uri,
        chainId: nonceInfo.chainId,
        nonce: nonceInfo.nonce,
      });

      const signature = await adapter.signSiweMessage(siweMessage);
      let loggedUser = await api.verifySiwe({
        message: siweMessage,
        signature,
      });

      if (customAlias && customAlias.trim().length > 0) {
        loggedUser = await api.updateProfile(customAlias.trim());
      }

      setUser(loggedUser);
      return loggedUser;
    },
    [api]
  );

  const loginWithDevPersona = useCallback(
    async (
      index: DevAnvilAccountIndex,
      customAlias?: string
    ): Promise<AuthenticatedUser> => {
      setAuthError(null);
      setAuthBusy(true);
      setPreviewWalletState(null);
      try {
        const cfg = config ?? (await api.getConfig());
        setConfig(cfg);
        const adapter = new DevAnvilAdapter({
          devWalletsEnabled: cfg.devWalletsEnabled,
          accountIndex: index,
        });
        attachAdapter(adapter);
        const { address } = await adapter.connect({
          chainId: ANVIL_CHAIN_ID,
          rpcUrl: cfg.rpcPublicUrl,
        });
        return await completeSiweLogin(adapter, address, customAlias);
      } catch (err) {
        const msg = sanitizeHumanError(
          err,
          "No se pudo iniciar sesión con la cuenta de pruebas local."
        );
        setAuthError(msg);
        throw err;
      } finally {
        setAuthBusy(false);
      }
    },
    [api, attachAdapter, completeSiweLogin, config]
  );

  const loginWithBrowserWallet = useCallback(
    async (customAlias?: string): Promise<AuthenticatedUser> => {
      setAuthError(null);
      setAuthBusy(true);
      setPreviewWalletState(null);
      try {
        const cfg = config ?? (await api.getConfig());
        setConfig(cfg);
        const adapter = new InjectedEip1193Adapter();
        attachAdapter(adapter);
        const { address } = await adapter.connect({
          chainId: cfg.chainId,
          rpcUrl: cfg.rpcPublicUrl,
        });
        await adapter.ensureChain(cfg.chainId);
        return await completeSiweLogin(adapter, address, customAlias);
      } catch (err) {
        const msg = sanitizeHumanError(
          err,
          "No se pudo conectar la billetera del navegador."
        );
        setAuthError(msg);
        throw err;
      } finally {
        setAuthBusy(false);
      }
    },
    [api, attachAdapter, completeSiweLogin, config]
  );

  const loginWithTangem = useCallback(
    async (options?: {
      projectIdOverride?: string;
      customAlias?: string;
      simulateOfflineQr?: boolean;
    }): Promise<AuthenticatedUser | null> => {
      setAuthError(null);
      setAuthBusy(true);
      setPreviewWalletState(null);

      try {
        const cfg = config ?? (await api.getConfig());
        setConfig(cfg);

        const projectId = (
          options?.projectIdOverride ??
          cfg.walletConnectProjectId ??
          (import.meta.env.VITE_WALLETCONNECT_PROJECT_ID ?? "")
        ).trim();

        // Si en la PoC aislada no hay Project ID configurado y se solicita vista previa local,
        // mostramos un QR de conexión estándar de demostración para inspeccionar el flujo visual NFC.
        if (!projectId) {
          if (options?.simulateOfflineQr !== false && api.mode === "demo") {
            const sampleUri =
              "wc:cambalache00000000000000000000000000000000000000000000000000000001@2?relay-protocol=irn&symKey=0000000000000000000000000000000000000000000000000000000000000000";
            setPreviewWalletState({
              status: "connecting",
              provider: "tangem_wc",
              qrUri: sampleUri,
              tangemDeepLink: buildTangemDeepLink(sampleUri),
            });
            return null;
          }
          throw new Error(
            "Para emparejar tu tarjeta física Tangem, el administrador debe configurar el identificador de conexión de WalletConnect."
          );
        }

        const adapter = new TangemWalletConnectAdapter({ projectId });
        attachAdapter(adapter);

        const controller = new AbortController();
        connectAbortRef.current = controller;

        const { address } = await adapter.connect({
          chainId: cfg.chainId,
          rpcUrl: cfg.rpcPublicUrl,
          walletConnectProjectId: projectId,
          signal: controller.signal,
        });

        return await completeSiweLogin(adapter, address, options?.customAlias);
      } catch (err) {
        const msg = sanitizeHumanError(
          err,
          "No se pudo completar la conexión con Tangem Wallet."
        );
        setAuthError(msg);
        return null;
      } finally {
        connectAbortRef.current = null;
        setAuthBusy(false);
      }
    },
    [api, attachAdapter, completeSiweLogin, config]
  );

  const resetTangemSession = useCallback(async () => {
    setAuthError(null);
    setPreviewWalletState(null);
    connectAbortRef.current?.abort();
    connectAbortRef.current = null;
    if (walletAdapter?.resetSession) {
      await walletAdapter.resetSession();
    } else if (walletAdapter) {
      await walletAdapter.disconnect();
    }
    setLiveWalletState({ status: "disconnected" });
  }, [walletAdapter]);

  const cancelWalletAction = useCallback(() => {
    connectAbortRef.current?.abort();
    connectAbortRef.current = null;
    walletAdapter?.cancelPending?.();
    setPreviewWalletState(null);
    setAuthBusy(false);
  }, [walletAdapter]);

  const updateDisplayName = useCallback(
    async (alias: string): Promise<AuthenticatedUser> => {
      const updated = await api.updateProfile(alias);
      setUser(updated);
      return updated;
    },
    [api]
  );

  const logout = useCallback(async () => {
    setAuthError(null);
    setPreviewWalletState(null);
    try {
      await api.logout();
    } finally {
      if (walletAdapter) {
        await walletAdapter.disconnect();
      }
      attachAdapter(null);
      setUser(null);
    }
  }, [api, attachAdapter, walletAdapter]);

  const effectiveWalletState = previewWalletState ?? liveWalletState;

  const value = useMemo<AppContextValue>(
    () => ({
      api,
      config,
      user,
      walletAdapter,
      walletState: effectiveWalletState,
      loadingConfig,
      authBusy,
      authError,
      demoMode: api.mode === "demo",
      clearAuthError: () => setAuthError(null),
      setPreviewWalletState,
      loginWithDevPersona,
      loginWithBrowserWallet,
      loginWithTangem,
      resetTangemSession,
      cancelWalletAction,
      updateDisplayName,
      logout,
    }),
    [
      api,
      config,
      user,
      walletAdapter,
      effectiveWalletState,
      loadingConfig,
      authBusy,
      authError,
      loginWithDevPersona,
      loginWithBrowserWallet,
      loginWithTangem,
      resetTangemSession,
      cancelWalletAction,
      updateDisplayName,
      logout,
    ]
  );

  return <AppContext.Provider value={value}>{children}</AppContext.Provider>;
}

export function useApp(): AppContextValue {
  const ctx = useContext(AppContext);
  if (!ctx) {
    throw new Error("useApp debe usarse dentro de AppProvider.");
  }
  return ctx;
}
