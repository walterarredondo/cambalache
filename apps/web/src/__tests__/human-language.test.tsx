import {
  FORBIDDEN_UI_JARGON_REGEX,
  HUMAN_NFC_PROMPTS,
  OnChainLockStatus,
  type WalletInteractionState,
} from "@cambalache/wallet";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { afterEach, describe, expect, it } from "vitest";
import { App } from "../App";
import { DEMO_DEV_ADDRESSES, DemoCambalacheApiClient } from "../api/client";
import type { DealRecord, DealState } from "../types/cambalache";

const STRICT_FORBIDDEN_REGEX =
  /\b(preimage|hashlock|htlc|timelock|beaver|xss|mpc|eip-712|bytes32|keccak|sha-256|personal_sign|eth_sendtransaction|caip-10|apdu)\b/i;

afterEach(() => {
  cleanup();
});

function assertNoForbiddenJargon(container: HTMLElement, contextLabel: string): void {
  const visibleText = container.textContent ?? "";
  const match = visibleText.match(STRICT_FORBIDDEN_REGEX);
  expect(
    match,
    `Se encontró jerga prohibida (${match?.[0] ?? ""}) en "${contextLabel}"`
  ).toBeNull();
  expect(visibleText).not.toMatch(FORBIDDEN_UI_JARGON_REGEX);
}

function createSampleDealWithState(state: DealState): DealRecord {
  const nowSec = Math.floor(Date.now() / 1000);
  const nowIso = new Date().toISOString();
  const nodeStatus =
    state === "DRAFT"
      ? "pending"
      : state === "DELETING_SELF"
        ? "wiping"
        : state === "DESTROYED"
          ? "destroyed"
          : "active";

  return {
    id: `trato-lang-${state.toLowerCase()}`,
    kind: "bien",
    settlementMode: "pago_con_garantia",
    title: "Automóvil sedán revisado por Taller Mecánico Central",
    description: "Entrega de vehículo revisado con llaves y factura original.",
    verificationCondition:
      "El taller mecánico aprobó la inspección y se entregaron llaves y documentos.",
    partyA: DEMO_DEV_ADDRESSES.ana,
    partyAAlias: "Ana (Compradora)",
    partyB: DEMO_DEV_ADDRESSES.beto,
    partyBAlias: "Beto (Vendedor)",
    verifier: DEMO_DEV_ADDRESSES.carlos,
    verifierAlias: "Carlos (Verificador)",
    chainId: 31337,
    rpcUrl: "http://127.0.0.1:8545",
    htlcContractAddress: "0x5FbDB2315678afecb367f032d93F642f64180aa3",
    legA: {
      token: "0x0000000000000000000000000000000000000000",
      tokenSymbol: "ETH",
      tokenDecimals: 18,
      amountWei: "1000000000000000000",
      sender: DEMO_DEV_ADDRESSES.ana,
      recipient: DEMO_DEV_ADDRESSES.beto,
      timelockUnix: nowSec + 3600,
      hashlock:
        "0x6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b",
      lockId:
        "0x1111111111111111111111111111111111111111111111111111111111111111",
      txHash:
        "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
      sharesSubmitted: state !== "DRAFT" && state !== "AHB_READY",
      funded:
        state !== "DRAFT" &&
        state !== "AHB_READY" &&
        state !== "SHARES_PENDING" &&
        state !== "MPC_VERIFYING" &&
        state !== "FUNDING_PENDING",
      claimed: state === "DESTROYED",
      refunded: false,
    },
    legB: {
      token: "0x0000000000000000000000000000000000000000",
      tokenSymbol: "ETH",
      tokenDecimals: 18,
      amountWei: "200000000000000000",
      sender: DEMO_DEV_ADDRESSES.beto,
      recipient: DEMO_DEV_ADDRESSES.beto,
      timelockUnix: nowSec + 3720,
      hashlock:
        "0xd4735e3a265e16eee03f59718b9b5d03019c07d8b6c51f90da3a666eec13ab35",
      lockId:
        "0x2222222222222222222222222222222222222222222222222222222222222222",
      txHash:
        "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
      sharesSubmitted: state !== "DRAFT" && state !== "AHB_READY",
      funded:
        state !== "DRAFT" &&
        state !== "AHB_READY" &&
        state !== "SHARES_PENDING" &&
        state !== "MPC_VERIFYING" &&
        state !== "FUNDING_PENDING",
      claimed: state === "DESTROYED",
      refunded: false,
    },
    timelockDurationSecs: 3600,
    guaranteeExtraSecs: 120,
    state,
    verdictDecision:
      state === "APPROVED" || state === "RELEASED" || state === "DESTROYED"
        ? 1
        : state === "REJECTED"
          ? 2
          : undefined,
    mpcVerified: state !== "DRAFT" && state !== "AHB_READY",
    nodes: ([0, 1, 2] as const).map((partyId) => ({
      partyId,
      label: `Nodo temporal ${partyId + 1}`,
      containerId: `cambalache-ahb-demo01-n${partyId}`,
      x25519Pubkey: "11".repeat(32),
      ed25519Pubkey: "22".repeat(32),
      status: nodeStatus,
      mpcVerified: state !== "DRAFT" && state !== "AHB_READY",
    })),
    createdAt: nowIso,
    updatedAt: nowIso,
    destroyedAt: state === "DESTROYED" ? nowIso : undefined,
  };
}

describe("Lenguaje humano estricto (UI-LANG-001) y acordeón de honestidad técnica (UI-LANG-002)", () => {
  it("UI-LANG-001: las 6 rutas principales, estados del trato y banner NFC de Tangem tienen CERO jerga criptográfica prohibida", async () => {
    const user = userEvent.setup();

    const nfcStateStep1: WalletInteractionState = {
      status: "awaiting_nfc_tap",
      provider: "tangem_wc",
      humanPrompt: HUMAN_NFC_PROMPTS.approveErc20Step1,
      step: { current: 1, total: 2 },
      startedAtMs: Date.now(),
      timeoutMs: 180_000,
    };

    const anaUser = {
      address: DEMO_DEV_ADDRESSES.ana,
      displayName: "Ana (Compradora)",
      createdAt: new Date().toISOString(),
    };
    const carlosUser = {
      address: DEMO_DEV_ADDRESSES.carlos,
      displayName: "Carlos (Verificador)",
      createdAt: new Date().toISOString(),
    };

    // 1. /ingresar (incluyendo QR de Tangem + banner awaiting_nfc_tap)
    {
      const demoApi = new DemoCambalacheApiClient();
      const { container } = render(
        <MemoryRouter initialEntries={["/ingresar"]}>
          <App
            providerProps={{
              apiClient: demoApi,
              initialWalletState: nfcStateStep1,
            }}
          />
        </MemoryRouter>
      );
      await screen.findByText(/Ingresa a Cambalache/i);
      expect(screen.getByTestId("nfc-tap-banner")).toBeInTheDocument();
      assertNoForbiddenJargon(container, "/ingresar con banner NFC");

      await user.click(
        screen.getByRole("button", {
          name: /Conectar Tangem Wallet \(tarjeta física\)/i,
        })
      );
      await screen.findByTestId("tangem-qr-panel");
      assertNoForbiddenJargon(container, "/ingresar con panel QR Tangem");
      cleanup();
    }

    // 2. / ("Mis tratos": en curso y terminados)
    {
      const demoApi = new DemoCambalacheApiClient({ initialUser: anaUser });
      const { container } = render(
        <MemoryRouter initialEntries={["/"]}>
          <App
            providerProps={{
              apiClient: demoApi,
              initialUser: anaUser,
            }}
          />
        </MemoryRouter>
      );
      await screen.findByText(/Automóvil sedán revisado por Taller Mecánico Central/i);
      assertNoForbiddenJargon(container, "/ tratos en curso");

      await user.click(screen.getByRole("button", { name: /Ver tratos terminados/i }));
      await screen.findByText(/Bicicleta de ruta revisada por taller/i);
      assertNoForbiddenJargon(container, "/ tratos terminados");
      cleanup();
    }

    // 2b. /como-funciona: recorrido animado completo en ambos desenlaces
    {
      const { container } = render(
        <MemoryRouter initialEntries={["/como-funciona"]}>
          <App providerProps={{ apiClient: new DemoCambalacheApiClient({ initialUser: anaUser }), initialUser: anaUser }} />
        </MemoryRouter>
      );
      await screen.findByTestId("how-it-works");
      for (const outcome of [/Si Carlos aprueba/i, /Si Carlos rechaza/i]) {
        await user.click(screen.getByRole("button", { name: outcome }));
        for (let i = 1; i <= 6; i++) {
          await user.click(screen.getByRole("tab", { name: new RegExp(`Paso ${i}:`) }));
          assertNoForbiddenJargon(container, `/como-funciona paso ${i} ${outcome}`);
          expect(container.textContent ?? "").not.toMatch(/cu[aá]ntic|quantum/i);
        }
      }
      cleanup();
    }

    // 3. /tratos/nuevo (formulario completo y los 3 tipos de trato)
    {
      const demoApi = new DemoCambalacheApiClient({ initialUser: anaUser });
      const { container } = render(
        <MemoryRouter initialEntries={["/tratos/nuevo"]}>
          <App
            providerProps={{
              apiClient: demoApi,
              initialUser: anaUser,
            }}
          />
        </MemoryRouter>
      );
      await screen.findByTestId("new-deal-form");
      assertNoForbiddenJargon(container, "/tratos/nuevo");

      await user.click(screen.getByRole("button", { name: /Usar un ejemplo/i }));
      assertNoForbiddenJargon(container, "/tratos/nuevo con ejemplo");

      for (const kind of [/Un servicio/i, /Intercambio directo de activos/i]) {
        await user.click(screen.getByRole("button", { name: kind }));
        assertNoForbiddenJargon(container, `/tratos/nuevo tipo ${kind}`);
      }
      cleanup();
    }

    // 4. /tratos/:id en TODOS los estados del ciclo de vida + banner awaiting_nfc_tap (acordeón cerrado)
    const allDealStates: DealState[] = [
      "DRAFT",
      "AHB_READY",
      "SHARES_PENDING",
      "MPC_VERIFYING",
      "FUNDING_PENDING",
      "AWAITING_VERIFIER",
      "RELEASED",
      "REJECTED",
      "EXPIRED",
      "DELETING_SELF",
      "DESTROYED",
    ];

    for (const dealState of allDealStates) {
      const demoApi = new DemoCambalacheApiClient({
        initialUser: anaUser,
        seedInitialDeals: false,
      });
      const deal = createSampleDealWithState(dealState);
      demoApi.seedCustomDeal(deal);

      const { container } = render(
        <MemoryRouter initialEntries={[`/tratos/${deal.id}`]}>
          <App
            providerProps={{
              apiClient: demoApi,
              initialUser: anaUser,
              initialWalletState: nfcStateStep1,
            }}
          />
        </MemoryRouter>
      );
      await screen.findByTestId("deal-timeline");
      // Verifica que el acordeón técnico empieza CERRADO
      expect(screen.queryByTestId("technical-details-body")).not.toBeInTheDocument();
      assertNoForbiddenJargon(container, `/tratos/:id estado=${dealState}`);
      cleanup();
    }

    // 5. /tratos/:id/verificar (incluyendo diálogo de confirmación y banner NFC)
    {
      const demoApi = new DemoCambalacheApiClient({ initialUser: carlosUser });
      const { container } = render(
        <MemoryRouter initialEntries={["/tratos/trato-auto-01/verificar"]}>
          <App
            providerProps={{
              apiClient: demoApi,
              initialUser: carlosUser,
              initialWalletState: {
                ...nfcStateStep1,
                humanPrompt: HUMAN_NFC_PROMPTS.signVerdict,
                step: undefined,
              },
            }}
          />
        </MemoryRouter>
      );
      await screen.findByTestId("verdict-decision-buttons");
      assertNoForbiddenJargon(container, "/tratos/:id/verificar");

      await user.click(screen.getByRole("button", { name: /Aprobar entrega/i }));
      await screen.findByTestId("verdict-confirm-dialog");
      assertNoForbiddenJargon(container, "/tratos/:id/verificar diálogo confirmación");
      cleanup();
    }

    // 6. /recuperar (incluyendo resultado consultado en cadena y panel de cobro abierto)
    {
      const nowSec = Math.floor(Date.now() / 1000);
      const { container } = render(
        <MemoryRouter initialEntries={["/recuperar"]}>
          <App
            recoverProps={{
              lockReader: async () => ({
                chainTimestampSec: nowSec + 60,
                lock: {
                  sender: DEMO_DEV_ADDRESSES.ana,
                  recipient: DEMO_DEV_ADDRESSES.beto,
                  token: "0x0000000000000000000000000000000000000000",
                  amount: 1_000_000_000_000_000_000n,
                  hashlock:
                    "0x6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b",
                  timelock: BigInt(nowSec),
                  status: OnChainLockStatus.LOCKED,
                },
              }),
            }}
          />
        </MemoryRouter>
      );
      await screen.findByTestId("recover-page");
      await user.type(
        screen.getByLabelText(/Dirección del contrato de respaldo/i),
        "0x5FbDB2315678afecb367f032d93F642f64180aa3"
      );
      await user.type(
        screen.getByLabelText(/Código del depósito/i),
        "0x1111111111111111111111111111111111111111111111111111111111111111"
      );
      await user.click(
        screen.getByRole("button", { name: /Consultar depósito en la red/i })
      );
      await screen.findByTestId("onchain-lock-result");
      await user.click(
        screen.getByRole("button", { name: /Tengo mi código de liberación/i })
      );
      assertNoForbiddenJargon(container, "/recuperar completo");
      cleanup();
    }
  }, 15_000);

  it("UI-LANG-002: al abrir explícitamente el acordeón 'Detalles técnicos y honestidad técnica' se muestra la explicación CAMB-PRIN-008", async () => {
    const user = userEvent.setup();
    const anaUser = {
      address: DEMO_DEV_ADDRESSES.ana,
      displayName: "Ana (Compradora)",
      createdAt: new Date().toISOString(),
    };
    const demoApi = new DemoCambalacheApiClient({ initialUser: anaUser });

    const { container } = render(
      <MemoryRouter initialEntries={["/tratos/trato-bici-03"]}>
        <App
          providerProps={{
            apiClient: demoApi,
            initialUser: anaUser,
          }}
        />
      </MemoryRouter>
    );

    await screen.findByTestId("technical-details-accordion");
    const trigger = screen.getByRole("button", {
      name: /Detalles técnicos y honestidad técnica/i,
    });

    // Cerrado por defecto -> cumple UI-LANG-001
    expect(trigger).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByTestId("technical-details-body")).not.toBeInTheDocument();
    assertNoForbiddenJargon(container, "/tratos/trato-bici-03 cerrado");

    // Al abrir explícitamente -> aparece honestidad técnica CAMB-PRIN-008
    await user.click(trigger);
    expect(trigger).toHaveAttribute("aria-expanded", "true");
    const body = await screen.findByTestId("technical-details-body");
    expect(body).toHaveTextContent(/MPC de SHA-256/i);
    expect(body).toHaveTextContent(/Funciona hoy/i);
    expect(body).toHaveTextContent(/En desarrollo \(WIP\)/i);
    expect(body).toHaveTextContent(/Tangem/i);
    // Sin promesas de resistencia cuántica (CAMB-PRIN-008 enmendado, UI-LANG-002)
    expect(body.textContent ?? "").not.toMatch(/cu[aá]ntic|quantum/i);
    expect(body).toHaveTextContent(/cambalache-ahb-/i);
    expect(body).toHaveTextContent(/CambalacheHTLC\.sol/i);
  });
});
