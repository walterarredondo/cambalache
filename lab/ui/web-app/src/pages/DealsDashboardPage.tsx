import React, { useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { useApp } from "../context/AppContext";
import {
  formatAssetAmount,
  getDealHumanStatus,
  getDealKindLabel,
  sanitizeHumanError,
} from "../lib/human-copy";
import type { DealRecord } from "../types/cambalache";

type DashboardTab = "activos" | "revisar" | "finalizados";

const TERMINAL_STATES = new Set([
  "DESTROYED",
  "ABORTED",
  "REJECTED",
  "EXPIRED",
]);

export function DealsDashboardPage(): React.ReactElement {
  const { api, user } = useApp();
  const [deals, setDeals] = useState<DealRecord[]>([]);
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<DashboardTab>("activos");

  useEffect(() => {
    if (!user) {
      setDeals([]);
      return;
    }
    let cancelled = false;
    setLoading(true);
    setError(null);

    api
      .listDeals()
      .then((list) => {
        if (!cancelled) {
          setDeals(list);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setError(
            sanitizeHumanError(err, "No pudimos cargar tus tratos en este momento.")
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
  }, [api, user]);

  const userAddr = user?.address.toLowerCase();

  const { activeDeals, verifierDeals, finishedDeals } = useMemo(() => {
    const active: DealRecord[] = [];
    const review: DealRecord[] = [];
    const finished: DealRecord[] = [];

    for (const deal of deals) {
      const isVerifier = userAddr === deal.verifier.toLowerCase();
      const isTerminal = TERMINAL_STATES.has(deal.state);

      if (isVerifier && !isTerminal) {
        review.push(deal);
      } else if (isTerminal) {
        finished.push(deal);
      } else {
        active.push(deal);
      }
    }

    return {
      activeDeals: active,
      verifierDeals: review,
      finishedDeals: finished,
    };
  }, [deals, userAddr]);

  const visibleDeals =
    activeTab === "activos"
      ? activeDeals
      : activeTab === "revisar"
        ? verifierDeals
        : finishedDeals;

  const getUserRoleLabel = (deal: DealRecord): string => {
    if (!userAddr) return "Participante";
    if (deal.partyA.toLowerCase() === userAddr) return "Comprador / Parte A";
    if (deal.partyB.toLowerCase() === userAddr) return "Vendedor / Parte B";
    if (deal.verifier.toLowerCase() === userAddr) return "Verificador";
    return "Participante";
  };

  return (
    <div className="page-stack">
      <section className="page-header page-header-split">
        <div>
          <h1>Mis tratos</h1>
          <p className="lead">
            Acuerda bienes, servicios o intercambios con protección directa desde
            tu billetera y sin intermediarios.
          </p>
        </div>
        <div className="header-actions">
          <Link to="/tratos/nuevo" className="btn btn-primary">
            Crear nuevo trato
          </Link>
        </div>
      </section>

      {!user ? (
        <section className="card empty-state">
          <h2>Conecta tu billetera para ver tus tratos</h2>
          <p className="muted-small">
            Solo las personas involucradas en cada acuerdo pueden ver su estado
            y su avance en tiempo real.
          </p>
          <div className="button-row">
            <Link to="/ingresar" className="btn btn-primary">
              Ingresar con mi billetera
            </Link>
            <Link to="/recuperar" className="btn btn-secondary">
              Recuperar fondos sin servidor
            </Link>
          </div>
        </section>
      ) : (
        <>
          <div className="tabs-bar" role="tablist" aria-label="Filtros de tratos">
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === "activos"}
              className={`tab-btn ${activeTab === "activos" ? "tab-btn-active" : ""}`}
              onClick={() => setActiveTab("activos")}
            >
              Activos <span className="tab-count">{activeDeals.length}</span>
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === "revisar"}
              className={`tab-btn ${activeTab === "revisar" ? "tab-btn-active" : ""}`}
              onClick={() => setActiveTab("revisar")}
            >
              Pendientes de revisar{" "}
              <span className="tab-count">{verifierDeals.length}</span>
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={activeTab === "finalizados"}
              className={`tab-btn ${activeTab === "finalizados" ? "tab-btn-active" : ""}`}
              onClick={() => setActiveTab("finalizados")}
            >
              Finalizados <span className="tab-count">{finishedDeals.length}</span>
            </button>
          </div>

          {error && (
            <div className="alert alert-error" role="alert">
              <p>{error}</p>
            </div>
          )}

          {loading ? (
            <section className="card">
              <p className="muted-small">Cargando tus tratos...</p>
            </section>
          ) : visibleDeals.length === 0 ? (
            <section className="card empty-state">
              <h3>
                {activeTab === "activos" && "Aún no tienes tratos activos"}
                {activeTab === "revisar" &&
                  "No tienes tratos pendientes de revisar como verificador"}
                {activeTab === "finalizados" && "Todavía no hay tratos finalizados"}
              </h3>
              <p className="muted-small">
                Puedes crear un nuevo trato en tres pasos simples o cambiar de
                cuenta para probar otro rol.
              </p>
              <Link to="/tratos/nuevo" className="btn btn-primary btn-sm">
                Crear nuevo trato
              </Link>
            </section>
          ) : (
            <div className="deals-list">
              {visibleDeals.map((deal) => {
                const isVerifier = userAddr === deal.verifier.toLowerCase();
                const targetUrl =
                  isVerifier && deal.state === "AWAITING_VERIFIER"
                    ? `/tratos/${deal.id}/verificar`
                    : `/tratos/${deal.id}`;

                return (
                  <article key={deal.id} className="card deal-card">
                    <div className="deal-card-top">
                      <div className="deal-badges">
                        <span className="pill pill-neutral">
                          {getDealKindLabel(deal.kind)}
                        </span>
                        <span className="pill pill-dark">
                          {getUserRoleLabel(deal)}
                        </span>
                      </div>
                      <span
                        className={`pill ${
                          deal.state === "DESTROYED"
                            ? "pill-neutral"
                            : deal.state === "AWAITING_VERIFIER"
                              ? "pill-amber"
                              : "pill-green"
                        }`}
                      >
                        {getDealHumanStatus(deal)}
                      </span>
                    </div>

                    <h2 className="deal-card-title">{deal.title}</h2>
                    <p className="muted-small">{deal.description}</p>

                    <div className="deal-card-meta">
                      <span>
                        Partes: <strong>{deal.partyAAlias}</strong> y{" "}
                        <strong>{deal.partyBAlias}</strong>
                      </span>
                      <span>
                        Verificador: <strong>{deal.verifierAlias}</strong>
                      </span>
                      <span>
                        Monto principal:{" "}
                        <strong>
                          {formatAssetAmount(
                            deal.legA.amountWei,
                            deal.legA.tokenDecimals,
                            deal.legA.tokenSymbol
                          )}
                        </strong>
                      </span>
                    </div>

                    <div className="deal-card-actions">
                      <Link to={targetUrl} className="btn btn-primary btn-sm">
                        {isVerifier && deal.state === "AWAITING_VERIFIER"
                          ? "Revisar y decidir"
                          : "Abrir sala del trato"}
                      </Link>
                      {isVerifier && deal.state === "AWAITING_VERIFIER" && (
                        <Link
                          to={`/tratos/${deal.id}`}
                          className="btn btn-ghost btn-sm"
                        >
                          Ver línea de tiempo
                        </Link>
                      )}
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </>
      )}

      <div className="recovery-callout">
        <span>
          ¿Guardaste un archivo de respaldo y el servidor no responde?
        </span>
        <Link to="/recuperar" className="inline-link">
          Recuperar fondos sin servidor
        </Link>
      </div>
    </div>
  );
}
