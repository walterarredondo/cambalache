import {
  computeDealCommitment,
  type VerdictTypedData,
} from "@cambalache/wallet";
import React, { useEffect, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { NfcTapBanner } from "../components/NfcTapBanner";
import { useApp } from "../context/AppContext";
import {
  formatCountdownSeconds,
  getDealKindLabel,
  sanitizeHumanError,
  shortenAddress,
} from "../lib/human-copy";
import type { DealRecord } from "../types/cambalache";

export interface VerifyDealPageProps {
  dealIdOverride?: string;
}

/**
 * Pantalla estrictamente binaria del Verificador (`UI-FLOW-002`, `CAMB-PRIN-005`).
 * Presenta únicamente el resumen del bien/servicio, la condición de verificación,
 * el tiempo restante y EXACTAMENTE dos botones de decisión: "Aprobar entrega" y "Rechazar trato".
 */
export function VerifyDealPage({
  dealIdOverride,
}: VerifyDealPageProps = {}): React.ReactElement {
  const params = useParams<{ id: string }>();
  const dealId = dealIdOverride ?? params.id ?? "";
  const navigate = useNavigate();

  const { api, user, walletAdapter, walletState, cancelWalletAction } =
    useApp();

  const [deal, setDeal] = useState<DealRecord | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [pendingDecision, setPendingDecision] = useState<1 | 2 | null>(null);
  const [submitting, setSubmitting] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [submittedDecision, setSubmittedDecision] = useState<1 | 2 | null>(null);
  const [nowSec, setNowSec] = useState<number>(() =>
    Math.floor(Date.now() / 1000)
  );

  useEffect(() => {
    const id = window.setInterval(() => {
      setNowSec(Math.floor(Date.now() / 1000));
    }, 1000);
    return () => window.clearInterval(id);
  }, []);

  useEffect(() => {
    if (!dealId || !user) {
      setLoading(false);
      return;
    }
    let cancelled = false;
    setLoading(true);

    api
      .getDeal(dealId)
      .then((loaded) => {
        if (!cancelled) {
          setDeal(loaded);
          if (loaded.verdictDecision) {
            setSubmittedDecision(loaded.verdictDecision);
          }
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(
            sanitizeHumanError(
              err,
              "No pudimos cargar los detalles de este trato para verificación."
            )
          );
        }
      })
      .finally(() => {
        if (!cancelled) {
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [api, dealId, user]);

  const handleConfirmDecision = async () => {
    if (!deal || !pendingDecision || !user) {
      return;
    }
    if (!walletAdapter || walletAdapter.getState().status !== "connected") {
      setError(
        "Conecta la billetera verificadora antes de firmar tu decisión."
      );
      return;
    }
    if (!deal.legA.hashlock || !deal.legB.hashlock) {
      setError("Los depósitos del trato todavía no están listos para revisión.");
      return;
    }

    setError(null);
    setSubmitting(true);

    try {
      const issuedAt = Math.floor(Date.now() / 1000);
      const expiresAt = Math.max(issuedAt + 600, deal.legA.timelockUnix);
      const dealCommitment = computeDealCommitment({
        dealId: deal.id,
        hashlockA: deal.legA.hashlock,
        hashlockB: deal.legB.hashlock,
        partyA: deal.partyA,
        partyB: deal.partyB,
        verifier: deal.verifier,
      });

      const payload: VerdictTypedData = {
        domain: {
          name: "CambalacheAHB",
          version: "1",
          chainId: deal.chainId,
          verifyingContract: deal.htlcContractAddress,
        },
        message: {
          dealCommitment,
          hashlockA: deal.legA.hashlock,
          hashlockB: deal.legB.hashlock,
          decision: pendingDecision,
          issuedAt: BigInt(issuedAt),
          expiresAt: BigInt(expiresAt),
        },
      };

      const signature = await walletAdapter.signVerdict(payload);
      const updated = await api.submitVerdict(deal.id, {
        decision: pendingDecision,
        issuedAt,
        expiresAt,
        signature,
      });

      setDeal(updated);
      setSubmittedDecision(pendingDecision);
      setPendingDecision(null);
    } catch (err) {
      setError(
        sanitizeHumanError(
          err,
          "No se pudo registrar tu decisión firmada. Intenta nuevamente."
        )
      );
    } finally {
      setSubmitting(false);
    }
  };

  if (!user) {
    return (
      <div className="page-stack">
        <section className="card empty-state">
          <h1>Verificación del trato</h1>
          <p className="muted-small">
            Ingresa con la billetera de la persona verificadora para revisar
            este acuerdo.
          </p>
          <Link to="/ingresar" className="btn btn-primary">
            Ingresar
          </Link>
        </section>
      </div>
    );
  }

  if (loading) {
    return (
      <div className="page-stack">
        <section className="card">
          <p className="muted-small">Cargando información de verificación...</p>
        </section>
      </div>
    );
  }

  if (!deal) {
    return (
      <div className="page-stack">
        <section className="card empty-state">
          <h1>Trato no disponible</h1>
          <p className="muted-small">
            {error ?? "No tienes acceso a este trato o no existe."}
          </p>
          <Link to="/" className="btn btn-primary">
            Volver a Mis tratos
          </Link>
        </section>
      </div>
    );
  }

  const isDesignatedVerifier =
    deal.verifier.toLowerCase() === user.address.toLowerCase();
  const remainingSecs = Math.max(0, deal.legA.timelockUnix - nowSec);
  const canDecide =
    isDesignatedVerifier &&
    deal.state === "AWAITING_VERIFIER" &&
    submittedDecision === null;

  return (
    <div className="page-stack verify-page">
      <section className="page-header">
        <span className="pill pill-amber">Verificación del mundo real</span>
        <h1>{deal.title}</h1>
        <p className="lead">
          Revisa el acuerdo y emite una respuesta clara y definitiva: aprobar la
          entrega o rechazar el trato.
        </p>
      </section>

      <NfcTapBanner walletState={walletState} onCancel={cancelWalletAction} />

      {error && (
        <div className="alert alert-error" role="alert">
          <p>{error}</p>
        </div>
      )}

      <section className="card verify-summary">
        <div className="verify-meta-grid">
          <div>
            <span className="meta-label">Tipo de trato</span>
            <strong>{getDealKindLabel(deal.kind)}</strong>
          </div>
          <div>
            <span className="meta-label">Quien compra / Parte A</span>
            <strong>{deal.partyAAlias}</strong>
            <span className="mono-small">{shortenAddress(deal.partyA)}</span>
          </div>
          <div>
            <span className="meta-label">Quien vende / Parte B</span>
            <strong>{deal.partyBAlias}</strong>
            <span className="mono-small">{shortenAddress(deal.partyB)}</span>
          </div>
          <div>
            <span className="meta-label">Tiempo restante</span>
            <strong data-testid="verifier-countdown">
              {formatCountdownSeconds(remainingSecs)}
            </strong>
          </div>
        </div>

        <div className="verify-block">
          <h2>Resumen del bien o servicio</h2>
          <p>{deal.description}</p>
        </div>

        <div className="verify-block verify-condition">
          <h2>Condición que debes comprobar</h2>
          <p>{deal.verificationCondition}</p>
        </div>
      </section>

      {submittedDecision !== null ? (
        <section className="card verify-done" role="status">
          <h2>
            {submittedDecision === 1
              ? "Decisión registrada: Entrega aprobada"
              : "Decisión registrada: Trato rechazado"}
          </h2>
          <p className="muted-small">
            {submittedDecision === 1
              ? "Ambas partes ya recibieron la autorización para completar el cierre del trato."
              : "El trato se cerró sin liberar fondos. Cada persona recuperará lo suyo al vencer el plazo."}
          </p>
          <button
            type="button"
            className="btn btn-secondary"
            onClick={() => navigate(`/tratos/${deal.id}`)}
          >
            Ver sala del trato
          </button>
        </section>
      ) : !isDesignatedVerifier ? (
        <section className="card">
          <p className="muted-small">
            Solo la cuenta verificadora designada ({deal.verifierAlias}) puede
            firmar la decisión de este trato.
          </p>
          <Link to={`/tratos/${deal.id}`} className="btn btn-secondary btn-sm">
            Volver a la sala del trato
          </Link>
        </section>
      ) : (
        <section className="card verify-decision-card">
          <h2>Tu decisión</h2>
          <p className="muted-small">
            Esta firma se realiza directamente desde tu billetera (tarjeta física
            Tangem o billetera del navegador) y no admite puntos medios.
          </p>

          {/* EXACTAMENTE 2 botones de decisión (UI-FLOW-002, CAMB-PRIN-005) */}
          <div className="verdict-buttons" data-testid="verdict-decision-buttons">
            <button
              type="button"
              className="btn btn-approve"
              disabled={!canDecide || submitting}
              onClick={() => setPendingDecision(1)}
            >
              Aprobar entrega
            </button>
            <button
              type="button"
              className="btn btn-reject"
              disabled={!canDecide || submitting}
              onClick={() => setPendingDecision(2)}
            >
              Rechazar trato
            </button>
          </div>
        </section>
      )}

      {pendingDecision !== null && (
        <div
          className="modal-backdrop"
          role="dialog"
          aria-modal="true"
          aria-labelledby="confirm-verdict-title"
          data-testid="verdict-confirm-dialog"
        >
          <div className="modal-card">
            <h3 id="confirm-verdict-title">
              {pendingDecision === 1
                ? "¿Confirmas aprobar entrega?"
                : "¿Confirmas rechazar trato?"}
            </h3>
            <p className="muted-small">
              {pendingDecision === 1
                ? "Esta decisión es definitiva. Al firmarla, las partes podrán completar el cobro simultáneo del acuerdo."
                : "Esta decisión es definitiva. Nadie perderá sus fondos: cada parte recuperará su depósito al vencer el plazo."}
            </p>
            <div className="button-row">
              <button
                type="button"
                className={
                  pendingDecision === 1 ? "btn btn-approve" : "btn btn-reject"
                }
                disabled={submitting}
                onClick={() => void handleConfirmDecision()}
              >
                {submitting
                  ? "Esperando tu firma..."
                  : pendingDecision === 1
                    ? "Sí, firmar aprobación"
                    : "Sí, firmar rechazo"}
              </button>
              <button
                type="button"
                className="btn btn-ghost"
                disabled={submitting}
                onClick={() => setPendingDecision(null)}
              >
                Volver
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
