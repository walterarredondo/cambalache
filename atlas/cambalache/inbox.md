# Inbox — Cambalache

**ID:** `ATLAS-CAMB-INBOX`  
Ley correspondiente: [law/cambalache/governance.md](../../law/cambalache/governance.md) · Plantilla: [law/cambalache/templates/inbox-item.md](../../law/cambalache/templates/inbox-item.md).

Registra aquí `DERIVA`, `AMBIGUEDAD`, `CONFLICTO` y `PROPUESTA`. Solo el usuario/equipo cierra ítems y los mueve a [log.md](./log.md) (`CAMB-AGENT-008`).

---

## PROPUESTA — Aprobar especificación v1 y registrar los 5 módulos base en `law/`

- **ID:** `INBOX-CAMB-20261209-01`
- **Tipo:** `PROPUESTA`
- **Abierto:** `2026-12-09`
- **Autor:** `agente`
- **Ley:** `CAMB-AGENT-001`, `CAMB-AGENT-007`, `CAMB-AGENT-009`, `CAMB-LAYOUT-002`, `CAMB-LAB-001`, `CAMB-LAB-004`, `CAMB-LAB-005`, `ADR-CAMB-0001`

### Observación
En `law/index.md` y `atlas/cambalache/pending.md` (`PEND-CAMB-001`, `PEND-CAMB-002`) aún no están definidos los módulos funcionales del MVP. Se redactó la especificación detallada de Cambalache v1 en `atlas/cambalache/spec-v1-propuesta.md` cubriendo despliegue en servidor propio, autenticación SIWE por wallet, trueque de bienes/servicios/activos bajo el protocolo AHB, 5 PoCs aisladas en `lab/` con pruebas manuales y compuerta de aprobación previa a la integración.

### Cita
> `CAMB-AGENT-001`: «`law/` es la fuente autoritativa de especificaciones y reglas del proyecto. Un agente NO DEBE crear, modificar ni eliminar archivos dentro de `law/` sin permiso explícito del usuario en la conversación actual.»

### Pregunta
¿Apruebas la especificación propuesta en `atlas/cambalache/spec-v1-propuesta.md` (incluyendo las 4 decisiones abiertas de su sección 12) y otorgas permiso explícito para crear los directorios espejo `law/<modulo>/` y `atlas/<modulo>/` (`mpc`, `contracts`, `ahb`, `server`, `ui`) y `ADR-CAMB-0002` antes de iniciar la implementación en `lab/`?

### Propuesta
1. Registrar los módulos `mpc`, `contracts`, `ahb`, `server` y `ui` en espejo en `law/` y `atlas/` (`law/index.md` y `atlas/index.md`), dividiendo cada archivo de `law/<modulo>/` por tema (`CAMB-LAYOUT-004`).
2. Crear `law/cambalache/decisions/0002-especificacion-v1.md` (`ADR-CAMB-0002`).
3. Ejecutar la implementación secuencial de las 5 PoCs en `lab/` hasta estado `verificado`, deteniéndose en la compuerta de aprobación antes de integrar al proyecto principal (`CAMB-LAB-005`).

<!-- Al cerrar este ítem, el usuario lo mueve a log.md agregando Cerrado y Resolución. -->

---

## DERIVA — `.gitignore` actual no ignora todos los artefactos exigidos por `CAMB-BUILD-005`

- **ID:** `INBOX-CAMB-20261209-02`
- **Tipo:** `DERIVA`
- **Abierto:** `2026-12-09`
- **Autor:** `agente`
- **Ley:** `CAMB-BUILD-005`, `CAMB-AGENT-006`

### Observación
El archivo `.gitignore` en la raíz contiene únicamente 4 líneas (`.env`, `__pycache__/`, `node_modules/`, `docs/`). No incluye todavía `target/`, `dist/`, `result` ni los directorios de caché de Foundry/Anchor (`out/`, `cache/`, `broadcast/`, `.anchor/`).

### Cita
> `CAMB-BUILD-005`: «Los artefactos generados (`target/`, `node_modules/`, `dist/`, `result`, caché de Foundry/Anchor) permanecen ignorados en `.gitignore`. Para compilaciones Nix usar `nix build --no-link` o enlaces fuera de directorios fuente.»

### Pregunta
¿Autorizas actualizar `.gitignore` al iniciar la Fase 0 de implementación para incluir `target/`, `dist/`, `result`, cachés de Foundry/Anchor y archivos locales de SQLite (`*.db`, `*.db-wal`, `*.db-shm`)?

### Propuesta
Completar `.gitignore` en la raíz antes de crear la primera PoC en `lab/`.

<!-- Al cerrar este ítem, el usuario lo mueve a log.md agregando Cerrado y Resolución. -->

---

## PROPUESTA — Agregar módulo independiente `wallet` (Tangem Wallet) a Cambalache v1

- **ID:** `INBOX-CAMB-20261209-03`
- **Tipo:** `PROPUESTA`
- **Abierto:** `2026-12-09`
- **Autor:** `agente`
- **Ley:** `CAMB-AGENT-001`, `CAMB-AGENT-007`, `CAMB-AGENT-009`, `CAMB-PRIN-001`, `CAMB-PRIN-005`, `CAMB-PRIN-007`, `CAMB-PRIN-008`, `CAMB-LAB-004`, `CAMB-LAYOUT-002`

### Observación
Se actualizó `atlas/cambalache/spec-v1-propuesta.md` para añadir un sexto módulo independiente, `wallet`, con PoC aislada `lab/wallet/tangem-connector/` (`LAB-WALLET-TANGEM-CONNECTOR`) y destino integrado `packages/cambalache-wallet/`. Dado que la app oficial de Tangem Wallet usa WalletConnect v2 (con toque físico NFC sobre chip EAL6+) y soporta exclusivamente mainnets (sin Sepolia ni Anvil), se especificó verificación en dos niveles: pruebas automatizadas con simulador WalletConnect v2 contra Anvil y prueba manual con tarjeta física Tangem en una L2 EVM mainnet económica (p. ej. Base `8453` o Polygon `137`).

### Cita
> `CAMB-AGENT-009`: «Todo módulo o componente nuevo se desarrolla y prueba manualmente primero de forma aislada en `lab/<modulo>/<slug>/`. Solo se integra al proyecto principal cuando el PoC está verificado y el usuario aprueba la integración.»

### Pregunta
¿Confirmas incluir `law/wallet/` y `atlas/wallet/` junto a los otros 5 módulos en la aprobación de v1, usar `WALLETCONNECT_PROJECT_ID` opcional para habilitar Tangem Wallet y elegir una L2 EVM mainnet económica (Base `8453` o Polygon `137`) para la verificación manual con tarjeta física Tangem?

### Propuesta
1. Registrar el módulo `wallet` en espejo en `law/wallet/` (`index.md`, `tangem-walletconnect.md`, `adapter-contract.md`) y `atlas/wallet/`.
2. Desarrollar y verificar de forma aislada la PoC `lab/wallet/tangem-connector/` antes de integrarla en `packages/cambalache-wallet/` y consumirla desde `apps/web/` y `/recuperar`.

<!-- Al cerrar este ítem, el usuario lo mueve a log.md agregando Cerrado y Resolución. -->
