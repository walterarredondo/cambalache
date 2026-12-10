# Inbox — Módulo `wallet`

**ID:** `ATLAS-WALLET-INBOX`  
Ley correspondiente: [law/wallet/index.md](../../law/wallet/index.md) · Plantilla: [law/cambalache/templates/inbox-item.md](../../law/cambalache/templates/inbox-item.md).

Registra aquí `DERIVA`, `AMBIGUEDAD`, `CONFLICTO` y `PROPUESTA`. Solo el usuario/equipo cierra ítems y los mueve a [log.md](./log.md) (`CAMB-AGENT-008`).

---

## CONFLICTO — Tangem debe integrarse mediante su servidor MCP, no por WalletConnect v2

- **ID:** `INBOX-WALLET-20261209-01`
- **Tipo:** `CONFLICTO`
- **Abierto:** `2026-12-09`
- **Autor:** `agente (Claude Code) a pedido del usuario`
- **Ley:** `WALL-TANGEM-001`, `CAMB-LAB-004`, `CAMB-AGENT-009`

### Observación
El usuario indicó que la integración correcta con Tangem es mediante el servidor MCP oficial
`https://mcp.tangem.org/mcp` (indicación de Tangem desde el inicio), reemplazando el flujo manual de
`lab/wallet/tangem-connector/`. El endpoint exige OAuth (`https://authentication.tangem.org`), por lo
que sus herramientas aún no se han inventariado. Se creó la PoC `LAB-WALLET-TANGEM-MCP` en `borrador`.
Mientras tanto, `apps/web/` sigue usando el conector de `lab/wallet/tangem-connector/src/lib` vía alias.

### Cita
`WALL-TANGEM-001`: «`TangemWalletConnectAdapter` conecta navegadores web con la app oficial de **Tangem Wallet** mediante WalletConnect v2 (QR `wc:...` en escritorio y enlace móvil `tangem://wc?uri=...`), …»

### Pregunta
¿Se enmienda `LAW-WALLET-TANGEM` para que el transporte sea el MCP de Tangem una vez inventariadas sus
herramientas? ¿Se abandona `LAB-WALLET-TANGEM-CONNECTOR` o se conserva para billeteras de navegador?

## DERIVA — `apps/web` usa el conector de billeteras directamente desde `lab/`

- **ID:** `INBOX-WALLET-20261209-02`
- **Tipo:** `DERIVA`
- **Abierto:** `2026-12-09`
- **Autor:** `agente (Claude Code)`
- **Ley:** `CAMB-AGENT-009`, `CAMB-LAB-005`

### Observación
`LAB-WALLET-TANGEM-CONNECTOR` sigue `activo` y no puede integrarse, pero la app integrada lo necesita
(`DevAnvilAdapter`, `InjectedEip1193Adapter`). `apps/web/tsconfig.json`, `vite.config.ts` y
`vitest.config.ts` apuntan el alias `@cambalache/wallet` a `../../lab/wallet/tangem-connector/src/lib`, y
`deploy/Dockerfile` copia ese directorio. No se modificó la PoC.

### Pregunta
¿Se acepta esta dependencia temporal hasta definir `INBOX-WALLET-20261209-01`, o se integran ya los
adaptadores no-Tangem en `packages/cambalache-wallet/`?
