import React, { useEffect, useState } from "react";

type Outcome = "aprobado" | "rechazado";

interface Scene {
  title: string;
  text: Record<Outcome, string>;
}

/** Recorrido animado de un trato completo, en lenguaje cotidiano (`CAMB-PRIN-007`). */
const SCENES: readonly Scene[] = [
  {
    title: "Acuerdan",
    text: {
      aprobado:
        "Ana quiere comprarle el auto a Beto. Acuerdan el precio, qué se entrega y eligen a Carlos, un mecánico de confianza, como Verificador.",
      rechazado:
        "Ana quiere comprarle el auto a Beto. Acuerdan el precio, qué se entrega y eligen a Carlos, un mecánico de confianza, como Verificador.",
    },
  },
  {
    title: "Aseguran el trato",
    text: {
      aprobado:
        "El navegador de Ana crea una llave secreta, la parte en 3 pedazos y envía cada uno, cifrado, a una sala privada temporal. Nadie tiene la llave completa, ni siquiera Cambalache.",
      rechazado:
        "El navegador de Ana crea una llave secreta, la parte en 3 pedazos y envía cada uno, cifrado, a una sala privada temporal. Nadie tiene la llave completa, ni siquiera Cambalache.",
    },
  },
  {
    title: "Depositan",
    text: {
      aprobado:
        "Ana deposita el pago y Beto una garantía. El dinero queda en una caja fuerte pública de la red: nadie puede tocarlo, tampoco Cambalache.",
      rechazado:
        "Ana deposita el pago y Beto una garantía. El dinero queda en una caja fuerte pública de la red: nadie puede tocarlo, tampoco Cambalache.",
    },
  },
  {
    title: "Se verifica",
    text: {
      aprobado: "Carlos revisa el auto en persona y responde «sí» desde su billetera.",
      rechazado: "Carlos revisa el auto en persona, encuentra un problema y responde «no».",
    },
  },
  {
    title: "Se cierra",
    text: {
      aprobado:
        "Con el sí, la sala junta los 3 pedazos y le entrega la llave a Beto: cobra el pago y recupera su garantía, todo a la vez.",
      rechazado:
        "Con el no, la llave nunca se arma. Al vencer el plazo, cada quien recupera el 100 % de lo que depositó.",
    },
  },
  {
    title: "Sin rastro",
    text: {
      aprobado:
        "La sala privada temporal borra su memoria y se destruye. Los detalles del trato no quedan guardados en ningún lado.",
      rechazado:
        "La sala privada temporal borra su memoria y se destruye. Los detalles del trato no quedan guardados en ningún lado.",
    },
  },
];

const STEP_MS = 5200;

function prefersReducedMotion(): boolean {
  return typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
}

export function HowItWorksAnimation({ compact = false }: { compact?: boolean }): React.ReactElement {
  const [step, setStep] = useState(0);
  const [outcome, setOutcome] = useState<Outcome>("aprobado");
  const [playing, setPlaying] = useState(() => !prefersReducedMotion());

  useEffect(() => {
    if (!playing) return;
    const id = window.setTimeout(() => {
      setStep((s) => {
        if (s < SCENES.length - 1) return s + 1;
        setOutcome((o) => (o === "aprobado" ? "rechazado" : "aprobado"));
        return 0;
      });
    }, STEP_MS);
    return () => window.clearTimeout(id);
  }, [playing, step]);

  const go = (next: number) => {
    setPlaying(false);
    setStep(Math.max(0, Math.min(SCENES.length - 1, next)));
  };

  const scene = SCENES[step]!;

  return (
    <section
      className={`hiw ${compact ? "hiw-compact" : ""}`}
      data-testid="how-it-works"
      aria-roledescription="recorrido animado"
    >
      <div className="hiw-outcome" role="group" aria-label="Resultado de la revisión">
        <button
          type="button"
          className="duration-pill"
          aria-pressed={outcome === "aprobado"}
          onClick={() => setOutcome("aprobado")}
        >
          Si Carlos aprueba
        </button>
        <button
          type="button"
          className="duration-pill"
          aria-pressed={outcome === "rechazado"}
          onClick={() => setOutcome("rechazado")}
        >
          Si Carlos rechaza
        </button>
      </div>

      <div className="hiw-stage" data-step={step} data-outcome={outcome} aria-hidden="true">
        <div className="hiw-actor hiw-ana">
          <span className="hiw-face">A</span>
          <span className="hiw-name">Ana</span>
          <span className="hiw-role">Compra</span>
        </div>
        <div className="hiw-actor hiw-beto">
          <span className="hiw-face">B</span>
          <span className="hiw-name">Beto</span>
          <span className="hiw-role">Vende</span>
        </div>
        <div className="hiw-actor hiw-carlos">
          <span className="hiw-face">C</span>
          <span className="hiw-name">Carlos</span>
          <span className="hiw-role">Verifica</span>
          <span className="hiw-verdict">{outcome === "aprobado" ? "✓" : "✕"}</span>
        </div>

        <div className="hiw-deal">
          <span>🚗</span>
          <small>Trato</small>
        </div>

        <div className="hiw-vault">
          <span className="hiw-vault-icon">🔒</span>
          <small>Caja fuerte</small>
        </div>

        <div className="hiw-room">
          <small>Sala privada temporal</small>
          <div className="hiw-nodes">
            <span className="hiw-node" />
            <span className="hiw-node" />
            <span className="hiw-node" />
          </div>
        </div>

        <span className="hiw-piece hiw-piece-1">🔑</span>
        <span className="hiw-piece hiw-piece-2">🔑</span>
        <span className="hiw-piece hiw-piece-3">🔑</span>

        <span className="hiw-coin hiw-coin-a">0.5</span>
        <span className="hiw-coin hiw-coin-b">0.1</span>
      </div>

      <div className="hiw-caption" aria-live="polite">
        <span className="eyebrow">
          Paso {step + 1} de {SCENES.length}
        </span>
        <h3>{scene.title}</h3>
        <p>{scene.text[outcome]}</p>
      </div>

      <div className="hiw-controls">
        <button type="button" className="btn btn-ghost btn-sm" onClick={() => go(step - 1)} disabled={step === 0}>
          ← Anterior
        </button>
        <div className="hiw-dots" role="tablist" aria-label="Pasos">
          {SCENES.map((s, i) => (
            <button
              key={s.title}
              type="button"
              role="tab"
              aria-selected={i === step}
              aria-label={`Paso ${i + 1}: ${s.title}`}
              className="hiw-dot"
              onClick={() => go(i)}
            />
          ))}
        </div>
        <button type="button" className="btn btn-ghost btn-sm" onClick={() => setPlaying((p) => !p)}>
          {playing ? "Pausar" : "Reproducir"}
        </button>
        <button
          type="button"
          className="btn btn-ghost btn-sm"
          onClick={() => go(step + 1)}
          disabled={step === SCENES.length - 1}
        >
          Siguiente →
        </button>
      </div>
    </section>
  );
}
