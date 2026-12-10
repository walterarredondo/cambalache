import React from "react";
import { Navigate, Route, Routes, useNavigate } from "react-router-dom";
import { AppShell } from "./components/AppShell";
import { AppProvider, useApp, type AppProviderProps } from "./context/AppContext";
import { DealRoomPage } from "./pages/DealRoomPage";
import { DealsDashboardPage } from "./pages/DealsDashboardPage";
import { LoginPage } from "./pages/LoginPage";
import { NewDealPage } from "./pages/NewDealPage";
import { RecoverPage, type RecoverPageProps } from "./pages/RecoverPage";
import { VerifyDealPage } from "./pages/VerifyDealPage";

function ConnectedShell({
  children,
}: {
  children: React.ReactNode;
}): React.ReactElement {
  const { user, demoMode, logout } = useApp();
  const navigate = useNavigate();

  const handleLogout = () => {
    void logout().then(() => {
      navigate("/ingresar");
    });
  };

  return (
    <AppShell user={user} demoMode={demoMode} onLogout={handleLogout}>
      {children}
    </AppShell>
  );
}

export interface AppProps {
  providerProps?: Omit<AppProviderProps, "children">;
  recoverProps?: RecoverPageProps;
}

export function App({
  providerProps,
  recoverProps,
}: AppProps = {}): React.ReactElement {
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
                <Route path="/" element={<DealsDashboardPage />} />
                <Route path="/ingresar" element={<LoginPage />} />
                <Route path="/tratos/nuevo" element={<NewDealPage />} />
                <Route path="/tratos/:id" element={<DealRoomPage />} />
                <Route path="/tratos/:id/verificar" element={<VerifyDealPage />} />
                <Route path="*" element={<Navigate to="/" replace />} />
              </Routes>
            </ConnectedShell>
          </AppProvider>
        }
      />
    </Routes>
  );
}
