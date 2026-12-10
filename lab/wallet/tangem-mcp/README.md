# LAB-WALLET-TANGEM-MCP — Firma con Tangem mediante el servidor MCP oficial

- **ID:** `LAB-WALLET-TANGEM-MCP`
- **Estado:** `borrador`
- **Ley:** `CAMB-PRIN-008`, `WALL-ADAPT-001`; reemplazaría `WALL-TANGEM-001` (pendiente de enmienda, ver `INBOX-WALLET-20261209-01`)
- **Destino:** `packages/cambalache-wallet/` (adaptador Tangem) y su integración en `apps/web/`

> Estados válidos: `borrador` | `activo` | `verificado` | `aceptado` | `integrado` | `abandonado`.

## Objetivo

Validar la integración con Tangem que pidió Tangem desde el inicio: usar su servidor MCP oficial
(`https://mcp.tangem.org/mcp`) en lugar del flujo manual actual basado en WalletConnect v2
(`LAB-WALLET-TANGEM-CONNECTOR`).

## Hechos verificados (2026-12-09)

- El endpoint responde `401` con `WWW-Authenticate: Bearer` y publica metadatos de recurso
  protegido OAuth en `/.well-known/oauth-protected-resource/mcp`.
- Servidor de autorización: `https://authentication.tangem.org` (código de autorización con PKCE
  `S256`, flujo de dispositivo, intercambio de tokens, DPoP).
- La lista de herramientas solo se ve tras iniciar sesión con una cuenta Tangem: aún no se sabe
  qué operaciones (firma de mensajes, envío de transacciones, red soportada) expone.

## Enfoque (a confirmar tras inspeccionar las herramientas)

1. Conectar el MCP en Claude Code con la cuenta Tangem de la persona usuaria:
   `claude mcp add --transport http tangem https://mcp.tangem.org/mcp` y completar el inicio de sesión.
2. Inventariar herramientas y esquemas, y guardar el resultado en `evidencia/herramientas.md`.
3. Decidir la arquitectura: el navegador o el servidor de Cambalache como cliente MCP (OAuth +
   PKCE), sin custodiar claves ni tokens ajenos (`CAMB-PRIN-001`).
4. Implementar un `TangemMcpAdapter` que cumpla `WalletAdapter` (`WALL-ADAPT-001`) en `src/`.

## Plan de pruebas manuales

1. Iniciar sesión con la cuenta Tangem y listar herramientas: debe responder sin `401`.
2. Firmar el mensaje de acceso de Cambalache y verificar la firma contra la dirección de la tarjeta.
3. Recorrer un trato completo en una red soportada por Tangem con montos mínimos.

## Evidencia

Pendiente.

## Notas de estado

- `2026-12-09`: creado en estado `borrador` a pedido del usuario.
