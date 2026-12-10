import React from "react";
import { Link, NavLink } from "react-router-dom";
import { shortenAddress } from "../lib/human-copy";
import type { AuthenticatedUser } from "../types/cambalache";

export interface AppShellProps {
  children: React.ReactNode;
  user?: AuthenticatedUser | null;
  demoMode?: boolean;
  standaloneOffline?: boolean;
  onLogout?: () => void;
}

export function AppShell({
  children,
  user = null,
  demoMode = false,
  standaloneOffline = false,
  onLogout,
}: AppShellProps): React.ReactElement {
  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="topbar-inner">
          <div className="brand-group">
            <Link to="/" className="brand-link">
              <span className="brand-mark" aria-hidden="true">
                C
              </span>
              <span>Cambalache</span>
            </Link>
            {standaloneOffline ? (
              <span className="pill pill-green">Modo autónomo sin servidor</span>
            ) : demoMode ? (
              <span className="pill pill-neutral">Demostración local</span>
            ) : null}
          </div>

          <nav className="topnav" aria-label="Navegación principal">
            <NavLink
              to="/"
              end
              className={({ isActive }) =>
                `nav-link ${isActive ? "nav-link-active" : ""}`
              }
            >
              Mis tratos
            </NavLink>
            <NavLink
              to="/tratos/nuevo"
              className={({ isActive }) =>
                `nav-link ${isActive ? "nav-link-active" : ""}`
              }
            >
              Crear nuevo trato
            </NavLink>
            <NavLink
              to="/recuperar"
              className={({ isActive }) =>
                `nav-link ${isActive ? "nav-link-active" : ""}`
              }
            >
              Recuperar fondos sin servidor
            </NavLink>
          </nav>

          <div className="account-bar">
            {user ? (
              <>
                <div className="user-chip" title={user.address}>
                  <strong>{user.displayName}</strong>
                  <span className="mono-small">{shortenAddress(user.address)}</span>
                </div>
                <Link to="/ingresar" className="btn btn-ghost btn-sm">
                  Cambiar cuenta
                </Link>
                {onLogout && (
                  <button
                    type="button"
                    className="btn btn-ghost btn-sm"
                    onClick={onLogout}
                  >
                    Salir
                  </button>
                )}
              </>
            ) : (
              <Link to="/ingresar" className="btn btn-primary btn-sm">
                Ingresar
              </Link>
            )}
          </div>
        </div>
      </header>

      <main className="main-content">{children}</main>

      <footer className="app-footer">
        <div className="footer-inner">
          <p className="muted-small">
            Cambalache nunca guarda ni mueve tu dinero. Si nuestros servidores
            desaparecen, tu dinero sigue a salvo.
          </p>
          <Link to="/recuperar" className="footer-link">
            Recuperar fondos sin servidor
          </Link>
        </div>
      </footer>
    </div>
  );
}
