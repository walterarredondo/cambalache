# ADR-CAMB-0002 — Especificación v1 de Cambalache y registro de los 6 módulos base

- **ID:** `ADR-CAMB-0002`
- **Estado:** `aceptado`
- **Fecha:** `2026-12-09`
- **Reemplazado por:** —

## Contexto

Con la estructura base definida en `ADR-CAMB-0001` y los pendientes `PEND-CAMB-001` y `PEND-CAMB-002`, el proyecto requiere una especificación v1 ejecutable que permita desplegar un servidor propio de **Cambalache** con autenticación por wallet, trueque privado de bienes, servicios o activos bajo el protocolo **AHB**, e integración dedicada con **Tangem Wallet**, respetando los ocho principios (`CAMB-PRIN-001` a `CAMB-PRIN-008`) y el flujo de PoCs aisladas en `lab/` (`CAMB-LAB-001` a `CAMB-LAB-007`). Referencias en inbox: `INBOX-CAMB-20261209-01` e `INBOX-CAMB-20261209-03`.

## Decisión

Adoptamos para **Cambalache v1** una arquitectura de dos planos sobre cadena pública EVM y seis módulos registrados en espejo en `law/` y `atlas/`:

1. **Separación de planos:** un servidor autoalojado persistente y sin custodia (`server` + `ui`) separado del clúster efímero **AHB** por trato (`ahb`, 3 nodos aislados con entrega E2EE de fragmentos **XSS** y destrucción verificable `delete(self)`), sobre un contrato **HTLC** inmutable sin administrador (`contracts`).
2. **Seis módulos funcionales con PoCs obligatorias en `lab/`:**
   - `mpc`: **XSS** $n$-de-$n$ y circuito booleano **MPC de SHA-256** en Rust con poda de estados y `zeroize`.
   - `contracts`: `CambalacheHTLC.sol` (ETH y ERC-20, sin metadatos privados on-chain) + trait Rust `HtlcReader` (estrategia EVM-first en v1, puerto listo para Solana en v2).
   - `wallet`: conector TypeScript aislado con soporte prioritario para **Tangem Wallet** vía WalletConnect v2 (toque físico NFC, timeouts largos, flujo ERC-20 en 2 pasos, compatibilidad EIP-712) más adaptadores EIP-1193 y modo local Anvil.
   - `ahb`: nodos efímeros AHB, veredicto binario EIP-712 del **Verificador**, consenso de liberación simultánea y `delete(self)` con drivers `docker` y `process`.
   - `server`: servidor Cambalache autoalojado en Rust (Axum + SQLite) con autenticación SIWE (EIP-4361), RBAC por trato, SSE en tiempo real, proxy opaco E2EE hacia el AHB, retención mínima/efímera (`RETENTION_MODE=ephemeral` por defecto) y empaquetado `docker compose`.
   - `ui`: interfaz web TypeScript en lenguaje humano (`CAMB-PRIN-007`) y herramienta autónoma `/recuperar` sin servidor.
3. **Compuerta de aprobación:** cada módulo se construye y prueba manualmente en `lab/<modulo>/<slug>/` hasta estado `verificado`, y solo tras aprobación explícita del usuario se integra al proyecto principal y se valida con los 7 escenarios E2E.

## Consecuencias

- Se crean los directorios espejo `law/{mpc,contracts,wallet,ahb,server,ui}/` y `atlas/{mpc,contracts,wallet,ahb,server,ui}/`.
- Se actualizan `law/index.md`, `atlas/index.md`, `law/cambalache/index.md` y `.gitignore` (cumpliendo `CAMB-BUILD-005`).
- La prueba manual con tarjeta física Tangem en `lab/wallet/tangem-connector/` se realiza sobre una L2 EVM mainnet económica soportada por Tangem (p. ej. Base `8453` o Polygon `137`) con `WALLETCONNECT_PROJECT_ID` opcional; el desarrollo local y CI usan Anvil y simulador WalletConnect v2.
- Cualquier integración fuera de `lab/` requiere verificación previa y aprobación del usuario (`CAMB-LAB-005`).
