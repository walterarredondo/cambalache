import { act, cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "../App";
import { DEMO_DEV_ADDRESSES, DemoCambalacheApiClient } from "../api/client";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("Flujo local XSS/E2EE y panel en vivo delete(self) (CAMB-PRIN-006, UI-FLOW-001, UI-FLOW-003)", () => {
  it("envía solo sobres cifrados E2EE desde el navegador (nunca el secreto en claro) y completa verificación privada", async () => {
    const user = userEvent.setup();
    const anaUser = {
      address: DEMO_DEV_ADDRESSES.ana,
      displayName: "Ana (Compradora)",
      createdAt: new Date().toISOString(),
    };

    const demoApi = new DemoCambalacheApiClient({
      initialUser: anaUser,
      destructionStepDelayMs: 0,
    });
    const submitShareSpy = vi.spyOn(demoApi, "submitEncryptedShare");

    render(
      <MemoryRouter initialEntries={["/tratos/trato-web-02"]}>
        <App
          providerProps={{
            apiClient: demoApi,
            initialUser: anaUser,
          }}
        />
      </MemoryRouter>
    );

    await screen.findByText(/Diseño e instalación de sitio web/i);
    await user.click(
      screen.getByRole("button", {
        name: /Completar preparación de ambas partes \(demo\)/i,
      })
    );

    await screen.findByRole("button", { name: /Proteger mis fondos ahora/i });

    // 2 piernas x 3 nodos temporales = 6 sobres cifrados E2EE enviados
    expect(submitShareSpy).toHaveBeenCalledTimes(6);
    for (const call of submitShareSpy.mock.calls) {
      const payload = call[2];
      expect(payload.e2eeEphemeralPubkey).toMatch(/^[0-9a-f]{64}$/);
      expect(payload.nonce).toMatch(/^[0-9a-f]{24}$/);
      expect(payload.ciphertext).toMatch(/^[0-9a-f]{96}$/);
      expect("preimage" in payload).toBe(false);
    }
  });

  it("transiciona en vivo por SSE las 3 tarjetas de nodos temporales: Activo -> Borrando memoria -> Destruido y eliminado", async () => {
    const anaUser = {
      address: DEMO_DEV_ADDRESSES.ana,
      displayName: "Ana (Compradora)",
      createdAt: new Date().toISOString(),
    };

    const demoApi = new DemoCambalacheApiClient({
      initialUser: anaUser,
      destructionStepDelayMs: 10,
    });

    render(
      <MemoryRouter initialEntries={["/tratos/trato-auto-01"]}>
        <App
          providerProps={{
            apiClient: demoApi,
            initialUser: anaUser,
          }}
        />
      </MemoryRouter>
    );

    await screen.findByTestId("ephemeral-nodes-panel");

    // Estado inicial: los 3 nodos temporales están "Activo"
    for (const partyId of [0, 1, 2] as const) {
      const card = screen.getByTestId(`ephemeral-node-${partyId}`);
      expect(card).toHaveAttribute("data-status", "active");
      expect(card).toHaveTextContent(`Nodo temporal ${partyId + 1}`);
      expect(card).toHaveTextContent("Activo");
    }

    // Emitimos evento SSE intermedio "Borrando memoria" en los 3 nodos
    const currentDeal = await demoApi.getDeal("trato-auto-01");
    await act(async () => {
      demoApi.emitSseEvent({
        type: "AHB_NODE_SELF_DESTRUCTING",
        dealId: currentDeal.id,
        timestamp: new Date().toISOString(),
        partyId: 0,
        deal: {
          ...currentDeal,
          state: "DELETING_SELF",
          nodes: currentDeal.nodes.map((node) => ({
            ...node,
            status: "wiping",
          })),
        },
      });
    });

    for (const partyId of [0, 1, 2] as const) {
      const card = screen.getByTestId(`ephemeral-node-${partyId}`);
      expect(card).toHaveAttribute("data-status", "wiping");
      expect(card).toHaveTextContent("Borrando memoria");
    }
    expect(
      within(screen.getByTestId("ephemeral-nodes-panel")).getByText(
        /Borrando infraestructura temporal\.\.\. sin rastro/i
      )
    ).toBeInTheDocument();

    // Ahora ejecutamos la secuencia real `delete(self)` del cliente demo hasta DESTROYED
    await act(async () => {
      await demoApi.runDestructionSequence("trato-auto-01", 0);
    });

    for (const partyId of [0, 1, 2] as const) {
      const card = screen.getByTestId(`ephemeral-node-${partyId}`);
      expect(card).toHaveAttribute("data-status", "destroyed");
      expect(card).toHaveTextContent("Destruido y eliminado");
    }
    expect(
      screen.getByText(
        /Sin rastro al terminar: los 3 nodos temporales fueron borrados y eliminados por completo/i
      )
    ).toBeInTheDocument();
  });
});
