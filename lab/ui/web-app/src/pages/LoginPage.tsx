import React, { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { NfcTapBanner } from "../components/NfcTapBanner";
import { QrCodeSvg } from "../components/QrCodeSvg";
import { useApp } from "../context/AppContext";
import { shortenAddress } from "../lib/human-copy";

export function LoginPage(): React.ReactElement {
  const {
    config,
    user,
    walletState,
    authBusy,
    authError,
    clearAuthError,
    loginWithTangem,
    loginWithBrowserWallet,
    loginWithDevPersona,
    resetTangemSession,
    cancelWalletAction,
    updateDisplayName,
  } = useApp();

  const navigate = useNavigate();
  const [aliasInput, setAliasInput] = useState<string>(user?.displayName ?? "");
  const [aliasSavedMsg, setAliasSavedMsg] = useState<string | null>(null);
  const [tangemProjectIdInput, setTangemProjectIdInput] = useState<string>("");

  const tangemEnabled = config?.tangemEnabled ?? true;
  const devWalletsEnabled = config?.devWalletsEnabled ?? false;

  const isTangemConnecting =
    walletState.status === "connecting" &&
    walletState.provider === "tangem_wc";

  const handleSaveAlias = async (event: React.FormEvent) => {
    event.preventDefault();
    setAliasSavedMsg(null);
    if (!aliasInput.trim()) {
      return;
    }
    try {
      await updateDisplayName(aliasInput.trim());
      setAliasSavedMsg("Alias actualizado correctamente.");
    } catch {
      // Manejado en contexto
    }
  };

  const handleDevLogin = async (index: 0 | 1 | 2) => {
    clearAuthError();
    try {
      await loginWithDevPersona(
        index,
        aliasInput.trim().length > 0 ? aliasInput.trim() : undefined
      );
      navigate("/");
    } catch {
      // Manejado en contexto
    }
  };

  const handleBrowserLogin = async () => {
    clearAuthError();
    try {
      await loginWithBrowserWallet(
        aliasInput.trim().length > 0 ? aliasInput.trim() : undefined
      );
      navigate("/");
    } catch {
      // Manejado en contexto
    }
  };

  const handleTangemLogin = async () => {
    clearAuthError();
    const logged = await loginWithTangem({
      projectIdOverride: tangemProjectIdInput.trim() || undefined,
      customAlias: aliasInput.trim().length > 0 ? aliasInput.trim() : undefined,
    });
    if (logged) {
      navigate("/");
    }
  };

  return (
    <div className="page-stack">
      <section className="page-header">
        <h1>Ingresa a Cambalache</h1>
        <p className="lead">
          Inicia sesión con tu billetera sin contraseñas ni intermediarios. Esta
          firma solo comprueba tu identidad y no mueve dinero ni tiene costo.
        </p>
      </section>

      <NfcTapBanner walletState={walletState} onCancel={cancelWalletAction} />

      {authError && (
        <div className="alert alert-error" role="alert">
          <p>{authError}</p>
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            onClick={clearAuthError}
          >
            Entendido
          </button>
        </div>
      )}

      <section className="card">
        <form onSubmit={handleSaveAlias} className="alias-form">
          <label htmlFor="alias-input" className="field-label">
            ¿Cómo quieres que te llamen en tus tratos?
          </label>
          <p className="muted-small">
            Este nombre legible ayuda a las demás personas del trato a
            identificarte fácilmente (por ejemplo, «Ana» o «Taller Mecánico
            Central»).
          </p>
          <div className="inline-field">
            <input
              id="alias-input"
              type="text"
              className="text-input"
              maxLength={40}
              placeholder="Ej. Ana o Taller Mecánico Central"
              value={aliasInput}
              onChange={(e) => {
                setAliasInput(e.target.value);
                setAliasSavedMsg(null);
              }}
            />
            {user && (
              <button type="submit" className="btn btn-secondary">
                Guardar nombre
              </button>
            )}
          </div>
          {aliasSavedMsg && <p className="success-text">{aliasSavedMsg}</p>}
        </form>
      </section>

      <div className="login-grid">
        {tangemEnabled && (
          <section className="card login-card" data-testid="tangem-login-card">
            <div className="card-badge">Recomendado · Tarjeta física NFC</div>
            <h2>Conectar Tangem Wallet (tarjeta física)</h2>
            <p className="muted-small">
              Tus llaves nunca salen de tu tarjeta. Escanea el código desde la
              app oficial de Tangem en tu teléfono y acerca la tarjeta para
              confirmar.
            </p>

            {!config?.walletConnectProjectId && (
              <div className="field-group">
                <label htmlFor="tangem-project-id" className="field-label-sm">
                  Identificador de conexión móvil (opcional en modo demo)
                </label>
                <input
                  id="tangem-project-id"
                  type="text"
                  className="text-input"
                  placeholder="Déjalo vacío para vista previa o pega tu identificador"
                  value={tangemProjectIdInput}
                  onChange={(e) => setTangemProjectIdInput(e.target.value)}
                />
              </div>
            )}

            <div className="button-row">
              <button
                type="button"
                className="btn btn-primary"
                disabled={authBusy}
                onClick={handleTangemLogin}
              >
                Conectar Tangem Wallet (tarjeta física)
              </button>
              <button
                type="button"
                className="btn btn-secondary"
                onClick={() => void resetTangemSession()}
              >
                Reiniciar sesión
              </button>
            </div>

            {isTangemConnecting && (
              <div
                className="tangem-qr-panel"
                data-testid="tangem-qr-panel"
                aria-live="polite"
              >
                <p className="tangem-steps">
                  Abre la app de Tangem en tu teléfono, escanea el código y
                  acerca tu tarjeta para confirmar.
                </p>
                {walletState.qrUri && (
                  <QrCodeSvg
                    value={walletState.qrUri}
                    label="Código QR de emparejamiento para Tangem Wallet"
                  />
                )}
                <div className="button-row">
                  {walletState.tangemDeepLink && (
                    <a
                      href={walletState.tangemDeepLink}
                      className="btn btn-primary btn-sm"
                    >
                      Abrir en la app de Tangem (móvil)
                    </a>
                  )}
                  <button
                    type="button"
                    className="btn btn-ghost btn-sm"
                    onClick={cancelWalletAction}
                  >
                    Cancelar
                  </button>
                </div>
              </div>
            )}
          </section>
        )}

        <section className="card login-card" data-testid="browser-login-card">
          <div className="card-badge">Extensión web</div>
          <h2>Conectar billetera del navegador</h2>
          <p className="muted-small">
            Usa una extensión instalada en este navegador (como MetaMask o
            Rabby) para confirmar tu identidad en un clic.
          </p>
          <div className="button-row">
            <button
              type="button"
              className="btn btn-secondary"
              disabled={authBusy}
              onClick={handleBrowserLogin}
            >
              Conectar billetera del navegador
            </button>
          </div>
          {user && (
            <p className="muted-small">
              Sesión activa actual: <strong>{user.displayName}</strong> (
              {shortenAddress(user.address)})
            </p>
          )}
        </section>
      </div>

      {devWalletsEnabled && (
        <section
          className="card dev-wallets-card"
          data-testid="dev-wallets-section"
        >
          <div className="section-head">
            <div>
              <h2>Modo de pruebas local</h2>
              <p className="muted-small">
                Elige un perfil ficticio para recorrer todo el trato en local sin
                necesidad de tarjeta física ni extensiones. Las firmas ocurren
                directamente en tu navegador.
              </p>
            </div>
            <span className="pill pill-neutral">Solo entorno de pruebas</span>
          </div>
          <div className="dev-persona-grid">
            <button
              type="button"
              className="btn btn-persona"
              disabled={authBusy}
              onClick={() => void handleDevLogin(0)}
            >
              <span className="persona-name">Ana (Compradora)</span>
              <span className="persona-desc">
                Crea tratos, protege el pago y revisa el cierre
              </span>
            </button>
            <button
              type="button"
              className="btn btn-persona"
              disabled={authBusy}
              onClick={() => void handleDevLogin(1)}
            >
              <span className="persona-name">Beto (Vendedor)</span>
              <span className="persona-desc">
                Acepta el acuerdo, aporta garantía y cobra al aprobarse
              </span>
            </button>
            <button
              type="button"
              className="btn btn-persona"
              disabled={authBusy}
              onClick={() => void handleDevLogin(2)}
            >
              <span className="persona-name">Carlos (Verificador)</span>
              <span className="persona-desc">
                Revisa la entrega y decide Aprobar o Rechazar
              </span>
            </button>
          </div>
        </section>
      )}

      <div className="recovery-callout">
        <span>¿Necesitas recuperar un depósito sin pasar por el servidor?</span>
        <Link to="/recuperar" className="inline-link">
          Ir a Recuperar fondos sin servidor
        </Link>
      </div>
    </div>
  );
}
