import {
  OnChainLockStatus,
  type WalletAdapter,
  type WalletInteractionState,
} from "@cambalache/wallet";
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MemoryRouter } from "react-router-dom";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "../App";
import { DEMO_DEV_ADDRESSES, DemoCambalacheApiClient } from "../api/client";
import {
  buildRecoveryBackup,
  getRecoveryBackupFilename,
  parseRecoveryBackup,
  serializeRecoveryBackup,
} from "../lib/backup";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

function createMockConnectedWallet(address: `0x${string}`): {
  adapter: WalletAdapter;
  refundSpy: ReturnType<typeof vi.fn>;
  claimSpy: ReturnType<typeof vi.fn>;
} {
  const state: WalletInteractionState = {
    status: "connected",
    address,
    chainId: 8453,
    provider: "tangem_wc",
  };
  const refundSpy = vi.fn(async () => ({
    txHash:
      "0x9999999999999999999999999999999999999999999999999999999999999999" as const,
  }));
  const claimSpy = vi.fn(async () => ({
    txHash:
      "0x8888888888888888888888888888888888888888888888888888888888888888" as const,
  }));

  const adapter: WalletAdapter = {
    kind: "tangem_wc",
    getState: () => state,
    subscribe: () => () => {},
    connect: async () => ({ address, chainId: 8453 }),
    disconnect: async () => {},
    ensureChain: async () => {},
    signSiweMessage: async () => "0x01",
    signVerdict: async () => "0x02",
    lockNative: async () => ({
      txHash: "0x03",
      lockId:
        "0x1111111111111111111111111111111111111111111111111111111111111111",
    }),
    lockERC20: async () => ({
      txHash: "0x04",
      lockId:
        "0x1111111111111111111111111111111111111111111111111111111111111111",
    }),
    claim: claimSpy,
    refund: refundSpy,
  };

  return { adapter, refundSpy, claimSpy };
}

describe("Respaldo local sin secretos (UI-REC-001) y recuperación autónoma /recuperar sin servidor (UI-REC-002)", () => {
  it("UI-REC-001: respaldo-trato-<id>.json contiene los campos exigidos y jamás claves privadas ni secretos ajenos", async () => {
    const anaUser = {
      address: DEMO_DEV_ADDRESSES.ana,
      displayName: "Ana (Compradora)",
      createdAt: new Date().toISOString(),
    };
    const demoApi = new DemoCambalacheApiClient({ initialUser: anaUser });
    const deal = await demoApi.getDeal("trato-auto-01");

    const backup = buildRecoveryBackup({ deal, leg: deal.legA });
    expect(getRecoveryBackupFilename(deal.id)).toBe(
      "respaldo-trato-trato-auto-01.json"
    );

    const serialized = serializeRecoveryBackup(backup);
    const parsed = parseRecoveryBackup(serialized);

    expect(parsed).toMatchObject({
      chainId: deal.chainId,
      rpcUrl: deal.rpcUrl,
      htlcContractAddress: deal.htlcContractAddress,
      lockId: deal.legA.lockId,
      hashlock: deal.legA.hashlock,
      timelock: deal.legA.timelockUnix,
      sender: deal.legA.sender,
      recipient: deal.legA.recipient,
      token: deal.legA.token,
      amount: deal.legA.amountWei,
    });

    // Ningún campo de secreto ni clave privada existe en el JSON generado
    const lowerJson = serialized.toLowerCase();
    expect(lowerJson).not.toContain("preimage");
    expect(lowerJson).not.toContain("privatekey");
    expect(lowerJson).not.toContain("mnemonic");
    expect(lowerJson).not.toContain("xssshare");

    // Y parseRecoveryBackup rechaza archivos que intenten inyectar secretos
    const poisoned = JSON.stringify({
      ...parsed,
      preimage: "0x".padEnd(66, "a"),
    });
    expect(() => parseRecoveryBackup(poisoned)).toThrow(
      /campos sensibles no permitidos/i
    );
  });

  it("UI-REC-002: /recuperar funciona 100% cuando el backend falla con TypeError: Failed to fetch, consultando solo el RPC", async () => {
    const user = userEvent.setup();
    const backendFetchAttempts: string[] = [];

    // Simula servidor Cambalache completamente caído / inalcanzable
    vi.spyOn(globalThis, "fetch").mockImplementation(async (input) => {
      const url = typeof input === "string" ? input : input.toString();
      if (url.includes("/api/v1/")) {
        backendFetchAttempts.push(url);
      }
      throw new TypeError("Failed to fetch");
    });

    const expiredTimelock = Math.floor(Date.now() / 1000) - 300;
    const sampleLockId =
      "0x1111111111111111111111111111111111111111111111111111111111111111" as const;
    const sampleContract =
      "0x5FbDB2315678afecb367f032d93F642f64180aa3" as const;
    const sampleHashlock =
      "0x6b86b273ff34fce19d6b804eff5a3f5747ada4eaa22f1d49c01e52ddb7875b4b" as const;

    const backupJson = serializeRecoveryBackup({
      schemaVersion: 1,
      dealId: "trato-sin-servidor",
      dealTitle: "Bicicleta de ruta revisada por taller",
      exportedAt: new Date().toISOString(),
      chainId: 8453,
      rpcUrl: "https://mainnet.base.org",
      htlcContractAddress: sampleContract,
      lockId: sampleLockId,
      hashlock: sampleHashlock,
      timelock: expiredTimelock,
      sender: DEMO_DEV_ADDRESSES.ana,
      recipient: DEMO_DEV_ADDRESSES.beto,
      token: "0x0000000000000000000000000000000000000000",
      amount: "500000000000000000",
    });

    const lockReaderSpy = vi.fn(async () => ({
      chainTimestampSec: expiredTimelock + 600,
      lock: {
        sender: DEMO_DEV_ADDRESSES.ana,
        recipient: DEMO_DEV_ADDRESSES.beto,
        token: "0x0000000000000000000000000000000000000000" as const,
        amount: 500_000_000_000_000_000n,
        hashlock: sampleHashlock,
        timelock: BigInt(expiredTimelock),
        status: OnChainLockStatus.LOCKED,
      },
    }));

    const { adapter, refundSpy, claimSpy } = createMockConnectedWallet(
      DEMO_DEV_ADDRESSES.ana
    );

    render(
      <MemoryRouter initialEntries={["/recuperar"]}>
        <App
          recoverProps={{
            lockReader: lockReaderSpy,
            walletAdapterOverride: adapter,
          }}
        />
      </MemoryRouter>
    );

    await screen.findByRole("heading", {
      level: 1,
      name: /Recuperar fondos sin servidor/i,
    });
    // Ambas opciones de billetera están presentes (Tangem y navegador)
    expect(
      screen.getByRole("button", {
        name: /Conectar Tangem Wallet \(tarjeta física\)/i,
      })
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: /Conectar billetera del navegador/i })
    ).toBeInTheDocument();

    // Subir archivo respaldo-trato.json
    const fileInput = screen.getByLabelText(/Subir archivo respaldo-trato\.json/i);
    const backupFile = new File([backupJson], "respaldo-trato-trato-sin-servidor.json", {
      type: "application/json",
    });
    Object.defineProperty(backupFile, "text", {
      value: async () => backupJson,
    });
    await user.upload(fileInput, backupFile);

    await screen.findByText(
      /Respaldo cargado: «Bicicleta de ruta revisada por taller»/i
    );

    // Consultar estado directamente contra el RPC
    await user.click(
      screen.getByRole("button", { name: /Consultar depósito en la red/i })
    );
    await screen.findByTestId("onchain-lock-result");
    expect(lockReaderSpy).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId("recover-countdown")).toHaveTextContent(
      /Plazo cumplido/i
    );

    // Ejecutar recuperación directa on-chain (`refund`)
    const refundBtn = screen.getByRole("button", {
      name: /Recuperar mis fondos ahora/i,
    });
    expect(refundBtn).toBeEnabled();
    await user.click(refundBtn);

    expect(refundSpy).toHaveBeenCalledWith({
      contractAddress: sampleContract,
      chainId: 8453,
      rpcUrl: "https://mainnet.base.org",
      lockId: sampleLockId,
    });
    await screen.findByText(/¡Fondos recuperados!/i);

    // También probamos "Completar cobro" (`claim`) con código de liberación
    await user.click(
      screen.getByRole("button", { name: /Tengo mi código de liberación/i })
    );
    const validPreimage =
      "0xabcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789" as const;
    await user.type(
      screen.getByLabelText(/Código de liberación recibido tras aprobación/i),
      validPreimage
    );
    await user.click(screen.getByRole("button", { name: /Completar cobro/i }));
    expect(claimSpy).toHaveBeenCalledWith({
      contractAddress: sampleContract,
      chainId: 8453,
      rpcUrl: "https://mainnet.base.org",
      lockId: sampleLockId,
      preimage: validPreimage,
    });

    // Garantía absoluta UI-REC-002: CERO peticiones hacia `/api/v1/*`
    expect(backendFetchAttempts).toHaveLength(0);
  });
});
