import { ANVIL_CHAIN_ID, DevAnvilAdapter } from "@cambalache/wallet";
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { afterEach, describe, expect, it } from "vitest";
import { App } from "../App";
import { DEMO_DEV_ADDRESSES, DemoCambalacheApiClient } from "../api/client";

afterEach(() => {
  cleanup();
});

describe("Pantalla estrictamente binaria del Verificador (UI-FLOW-002, CAMB-PRIN-005)", () => {
  it("muestra resumen, condición, cuenta regresiva y EXACTAMENTE dos botones de decisión (Aprobar entrega y Rechazar trato) firmando EIP-712", async () => {
    const user = userEvent.setup();
    const carlosUser = {
      address: DEMO_DEV_ADDRESSES.carlos,
      displayName: "Carlos (Verificador)",
      createdAt: new Date().toISOString(),
    };

    const demoApi = new DemoCambalacheApiClient({
      initialUser: carlosUser,
      destructionStepDelayMs: 0,
    });

    const verifierAdapter = new DevAnvilAdapter({
      devWalletsEnabled: true,
      accountIndex: 2, // Carlos (Verificador)
    });
    await verifierAdapter.connect({
      chainId: ANVIL_CHAIN_ID,
      rpcUrl: "http://127.0.0.1:8545",
    });

    render(
      <MemoryRouter initialEntries={["/tratos/trato-auto-01/verificar"]}>
        <App
          providerProps={{
            apiClient: demoApi,
            initialUser: carlosUser,
            initialWalletAdapter: verifierAdapter,
          }}
        />
      </MemoryRouter>
    );

    const decisionGroup = await screen.findByTestId("verdict-decision-buttons");
    const buttons = within(decisionGroup).getAllByRole("button");

    // Invariante estricto CAMB-PRIN-005 / UI-FLOW-002: exactamente 2 botones
    expect(buttons).toHaveLength(2);
    expect(buttons.map((b) => b.textContent?.trim())).toEqual([
      "Aprobar entrega",
      "Rechazar trato",
    ]);

    // Muestra resumen del bien, condición y tiempo restante
    expect(
      screen.getByText(/Automóvil sedán revisado por Taller Mecánico Central/i)
    ).toBeInTheDocument();
    expect(
      screen.getByText(/El taller mecánico confirmó revisión satisfactoria/i)
    ).toBeInTheDocument();
    expect(screen.getByTestId("verifier-countdown")).toBeInTheDocument();

    // Flujo de confirmación explícita y firma EIP-712 real verificada por el servidor demo
    await user.click(buttons[0]!);
    const dialog = await screen.findByTestId("verdict-confirm-dialog");
    expect(dialog).toHaveTextContent(/¿Confirmas aprobar entrega\?/i);

    await user.click(
      within(dialog).getByRole("button", { name: /Sí, firmar aprobación/i })
    );

    await screen.findByText(/Decisión registrada: Entrega aprobada/i);
    const updatedDeal = await demoApi.getDeal("trato-auto-01");
    expect(updatedDeal.state).toBe("RELEASED");
    expect(updatedDeal.verdictDecision).toBe(1);
  });

  it("permite rechazar el trato con firma EIP-712 binaria (decision=2) disparando destrucción inmediata", async () => {
    const user = userEvent.setup();
    const carlosUser = {
      address: DEMO_DEV_ADDRESSES.carlos,
      displayName: "Carlos (Verificador)",
      createdAt: new Date().toISOString(),
    };

    const demoApi = new DemoCambalacheApiClient({
      initialUser: carlosUser,
      destructionStepDelayMs: 0,
    });
    const verifierAdapter = new DevAnvilAdapter({
      devWalletsEnabled: true,
      accountIndex: 2,
    });
    await verifierAdapter.connect({
      chainId: ANVIL_CHAIN_ID,
      rpcUrl: "http://127.0.0.1:8545",
    });

    render(
      <MemoryRouter initialEntries={["/tratos/trato-auto-01/verificar"]}>
        <App
          providerProps={{
            apiClient: demoApi,
            initialUser: carlosUser,
            initialWalletAdapter: verifierAdapter,
          }}
        />
      </MemoryRouter>
    );

    const decisionGroup = await screen.findByTestId("verdict-decision-buttons");
    await user.click(
      within(decisionGroup).getByRole("button", { name: /Rechazar trato/i })
    );

    const dialog = await screen.findByTestId("verdict-confirm-dialog");
    await user.click(
      within(dialog).getByRole("button", { name: /Sí, firmar rechazo/i })
    );

    await screen.findByText(/Decisión registrada: Trato rechazado/i);
    const updatedDeal = await demoApi.getDeal("trato-auto-01");
    expect(updatedDeal.verdictDecision).toBe(2);
    expect(["REJECTED", "DELETING_SELF", "DESTROYED"]).toContain(
      updatedDeal.state
    );
  });
});
