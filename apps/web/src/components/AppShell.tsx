import React from "react";
import { Link, NavLink } from "react-router-dom";
import type { AuthenticatedUser } from "../types/cambalache";

export interface AppShellProps {
  children: React.ReactNode;
  user?: AuthenticatedUser | null;
  /** Muestra un aviso discreto cuando la red es de prueba (dinero ficticio). */
  testNetwork?: boolean;
  /** `/recuperar` funciona sin el servidor: oculta la navegación que depende de él. */
  standaloneOffline?: boolean;
  onLogout?: () => void;
}

export function BrandLink(): React.ReactElement {
  return (
    <Link to="/" className="brand-link" aria-label="Cambalache, ir a Mis tratos">
      <img src="/brand/mark.png" alt="" width={34} height={34} />
      <span className="brand-word">CAMBALACHE</span>
    </Link>
  );
}

function initialOf(name: string): string {
  const trimmed = name.trim();
  if (!trimmed || trimmed.startsWith("0x")) return "?";
  return trimmed.charAt(0).toUpperCase();
}

export function AppShell({
  children,
  user = null,
  testNetwork = false,
  standaloneOffline = false,
  onLogout,
}: AppShellProps): React.ReactElement {
  const navClass = ({ isActive }: { isActive: boolean }) =>
    `nav-link ${isActive ? "nav-link-active" : ""}`;

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="topbar-inner">
          <BrandLink />

          {!standaloneOffline && (
            <nav className="topnav" aria-label="Navegación principal">
              {user && (
                <>
                  <NavLink to="/" end className={navClass}>
                    Mis tratos
                  </NavLink>
                  <NavLink to="/tratos/nuevo" className={navClass}>
                    Nuevo trato
                  </NavLink>
                </>
              )}
              <NavLink to="/como-funciona" className={navClass}>
                Cómo funciona
              </NavLink>
            </nav>
          )}

          <div className="account-bar">
            {testNetwork && <span className="test-badge">Red de prueba</span>}
            {standaloneOffline ? (
              <span className="pill pill-green">Funciona sin servidor</span>
            ) : user ? (
              <>
                <span className="user-chip" title={user.address}>
                  <span className="avatar" aria-hidden="true">
                    {initialOf(user.displayName)}
                  </span>
                  <strong>{user.displayName}</strong>
                </span>
                {onLogout && (
                  <button type="button" className="btn btn-ghost btn-sm" onClick={onLogout}>
                    Salir
                  </button>
                )}
              </>
            ) : null}
          </div>
        </div>
      </header>

      <main className="main-content">{children}</main>

      <footer className="app-footer">
        <div className="footer-inner">
          <span>Cambalache nunca guarda ni mueve tu dinero.</span>
          <Link to="/recuperar" className="footer-link">
            Recuperar fondos sin servidor
          </Link>
        </div>
      </footer>
    </div>
  );
}
