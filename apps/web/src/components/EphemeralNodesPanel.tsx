import React from "react";
import { getEphemeralNodeStatusLabel } from "../lib/human-copy";
import type { DealState, EphemeralNodeInfo } from "../types/cambalache";

export interface EphemeralNodesPanelProps {
  nodes: readonly EphemeralNodeInfo[];
  dealState: DealState;
  destroyedAt?: string;
}

/**
 * Sala privada temporal del trato y su borrado en vivo (`CAMB-PRIN-006`, `UI-FLOW-003`).
 * Los 3 nodos temporales pasan de Activo -> Borrando memoria -> Destruido y eliminado.
 */
export function EphemeralNodesPanel({
  nodes,
  dealState,
  destroyedAt,
}: EphemeralNodesPanelProps): React.ReactElement {
  const isWiping = dealState === "DELETING_SELF" || nodes.some((n) => n.status === "wiping");
  const allDestroyed =
    dealState === "DESTROYED" || (nodes.length > 0 && nodes.every((n) => n.status === "destroyed"));

  return (
    <section
      className={`card ephemeral-panel ${allDestroyed ? "ephemeral-panel-destroyed" : ""}`}
      data-testid="ephemeral-nodes-panel"
    >
      <div className="section-head">
        <div>
          <h3>Sala privada temporal</h3>
          <p className="muted-small">
            {allDestroyed
              ? "Sin rastro al terminar: los 3 nodos temporales fueron borrados y eliminados."
              : isWiping
                ? "Borrando infraestructura temporal... sin rastro"
                : "Existe solo para este trato, vive en memoria y se autodestruye al terminar."}
          </p>
        </div>
        <span className={`pill ${allDestroyed ? "pill-muted" : isWiping ? "pill-amber" : "pill-info"}`}>
          {allDestroyed ? "Sin rastro" : isWiping ? "Borrando" : "Activa"}
        </span>
      </div>

      <div className="nodes-grid">
        {nodes.map((node) => (
          <article
            key={node.partyId}
            className={`node-card node-status-${node.status}`}
            data-testid={`ephemeral-node-${node.partyId}`}
            data-status={node.status}
          >
            <div className="node-card-top">
              <span className="node-title">Nodo temporal {node.partyId + 1}</span>
              <span className={`status-dot dot-${node.status}`} aria-hidden="true" />
            </div>
            <p className="node-state-label">{getEphemeralNodeStatusLabel(node.status)}</p>
          </article>
        ))}
      </div>

      {allDestroyed && destroyedAt && (
        <p className="muted-small destroyed-timestamp">
          Borrado confirmado el {new Date(destroyedAt).toLocaleString("es-ES")}.
        </p>
      )}
    </section>
  );
}
