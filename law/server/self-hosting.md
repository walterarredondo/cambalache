# Despliegue de servidor propio (Self-Hosting)

**ID:** `LAW-SERVER-DEPLOY`  
Volver a [law/server/index.md](./index.md).

---

## SRV-DEPLOY-001 — Empaquetado reproducible con Docker Compose y SQLite embebido
- **ID:** `SRV-DEPLOY-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El despliegue propio de Cambalache v1 funciona con `deploy/docker-compose.yml` sin dependencias SaaS obligatorias: un servicio `cambalache-server` (sirviendo también los estáticos de `ui`) con SQLite local, un proxy restringido del socket Docker (`docker-socket-proxy`) para gestionar contenedores efímeros **AHB**, perfil `local` (con Anvil y despliegue automático de `CambalacheHTLC.sol`) y perfil `tls` (con Caddy TLS automático).

**Razón:** Cumple el objetivo v1 de desplegar un servidor propio completo de forma simple y reproducible.

---

## SRV-DEPLOY-002 — Configuración pública segura y observabilidad de salud
- **ID:** `SRV-DEPLOY-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`GET /api/v1/config` expone los parámetros públicos necesarios para `ui` y `wallet` (incluyendo `chainId`, `rpcPublicUrl`, `htlcContractAddress`, tokens soportados y `walletConnectProjectId` opcional para Tangem Wallet). `GET /api/v1/health` verifica conectividad RPC, contrato HTLC y disponibilidad del driver **AHB**.

**Razón:** Permite validar el despliegue propio en segundos sin exponer secretos de configuración.
