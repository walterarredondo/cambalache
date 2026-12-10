# Flujos de usuario y panel en vivo `delete(self)`

**ID:** `LAW-UI-FLOWS`  
Volver a [law/ui/index.md](./index.md).

---

## UI-FLOW-001 — Criptografía de secretos estrictamente local en el navegador
- **ID:** `UI-FLOW-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Los `preimages` se generan en el navegador mediante Web Crypto CSPRNG, se dividen localmente por **XSS** y cada fragmento se cifra E2EE (`X25519` + `HKDF-SHA256` + `ChaCha20-Poly1305`) con la clave pública efímera del nodo **AHB** correspondiente antes de transmitirse. El `preimage` en claro nunca se envía al servidor Cambalache.

**Razón:** Mantiene la propiedad de cero custodia y privacidad (`CAMB-PRIN-001`, `CAMB-PRIN-004`).

---

## UI-FLOW-002 — Pantalla estrictamente binaria del Verificador
- **ID:** `UI-FLOW-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

La ruta `/tratos/:id/verificar` muestra únicamente el resumen del bien o servicio, la condición de verificación y exactamente dos acciones: **"Aprobar entrega"** y **"Rechazar trato"**, firmando mediante `WalletAdapter.signVerdict` (compatible con Tangem Wallet y wallets de navegador).

**Razón:** Cumplimiento literal de `CAMB-PRIN-005`.

---

## UI-FLOW-003 — Visualización en vivo de `delete(self)` y guía NFC
- **ID:** `UI-FLOW-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

La sala del trato (`/tratos/:id`) muestra en tiempo real (vía SSE) las 3 tarjetas de la infraestructura temporal transitando de *Activo* a *Borrando memoria* y *Destruido y eliminado* (`CAMB-PRIN-006`), así como el indicador de espera de toque NFC (`awaiting_nfc_tap`) con pasos numerados para Tangem Wallet (`WALL-TANGEM-002`).

**Razón:** Hace tangible el valor diferencial de Cambalache y guía sin fricción al usuario de Tangem.
