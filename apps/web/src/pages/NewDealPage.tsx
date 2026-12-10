import React, { useEffect, useMemo, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { isAddress, parseUnits, zeroAddress } from "viem";
import { DEMO_DEV_ADDRESSES } from "../api/client";
import { useApp } from "../context/AppContext";
import { getRoleNames } from "../lib/deal-view";
import {
  HUMAN_DURATION_PRESETS,
  getSettlementModeHumanLabel,
  mapDealKindToDefaultMode,
  sanitizeHumanError,
} from "../lib/human-copy";
import type { DealKind, SettlementMode } from "../types/cambalache";

const KIND_OPTIONS: ReadonlyArray<{ value: DealKind; title: string; desc: string }> = [
  {
    value: "bien",
    title: "Un bien",
    desc: "Compras algo físico: un auto, una bici, un equipo.",
  },
  {
    value: "servicio",
    title: "Un servicio",
    desc: "Un trabajo: reparación, diseño, una instalación.",
  },
  {
    value: "activo_por_activo",
    title: "Intercambio directo de activos",
    desc: "Cambias un activo digital por otro, a la vez.",
  },
];

const EXAMPLES: Record<DealKind, { title: string; description: string; condition: string }> = {
  bien: {
    title: "Automóvil sedán revisado por Taller Mecánico Central",
    description: "Sedán con historial de mantenimiento, dos juegos de llaves y factura original.",
    condition:
      "El taller mecánico aprobó la inspección completa y se entregaron llaves y documentación en regla.",
  },
  servicio: {
    title: "Diseño e instalación de sitio web",
    description: "Diseño adaptable a móvil, publicación en dominio propio y formulario de contacto.",
    condition:
      "El sitio está publicado, carga bien en móvil y el formulario envía mensajes.",
  },
  activo_por_activo: {
    title: "Intercambio directo entre activos digitales",
    description: "Intercambio simultáneo acordado en privado entre ambas partes.",
    condition: "Ambas partes confirmaron el tipo de cambio y las condiciones pactadas.",
  },
};

function amountLabels(mode: SettlementMode): { a: string; b: string; bHint: string } {
  switch (mode) {
    case "pago_con_garantia":
      return {
        a: "Pagas",
        b: "Garantía del vendedor",
        bHint: "La deposita el vendedor y la recupera cuando se aprueba la entrega.",
      };
    case "garantia_mutua":
      return {
        a: "Tu garantía",
        b: "Garantía del proveedor",
        bHint: "Cada parte recupera su garantía cuando se aprueba el trabajo.",
      };
    case "intercambio":
      return {
        a: "Entregas",
        b: "Recibes",
        bHint: "Ambos aportes se intercambian al mismo tiempo cuando se aprueba.",
      };
  }
}

export function NewDealPage(): React.ReactElement {
  const { api, config, user } = useApp();
  const navigate = useNavigate();
  const devWallets = !!config?.devWalletsEnabled;

  const [kind, setKind] = useState<DealKind>("bien");
  const settlementMode = mapDealKindToDefaultMode(kind);
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [condition, setCondition] = useState("");
  const [partyB, setPartyB] = useState("");
  const [verifier, setVerifier] = useState("");
  const [tokenA, setTokenA] = useState<string>(zeroAddress);
  const [tokenB, setTokenB] = useState<string>(zeroAddress);
  const [amountA, setAmountA] = useState("0.5");
  const [amountB, setAmountB] = useState("0.1");
  const [durationSecs, setDurationSecs] = useState<number>(HUMAN_DURATION_PRESETS[1]!.seconds);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // En la red de prueba, propone directamente a Beto y Carlos.
  useEffect(() => {
    if (!devWallets) return;
    setPartyB((prev) => prev || DEMO_DEV_ADDRESSES.beto);
    setVerifier((prev) => prev || DEMO_DEV_ADDRESSES.carlos);
    setDurationSecs(HUMAN_DURATION_PRESETS[0]!.seconds);
  }, [devWallets]);

  const tokens = useMemo(
    () =>
      config?.supportedTokens?.length
        ? config.supportedTokens
        : [{ symbol: "ETH", name: "Ether", address: zeroAddress, decimals: 18, isNative: true }],
    [config]
  );

  const roles = getRoleNames(settlementMode);
  const labels = amountLabels(settlementMode);
  const durationLabel =
    HUMAN_DURATION_PRESETS.find((p) => p.seconds === durationSecs)?.label ?? "";

  const knownName = (address: string): string => {
    const lower = address.trim().toLowerCase();
    if (!devWallets) return "";
    if (lower === DEMO_DEV_ADDRESSES.ana.toLowerCase()) return "Ana";
    if (lower === DEMO_DEV_ADDRESSES.beto.toLowerCase()) return "Beto";
    if (lower === DEMO_DEV_ADDRESSES.carlos.toLowerCase()) return "Carlos";
    return "";
  };
  const partyBName = knownName(partyB) || `el ${roles.b.toLowerCase()}`;
  const verifierName = knownName(verifier) || "el Verificador";

  const applyExample = () => {
    const sample = EXAMPLES[kind];
    setTitle(sample.title);
    setDescription(sample.description);
    setCondition(sample.condition);
  };

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    setError(null);
    if (!user) return;

    if (title.trim().length < 4) {
      setError("Ponle un nombre claro al trato (al menos 4 caracteres).");
      return;
    }
    if (condition.trim().length < 8) {
      setError("Escribe qué debe comprobar el Verificador para aprobar.");
      return;
    }
    if (!isAddress(partyB.trim())) {
      setError(`La billetera de ${partyBName} no tiene un formato válido.`);
      return;
    }
    if (!isAddress(verifier.trim())) {
      setError("La billetera del Verificador no tiene un formato válido.");
      return;
    }
    const a = user.address.toLowerCase();
    const b = partyB.trim().toLowerCase();
    const v = verifier.trim().toLowerCase();
    if (a === b || a === v || b === v) {
      setError("Tú, la otra persona y el Verificador deben usar tres billeteras distintas.");
      return;
    }

    const tokenAInfo = tokens.find((t) => t.address.toLowerCase() === tokenA.toLowerCase()) ?? tokens[0]!;
    const tokenBInfo = tokens.find((t) => t.address.toLowerCase() === tokenB.toLowerCase()) ?? tokens[0]!;
    let amountAWei: bigint;
    let amountBWei: bigint;
    try {
      amountAWei = parseUnits(amountA.trim().replace(",", ".") || "0", tokenAInfo.decimals);
      amountBWei = parseUnits(amountB.trim().replace(",", ".") || "0", tokenBInfo.decimals);
    } catch {
      setError("Revisa los montos: usa números como 0.5");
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
        description: description.trim() || title.trim(),
        verificationCondition: condition.trim(),
        partyBAddress: partyB.trim() as `0x${string}`,
        verifierAddress: verifier.trim() as `0x${string}`,
        legA: { token: tokenAInfo.address, amountWei: amountAWei.toString(10) },
        legB: { token: tokenBInfo.address, amountWei: amountBWei.toString(10) },
        timelockDurationSecs: durationSecs,
        guaranteeExtraSecs: settlementMode === "pago_con_garantia" ? 120 : 0,
      });
      navigate(`/tratos/${created.id}`);
    } catch (err) {
      setError(sanitizeHumanError(err, "No se pudo crear el trato. Intenta de nuevo."));
    } finally {
      setSubmitting(false);
    }
  };

  const tokenSelect = (value: string, onChange: (v: string) => void, label: string) => (
    <select
      aria-label={label}
      className="select-input"
      value={value}
      onChange={(e) => onChange(e.target.value)}
    >
      {tokens.map((t) => (
        <option key={t.address} value={t.address}>
          {t.symbol}
        </option>
      ))}
    </select>
  );

  return (
    <div className="page-stack" style={{ maxWidth: 760 }}>
      <section className="page-header">
        <Link to="/" className="back-link">
          ← Mis tratos
        </Link>
        <h1>Nuevo trato</h1>
        <p className="muted">
          Los detalles quedan privados entre ustedes: nunca se publican en la red.
        </p>
      </section>

      {error && (
        <div className="alert alert-error" role="alert">
          <p>{error}</p>
        </div>
      )}

      <form className="card form-stack" onSubmit={handleSubmit} data-testid="new-deal-form" noValidate>
        <div className="form-section">
          <div className="form-section-title">
            <span className="step-num">1</span>
            <h2>¿Qué van a intercambiar?</h2>
          </div>
          <div className="choice-grid">
            {KIND_OPTIONS.map((option) => (
              <button
                key={option.value}
                type="button"
                className="choice-card"
                aria-pressed={kind === option.value}
                onClick={() => setKind(option.value)}
              >
                <strong>{option.title}</strong>
                <span>{option.desc}</span>
              </button>
            ))}
          </div>
          <p className="field-hint" data-testid="settlement-mode-label">
            Protección: <strong>{getSettlementModeHumanLabel(settlementMode)}</strong>. Tú eres el{" "}
            {roles.a.toLowerCase()}.
          </p>
        </div>

        <div className="form-section">
          <div className="section-head" style={{ marginBottom: 0 }}>
            <div className="form-section-title">
              <span className="step-num">2</span>
              <h2>Describe el trato</h2>
            </div>
            <button type="button" className="btn-link" onClick={applyExample}>
              Usar un ejemplo
            </button>
          </div>
          <div className="field-group">
            <label htmlFor="deal-title" className="field-label">
              Nombre del trato
            </label>
            <input
              id="deal-title"
              className="text-input"
              maxLength={120}
              placeholder={EXAMPLES[kind].title}
              value={title}
              onChange={(e) => setTitle(e.target.value)}
            />
          </div>
          <div className="field-group">
            <label htmlFor="deal-description" className="field-label">
              Detalles (opcional)
            </label>
            <textarea
              id="deal-description"
              rows={2}
              className="text-input"
              placeholder={EXAMPLES[kind].description}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
            />
          </div>
          <div className="field-group">
            <label htmlFor="deal-condition" className="field-label">
              ¿Qué debe comprobar el Verificador para aprobar?
            </label>
            <textarea
              id="deal-condition"
              rows={2}
              className="text-input"
              placeholder={EXAMPLES[kind].condition}
              value={condition}
              onChange={(e) => setCondition(e.target.value)}
            />
            <p className="field-hint">Debe poder responderse con un sí o un no.</p>
          </div>
        </div>

        <div className="form-section">
          <div className="form-section-title">
            <span className="step-num">3</span>
            <h2>Personas y dinero</h2>
          </div>
          <div className="two-col-grid">
            <div className="field-group">
              <label htmlFor="party-b-addr" className="field-label">
                Billetera del {roles.b.toLowerCase()}
              </label>
              <input
                id="party-b-addr"
                className="text-input mono"
                placeholder="0x…"
                value={partyB}
                onChange={(e) => setPartyB(e.target.value)}
              />
              {devWallets && (
                <div className="quick-fill-row">
                  <button type="button" className="chip-btn" onClick={() => setPartyB(DEMO_DEV_ADDRESSES.beto)}>
                    Beto
                  </button>
                  <button type="button" className="chip-btn" onClick={() => setPartyB(DEMO_DEV_ADDRESSES.ana)}>
                    Ana
                  </button>
                </div>
              )}
            </div>
            <div className="field-group">
              <label htmlFor="verifier-addr" className="field-label">
                Billetera del Verificador
              </label>
              <input
                id="verifier-addr"
                className="text-input mono"
                placeholder="0x…"
                value={verifier}
                onChange={(e) => setVerifier(e.target.value)}
              />
              {devWallets && (
                <div className="quick-fill-row">
                  <button type="button" className="chip-btn" onClick={() => setVerifier(DEMO_DEV_ADDRESSES.carlos)}>
                    Carlos
                  </button>
                </div>
              )}
              <p className="field-hint">Una persona de confianza para ambos, p. ej. un mecánico.</p>
            </div>
          </div>

          <div className="two-col-grid">
            <div className="field-group">
              <label htmlFor="amount-a" className="field-label">
                {labels.a}
              </label>
              <div className="amount-row">
                <input
                  id="amount-a"
                  inputMode="decimal"
                  className="text-input"
                  value={amountA}
                  onChange={(e) => setAmountA(e.target.value)}
                />
                {tokenSelect(tokenA, setTokenA, "Moneda de tu depósito")}
              </div>
            </div>
            <div className="field-group">
              <label htmlFor="amount-b" className="field-label">
                {labels.b}
              </label>
              <div className="amount-row">
                <input
                  id="amount-b"
                  inputMode="decimal"
                  className="text-input"
                  value={amountB}
                  onChange={(e) => setAmountB(e.target.value)}
                />
                {tokenSelect(tokenB, setTokenB, "Moneda del otro depósito")}
              </div>
              <p className="field-hint">{labels.bHint}</p>
            </div>
          </div>

          <div className="field-group">
            <span className="field-label" id="duration-label">
              Plazo para verificar
            </span>
            <div className="duration-grid" role="radiogroup" aria-labelledby="duration-label">
              {HUMAN_DURATION_PRESETS.map((preset) => (
                <button
                  key={preset.seconds}
                  type="button"
                  role="radio"
                  aria-checked={durationSecs === preset.seconds}
                  className="duration-pill"
                  title={preset.description}
                  onClick={() => setDurationSecs(preset.seconds)}
                >
                  {preset.label}
                </button>
              ))}
            </div>
          </div>
        </div>

        <div className="summary-box" data-testid="deal-summary">
          Si <strong>{verifierName}</strong> aprueba, el trato se cierra para ambos a la vez. Si
          rechaza o no responde en <strong>{durationLabel}</strong>, cada quien recupera el 100 % de
          lo que depositó.
        </div>

        <div className="form-actions">
          <Link to="/" className="btn btn-ghost">
            Cancelar
          </Link>
          <button type="submit" className="btn btn-primary btn-lg" disabled={submitting}>
            {submitting ? "Creando…" : "Crear trato"}
          </button>
        </div>
      </form>
    </div>
  );
}
