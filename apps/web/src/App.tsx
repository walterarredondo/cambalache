import React from "react";
import { Navigate, Route, Routes, useLocation, useNavigate } from "react-router-dom";
import { AppShell } from "./components/AppShell";
import { AppProvider, useApp, type AppProviderProps } from "./context/AppContext";
import { DealRoomPage } from "./pages/DealRoomPage";
import { DealsDashboardPage } from "./pages/DealsDashboardPage";
import { HowItWorksPage } from "./pages/HowItWorksPage";
import { LoginPage } from "./pages/LoginPage";
import { NewDealPage } from "./pages/NewDealPage";
import { RecoverPage, type RecoverPageProps } from "./pages/RecoverPage";
import { VerifyDealPage } from "./pages/VerifyDealPage";

const ANVIL_LOCAL_CHAIN_ID = 31337;

function ConnectedShell({ children }: { children: React.ReactNode }): React.ReactElement {
  const { user, config, logout } = useApp();
  const navigate = useNavigate();

  const handleLogout = () => {
    void logout().then(() => {
      navigate("/ingresar");
    });
  };

  return (
    <AppShell
      user={user}
      testNetwork={config?.chainId === ANVIL_LOCAL_CHAIN_ID}
      onLogout={handleLogout}
    >
      {children}
    </AppShell>
  );
}

/** Redirige a `/ingresar` (recordando a dónde volver) si no hay sesión. */
function RequireUser({ children }: { children: React.ReactElement }): React.ReactElement {
  const { user, loadingConfig } = useApp();
  const location = useLocation();
  if (loadingConfig) {
    return (
      <div className="page-stack">
        <p className="muted-small">Cargando…</p>
      </div>
    );
  }
  if (!user) {
    const next = `${location.pathname}${location.search}`;
    return <Navigate to={`/ingresar?volver=${encodeURIComponent(next)}`} replace />;
  }
  return children;
}

export interface AppProps {
  providerProps?: Omit<AppProviderProps, "children">;
  recoverProps?: RecoverPageProps;
}

export function App({ providerProps, recoverProps }: AppProps = {}): React.ReactElement {
  return (
    <Routes>
      {/* /recuperar opera 100% fuera de AppProvider y del cliente backend (UI-REC-002) */}
      <Route path="/recuperar" element={<RecoverPage {...recoverProps} />} />

      <Route
        path="/*"
        element={
          <AppProvider {...providerProps}>
            <ConnectedShell>
              <Routes>
                <Route path="/ingresar" element={<LoginPage />} />
                <Route path="/como-funciona" element={<HowItWorksPage />} />
                <Route path="/" element={<RequireUser><DealsDashboardPage /></RequireUser>} />
                <Route path="/tratos/nuevo" element={<RequireUser><NewDealPage /></RequireUser>} />
                <Route path="/tratos/:id" element={<RequireUser><DealRoomPage /></RequireUser>} />
                <Route
                  path="/tratos/:id/verificar"
                  element={<RequireUser><VerifyDealPage /></RequireUser>}
                />
                <Route path="*" element={<Navigate to="/" replace />} />
              </Routes>
            </ConnectedShell>
          </AppProvider>
        }
      />
    </Routes>
  );
}
