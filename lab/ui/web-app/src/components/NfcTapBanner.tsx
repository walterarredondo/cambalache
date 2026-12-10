import type { WalletInteractionState } from "@cambalache/wallet";
import React, { useEffect, useState } from "react";

export interface NfcTapBannerProps {
  walletState: WalletInteractionState;
  onCancel?: () => void;
}

/**
 * Banner en vivo de espera de confirmación física NFC para Tangem Wallet (`UI-FLOW-003`, `WALL-TANGEM-002`).
 * Muestra cuenta regresiva de 180 s, número de paso (`Paso 1 de 2` / `Paso 2 de 2`) y botón cancelar.
 */
export function NfcTapBanner({
  walletState,
  onCancel,
}: NfcTapBannerProps): React.ReactElement | null {
  const [nowMs, setNowMs] = useState<number>(() => Date.now());

  useEffect(() => {
    if (walletState.status !== "awaiting_nfc_tap") {
      return;
    }
    setNowMs(Date.now());
    const id = window.setInterval(() => {
      setNowMs(Date.now());
    }, 500);
    return () => window.clearInterval(id);
  }, [walletState.status]);

  if (walletState.status !== "awaiting_nfc_tap") {
    return null;
  }

  const elapsedMs = Math.max(0, nowMs - walletState.startedAtMs);
  const remainingSec = Math.max(
    0,
    Math.ceil((walletState.timeoutMs - elapsedMs) / 1000)
  );
  const isTangem = walletState.provider === "tangem_wc";

  return (
    <section
      className="nfc-banner"
      role="status"
      aria-live="polite"
      data-testid="nfc-tap-banner"
    >
      <div className="nfc-banner-header">
        <div className="nfc-pulse-dot" aria-hidden="true" />
        <div className="nfc-banner-titles">
          <div className="nfc-banner-meta">
            <span className="pill pill-amber">
              {isTangem
                ? "Esperando tarjeta física Tangem"
                : "Esperando confirmación en tu billetera"}
            </span>
            {walletState.step && (
              <span className="pill pill-dark" data-testid="nfc-step-badge">
                Paso {walletState.step.current} de {walletState.step.total}
              </span>
            )}
            <span className="nfc-countdown" data-testid="nfc-countdown">
              Tiempo restante: {remainingSec} s
            </span>
          </div>
          <p className="nfc-prompt">{walletState.humanPrompt}</p>
        </div>
      </div>

      <div className="nfc-banner-footer">
        <p className="muted-small">
          {isTangem
            ? "Mantén la app de Tangem abierta en tu teléfono y acerca la tarjeta a la antena NFC hasta sentir la confirmación."
            : "Revisa la ventana emergente de tu billetera para autorizar esta acción."}
        </p>
        {onCancel && (
          <button
            type="button"
            className="btn btn-secondary btn-sm"
            onClick={onCancel}
          >
            Cancelar operación
          </button>
        )}
      </div>
    </section>
  );
}
