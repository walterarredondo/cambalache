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
  it("permite iniciar sesión con cuenta de pruebas local (SIWE real), personalizar alias y crear un trato en 3 pasos", async () => {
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

    // Alias humano antes de entrar
    const aliasInput = screen.getByLabelText(
      /¿Cómo quieres que te llamen en tus tratos\?/i
    );
    await user.type(aliasInput, "Ana Sofía");

    // Entra como Ana (Compradora) usando DevAnvilAdapter real + firma SIWE verificada
    await user.click(screen.getByRole("button", { name: /Ana \(Compradora\)/i }));

    // Aterriza en "/" ("Mis tratos")
    await screen.findByRole("heading", { level: 1, name: /Mis tratos/i });
    expect(screen.getByText("Ana Sofía")).toBeInTheDocument();

    // Navega a /tratos/nuevo
    await user.click(
      screen.getAllByRole("link", { name: /Crear nuevo trato/i })[0]!
    );
    await screen.findByTestId("wizard-step-1");

    // Verifica mapeo automático: Un bien -> pago_con_garantia, Un servicio -> garantia_mutua, Intercambio -> intercambio
    await user.click(screen.getByRole("button", { name: /Un servicio/i }));
    expect(
      screen.getByText("Garantía mutua de cumplimiento")
    ).toBeInTheDocument();

    await user.click(
      screen.getByRole("button", { name: /Intercambio directo de activos/i })
    );
    expect(
      screen.getByText("Intercambio directo simultáneo")
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: /Un bien/i }));
    expect(
      screen.getByText("Pago protegido con garantía de entrega")
    ).toBeInTheDocument();

    // Paso 2
    await user.click(
      screen.getByRole("button", { name: /Continuar al paso 2/i })
    );
    await screen.findByTestId("wizard-step-2");
    await user.type(
      screen.getByLabelText(/Título del trato/i),
      "Bicicleta de ruta revisada por taller"
    );
    await user.type(
      screen.getByLabelText(/Descripción cotidiana/i),
      "Bicicleta talla M con revisión completa."
    );
    await user.type(
      screen.getByLabelText(/Condición clara de sí o no/i),
      "El taller confirmó frenos y cuadro en perfecto estado."
    );

    // Paso 3
    await user.click(
      screen.getByRole("button", { name: /Continuar al paso 3/i })
    );
    await screen.findByTestId("wizard-step-3");
    expect(screen.getByRole("radio", { name: /3 min \(prueba\)/i })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /2 horas/i })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /24 horas/i })).toBeInTheDocument();
    expect(screen.getByRole("radio", { name: /3 días/i })).toBeInTheDocument();

    // Selecciona 24 horas y crea el trato
    await user.click(screen.getByRole("radio", { name: /24 horas/i }));
    await user.click(
      screen.getByRole("button", { name: /Crear trato ahora/i })
    );

    // Navega a /tratos/:id y muestra la línea de tiempo de 6 pasos
    await screen.findByTestId("deal-timeline");
    expect(
      screen.getByRole("heading", {
        level: 1,
        name: /Bicicleta de ruta revisada por taller/i,
      })
    ).toBeInTheDocument();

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
