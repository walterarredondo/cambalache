import React from "react";
import { getEphemeralNodeStatusLabel } from "../lib/human-copy";
import type { DealState, EphemeralNodeInfo } from "../types/cambalache";

export interface EphemeralNodesPanelProps {
  nodes: readonly EphemeralNodeInfo[];
  dealState: DealState;
  destroyedAt?: string;
}

/**
 * Panel visual en vivo de la infraestructura temporal y `delete(self)` (`CAMB-PRIN-006`, `UI-FLOW-003`).
 * Muestra los 3 nodos temporales transitando: Activo -> Borrando memoria -> Destruido y eliminado.
 */
export function EphemeralNodesPanel({
  nodes,
  dealState,
  destroyedAt,
}: EphemeralNodesPanelProps): React.ReactElement {
  const isWiping =
    dealState === "DELETING_SELF" ||
    nodes.some((node) => node.status === "wiping");
  const allDestroyed =
    dealState === "DESTROYED" ||
    (nodes.length > 0 && nodes.every((node) => node.status === "destroyed"));

  return (
    <section
      className={`card ephemeral-panel ${allDestroyed ? "ephemeral-panel-destroyed" : ""}`}
      data-testid="ephemeral-nodes-panel"
    >
      <div className="section-head">
        <div>
          <h3>Infraestructura temporal del trato</h3>
          <p className="muted-small">
            {allDestroyed
              ? "Sin rastro al terminar: los 3 nodos temporales fueron borrados y eliminados por completo."
              : isWiping
                ? "Borrando infraestructura temporal... sin rastro"
                : "Esta cámara privada vive solo en memoria temporal y se autodestruye al terminar o cancelar el trato."}
          </p>
        </div>
        <span
          className={`pill ${
            allDestroyed
              ? "pill-neutral"
              : isWiping
                ? "pill-amber"
                : "pill-green"
          }`}
        >
          {allDestroyed
            ? "Sin rastro"
            : isWiping
              ? "Borrando memoria"
              : "Cámara privada activa"}
        </span>
      </div>

      <div className="nodes-grid">
        {nodes.map((node) => {
          const statusLabel = getEphemeralNodeStatusLabel(node.status);
          return (
            <article
              key={node.partyId}
              className={`node-card node-status-${node.status}`}
              data-testid={`ephemeral-node-${node.partyId}`}
              data-status={node.status}
            >
              <div className="node-card-top">
                <span className="node-title">
                  Nodo temporal {node.partyId + 1}
                </span>
                <span className={`status-dot dot-${node.status}`} aria-hidden="true" />
              </div>
              <p className="node-state-label">{statusLabel}</p>
              <p className="node-caption">
                {node.status === "pending" && "Se encenderá al aceptar el acuerdo."}
                {node.status === "active" &&
                  (node.mpcVerified
                    ? "Verificación privada automática completada."
                    : "Operando exclusivamente en memoria temporal.")}
                {node.status === "wiping" &&
                  "Limpiando memoria y cerrando la sesión temporal..."}
                {node.status === "destroyed" &&
                  "Memoria borrada y nodo eliminado permanentemente."}
              </p>
            </article>
          );
        })}
      </div>

      {allDestroyed && destroyedAt && (
        <p className="muted-small destroyed-timestamp">
          Cierre sin rastro confirmado el{" "}
          {new Date(destroyedAt).toLocaleString("es-ES")}.
        </p>
      )}
    </section>
  );
}
