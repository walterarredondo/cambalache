# Ley — Módulo `wallet`

**ID:** `LAW-WALLET`  
Volver a [law/index.md](../index.md) · Estado actual en [atlas/wallet/index.md](../../atlas/wallet/index.md).

## Propósito

Especificar la capa independiente de conexión y firma sin custodia en TypeScript, con soporte prioritario para **Tangem Wallet** (hardware cold wallet NFC mediante WalletConnect v2) más adaptadores complementarios EIP-1193 y modo de pruebas local, reutilizada por `ui` y `/recuperar` (`CAMB-PRIN-001`, `CAMB-PRIN-003`, `CAMB-PRIN-005`, `CAMB-PRIN-007`, `CAMB-PRIN-008`).

## Documentos normativos

| Tema | Archivo | ID |
|---|---|---|
| Integración con Tangem Wallet (WalletConnect v2 + NFC) | [tangem-walletconnect.md](./tangem-walletconnect.md) | `LAW-WALLET-TANGEM` |
| Contrato del adaptador `WalletAdapter` | [adapter-contract.md](./adapter-contract.md) | `LAW-WALLET-ADAPTER` |

## Referencias

- PoC aislada prevista: `lab/wallet/tangem-connector/` (`LAB-WALLET-TANGEM-CONNECTOR`).
- Destino integrado previsto: `packages/cambalache-wallet/`.
- Decisión marco: [ADR-CAMB-0002](../cambalache/decisions/0002-especificacion-v1.md).
