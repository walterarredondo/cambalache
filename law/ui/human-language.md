# Lenguaje humano obligatorio en la interfaz

**ID:** `LAW-UI-LANG`  
Volver a [law/ui/index.md](./index.md).

---

## UI-LANG-001 — Prohibición verificada de jerga criptográfica en vistas principales
- **ID:** `UI-LANG-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Las vistas principales (`/ingresar`, `/`, `/tratos/nuevo`, `/tratos/:id`, `/tratos/:id/verificar`, `/recuperar`) DEBEN expresar todos los estados en español cotidiano (p. ej. *"Esperando a `<alias>`"*, *"Proteger mis fondos ahora"*, *"Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar"*, *"Borrando infraestructura temporal... sin rastro"*). Una prueba automatizada DEBE fallar si el DOM visible (con el acordeón técnico cerrado) contiene cualquiera de: `preimage`, `hashlock`, `htlc`, `timelock`, `beaver`, `xss`, `mpc`, `eip-712`, `bytes32`, `keccak`, `sha-256`, `personal_sign`, `eth_sendtransaction`, `caip-10`, `apdu`.

**Razón:** Garantiza de forma verificable el cumplimiento continuo de `CAMB-PRIN-007`.

---

## UI-LANG-002 — Acordeón colapsado de honestidad técnica para revisores
- **ID:** `UI-LANG-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

- **Enmendado:** `2026-12-09` (por indicación del usuario: sin promesas post-cuánticas; solo lo realizable, el resto como WIP)

La sala del trato incluye un acordeón colapsado (cerrado por defecto) titulado *"Detalles técnicos y honestidad técnica"* con dos apartados: **"Funciona hoy"**, que describe solo capacidades construidas y verificadas (estado de la verificación privada, comprobantes de transacción e IDs de contenedores destruidos), y **"En desarrollo (WIP)"**, que lista las especificaciones del artículo de referencia aún no implementadas. El acordeón NO DEBE afirmar resistencia a ataques cuánticos.

**Razón:** Satisface `CAMB-PRIN-008` ante revisores técnicos sin contaminar la experiencia cotidiana (`CAMB-PRIN-007`).
