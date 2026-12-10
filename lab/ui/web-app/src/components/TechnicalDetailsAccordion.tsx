import React, { useState } from "react";
import type { DealRecord } from "../types/cambalache";

export interface TechnicalDetailsAccordionProps {
  deal: DealRecord;
  explorerUrl?: string;
}

/**
 * Acordeón colapsado (CERRADO por defecto) para revisores técnicos (`UI-LANG-002`, `CAMB-PRIN-008`).
 * Cuando está cerrado NO monta ningún contenido técnico en el DOM para garantizar 0 fugas
 * de jerga en vistas principales (`UI-LANG-001`).
 */
export function TechnicalDetailsAccordion({
  deal,
  explorerUrl,
}: TechnicalDetailsAccordionProps): React.ReactElement {
  const [isOpen, setIsOpen] = useState(false);

  const txUrl = (txHash?: string) => {
    if (!txHash || !explorerUrl || deal.chainId === 31337) {
      return null;
    }
    return `${explorerUrl.replace(/\/+$/, "")}/tx/${txHash}`;
  };

  return (
    <section
      className="card tech-accordion"
      data-testid="technical-details-accordion"
    >
      <button
        type="button"
        className="tech-accordion-trigger"
        aria-expanded={isOpen}
        aria-controls="technical-details-panel"
        onClick={() => setIsOpen((prev) => !prev)}
      >
        <span>Detalles técnicos y honestidad técnica</span>
        <span className="tech-accordion-caret" aria-hidden="true">
          {isOpen ? "Ocultar ▲" : "Mostrar ▼"}
        </span>
      </button>

      {isOpen && (
        <div
          id="technical-details-panel"
          className="tech-accordion-body"
          data-testid="technical-details-body"
        >
          <div className="tech-notice">
            <h4>Honestidad técnica y límites criptográficos (CAMB-PRIN-008)</h4>
            <ul>
              <li>
                <strong>Resistencia post-cuántica de la capa AHB:</strong> la
                división <strong>XSS</strong> (3-de-3) y la verificación
                distribuida por <strong>MPC de SHA-256</strong> son resistentes
                a ataques cuánticos (primitiva simétrica sin supuestos de
                factorización ni logaritmo discreto).
              </li>
              <li>
                <strong>Frontera no post-cuántica en firmas EVM y Tangem:</strong>{" "}
                las firmas nativas de Ethereum (<code>secp256k1</code>, SIWE y
                veredicto binario <strong>EIP-712</strong>), incluidas las
                emitidas por el chip seguro EAL6+ de <strong>Tangem Wallet</strong>,{" "}
                <strong>no</strong> son resistentes a ataques cuánticos.
              </li>
              <li>
                <strong>Cifrado E2EE hacia nodos AHB:</strong> cada fragmento XSS
                se cifra en el navegador con{" "}
                <code>X25519 + HKDF-SHA256 + ChaCha20-Poly1305</code>; el
                servidor Cambalache y el relay WalletConnect v2 nunca ven
                claves privadas ni <code>preimages</code> en claro.
              </li>
              <li>
                <strong>Alcance v1:</strong> los bienes físicos y servicios
                fuera de cadena dependen de la decisión binaria honesta del
                Verificador; la generación offline de triples de Beaver se
                abstrae tras <code>TripleProvider</code>; la app comercial de
                Tangem opera exclusivamente sobre mainnets EVM.
              </li>
            </ul>
          </div>

          <div className="tech-grid">
            <div>
              <h4>Contrato y compromisos (HTLC)</h4>
              <dl className="tech-dl">
                <dt>Contrato CambalacheHTLC.sol</dt>
                <dd className="mono">{deal.htlcContractAddress}</dd>
                <dt>Red / chainId</dt>
                <dd className="mono">{deal.chainId}</dd>
                <dt>Estado MPC de SHA-256</dt>
                <dd className="mono">
                  {deal.mpcVerified ? "VERIFIED (3/3)" : "PENDING"}
                </dd>
                <dt>hashlock A</dt>
                <dd className="mono">{deal.legA.hashlock ?? "—"}</dd>
                <dt>lockId A</dt>
                <dd className="mono">{deal.legA.lockId ?? "—"}</dd>
                <dt>hashlock B</dt>
                <dd className="mono">{deal.legB.hashlock ?? "—"}</dd>
                <dt>lockId B</dt>
                <dd className="mono">{deal.legB.lockId ?? "—"}</dd>
              </dl>
            </div>

            <div>
              <h4>Contenedores efímeros AHB (delete(self))</h4>
              <ul className="tech-list">
                {deal.nodes.map((node) => (
                  <li key={node.partyId} className="mono">
                    {node.containerId} — estado: {node.status}
                  </li>
                ))}
              </ul>

              <h4>Transacciones on-chain</h4>
              <ul className="tech-list">
                {[
                  { label: "lock A", hash: deal.legA.txHash },
                  { label: "lock B", hash: deal.legB.txHash },
                  { label: "claim A", hash: deal.legA.claimTxHash },
                  { label: "claim B", hash: deal.legB.claimTxHash },
                ].map((item) => {
                  const href = txUrl(item.hash);
                  return (
                    <li key={item.label} className="mono">
                      {item.label}:{" "}
                      {item.hash ? (
                        href ? (
                          <a href={href} target="_blank" rel="noreferrer">
                            {item.hash}
                          </a>
                        ) : (
                          item.hash
                        )
                      ) : (
                        "—"
                      )}
                    </li>
                  );
                })}
              </ul>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
