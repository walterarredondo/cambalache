import { computeLockId, type WalletAdapter } from "@cambalache/wallet";
import React, { useCallback, useEffect, useState } from "react";
import { Link, useNavigate, useParams } from "react-router-dom";
import { DemoCambalacheApiClient } from "../api/client";
import { EphemeralNodesPanel } from "../components/EphemeralNodesPanel";
import { NfcTapBanner } from "../components/NfcTapBanner";
import { TechnicalDetailsAccordion } from "../components/TechnicalDetailsAccordion";
import { useApp } from "../context/AppContext";
import {
  buildShareAuthMessage,
  bytesToPrefixedHex,
  hexToBytesFlexible,
  prepareEncryptedSharesForDeal,
  reconstructXss,
  wipeBytes,
  type XssShare,
} from "../crypto/local-secrets";
import {
  buildRecoveryBackup,
  getRecoveryBackupFilename,
  triggerRecoveryBackupDownload,
} from "../lib/backup";
import {
  PROGRESS_STEPS,
  describeLeg,
  describeLegOutcome,
  getLegsToPrepare,
  getMyClaimLegs,
  getMyFundingLegs,
  getMyRole,
  getNextStep,
  getRoleLabel,
  getStatusChip,
  legAmountLabel,
  markLegRefunded,
  withLocalRefunds,
  type DealRole,
} from "../lib/deal-view";
import {
  buildDealTimeline,
  formatCountdownSeconds,
  getDealKindLabel,
  isNativeAsset,
  sanitizeHumanError,
  shortenAddress,
} from "../lib/human-copy";
import type { DealLeg, DealRecord } from "../types/cambalache";

export interface DealRoomPageProps {
  /** Permite pruebas unitarias directas sin depender de parámetros URL. */
  dealIdOverride?: string;
}

function randomBytes32Hex(): `0x${string}` {
  const buf = new Uint8Array(32);
  globalThis.crypto.getRandomValues(buf);
  return bytesToPrefixedHex(buf);
}

function durationText(secs: number): string {
  if (secs >= 86400) {
    const d = Math.round(secs / 86400);
    return `${d} ${d === 1 ? "día" : "días"}`;
  }
  if (secs >= 3600) {
    const h = Math.round(secs / 3600);
    return `${h} ${h === 1 ? "hora" : "horas"}`;
  }
  return `${Math.round(secs / 60)} min`;
}

function Person({
  name,
  address,
  role,
  isMe,
}: {
  name: string;
  address: string;
  role: string;
  isMe: boolean;
}): React.ReactElement {
  const initial = name.trim().startsWith("0x") ? "?" : name.trim().charAt(0).toUpperCase();
  return (
    <li className="person" title={address}>
      <span className="avatar" aria-hidden="true">
        {initial}
      </span>
      <span className="person-text">
        <span>
          <strong>{name}</strong>
          {isMe && <span className="you-tag">TÚ</span>}
        </span>
        <span className="person-role">
          {role} · <span className="mono">{shortenAddress(address)}</span>
        </span>
      </span>
    </li>
  );
}

export function DealRoomPage({ dealIdOverride }: DealRoomPageProps = {}): React.ReactElement {
  const params = useParams<{ id: string }>();
  const dealId = dealIdOverride ?? params.id ?? "";
  const navigate = useNavigate();

  const { api, config, user, walletState, demoMode, cancelWalletAction, ensureWallet } = useApp();

  const [rawDeal, setDeal] = useState<DealRecord | null>(null);
  const deal = rawDeal ? withLocalRefunds(rawDeal) : null;
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [nowSec, setNowSec] = useState(() => Math.floor(Date.now() / 1000));

  useEffect(() => {
    const timer = window.setInterval(() => setNowSec(Math.floor(Date.now() / 1000)), 1000);
    return () => window.clearInterval(timer);
  }, []);

  const refreshDeal = useCallback(async () => {
    if (!dealId || !user) {
      setLoading(false);
      return;
    }
    try {
      setDeal(await api.getDeal(dealId));
      setError(null);
    } catch (err) {
      setError(sanitizeHumanError(err, "No pudimos abrir este trato."));
    } finally {
      setLoading(false);
    }
  }, [api, dealId, user]);

  useEffect(() => {
    setLoading(true);
    void refreshDeal();
  }, [refreshDeal]);

  // Estado en tiempo real (SSE) para todos los pasos y la destrucción en vivo (`UI-FLOW-003`).
  useEffect(() => {
    if (!dealId || !user) return;
    return api.subscribeDealEvents(dealId, (event) => {
      if (event.deal) {
        setDeal(event.deal);
      } else {
        void refreshDeal();
      }
    });
  }, [api, dealId, user, refreshDeal]);

  /** Billetera lista para firmar, o `null` solo en el simulador sin billetera. */
  const walletForAction = async (): Promise<WalletAdapter | null> => {
    try {
      return await ensureWallet();
    } catch (err) {
      if (demoMode) return null;
      throw err;
    }
  };

  const run = async (key: string, action: () => Promise<string | void>, fallbackError: string) => {
    setError(null);
    setNotice(null);
    setBusy(key);
    try {
      const message = await action();
      if (message) setNotice(message);
    } catch (err) {
      setError(sanitizeHumanError(err, fallbackError));
    } finally {
      setBusy(null);
    }
  };

  const handleAccept = () =>
    run(
      "accept",
      async () => {
        if (!deal) return;
        setDeal(await api.acceptDeal(deal.id));
        return "Trato aceptado.";
      },
      "No se pudo aceptar el trato."
    );

  const handleCancel = () =>
    run(
      "cancel",
      async () => {
        if (!deal) return;
        setDeal(await api.cancelDeal(deal.id));
        return "Trato cancelado. No se movió dinero.";
      },
      "No se pudo cancelar el trato."
    );

  /**
   * Genera los secretos en el navegador, los divide entre los 3 nodos temporales y cifra cada
   * fragmento para su nodo. Cada sobre se firma con el mensaje canónico del nodo. El secreto en
   * claro nunca sale del navegador (`UI-FLOW-001`).
   */
  const prepareLegs = async (legs: Array<"A" | "B">, adapter: WalletAdapter | null) => {
    if (!deal || !user) return;
    let latest = deal;
    for (const leg of legs) {
      const bundle = prepareEncryptedSharesForDeal({
        dealId: deal.id,
        nodes: latest.nodes.map((node) => ({ partyId: node.partyId, x25519Pubkey: node.x25519Pubkey })),
      });
      for (const packet of bundle.envelopes) {
        let signature: `0x${string}` = "0x";
        if (adapter) {
          signature = await adapter.signSiweMessage(
            buildShareAuthMessage({
              dealId: deal.id,
              partyId: packet.partyId,
              leg,
              hashlockHex: bundle.hashlockHex,
              envelope: packet.envelope,
            })
          );
        }
        latest = await api.submitEncryptedShare(deal.id, packet.partyId as 0 | 1 | 2, {
          leg,
          hashlockHex: bundle.hashlockHex,
          senderAddress: user.address,
          senderSignatureEip191: signature,
          e2eeEphemeralPubkey: packet.envelope.e2eeEphemeralPubkey,
          nonce: packet.envelope.nonce,
          ciphertext: packet.envelope.ciphertext,
        });
      }
    }
    setDeal(latest);
  };

  const handlePrepare = () =>
    run(
      "prepare",
      async () => {
        if (!deal || !user) return;
        const adapter = await walletForAction();
        await prepareLegs(getLegsToPrepare(deal, user.address), adapter);
        return "Listo: tu parte del trato quedó asegurada.";
      },
      "No se pudo asegurar el trato."
    );

  const lockOnChain = async (
    adapter: WalletAdapter | null,
    target: DealRecord,
    leg: DealLeg
  ): Promise<{ lockId: `0x${string}`; txHash: `0x${string}` }> => {
    if (!leg.hashlock) {
      throw new Error("El trato todavía no está listo para depósitos.");
    }
    const salt = randomBytes32Hex();
    const common = {
      contractAddress: target.htlcContractAddress,
      chainId: target.chainId,
      rpcUrl: target.rpcUrl,
      recipient: leg.recipient,
      hashlock: leg.hashlock,
      timelock: BigInt(leg.timelockUnix),
      salt,
    };
    if (adapter) {
      if (isNativeAsset(leg.token)) {
        return adapter.lockNative({ ...common, amountWei: BigInt(leg.amountWei) });
      }
      const res = await adapter.lockERC20({ ...common, token: leg.token, amount: BigInt(leg.amountWei) });
      return { lockId: res.lockId, txHash: res.txHash };
    }
    // Solo simulador: comprobante determinista sin red.
    return {
      lockId: computeLockId({
        chainId: target.chainId,
        contractAddress: target.htlcContractAddress,
        sender: leg.sender,
        recipient: leg.recipient,
        token: leg.token,
        amount: BigInt(leg.amountWei),
        hashlock: leg.hashlock,
        timelock: BigInt(leg.timelockUnix),
        salt,
      }),
      txHash: randomBytes32Hex(),
    };
  };

  const handleFund = () =>
    run(
      "fund",
      async () => {
        if (!deal || !user) return;
        const adapter = await walletForAction();
        let latest = deal;
        for (const item of getMyFundingLegs(deal, user.address).filter((l) => !l.leg.funded)) {
          const { lockId, txHash } = await lockOnChain(adapter, latest, item.leg);
          latest = await api.registerHtlc(deal.id, { leg: item.key, lockId, txHash });
        }
        setDeal(latest);
        return "Depósito protegido. Te recomendamos descargar tu respaldo.";
      },
      "No se pudo completar el depósito. Tu dinero no se movió."
    );

  const handleClaim = () =>
    run(
      "claim",
      async () => {
        if (!deal || !user) return;
        const adapter = await walletForAction();
        const release = await api.getReleaseShares(deal.id);
        let latest = deal;
        for (const item of getMyClaimLegs(deal, user.address).filter((l) => !l.leg.claimed)) {
          const raw = item.key === "A" ? release.legAShares : release.legBShares;
          if (!raw || raw.length < 2) {
            throw new Error("La autorización de cobro todavía no está disponible. Intenta en unos segundos.");
          }
          const shares: XssShare[] = raw.map((s) => ({
            partyId: s.partyId,
            totalParties: s.totalParties,
            bytes: hexToBytesFlexible(s.shareHex, 32),
          }));
          const secret = reconstructXss(shares);
          const secretHex = bytesToPrefixedHex(secret);
          wipeBytes(secret);
          shares.forEach((s) => wipeBytes(s.bytes));

          let txHash: `0x${string}` = randomBytes32Hex();
          if (adapter && item.leg.lockId) {
            const res = await adapter.claim({
              contractAddress: deal.htlcContractAddress,
              chainId: deal.chainId,
              rpcUrl: deal.rpcUrl,
              lockId: item.leg.lockId,
              preimage: secretHex,
            });
            txHash = res.txHash;
          }
          latest = await api.ackRelease(deal.id, { leg: item.key, txHash });
        }
        setDeal(latest);
        return "¡Cobro completado! El dinero ya está en tu billetera.";
      },
      "No se pudo completar el cobro."
    );

  const handleRefund = () =>
    run(
      "refund",
      async () => {
        if (!deal || !user) return;
        const adapter = await walletForAction();
        for (const item of getMyFundingLegs(deal, user.address)) {
          if (!item.leg.lockId || item.leg.claimed || item.leg.refunded) continue;
          if (adapter) {
            await adapter.refund({
              contractAddress: deal.htlcContractAddress,
              chainId: deal.chainId,
              rpcUrl: deal.rpcUrl,
              lockId: item.leg.lockId,
            });
          }
          markLegRefunded(deal.id, item.key);
        }
        await refreshDeal();
        return "Recuperaste tu depósito. Ya está de vuelta en tu billetera.";
      },
      "Todavía no se puede recuperar el depósito o la billetera canceló la operación."
    );

  const handleDownloadBackup = (leg: DealLeg) => {
    if (!deal) return;
    try {
      triggerRecoveryBackupDownload(buildRecoveryBackup({ deal, leg }));
      setNotice(`Respaldo ${getRecoveryBackupFilename(deal.id)} descargado. Guárdalo en un lugar seguro.`);
    } catch (err) {
      setError(sanitizeHumanError(err, "Todavía no hay datos suficientes para el respaldo."));
    }
  };

  const handleCopyLink = async () => {
    try {
      await navigator.clipboard.writeText(window.location.href);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false);
    }
  };

  /** Solo simulador: completa lo que harían las otras personas para recorrer la interfaz. */
  const handleDemoAdvance = () =>
    run(
      "demo",
      async () => {
        if (!(api instanceof DemoCambalacheApiClient) || !deal) return;
        if (["AHB_READY", "SHARES_PENDING"].includes(deal.state)) {
          const missing: Array<"A" | "B"> = [];
          if (!deal.legA.sharesSubmitted) missing.push("A");
          if (!deal.legB.sharesSubmitted) missing.push("B");
          await prepareLegs(missing, null);
        } else if (deal.state === "FUNDING_PENDING") {
          let latest = deal;
          for (const key of ["A", "B"] as const) {
            const leg = key === "A" ? latest.legA : latest.legB;
            if (leg.funded || !leg.hashlock) continue;
            const { lockId, txHash } = await lockOnChain(null, latest, leg);
            latest = await api.registerHtlc(latest.id, { leg: key, lockId, txHash });
          }
          setDeal(latest);
        } else if (deal.state === "RELEASED" || deal.state === "APPROVED") {
          await api.runDestructionSequence(deal.id);
        }
      },
      "No se pudo avanzar la demostración."
    );

  if (loading) {
    return <p className="muted-small">Cargando el trato…</p>;
  }

  if (!deal) {
    return (
      <section className="card empty-state">
        <h1>No encontramos este trato</h1>
        <p className="muted">
          {error ?? "Revisa que entraste con una de las billeteras que participan en el trato."}
        </p>
        <Link to="/" className="btn btn-primary">
          Volver a Mis tratos
        </Link>
      </section>
    );
  }

  const me = user?.address ?? "";
  const role: DealRole = getMyRole(deal, me);
  const next = getNextStep(deal, me);
  const chip = getStatusChip(deal);
  const timeline = buildDealTimeline(deal);
  const fundingLegs = getMyFundingLegs(deal, me);
  const backupLeg = fundingLegs.find((l) => l.leg.funded && l.leg.lockId)?.leg ?? null;
  const myRefundLeg = fundingLegs.find((l) => l.leg.lockId)?.leg;
  const refundWait = myRefundLeg ? Math.max(0, myRefundLeg.timelockUnix - nowSec) : 0;
  const funded = deal.legA.funded || deal.legB.funded;
  const deadline = funded ? Math.max(0, deal.legA.timelockUnix - nowSec) : null;
  const isParty = role === "partyA" || role === "partyB";
  const canCancel =
    isParty && ["DRAFT", "ACCEPTED", "AHB_READY", "SHARES_PENDING"].includes(deal.state);
  const showNodes = deal.nodes.length > 0;

  const primaryAction = (() => {
    switch (next.kind) {
      case "accept":
        return (
          <button type="button" className="btn btn-primary btn-lg" disabled={busy !== null} onClick={() => void handleAccept()}>
            {busy === "accept" ? "Aceptando…" : "Aceptar el trato"}
          </button>
        );
      case "prepare":
        return (
          <button type="button" className="btn btn-primary btn-lg" disabled={busy !== null} onClick={() => void handlePrepare()}>
            {busy === "prepare" ? "Asegurando…" : "Asegurar el trato"}
          </button>
        );
      case "fund":
        return (
          <button type="button" className="btn btn-primary btn-lg" disabled={busy !== null} onClick={() => void handleFund()}>
            {busy === "fund" ? "Depositando…" : "Depositar ahora"}
          </button>
        );
      case "verify":
        return (
          <button type="button" className="btn btn-primary btn-lg" onClick={() => navigate(`/tratos/${deal.id}/verificar`)}>
            Revisar y decidir
          </button>
        );
      case "claim":
        return (
          <button type="button" className="btn btn-primary btn-lg" disabled={busy !== null} onClick={() => void handleClaim()}>
            {busy === "claim" ? "Cobrando…" : "Cobrar ahora"}
          </button>
        );
      case "refund":
        return (
          <>
            <button
              type="button"
              className="btn btn-primary btn-lg"
              disabled={busy !== null || refundWait > 0}
              onClick={() => void handleRefund()}
            >
              {busy === "refund" ? "Recuperando…" : "Recuperar mi depósito"}
            </button>
            {refundWait > 0 && (
              <span className="muted-small">Disponible en {formatCountdownSeconds(refundWait)}</span>
            )}
          </>
        );
      default:
        return null;
    }
  })();

  return (
    <div className="page-stack">
      <header className="room-header">
        <Link to="/" className="back-link">
          ← Mis tratos
        </Link>
        <div className="room-header-top">
          <span className="pill pill-neutral">{getDealKindLabel(deal.kind)}</span>
          <span className={`pill pill-${chip.tone}`}>{chip.label}</span>
          {role !== "none" && <span className="pill pill-dark">Tú: {getRoleLabel(deal, role)}</span>}
        </div>
        <h1>{deal.title}</h1>
      </header>

      <ol className="stepper" data-testid="deal-timeline" aria-label="Progreso del trato">
        {timeline.map((step, index) => (
          <li
            key={step.id}
            className={`step-${step.status}`}
            aria-current={step.status === "current" ? "step" : undefined}
            title={step.description}
          >
            {PROGRESS_STEPS[index]}
          </li>
        ))}
      </ol>

      <NfcTapBanner walletState={walletState} onCancel={cancelWalletAction} />

      {error && (
        <div className="alert alert-error" role="alert">
          <p>{error}</p>
        </div>
      )}
      {notice && (
        <div className="alert alert-success" role="status">
          <p>{notice}</p>
        </div>
      )}

      <div className="room-grid">
        <div className="room-main">
          <section
            className={`card next-card ${next.isMyTurn ? "next-card-mine" : ""}`}
            data-testid="deal-action-panel"
            aria-live="polite"
          >
            <span className="eyebrow">{next.isMyTurn ? "Te toca" : "Siguiente paso"}</span>
            <p className="next-card-title">
              {!next.isMyTurn && next.kind === "wait" && <span className="waiting-dot" aria-hidden="true" />}
              {next.title}
            </p>
            <p className="muted">{next.detail}</p>
            {(primaryAction || canCancel || (demoMode && !next.isMyTurn)) && (
              <div className="button-row">
                {primaryAction}
                {demoMode && ["AHB_READY", "SHARES_PENDING", "FUNDING_PENDING", "RELEASED", "APPROVED"].includes(deal.state) && (
                  <button type="button" className="btn btn-secondary" disabled={busy !== null} onClick={() => void handleDemoAdvance()}>
                    Simular a la otra parte
                  </button>
                )}
                {canCancel && (
                  <button type="button" className="btn btn-ghost" disabled={busy !== null} onClick={() => void handleCancel()}>
                    Cancelar trato
                  </button>
                )}
              </div>
            )}
            {deal.state === "DRAFT" && role === "partyA" && (
              <div className="share-box">
                <input className="text-input" readOnly value={window.location.href} aria-label="Enlace del trato" />
                <button type="button" className="btn btn-secondary" onClick={() => void handleCopyLink()}>
                  {copied ? "¡Copiado!" : "Copiar enlace"}
                </button>
              </div>
            )}
            {backupLeg && !["DESTROYED", "ABORTED"].includes(deal.state) && (
              <p className="muted-small">
                Por seguridad,{" "}
                <button type="button" className="btn-link" onClick={() => handleDownloadBackup(backupLeg)}>
                  descarga tu respaldo
                </button>
                : te permite recuperar tu depósito aunque Cambalache desaparezca.
              </p>
            )}
          </section>

          <section className="card">
            <h2>Lo acordado</h2>
            <p className="muted" style={{ marginTop: "0.35rem" }}>
              {deal.description}
            </p>
            <p className="field-label" style={{ marginTop: "1rem" }}>
              El Verificador aprueba si:
            </p>
            <blockquote className="condition-box">{deal.verificationCondition}</blockquote>
          </section>

          {showNodes && (
            <EphemeralNodesPanel nodes={deal.nodes} dealState={deal.state} destroyedAt={deal.destroyedAt} />
          )}
        </div>

        <aside className="room-side">
          <section className="card">
            <h3>Personas</h3>
            <ul className="people-list" style={{ marginTop: "0.75rem" }}>
              <Person name={deal.partyAAlias} address={deal.partyA} role={getRoleLabel(deal, "partyA")} isMe={role === "partyA"} />
              <Person name={deal.partyBAlias} address={deal.partyB} role={getRoleLabel(deal, "partyB")} isMe={role === "partyB"} />
              {deal.verifier && (
                <Person name={deal.verifierAlias} address={deal.verifier} role="Verificador" isMe={role === "verifier"} />
              )}
            </ul>
          </section>

          <section className="card">
            <h3>Dinero protegido</h3>
            <ul className="money-list" style={{ marginTop: "0.75rem" }}>
              {(["A", "B"] as const).map((key) => {
                const leg = key === "A" ? deal.legA : deal.legB;
                return (
                  <li key={key} className="money-item">
                    <span>
                      {describeLeg(deal, key)}
                      <br />
                      <span className="muted-small">{describeLegOutcome(deal, key)}</span>
                    </span>
                    <span style={{ textAlign: "right" }}>
                      <span className="money-amount">{legAmountLabel(leg)}</span>
                      <br />
                      <span className={`pill ${leg.claimed ? "pill-success" : leg.refunded ? "pill-muted" : leg.funded ? "pill-info" : "pill-muted"}`}>
                        {leg.claimed ? "Entregado" : leg.refunded ? "Devuelto" : leg.funded ? "Protegido" : "Pendiente"}
                      </span>
                    </span>
                  </li>
                );
              })}
            </ul>
            <dl className="kv" style={{ marginTop: "1rem" }}>
              <dt>Plazo</dt>
              <dd>
                {deadline !== null
                  ? deadline > 0
                    ? `Quedan ${formatCountdownSeconds(deadline)}`
                    : "Vencido: cada quien puede recuperar lo suyo"
                  : `${durationText(deal.timelockDurationSecs)} desde los depósitos`}
              </dd>
              <dt>Red</dt>
              <dd>{config?.chainName ?? `Red ${deal.chainId}`}</dd>
            </dl>
          </section>
        </aside>
      </div>

      {/* Acordeón cerrado por defecto para revisores técnicos (UI-LANG-002, CAMB-PRIN-008) */}
      <TechnicalDetailsAccordion deal={deal} explorerUrl={config?.explorerUrl} />
    </div>
  );
}
