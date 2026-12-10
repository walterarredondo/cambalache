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
            <h4>Funciona hoy</h4>
            <ul>
              <li>
                El secreto de cada depósito se genera y se divide en 3 fragmentos (
                <strong>XSS</strong> 3-de-3) dentro del navegador; cada fragmento viaja cifrado a su
                nodo con <code>X25519 + HKDF-SHA256 + ChaCha20-Poly1305</code>. El servidor nunca ve
                el secreto en claro.
              </li>
              <li>
                Los 3 nodos temporales comprueban en privado que los fragmentos corresponden al
                compromiso publicado mediante <strong>MPC de SHA-256</strong>. Estado de este trato:{" "}
                <strong>{deal.mpcVerified ? "verificado (3/3)" : "pendiente"}</strong>.
              </li>
              <li>
                Los depósitos quedan en el contrato <strong>CambalacheHTLC.sol</strong>, sin
                custodia: se cobran con el secreto o se reembolsan al vencer el plazo, también desde
                /recuperar sin depender del servidor.
              </li>
              <li>
                El Verificador firma un veredicto binario <strong>EIP-712</strong> desde su
                billetera; al cerrar, los contenedores de los nodos se destruyen (IDs abajo).
              </li>
              <li>
                Límite: en bienes físicos y servicios, el resultado depende de la decisión honesta
                del Verificador elegido por ambas partes.
              </li>
            </ul>
            <h4>En desarrollo (WIP)</h4>
            <ul>
              <li>
                Generación distribuida de los triples de Beaver entre los nodos; hoy los aporta un
                generador local detrás de <code>TripleProvider</code>.
              </li>
              <li>Firma con tarjeta Tangem mediante el servidor MCP oficial de Tangem.</li>
              <li>Auditoría externa del contrato antes de operar con dinero real.</li>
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
