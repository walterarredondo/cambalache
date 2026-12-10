import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { afterEach, describe, expect, it } from "vitest";
import { App } from "../App";
import { DEMO_DEV_ADDRESSES, DemoCambalacheApiClient } from "../api/client";

afterEach(() => {
  cleanup();
});

describe("Acceso sin custodia (/ingresar) y asistente de creación (/tratos/nuevo)", () => {
  it("permite iniciar sesión con cuenta de prueba (SIWE real) y crear un trato en un solo formulario", async () => {
    const user = userEvent.setup();
    const demoApi = new DemoCambalacheApiClient({ destructionStepDelayMs: 0 });

    render(
      <MemoryRouter initialEntries={["/ingresar"]}>
        <App providerProps={{ apiClient: demoApi }} />
      </MemoryRouter>
    );

    // Opciones principales presentes en /ingresar
    expect(
      await screen.findByRole("button", {
        name: /Conectar Tangem Wallet \(tarjeta física\)/i,
      })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Conectar billetera del navegador/i })
    ).toBeInTheDocument();
    expect(screen.getByTestId("dev-wallets-section")).toBeInTheDocument();

    // Entra como Ana usando DevAnvilAdapter real + firma SIWE verificada
    await user.click(screen.getByRole("button", { name: /Ana\s*Compradora/i }));

    // Aterriza en "/" ("Mis tratos") con un nombre amable por defecto
    await screen.findByRole("heading", { level: 1, name: /Mis tratos/i });
    expect(screen.getAllByText(/^Ana\b/).length).toBeGreaterThan(0);

    // Navega a /tratos/nuevo
    await user.click(screen.getAllByRole("link", { name: /Nuevo trato/i })[0]!);
    await screen.findByTestId("new-deal-form");

    // Mapeo automático: Un bien -> pago_con_garantia, Un servicio -> garantia_mutua, Intercambio -> intercambio
    const modeLabel = screen.getByTestId("settlement-mode-label");
    await user.click(screen.getByRole("button", { name: /Un servicio/i }));
    expect(modeLabel).toHaveTextContent("Garantía mutua de cumplimiento");
    await user.click(screen.getByRole("button", { name: /Intercambio directo de activos/i }));
    expect(modeLabel).toHaveTextContent("Intercambio directo simultáneo");
    await user.click(screen.getByRole("button", { name: /Un bien/i }));
    expect(modeLabel).toHaveTextContent("Pago protegido con garantía de entrega");

    await user.type(screen.getByLabelText(/Nombre del trato/i), "Bicicleta de ruta revisada por taller");
    await user.type(screen.getByLabelText(/Detalles/i), "Bicicleta talla M con revisión completa.");
    await user.type(
      screen.getByLabelText(/Qué debe comprobar el Verificador/i),
      "El taller confirmó frenos y cuadro en perfecto estado."
    );

    // Plazos disponibles
    expect(screen.getByRole("radio", { name: /3 min \(prueba\)/i })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /2 horas/i })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /24 horas/i })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /3 días/i })).toBeInTheDocument();

    // Selecciona 24 horas y crea el trato
    await user.click(screen.getByRole("radio", { name: /24 horas/i }));
    await user.click(screen.getByRole("button", { name: /^Crear trato$/i }));

    // Navega a /tratos/:id y muestra el progreso de 6 pasos
    await screen.findByTestId("deal-timeline");
    expect(
      screen.getByRole("heading", { level: 1, name: /Bicicleta de ruta revisada por taller/i })
    ).toBeInTheDocument();
    expect(screen.getByTestId("deal-timeline").querySelectorAll("li")).toHaveLength(6);

    const deals = await demoApi.listDeals();
    const created = deals.find(
      (d) => d.title === "Bicicleta de ruta revisada por taller" && d.state === "DRAFT"
    );
    expect(created).toBeDefined();
    expect(created?.settlementMode).toBe("pago_con_garantia");
    expect(created?.timelockDurationSecs).toBe(86400);
    expect(created?.partyA).toBe(DEMO_DEV_ADDRESSES.ana);
    expect(created?.partyB).toBe(DEMO_DEV_ADDRESSES.beto);
    expect(created?.verifier).toBe(DEMO_DEV_ADDRESSES.carlos);
  });
});
