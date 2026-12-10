import React, { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { isAddress, parseUnits, zeroAddress } from "viem";
import { DEMO_DEV_ADDRESSES } from "../api/client";
import { useApp } from "../context/AppContext";
import {
  HUMAN_DURATION_PRESETS,
  getDealKindLabel,
  getLegRoleLabels,
  getSettlementModeHumanLabel,
  mapDealKindToDefaultMode,
  sanitizeHumanError,
} from "../lib/human-copy";
import type { DealKind, SettlementMode } from "../types/cambalache";

const EXAMPLES_BY_KIND: Record<
  DealKind,
  { title: string; description: string; condition: string }
> = {
  bien: {
    title: "Automóvil sedán revisado por Taller Mecánico Central",
    description:
      "Compra de automóvil sedán con historial de mantenimiento, dos juegos de llaves y factura original.",
    condition:
      "El taller mecánico aprobó la inspección completa y se entregaron llaves y documentación en regla.",
  },
  servicio: {
    title: "Diseño e instalación de sitio web",
    description:
      "Diseño visual adaptable a móvil, publicación en dominio propio y formulario de contacto probado.",
    condition:
      "El sitio web está publicado en línea, carga correctamente en móvil y el formulario envía mensajes.",
  },
  activo_por_activo: {
    title: "Intercambio directo entre activos digitales",
    description:
      "Intercambio simultáneo acordado en privado entre ambas partes con confirmación de entrega.",
    condition:
      "Ambas partes confirmaron el tipo de cambio y las condiciones pactadas fuera de cadena.",
  },
};

export function NewDealPage(): React.ReactElement {
  const { api, config, user } = useApp();
  const navigate = useNavigate();

  const [step, setStep] = useState<1 | 2 | 3>(1);
  const [kind, setKind] = useState<DealKind>("bien");
  const [settlementMode, setSettlementMode] = useState<SettlementMode>(
    mapDealKindToDefaultMode("bien")
  );
  const [title, setTitle] = useState<string>("");
  const [description, setDescription] = useState<string>("");
  const [verificationCondition, setVerificationCondition] =
    useState<string>("");

  const [partyBAddress, setPartyBAddress] = useState<string>(
    config?.devWalletsEnabled ? DEMO_DEV_ADDRESSES.beto : ""
  );
  const [verifierAddress, setVerifierAddress] = useState<string>(
    config?.devWalletsEnabled ? DEMO_DEV_ADDRESSES.carlos : ""
  );
  const [tokenA, setTokenA] = useState<`0x${string}`>(zeroAddress);
  const [amountA, setAmountA] = useState<string>("0.5");
  const [tokenB, setTokenB] = useState<`0x${string}`>(zeroAddress);
  const [amountB, setAmountB] = useState<string>("0.1");
  const [durationSecs, setDurationSecs] = useState<number>(
    HUMAN_DURATION_PRESETS[0]!.seconds
  );

  const [submitting, setSubmitting] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const tokens = config?.supportedTokens ?? [
    {
      symbol: "ETH",
      name: "Ether",
      address: zeroAddress,
      decimals: 18,
      isNative: true,
    },
  ];

  const handleSelectKind = (nextKind: DealKind) => {
    setKind(nextKind);
    setSettlementMode(mapDealKindToDefaultMode(nextKind));
  };

  const applyExample = () => {
    const sample = EXAMPLES_BY_KIND[kind];
    setTitle(sample.title);
    setDescription(sample.description);
    setVerificationCondition(sample.condition);
  };

  const validateStep2 = (): boolean => {
    if (title.trim().length < 4) {
      setError("Escribe un título claro para identificar tu trato.");
      return false;
    }
    if (verificationCondition.trim().length < 8) {
      setError(
        "Describe una condición clara de sí o no para que el verificador pueda decidir sin dudas."
      );
      return false;
    }
    setError(null);
    return true;
  };

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    setError(null);

    if (!user) {
      setError("Primero inicia sesión con tu billetera.");
      return;
    }

    if (!isAddress(partyBAddress.trim())) {
      setError("La dirección de la contraparte no tiene un formato válido.");
      return;
    }
    if (!isAddress(verifierAddress.trim())) {
      setError("La dirección de quien verifica no tiene un formato válido.");
      return;
    }

    const aLower = user.address.toLowerCase();
    const bLower = partyBAddress.trim().toLowerCase();
    const vLower = verifierAddress.trim().toLowerCase();

    if (aLower === bLower || aLower === vLower || bLower === vLower) {
      setError(
        "Tu cuenta, la contraparte y quien verifica deben ser tres billeteras distintas."
      );
      return;
    }

    const tokenAInfo =
      tokens.find((t) => t.address.toLowerCase() === tokenA.toLowerCase()) ??
      tokens[0]!;
    const tokenBInfo =
      tokens.find((t) => t.address.toLowerCase() === tokenB.toLowerCase()) ??
      tokens[0]!;

    let amountAWei: bigint;
    let amountBWei: bigint;
    try {
      amountAWei = parseUnits(amountA.trim() || "0", tokenAInfo.decimals);
      amountBWei = parseUnits(amountB.trim() || "0", tokenBInfo.decimals);
    } catch {
      setError("Revisa los montos indicados: usa números positivos válidos.");
      return;
    }

    if (amountAWei <= 0n || amountBWei <= 0n) {
      setError("Ambos montos deben ser mayores que cero.");
      return;
    }

    setSubmitting(true);
    try {
      const created = await api.createDeal({
        kind,
        settlementMode,
        title: title.trim(),
        description:
          description.trim() || "Acuerdo privado protegido con Cambalache.",
        verificationCondition: verificationCondition.trim(),
        partyBAddress: partyBAddress.trim() as `0x${string}`,
        verifierAddress: verifierAddress.trim() as `0x${string}`,
        legA: {
          token: tokenAInfo.address,
          amountWei: amountAWei.toString(10),
        },
        legB: {
          token: tokenBInfo.address,
          amountWei: amountBWei.toString(10),
        },
        timelockDurationSecs: durationSecs,
        guaranteeExtraSecs:
          settlementMode === "pago_con_garantia" ? 120 : 0,
      });

      navigate(`/tratos/${created.id}`);
    } catch (err) {
      setError(
        sanitizeHumanError(err, "No se pudo crear el trato. Intenta nuevamente.")
      );
    } finally {
      setSubmitting(false);
    }
  };

  const legLabels = getLegRoleLabels(settlementMode);

  if (!user) {
    return (
      <div className="page-stack">
        <section className="card empty-state">
          <h1>Crear nuevo trato</h1>
          <p className="muted-small">
            Conecta tu billetera antes de proponer un nuevo trato.
          </p>
          <Link to="/ingresar" className="btn btn-primary">
            Ir a ingresar
          </Link>
        </section>
      </div>
    );
  }

  return (
    <div className="page-stack">
      <section className="page-header">
        <h1>Crear nuevo trato</h1>
        <p className="lead">
          Configura tu acuerdo en 3 pasos simples. Las condiciones del mundo real
          quedan privadas entre ustedes y nunca se publican en la red.
        </p>
      </section>

      <ol className="wizard-steps" aria-label="Pasos del asistente">
        <li className={step === 1 ? "wizard-step-active" : step > 1 ? "wizard-step-done" : ""}>
          <span>1</span> Qué vas a intercambiar
        </li>
        <li className={step === 2 ? "wizard-step-active" : step > 2 ? "wizard-step-done" : ""}>
          <span>2</span> Descripción y condición
        </li>
        <li className={step === 3 ? "wizard-step-active" : ""}>
          <span>3</span> Personas, montos y plazo
        </li>
      </ol>

      {error && (
        <div className="alert alert-error" role="alert">
          <p>{error}</p>
        </div>
      )}

      <form className="card wizard-card" onSubmit={handleSubmit}>
        {step === 1 && (
          <div className="wizard-body" data-testid="wizard-step-1">
            <h2>Paso 1: Elige qué vas a intercambiar</h2>
            <p className="muted-small">
              Cada opción configura automáticamente la modalidad de protección
              más adecuada.
            </p>

            <div className="kind-grid">
              {(
                [
                  {
                    value: "bien",
                    title: "Un bien",
                    desc: "Auto, bicicleta de ruta revisada por taller, equipo o artículo físico con entrega verificable.",
                    modeText: "Protección: pago acordado + garantía de entrega",
                  },
                  {
                    value: "servicio",
                    title: "Un servicio",
                    desc: "Reparación, diseño e instalación de sitio web, asesoría o trabajo profesional.",
                    modeText: "Protección: garantía mutua de cumplimiento",
                  },
                  {
                    value: "activo_por_activo",
                    title: "Intercambio directo de activos",
                    desc: "Canje simultáneo de un activo por otro entre dos personas.",
                    modeText: "Protección: intercambio directo simultáneo",
                  },
                ] as const
              ).map((option) => (
                <button
                  key={option.value}
                  type="button"
                  className={`kind-card ${kind === option.value ? "kind-card-selected" : ""}`}
                  aria-pressed={kind === option.value}
                  onClick={() => handleSelectKind(option.value)}
                >
                  <strong>{option.title}</strong>
                  <span>{option.desc}</span>
                  <small>{option.modeText}</small>
                </button>
              ))}
            </div>

            <div className="mode-summary-box">
              <span>Modalidad seleccionada automáticamente:</span>{" "}
              <strong>{getSettlementModeHumanLabel(settlementMode)}</strong>
            </div>

            <div className="wizard-actions">
              <Link to="/" className="btn btn-ghost">
                Cancelar
              </Link>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  setError(null);
                  setStep(2);
                }}
              >
                Continuar al paso 2
              </button>
            </div>
          </div>
        )}

        {step === 2 && (
          <div className="wizard-body" data-testid="wizard-step-2">
            <div className="section-head">
              <div>
                <h2>Paso 2: Describe el trato y la condición de entrega</h2>
                <p className="muted-small">
                  Tipo elegido: <strong>{getDealKindLabel(kind)}</strong>.
                </p>
              </div>
              <button
                type="button"
                className="btn btn-secondary btn-sm"
                onClick={applyExample}
              >
                Rellenar con ejemplo cotidiano
              </button>
            </div>

            <div className="field-group">
              <label htmlFor="deal-title" className="field-label">
                Título del trato
              </label>
              <input
                id="deal-title"
                type="text"
                className="text-input"
                placeholder={EXAMPLES_BY_KIND[kind].title}
                value={title}
                onChange={(e) => setTitle(e.target.value)}
              />
            </div>

            <div className="field-group">
              <label htmlFor="deal-description" className="field-label">
                Descripción cotidiana
              </label>
              <textarea
                id="deal-description"
                rows={3}
                className="text-input"
                placeholder={EXAMPLES_BY_KIND[kind].description}
                value={description}
                onChange={(e) => setDescription(e.target.value)}
              />
            </div>

            <div className="field-group">
              <label htmlFor="deal-condition" className="field-label">
                Condición clara de sí o no para quien verifica
              </label>
              <textarea
                id="deal-condition"
                rows={3}
                className="text-input"
                placeholder={EXAMPLES_BY_KIND[kind].condition}
                value={verificationCondition}
                onChange={(e) => setVerificationCondition(e.target.value)}
              />
              <p className="muted-small">
                Quien verifica únicamente responderá «Aprobar entrega» o
                «Rechazar trato». Redacta una condición verificable y sin
                ambigüedades.
              </p>
            </div>

            <div className="wizard-actions">
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setStep(1)}
              >
                Volver al paso 1
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  if (validateStep2()) {
                    setStep(3);
                  }
                }}
              >
                Continuar al paso 3
              </button>
            </div>
          </div>
        )}

        {step === 3 && (
          <div className="wizard-body" data-testid="wizard-step-3">
            <h2>Paso 3: Contraparte, verificador, montos y plazo máximo</h2>
            <p className="muted-small">
              Si el verificador no responde o rechaza el trato, cada persona
              recupera el 100 % de sus fondos al vencer el plazo.
            </p>

            <div className="two-col-grid">
              <div className="field-group">
                <label htmlFor="party-b-addr" className="field-label">
                  Billetera de la contraparte
                </label>
                <input
                  id="party-b-addr"
                  type="text"
                  className="text-input mono"
                  placeholder="0x..."
                  value={partyBAddress}
                  onChange={(e) => setPartyBAddress(e.target.value)}
                />
                {config?.devWalletsEnabled && (
                  <div className="quick-fill-row">
                    <button
                      type="button"
                      className="btn-link-sm"
                      onClick={() => setPartyBAddress(DEMO_DEV_ADDRESSES.beto)}
                    >
                      Usar Beto (Vendedor)
                    </button>
                    <button
                      type="button"
                      className="btn-link-sm"
                      onClick={() => setPartyBAddress(DEMO_DEV_ADDRESSES.ana)}
                    >
                      Usar Ana (Compradora)
                    </button>
                  </div>
                )}
              </div>

              <div className="field-group">
                <label htmlFor="verifier-addr" className="field-label">
                  Billetera de quien verifica
                </label>
                <input
                  id="verifier-addr"
                  type="text"
                  className="text-input mono"
                  placeholder="0x..."
                  value={verifierAddress}
                  onChange={(e) => setVerifierAddress(e.target.value)}
                />
                {config?.devWalletsEnabled && (
                  <div className="quick-fill-row">
                    <button
                      type="button"
                      className="btn-link-sm"
                      onClick={() =>
                        setVerifierAddress(DEMO_DEV_ADDRESSES.carlos)
                      }
                    >
                      Usar Carlos (Verificador)
                    </button>
                  </div>
                )}
              </div>
            </div>

            <div className="two-col-grid">
              <div className="field-group">
                <label htmlFor="amount-a" className="field-label">
                  {legLabels.legALabel}
                </label>
                <div className="amount-row">
                  <input
                    id="amount-a"
                    type="text"
                    inputMode="decimal"
                    className="text-input"
                    value={amountA}
                    onChange={(e) => setAmountA(e.target.value)}
                  />
                  <select
                    aria-label="Moneda parte A"
                    className="select-input"
                    value={tokenA}
                    onChange={(e) => setTokenA(e.target.value as `0x${string}`)}
                  >
                    {tokens.map((t) => (
                      <option key={t.address} value={t.address}>
                        {t.symbol}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              <div className="field-group">
                <label htmlFor="amount-b" className="field-label">
                  {legLabels.legBLabel}
                </label>
                <div className="amount-row">
                  <input
                    id="amount-b"
                    type="text"
                    inputMode="decimal"
                    className="text-input"
                    value={amountB}
                    onChange={(e) => setAmountB(e.target.value)}
                  />
                  <select
                    aria-label="Moneda parte B"
                    className="select-input"
                    value={tokenB}
                    onChange={(e) => setTokenB(e.target.value as `0x${string}`)}
                  >
                    {tokens.map((t) => (
                      <option key={t.address} value={t.address}>
                        {t.symbol}
                      </option>
                    ))}
                  </select>
                </div>
              </div>
            </div>

            <div className="field-group">
              <span className="field-label">Plazo máximo de protección</span>
              <div className="duration-grid" role="radiogroup" aria-label="Plazo máximo">
                {HUMAN_DURATION_PRESETS.map((preset) => (
                  <button
                    key={preset.seconds}
                    type="button"
                    role="radio"
                    aria-checked={durationSecs === preset.seconds}
                    className={`duration-pill ${
                      durationSecs === preset.seconds
                        ? "duration-pill-selected"
                        : ""
                    }`}
                    onClick={() => setDurationSecs(preset.seconds)}
                  >
                    <strong>{preset.label}</strong>
                    <small>{preset.description}</small>
                  </button>
                ))}
              </div>
            </div>

            <div className="wizard-actions">
              <button
                type="button"
                className="btn btn-ghost"
                onClick={() => setStep(2)}
              >
                Volver al paso 2
              </button>
              <button
                type="submit"
                className="btn btn-primary"
                disabled={submitting}
              >
                {submitting ? "Creando trato..." : "Crear trato ahora"}
              </button>
            </div>
          </div>
        )}
      </form>
    </div>
  );
}
