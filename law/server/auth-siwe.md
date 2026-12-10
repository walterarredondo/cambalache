# Autenticación sin custodia (SIWE / EIP-4361)

**ID:** `LAW-SERVER-AUTH`  
Volver a [law/server/index.md](./index.md).

---

## SRV-AUTH-001 — Inicio de sesión por wallet con nonce de un solo uso
- **ID:** `SRV-AUTH-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

La autenticación del servidor propio utiliza exclusivamente Sign-In with Ethereum (SIWE / EIP-4361) mediante `/api/v1/auth/nonce` (CSPRNG de 16 bytes, TTL 300 s, consumo atómico único), `/api/v1/auth/verify`, `/api/v1/auth/me`, `/api/v1/auth/profile` (alias humano) y `/api/v1/auth/logout`. Las sesiones usan tokens opacos de 256 bits almacenados con hash SHA-256 en SQLite y entregados en cookie `HttpOnly; SameSite=Strict` (+ `Secure` bajo HTTPS).

**Razón:** Evita contraseñas y custodia de llaves (`CAMB-PRIN-001`) y unifica el acceso para Tangem Wallet y wallets de navegador.

---

## SRV-AUTH-002 — Allowlist comunitaria y aislamiento del modo desarrollo
- **ID:** `SRV-AUTH-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El servidor soporta una lista blanca opcional `ALLOWED_WALLETS` para comunidades privadas. El modo de cuentas locales `CAMBALACHE_DEV_WALLETS` permanece desactivado por defecto (`false`) y solo puede habilitarse junto con cadenas locales de pruebas (`chainId == 31337`), sin que el servidor firme jamás por el usuario.

**Razón:** Permite pruebas reproducibles sin introducir riesgos en despliegues públicos o privados reales.
