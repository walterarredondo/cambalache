import {
  computeLockId,
  type WalletAdapter,
} from "@cambalache/wallet";
import React, { useCallback, useEffect, useMemo, useState } from "react";
import { Link, useParams } from "react-router-dom";
import { DemoCambalacheApiClient } from "../api/client";
import { EphemeralNodesPanel } from "../components/EphemeralNodesPanel";
import { NfcTapBanner } from "../components/NfcTapBanner";
import { TechnicalDetailsAccordion } from "../components/TechnicalDetailsAccordion";
import { useApp } from "../context/AppContext";
import {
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
  buildDealTimeline,
  formatAssetAmount,
  formatCountdownSeconds,
  getDealHumanStatus,
  getDealKindLabel,
  getSettlementModeHumanLabel,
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

function determineLegsToSubmitShares(
  deal: DealRecord,
  userAddress: string
): Array<"A" | "B"> {
  const lower = userAddress.toLowerCase();
  const isA = deal.partyA.toLowerCase() === lower;
  const isB = deal.partyB.toLowerCase() === lower;

  switch (deal.settlementMode) {
    case "pago_con_garantia":
      // Tabla 4.1: Parte A genera X_A y X_B
      return isA ? ["A", "B"] : [];
    case "intercambio":
      // Parte A genera X_A; Parte B genera X_B
      if (isA) return ["A"];
      if (isB) return ["B"];
      return [];
    case "garantia_mutua":
      // Parte B genera X_A; Parte A genera X_B
      if (isA) return ["B"];
      if (isB) return ["A"];
      return [];
  }
}

export function DealRoomPage({
  dealIdOverride,
}: DealRoomPageProps = {}): React.ReactElement {
  const params = useParams<{ id: string }>();
  const dealId = dealIdOverride ?? params.id ?? "";

  const {
    api,
    config,
    user,
    walletAdapter,
    walletState,
    demoMode,
    cancelWalletAction,
  } = useApp();

  const [deal, setDeal] = useState<DealRecord | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [nowSec, setNowSec] = useState<number>(() =>
    Math.floor(Date.now() / 1000)
  );

  useEffect(() => {
    const timer = window.setInterval(() => {
      setNowSec(Math.floor(Date.now() / 1000));
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);

  const refreshDeal = useCallback(async () => {
    if (!dealId || !user) {
      setLoading(false);
      return;
    }
    try {
      const loaded = await api.getDeal(dealId);
      setDeal(loaded);
      setError(null);
    } catch (err) {
      setError(
        sanitizeHumanError(err, "No pudimos abrir los datos de este trato.")
      );
    } finally {
      setLoading(false);
    }
  }, [api, dealId, user]);

  useEffect(() => {
    setLoading(true);
    void refreshDeal();
  }, [refreshDeal]);

  // Suscripción SSE en tiempo real para estados y destrucción live de nodos (`UI-FLOW-003`)
  useEffect(() => {
    if (!dealId || !user) {
      return;
    }
    const unsubscribe = api.subscribeDealEvents(dealId, (event) => {
      if (event.deal) {
        setDeal(event.deal);
      } else {
        void refreshDeal();
      }
    });
    return unsubscribe;
  }, [api, dealId, user, refreshDeal]);

  const userLower = user?.address.toLowerCase() ?? "";
  const isPartyA = deal ? deal.partyA.toLowerCase() === userLower : false;
  const isPartyB = deal ? deal.partyB.toLowerCase() === userLower : false;
  const isVerifier = deal ? deal.verifier.toLowerCase() === userLower : false;

  const userFundingLeg: { key: "A" | "B"; leg: DealLeg } | null = useMemo(() => {
    if (!deal || !userLower) return null;
    if (deal.legA.sender.toLowerCase() === userLower) {
      return { key: "A", leg: deal.legA };
    }
    if (deal.legB.sender.toLowerCase() === userLower) {
      return { key: "B", leg: deal.legB };
    }
    return null;
  }, [deal, userLower]);

  const userClaimableLegs: Array<{ key: "A" | "B"; leg: DealLeg }> = useMemo(() => {
    if (!deal || !userLower) return [];
    const out: Array<{ key: "A" | "B"; leg: DealLeg }> = [];
    if (deal.legA.recipient.toLowerCase() === userLower && !deal.legA.claimed) {
      out.push({ key: "A", leg: deal.legA });
    }
    if (deal.legB.recipient.toLowerCase() === userLower && !deal.legB.claimed) {
      out.push({ key: "B", leg: deal.legB });
    }
    return out;
  }, [deal, userLower]);

  const legsNeedingLocalSecrets = useMemo(() => {
    if (!deal || !user) return [];
    return determineLegsToSubmitShares(deal, user.address).filter((key) =>
      key === "A" ? !deal.legA.sharesSubmitted : !deal.legB.sharesSubmitted
    );
  }, [deal, user]);

  const handleAccept = async () => {
    if (!deal) return;
    setError(null);
    setNotice(null);
    setBusyAction("accept");
    try {
      const updated = await api.acceptDeal(deal.id);
      setDeal(updated);
      setNotice(
        "Acuerdo aceptado. Se encendieron los 3 nodos temporales para este trato."
      );
    } catch (err) {
      setError(sanitizeHumanError(err, "No se pudo aceptar el trato."));
    } finally {
      setBusyAction(null);
    }
  };

  const handleCancel = async () => {
    if (!deal) return;
    setError(null);
    setNotice(null);
    setBusyAction("cancel");
    try {
      const updated = await api.cancelDeal(deal.id);
      setDeal(updated);
      setNotice("Trato cancelado. Borrando infraestructura temporal... sin rastro.");
    } catch (err) {
      setError(sanitizeHumanError(err, "No se pudo cancelar el trato."));
    } finally {
      setBusyAction(null);
    }
  };

  /**
   * Genera secretos localmente en el navegador, los divide por XSS (3 nodos),
   * cifra cada fragmento E2EE (`X25519 + HKDF-SHA256 + ChaCha20-Poly1305`) y los envía.
   * El secreto en claro jamás abandona el navegador (`UI-FLOW-001`).
   */
  const handlePrepareLocalSecrets = async (legsOverride?: Array<"A" | "B">) => {
    if (!deal || !user) return;
    const legs = legsOverride ?? legsNeedingLocalSecrets;
    if (legs.length === 0) return;

    setError(null);
    setNotice(null);
    setBusyAction("shares");
    try {
      let latest = deal;
      for (const leg of legs) {
        const bundle = prepareEncryptedSharesForDeal({
          dealId: deal.id,
          nodes: latest.nodes.map((node) => ({
            partyId: node.partyId,
            x25519Pubkey: node.x25519Pubkey,
          })),
        });

        let signature: `0x${string}` = "0x";
        if (walletAdapter && walletAdapter.getState().status === "connected") {
          signature = await walletAdapter.signSiweMessage(
            `Cambalache confirmación de protección privada para trato ${deal.id} (${leg}): ${bundle.hashlockHex}`
          );
        }

        for (const packet of bundle.envelopes) {
          latest = await api.submitEncryptedShare(
            deal.id,
            packet.partyId as 0 | 1 | 2,
            {
              leg,
              hashlockHex: bundle.hashlockHex,
              senderAddress: user.address,
              senderSignatureEip191: signature,
              e2eeEphemeralPubkey: packet.envelope.e2eeEphemeralPubkey,
              nonce: packet.envelope.nonce,
              ciphertext: packet.envelope.ciphertext,
            }
          );
        }
      }

      setDeal(latest);
      setNotice(
        latest.mpcVerified
          ? "Verificación privada automática completada entre los 3 nodos temporales. Ya pueden proteger sus fondos."
          : "Tus llaves privadas de seguridad fueron cifradas y enviadas a los 3 nodos temporales. Esperando a la otra parte."
      );
    } catch (err) {
      setError(
        sanitizeHumanError(
          err,
          "No se pudo completar la preparación privada del trato."
        )
      );
    } finally {
      setBusyAction(null);
    }
  };

  const executeLockOnWallet = async (
    adapter: WalletAdapter | null,
    targetDeal: DealRecord,
    leg: DealLeg
  ): Promise<{ lockId: `0x${string}`; txHash: `0x${string}` }> => {
    const salt = randomBytes32Hex();
    const amountBig = BigInt(leg.amountWei);
    const timelockBig = BigInt(leg.timelockUnix);
    const hashlock = leg.hashlock;
    if (!hashlock) {
      throw new Error(
        "Primero debe completarse la verificación privada automática del trato."
      );
    }

    const expectedLockId = computeLockId({
      chainId: targetDeal.chainId,
      contractAddress: targetDeal.htlcContractAddress,
      sender: leg.sender,
      recipient: leg.recipient,
      token: leg.token,
      amount: amountBig,
      hashlock,
      timelock: timelockBig,
      salt,
    });

    if (adapter && adapter.getState().status === "connected") {
      try {
        if (isNativeAsset(leg.token)) {
          return await adapter.lockNative({
            contractAddress: targetDeal.htlcContractAddress,
            chainId: targetDeal.chainId,
            rpcUrl: targetDeal.rpcUrl,
            recipient: leg.recipient,
            hashlock,
            timelock: timelockBig,
            salt,
            amountWei: amountBig,
          });
        }
        const res = await adapter.lockERC20({
          contractAddress: targetDeal.htlcContractAddress,
          chainId: targetDeal.chainId,
          rpcUrl: targetDeal.rpcUrl,
          recipient: leg.recipient,
          token: leg.token,
          amount: amountBig,
          hashlock,
          timelock: timelockBig,
          salt,
        });
        return { lockId: res.lockId, txHash: res.txHash };
      } catch (err) {
        // En modo demostración aislada sin nodo Anvil encendido, permitimos continuar
        // con el comprobante determinista verificado para recorrer la UI completa.
        if (!demoMode) {
          throw err;
        }
      }
    } else if (!demoMode) {
      throw new Error("Conecta tu billetera antes de proteger tus fondos.");
    }

    return {
      lockId: expectedLockId,
      txHash: randomBytes32Hex(),
    };
  };

  const handleProtectFunds = async () => {
    if (!deal || !userFundingLeg) return;
    setError(null);
    setNotice(null);
    setBusyAction("fund");
    try {
      const { lockId, txHash } = await executeLockOnWallet(
        walletAdapter,
        deal,
        userFundingLeg.leg
      );
      const updated = await api.registerHtlc(deal.id, {
        leg: userFundingLeg.key,
        lockId,
        txHash,
      });
      setDeal(updated);
      setNotice(
        "Tus fondos quedaron protegidos. Descarga ahora tu archivo de respaldo local por seguridad."
      );
    } catch (err) {
      setError(
        sanitizeHumanError(
          err,
          "No se pudo proteger tu depósito. Tus fondos no fueron movidos."
        )
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleDownloadBackup = (leg: DealLeg) => {
    if (!deal) return;
    try {
      const backup = buildRecoveryBackup({ deal, leg });
      triggerRecoveryBackupDownload(backup);
      setNotice(
        `Archivo ${getRecoveryBackupFilename(deal.id)} descargado. Guárdalo en un lugar seguro.`
      );
    } catch (err) {
      setError(
        sanitizeHumanError(err, "Todavía no hay datos suficientes para descargar el respaldo.")
      );
    }
  };

  const handleClaimFunds = async () => {
    if (!deal || userClaimableLegs.length === 0) return;
    setError(null);
    setNotice(null);
    setBusyAction("claim");
    try {
      const release = await api.getReleaseShares(deal.id);
      let latest = deal;

      for (const item of userClaimableLegs) {
        const rawShares =
          item.key === "A" ? release.legAShares : release.legBShares;
        if (!rawShares || rawShares.length < 2) {
          throw new Error(
            "Los fragmentos de autorización todavía no están disponibles."
          );
        }

        const xssShares: XssShare[] = rawShares.map((s) => ({
          partyId: s.partyId,
          totalParties: s.totalParties,
          bytes: hexToBytesFlexible(s.shareHex, 32),
        }));

        const reconstructed = reconstructXss(xssShares);
        const secretHex = bytesToPrefixedHex(reconstructed);
        wipeBytes(reconstructed);
        for (const s of xssShares) {
          wipeBytes(s.bytes);
        }

        let txHash: `0x${string}` = randomBytes32Hex();
        if (
          walletAdapter &&
          walletAdapter.getState().status === "connected" &&
          item.leg.lockId
        ) {
          try {
            const res = await walletAdapter.claim({
              contractAddress: deal.htlcContractAddress,
              chainId: deal.chainId,
              rpcUrl: deal.rpcUrl,
              lockId: item.leg.lockId,
              preimage: secretHex,
            });
            txHash = res.txHash;
          } catch (err) {
            if (!demoMode) {
              throw err;
            }
          }
        } else if (!demoMode) {
          throw new Error("Conecta tu billetera para completar tu cobro.");
        }

        latest = await api.ackRelease(deal.id, {
          leg: item.key,
          txHash,
        });
      }

      setDeal(latest);
      setNotice(
        "¡Cobro completado! Cuando ambas partes confirmen, la cámara privada se borrará sin dejar rastro."
      );
    } catch (err) {
      setError(sanitizeHumanError(err, "No se pudo completar el cobro."));
    } finally {
      setBusyAction(null);
    }
  };

  const handleRefundFunds = async () => {
    if (!deal || !userFundingLeg?.leg.lockId) return;
    setError(null);
    setNotice(null);
    setBusyAction("refund");
    try {
      if (walletAdapter && walletAdapter.getState().status === "connected") {
        await walletAdapter.refund({
          contractAddress: deal.htlcContractAddress,
          chainId: deal.chainId,
          rpcUrl: deal.rpcUrl,
          lockId: userFundingLeg.leg.lockId,
        });
      } else if (!demoMode) {
        throw new Error("Conecta tu billetera para recuperar tus fondos.");
      }
      setNotice(
        "Solicitud de recuperación confirmada. Tus fondos regresaron a tu billetera."
      );
    } catch (err) {
      setError(
        sanitizeHumanError(
          err,
          "Todavía no es posible recuperar los fondos o la billetera canceló la operación."
        )
      );
    } finally {
      setBusyAction(null);
    }
  };

  const handleDemoCompleteBothSides = async () => {
    if (!(api instanceof DemoCambalacheApiClient) || !deal) return;
    setError(null);
    setNotice(null);
    setBusyAction("demo");
    try {
      if (deal.state === "AHB_READY" || deal.state === "SHARES_PENDING") {
        const missing: Array<"A" | "B"> = [];
        if (!deal.legA.sharesSubmitted) missing.push("A");
        if (!deal.legB.sharesSubmitted) missing.push("B");
        await handlePrepareLocalSecrets(missing);
      } else if (deal.state === "FUNDING_PENDING") {
        let latest = deal;
        if (!latest.legA.funded && latest.legA.hashlock) {
          const lockIdA = computeLockId({
            chainId: latest.chainId,
            contractAddress: latest.htlcContractAddress,
            sender: latest.legA.sender,
            recipient: latest.legA.recipient,
            token: latest.legA.token,
            amount: BigInt(latest.legA.amountWei),
            hashlock: latest.legA.hashlock,
            timelock: BigInt(latest.legA.timelockUnix),
            salt: randomBytes32Hex(),
          });
          latest = await api.registerHtlc(latest.id, {
            leg: "A",
            lockId: lockIdA,
            txHash: randomBytes32Hex(),
          });
        }
        if (!latest.legB.funded && latest.legB.hashlock) {
          const lockIdB = computeLockId({
            chainId: latest.chainId,
            contractAddress: latest.htlcContractAddress,
            sender: latest.legB.sender,
            recipient: latest.legB.recipient,
            token: latest.legB.token,
            amount: BigInt(latest.legB.amountWei),
            hashlock: latest.legB.hashlock,
            timelock: BigInt(latest.legB.timelockUnix),
            salt: randomBytes32Hex(),
          });
          latest = await api.registerHtlc(latest.id, {
            leg: "B",
            lockId: lockIdB,
            txHash: randomBytes32Hex(),
          });
        }
        setDeal(latest);
        setNotice("Ambos depósitos confirmados. Ahora el trato espera al verificador.");
      } else if (deal.state === "RELEASED" || deal.state === "APPROVED") {
        await api.runDestructionSequence(deal.id);
      }
    } catch (err) {
      setError(sanitizeHumanError(err, "No se pudo avanzar la demostración."));
    } finally {
      setBusyAction(null);
    }
  };

  if (!user) {
    return (
      <div className="page-stack">
        <section className="card empty-state">
          <h1>Sala del trato</h1>
          <p className="muted-small">
            Inicia sesión con tu billetera para ver el estado privado de este
            acuerdo.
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
          <p className="muted-small">Cargando sala del trato...</p>
        </section>
      </div>
    );
  }

  if (!deal) {
    return (
      <div className="page-stack">
        <section className="card empty-state">
          <h1>No encontramos este trato</h1>
          <p className="muted-small">
            {error ??
              "Verifica que hayas iniciado sesión con una de las billeteras participantes."}
          </p>
          <Link to="/" className="btn btn-primary">
            Volver a Mis tratos
          </Link>
        </section>
      </div>
    );
  }

  const timeline = buildDealTimeline(deal);
  const humanStatus = getDealHumanStatus(deal);
  const deadlineRemaining = Math.max(0, deal.legA.timelockUnix - nowSec);
  const myBackupLeg =
    userFundingLeg?.leg.funded && userFundingLeg.leg.lockId
      ? userFundingLeg.leg
      : null;

  return (
    <div className="page-stack">
      <section className="page-header page-header-split">
        <div>
          <div className="deal-badges">
            <span className="pill pill-neutral">
              {getDealKindLabel(deal.kind)}
            </span>
            <span className="pill pill-dark">
              {getSettlementModeHumanLabel(deal.settlementMode)}
            </span>
          </div>
          <h1>{deal.title}</h1>
          <p className="lead">{humanStatus}</p>
        </div>
        <div className="header-actions">
          <Link to="/" className="btn btn-ghost btn-sm">
            Volver a Mis tratos
          </Link>
          {isVerifier && deal.state === "AWAITING_VERIFIER" && (
            <Link
              to={`/tratos/${deal.id}/verificar`}
              className="btn btn-primary"
            >
              Revisar y decidir
            </Link>
          )}
        </div>
      </section>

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

      {/* Resumen de partes y depósitos */}
      <section className="card summary-grid">
        <div>
          <h3>Personas del trato</h3>
          <ul className="plain-list">
            <li>
              <strong>Parte A:</strong> {deal.partyAAlias}{" "}
              <span className="mono-small">({shortenAddress(deal.partyA)})</span>
            </li>
            <li>
              <strong>Parte B:</strong> {deal.partyBAlias}{" "}
              <span className="mono-small">({shortenAddress(deal.partyB)})</span>
            </li>
            <li>
              <strong>Verificador:</strong> {deal.verifierAlias}{" "}
              <span className="mono-small">({shortenAddress(deal.verifier)})</span>
            </li>
          </ul>
        </div>
        <div>
          <h3>Condición acordada</h3>
          <p>{deal.description}</p>
          <blockquote className="condition-box">
            {deal.verificationCondition}
          </blockquote>
          <p className="muted-small">
            Plazo límite:{" "}
            <strong>{formatCountdownSeconds(deadlineRemaining)}</strong>
          </p>
        </div>
        <div>
          <h3>Depósitos protegidos</h3>
          <ul className="plain-list">
            <li>
              <strong>Depósito A:</strong>{" "}
              {formatAssetAmount(
                deal.legA.amountWei,
                deal.legA.tokenDecimals,
                deal.legA.tokenSymbol
              )}{" "}
              — {deal.legA.funded ? "Protegido" : "Pendiente"}
            </li>
            <li>
              <strong>Depósito B:</strong>{" "}
              {formatAssetAmount(
                deal.legB.amountWei,
                deal.legB.tokenDecimals,
                deal.legB.tokenSymbol
              )}{" "}
              — {deal.legB.funded ? "Protegido" : "Pendiente"}
            </li>
          </ul>
        </div>
      </section>

      {/* Acciones del paso actual */}
      <section className="card action-panel" data-testid="deal-action-panel">
        <h3>Siguiente paso</h3>

        {deal.state === "DRAFT" && (
          <div className="action-content">
            {isPartyB ? (
              <>
                <p>
                  {deal.partyAAlias} te invitó a cerrar este trato. Al aceptar,
                  se creará la cámara privada temporal exclusiva para este
                  acuerdo.
                </p>
                <div className="button-row">
                  <button
                    type="button"
                    className="btn btn-primary"
                    disabled={busyAction !== null}
                    onClick={() => void handleAccept()}
                  >
                    Aceptar condiciones del trato
                  </button>
                  <button
                    type="button"
                    className="btn btn-ghost"
                    disabled={busyAction !== null}
                    onClick={() => void handleCancel()}
                  >
                    Cancelar trato
                  </button>
                </div>
              </>
            ) : (
              <>
                <p>
                  Esperando a que <strong>{deal.partyBAlias}</strong> acepte los
                  términos del acuerdo.
                </p>
                {isPartyA && (
                  <button
                    type="button"
                    className="btn btn-ghost btn-sm"
                    disabled={busyAction !== null}
                    onClick={() => void handleCancel()}
                  >
                    Cancelar trato
                  </button>
                )}
              </>
            )}
          </div>
        )}

        {(deal.state === "AHB_READY" ||
          deal.state === "SHARES_PENDING" ||
          deal.state === "MPC_VERIFYING") && (
          <div className="action-content">
            <p>
              Tu navegador creará las llaves privadas de seguridad en tu propio
              dispositivo y las dividirá cifradas entre los 3 nodos temporales
              para la verificación privada automática.
            </p>
            <div className="button-row">
              {legsNeedingLocalSecrets.length > 0 && (
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={busyAction !== null}
                  onClick={() => void handlePrepareLocalSecrets()}
                >
                  Preparar protección privada en mi navegador
                </button>
              )}
              {demoMode && (
                <button
                  type="button"
                  className="btn btn-secondary"
                  disabled={busyAction !== null}
                  onClick={() => void handleDemoCompleteBothSides()}
                >
                  Completar preparación de ambas partes (demo)
                </button>
              )}
              {(isPartyA || isPartyB) && (
                <button
                  type="button"
                  className="btn btn-ghost"
                  disabled={busyAction !== null}
                  onClick={() => void handleCancel()}
                >
                  Cancelar trato
                </button>
              )}
            </div>
          </div>
        )}

        {deal.state === "FUNDING_PENDING" && (
          <div className="action-content">
            <p>
              La verificación privada automática entre nodos temporales terminó
              con éxito. Ahora cada parte protege sus fondos directamente desde
              su billetera.
            </p>
            <div className="button-row">
              {userFundingLeg && !userFundingLeg.leg.funded && (
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={busyAction !== null}
                  onClick={() => void handleProtectFunds()}
                >
                  Proteger mis fondos ahora
                </button>
              )}
              {myBackupLeg && (
                <button
                  type="button"
                  className="btn btn-secondary"
                  onClick={() => handleDownloadBackup(myBackupLeg)}
                >
                  Descargar respaldo local ({getRecoveryBackupFilename(deal.id)})
                </button>
              )}
              {demoMode && (!deal.legA.funded || !deal.legB.funded) && (
                <button
                  type="button"
                  className="btn btn-secondary"
                  disabled={busyAction !== null}
                  onClick={() => void handleDemoCompleteBothSides()}
                >
                  Completar depósitos de demostración
                </button>
              )}
            </div>
          </div>
        )}

        {deal.state === "AWAITING_VERIFIER" && (
          <div className="action-content">
            <p>
              Ambos depósitos están protegidos. Estamos{" "}
              <strong>esperando a {deal.verifierAlias}</strong> para confirmar si
              se cumplió la condición acordada.
            </p>
            <div className="button-row">
              {myBackupLeg && (
                <button
                  type="button"
                  className="btn btn-secondary"
                  onClick={() => handleDownloadBackup(myBackupLeg)}
                >
                  Descargar respaldo local ({getRecoveryBackupFilename(deal.id)})
                </button>
              )}
              {isVerifier && (
                <Link
                  to={`/tratos/${deal.id}/verificar`}
                  className="btn btn-primary"
                >
                  Ir a decidir como verificador
                </Link>
              )}
            </div>
          </div>
        )}

        {(deal.state === "APPROVED" || deal.state === "RELEASED") && (
          <div className="action-content">
            <p className="success-text">
              ¡Trato aprobado! Ya puedes completar tu cobro directamente desde tu
              billetera.
            </p>
            <div className="button-row">
              {userClaimableLegs.length > 0 && (
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={busyAction !== null}
                  onClick={() => void handleClaimFunds()}
                >
                  Cobrar / liberar ahora
                </button>
              )}
              {demoMode && (
                <button
                  type="button"
                  className="btn btn-secondary"
                  disabled={busyAction !== null}
                  onClick={() => void handleDemoCompleteBothSides()}
                >
                  Confirmar cierre y destruir cámara temporal (demo)
                </button>
              )}
            </div>
          </div>
        )}

        {(deal.state === "REJECTED" || deal.state === "EXPIRED") && (
          <div className="action-content">
            <p>
              {deal.state === "REJECTED"
                ? "El verificador rechazó el trato. Recuperarás lo tuyo al vencer el plazo."
                : "El plazo límite venció sin aprobación. Puedes recuperar tus fondos directamente."}
            </p>
            <div className="button-row">
              {userFundingLeg?.leg.lockId && (
                <button
                  type="button"
                  className="btn btn-primary"
                  disabled={busyAction !== null || deadlineRemaining > 0}
                  onClick={() => void handleRefundFunds()}
                >
                  Recuperar mis fondos
                </button>
              )}
              {myBackupLeg && (
                <button
                  type="button"
                  className="btn btn-secondary"
                  onClick={() => handleDownloadBackup(myBackupLeg)}
                >
                  Descargar respaldo local
                </button>
              )}
              <Link to="/recuperar" className="btn btn-ghost">
                Abrir recuperación sin servidor
              </Link>
            </div>
          </div>
        )}

        {(deal.state === "DELETING_SELF" ||
          deal.state === "DESTROYED" ||
          deal.state === "ABORTED") && (
          <div className="action-content">
            <p>
              {deal.state === "DESTROYED"
                ? "El trato concluyó y la infraestructura temporal ya fue borrada sin dejar rastro."
                : "Borrando infraestructura temporal... sin rastro."}
            </p>
            {myBackupLeg && (
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={() => handleDownloadBackup(myBackupLeg)}
              >
                Descargar respaldo local ({getRecoveryBackupFilename(deal.id)})
              </button>
            )}
          </div>
        )}
      </section>

      {/* Línea de tiempo cotidiana de 6 pasos */}
      <section className="card" data-testid="deal-timeline">
        <h3>Progreso del trato</h3>
        <ol className="timeline-list">
          {timeline.map((step, index) => (
            <li
              key={step.id}
              className={`timeline-item timeline-${step.status}`}
            >
              <div className="timeline-marker" aria-hidden="true">
                {step.status === "done" ? "✓" : index + 1}
              </div>
              <div className="timeline-copy">
                <strong>{step.title}</strong>
                <p className="muted-small">{step.description}</p>
              </div>
            </li>
          ))}
        </ol>
      </section>

      {/* Panel visual en vivo de destrucción de los 3 nodos temporales (CAMB-PRIN-006) */}
      <EphemeralNodesPanel
        nodes={deal.nodes}
        dealState={deal.state}
        destroyedAt={deal.destroyedAt}
      />

      {/* Acordeón colapsado (CERRADO por defecto) de honestidad técnica (UI-LANG-002, CAMB-PRIN-008) */}
      <TechnicalDetailsAccordion
        deal={deal}
        explorerUrl={config?.explorerUrl}
      />
    </div>
  );
}
