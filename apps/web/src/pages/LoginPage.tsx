import React from "react";
import { Link, useNavigate, useSearchParams } from "react-router-dom";
import { NfcTapBanner } from "../components/NfcTapBanner";
import { QrCodeSvg } from "../components/QrCodeSvg";
import { useApp } from "../context/AppContext";

const PERSONAS = [
  { index: 0, name: "Ana", role: "Compradora" },
  { index: 1, name: "Beto", role: "Vendedor" },
  { index: 2, name: "Carlos", role: "Verificador" },
] as const;

/** Solo se permite volver a rutas internas de la app. */
function safeReturnPath(raw: string | null): string {
  if (!raw || !raw.startsWith("/") || raw.startsWith("//") || raw.startsWith("/ingresar")) {
    return "/";
  }
  return raw;
}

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
  } = useApp();

  const navigate = useNavigate();
  const [params] = useSearchParams();
  const returnTo = safeReturnPath(params.get("volver"));

  const tangemEnabled = config?.tangemEnabled ?? false;
  const devWalletsEnabled = config?.devWalletsEnabled ?? false;
  const isTangemConnecting =
    walletState.status === "connecting" && walletState.provider === "tangem_wc";

  const handleDevLogin = async (index: 0 | 1 | 2) => {
    clearAuthError();
    try {
      await loginWithDevPersona(index);
      navigate(returnTo);
    } catch {
      // El contexto muestra el error.
    }
  };

  const handleBrowserLogin = async () => {
    clearAuthError();
    try {
      await loginWithBrowserWallet();
      navigate(returnTo);
    } catch {
      // El contexto muestra el error.
    }
  };

  const handleTangemLogin = async () => {
    clearAuthError();
    const logged = await loginWithTangem();
    if (logged) {
      navigate(returnTo);
    }
  };

  return (
    <div className="login-wrap">
      <section className="login-hero">
        <img src="/brand/logo.webp" alt="Cambalache — Private Barter" width={220} />
        <h1>Cierra tratos sin intermediarios</h1>
        <p className="lead">
          Compra, vende o intercambia con otra persona. El dinero queda protegido hasta que
          alguien de confianza confirme la entrega.
        </p>
        <ul className="promise-list">
          <li>Nadie, ni siquiera Cambalache, puede tocar tu dinero.</li>
          <li>Si el trato no se cumple, recuperas el 100 % al vencer el plazo.</li>
          <li>Al terminar, la sala privada del trato se borra sin dejar rastro.</li>
        </ul>
        <Link to="/como-funciona" className="btn btn-secondary">
          ▶ Ver cómo funciona (1 min)
        </Link>
      </section>

      <section className="card login-panel" aria-labelledby="login-title">
        <div>
          <h2 id="login-title">Ingresa a Cambalache</h2>
          <p className="muted-small">
            Entras firmando con tu billetera: sin contraseñas y sin mover dinero.
          </p>
        </div>

        <NfcTapBanner walletState={walletState} onCancel={cancelWalletAction} />

        {authError && (
          <div className="alert alert-error" role="alert">
            <p>{authError}</p>
            <button type="button" className="btn btn-ghost btn-sm" onClick={clearAuthError}>
              Cerrar
            </button>
          </div>
        )}

        {user && (
          <div className="alert alert-info">
            <p>
              Ya entraste como <strong>{user.displayName}</strong>.
            </p>
            <Link to={returnTo} className="btn btn-primary btn-sm">
              Continuar
            </Link>
          </div>
        )}

        {devWalletsEnabled && (
          <div className="login-option" data-testid="dev-wallets-section">
            <div>
              <h3>Prueba con cuentas de demostración</h3>
              <p className="muted-small">
                Red de prueba con dinero ficticio. Abre cada persona en una ventana distinta
                (o en modo incógnito) para recorrer un trato completo.
              </p>
            </div>
            <div className="persona-grid">
              {PERSONAS.map((persona) => (
                <button
                  key={persona.index}
                  type="button"
                  className="btn btn-persona"
                  disabled={authBusy}
                  onClick={() => void handleDevLogin(persona.index)}
                >
                  <span className="persona-name">{persona.name}</span>
                  <span className="persona-desc">{persona.role}</span>
                </button>
              ))}
            </div>
            <div className="divider">o usa tu propia billetera</div>
          </div>
        )}

        <div className="login-option" data-testid="browser-login-card">
          <button
            type="button"
            className={`btn btn-block btn-lg ${devWalletsEnabled ? "btn-secondary" : "btn-primary"}`}
            disabled={authBusy}
            onClick={() => void handleBrowserLogin()}
          >
            Conectar billetera del navegador
          </button>
          <p className="muted-small">Por ejemplo MetaMask o Rabby.</p>
        </div>

        {tangemEnabled && (
          <div className="login-option" data-testid="tangem-login-card">
            <button
              type="button"
              className="btn btn-secondary btn-block btn-lg"
              disabled={authBusy}
              onClick={() => void handleTangemLogin()}
            >
              Conectar Tangem Wallet (tarjeta física)
            </button>
            {isTangemConnecting && (
              <div className="tangem-qr-panel" data-testid="tangem-qr-panel" aria-live="polite">
                <p className="muted-small">
                  Abre la app de Tangem en tu teléfono, escanea el código y acerca tu tarjeta
                  para confirmar.
                </p>
                {walletState.qrUri && (
                  <QrCodeSvg
                    value={walletState.qrUri}
                    label="Código QR de emparejamiento para Tangem Wallet"
                  />
                )}
                <div className="button-row">
                  {walletState.tangemDeepLink && (
                    <a href={walletState.tangemDeepLink} className="btn btn-primary btn-sm">
                      Abrir en la app de Tangem
                    </a>
                  )}
                  <button type="button" className="btn btn-ghost btn-sm" onClick={cancelWalletAction}>
                    Cancelar
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost btn-sm"
                    onClick={() => void resetTangemSession()}
                  >
                    Reiniciar conexión
                  </button>
                </div>
              </div>
            )}
          </div>
        )}
      </section>
    </div>
  );
}
