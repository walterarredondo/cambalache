import React, { useCallback, useEffect, useMemo, useState } from "react";
import { Link } from "react-router-dom";
import { useApp } from "../context/AppContext";
import {
  TERMINAL_STATES,
  getMyRole,
  getNextStep,
  getRoleLabel,
  getStatusChip,
  legAmountLabel,
} from "../lib/deal-view";
import { getDealKindLabel, sanitizeHumanError } from "../lib/human-copy";
import type { DealRecord } from "../types/cambalache";

const REFRESH_MS = 5000;

function NamePrompt(): React.ReactElement | null {
  const { user, updateDisplayName } = useApp();
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  if (!user || !user.displayName.trim().toLowerCase().startsWith("0x")) {
    return null;
  }

  const save = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!name.trim()) return;
    setBusy(true);
    setError(null);
    try {
      await updateDisplayName(name.trim());
    } catch (err) {
      setError(sanitizeHumanError(err, "No pudimos guardar tu nombre."));
    } finally {
      setBusy(false);
    }
  };

  return (
    <form className="card card-tight form-stack" onSubmit={save} data-testid="name-prompt">
      <div className="field-group">
        <label htmlFor="display-name" className="field-label">
          ¿Cómo quieres que te vean las otras personas del trato?
        </label>
        <div className="share-box">
          <input
            id="display-name"
            className="text-input"
            maxLength={40}
            placeholder="Ej. Ana o Taller Central"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
          <button type="submit" className="btn btn-primary" disabled={busy || !name.trim()}>
            Guardar
          </button>
        </div>
        {error && <p className="field-hint" role="alert">{error}</p>}
      </div>
    </form>
  );
}

function DealRow({ deal, address }: { deal: DealRecord; address: string }): React.ReactElement {
  const role = getMyRole(deal, address);
  const next = getNextStep(deal, address);
  const chip = getStatusChip(deal);
  const others = [
    role !== "partyA" ? deal.partyAAlias : null,
    role !== "partyB" ? deal.partyBAlias : null,
  ].filter(Boolean);

  return (
    <Link
      to={`/tratos/${deal.id}`}
      className={`deal-row ${next.isMyTurn ? "deal-row-mine" : ""}`}
      data-testid={`deal-row-${deal.id}`}
    >
      <div>
        <div className="deal-row-title">{deal.title}</div>
        <div className="deal-row-meta">
          <span>{getDealKindLabel(deal.kind)}</span>
          <span>Tú: {getRoleLabel(deal, role)}</span>
          {others.length > 0 && <span>Con {others.join(" y ")}</span>}
          <span>{legAmountLabel(deal.legA)}</span>
        </div>
        <div className="deal-row-next">
          {next.isMyTurn ? (
            <>
              <strong>Te toca:</strong> {next.title}
            </>
          ) : (
            next.title
          )}
        </div>
      </div>
      <div className="deal-row-side">
        <span className={`pill pill-${next.isMyTurn ? "action" : chip.tone}`}>
          {next.isMyTurn ? "Te toca" : chip.label}
        </span>
      </div>
    </Link>
  );
}

export function DealsDashboardPage(): React.ReactElement {
  const { api, user } = useApp();
  const [deals, setDeals] = useState<DealRecord[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [showFinished, setShowFinished] = useState(false);

  const load = useCallback(async () => {
    if (!user) return;
    try {
      const list = await api.listDeals();
      setDeals(list);
      setError(null);
    } catch (err) {
      setError(sanitizeHumanError(err, "No pudimos cargar tus tratos en este momento."));
    } finally {
      setLoaded(true);
    }
  }, [api, user]);

  useEffect(() => {
    void load();
    const id = window.setInterval(() => {
      if (document.visibilityState === "visible") void load();
    }, REFRESH_MS);
    return () => window.clearInterval(id);
  }, [load]);

  const address = user?.address ?? "";

  const { mine, ongoing, finished } = useMemo(() => {
    const sorted = [...deals].sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
    const mineList: DealRecord[] = [];
    const ongoingList: DealRecord[] = [];
    const finishedList: DealRecord[] = [];
    for (const deal of sorted) {
      if (TERMINAL_STATES.has(deal.state)) {
        finishedList.push(deal);
      } else if (getNextStep(deal, address).isMyTurn) {
        mineList.push(deal);
      } else {
        ongoingList.push(deal);
      }
    }
    return { mine: mineList, ongoing: ongoingList, finished: finishedList };
  }, [deals, address]);

  const hasActive = mine.length + ongoing.length > 0;

  return (
    <div className="page-stack">
      <section className="page-header page-header-split">
        <div>
          <h1>Mis tratos</h1>
          <p className="muted">Hola, {user?.displayName}. Aquí ves en qué va cada acuerdo.</p>
        </div>
        <Link to="/tratos/nuevo" className="btn btn-primary">
          Nuevo trato
        </Link>
      </section>

      <NamePrompt />

      {error && (
        <div className="alert alert-error" role="alert">
          <p>{error}</p>
        </div>
      )}

      {!loaded && <p className="muted-small">Cargando tus tratos…</p>}

      {loaded && !hasActive && (
        <section className="card empty-state" data-testid="empty-deals">
          <h2>Todavía no tienes tratos en curso</h2>
          <p className="muted">
            Crea uno e invita a la otra persona y a alguien de confianza que verifique la entrega.
          </p>
          <ol className="how-steps">
            <li>
              <strong>1. Acuerdan</strong>
              Qué se entrega y cómo se aprueba.
            </li>
            <li>
              <strong>2. Depositan</strong>
              El dinero queda bloqueado, nadie lo controla.
            </li>
            <li>
              <strong>3. Se verifica</strong>
              El Verificador aprueba o rechaza.
            </li>
            <li>
              <strong>4. Se cierra</strong>
              Cobro simultáneo o devolución completa.
            </li>
          </ol>
          <div className="button-row" style={{ justifyContent: "center" }}>
            <Link to="/tratos/nuevo" className="btn btn-primary">
              Crear mi primer trato
            </Link>
            <Link to="/como-funciona" className="btn btn-secondary">
              ▶ Ver cómo funciona
            </Link>
          </div>
        </section>
      )}

      {mine.length > 0 && (
        <section aria-labelledby="mine-title">
          <h2 id="mine-title" className="section-title">
            Te toca ({mine.length})
          </h2>
          <div className="deal-list">
            {mine.map((deal) => (
              <DealRow key={deal.id} deal={deal} address={address} />
            ))}
          </div>
        </section>
      )}

      {ongoing.length > 0 && (
        <section aria-labelledby="ongoing-title">
          <h2 id="ongoing-title" className="section-title">
            En curso ({ongoing.length})
          </h2>
          <div className="deal-list">
            {ongoing.map((deal) => (
              <DealRow key={deal.id} deal={deal} address={address} />
            ))}
          </div>
        </section>
      )}

      {finished.length > 0 && (
        <section aria-labelledby="finished-title">
          <button
            type="button"
            className="btn btn-ghost btn-sm"
            aria-expanded={showFinished}
            onClick={() => setShowFinished((v) => !v)}
            id="finished-title"
          >
            {showFinished ? "Ocultar" : "Ver"} tratos terminados ({finished.length})
          </button>
          {showFinished && (
            <div className="deal-list">
              {finished.map((deal) => (
                <DealRow key={deal.id} deal={deal} address={address} />
              ))}
            </div>
          )}
        </section>
      )}
    </div>
  );
}
