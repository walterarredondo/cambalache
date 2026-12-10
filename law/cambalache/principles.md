# Principios de Cambalache

**ID:** `LAW-CAMB-PRINCIPLES`  
Volver a [law/cambalache/index.md](./index.md).

Estos ocho principios rigen toda decisión de diseño, implementación y demostración en Cambalache. Ningún módulo ni integración puede violarlos.

---

## CAMB-PRIN-001 — Cero custodia
- **ID:** `CAMB-PRIN-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Ni el equipo ni la aplicación pueden tocar ni mover el dinero en ningún momento. Los fondos se bloquean en un contrato HTLC y solo los libera el preimage correcto.

**Implicación para la demo:** Debe quedar explícito que «si nuestros servidores desaparecen, tu dinero sigue a salvo».

---

## CAMB-PRIN-002 — Todo o nada (atomicidad)
- **ID:** `CAMB-PRIN-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

O se entregan las dos partes del trato o no se entrega ninguna. Nunca puede ocurrir que una parte reciba el activo y la otra no. Los preimages de comprador y vendedor se liberan juntos.

---

## CAMB-PRIN-003 — Siempre hay salida
- **ID:** `CAMB-PRIN-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Si el verificador nunca firma o el trato se cae, cada parte recupera lo suyo cuando vence el plazo (timelock). Ningún escenario puede dejar fondos atrapados.

**Implicación para la demo:** Este es el principio que más tranquiliza a un usuario normal; la demo debe mostrar el camino de recuperación por vencimiento.

---

## CAMB-PRIN-004 — Privado hacia afuera, transparente hacia adentro
- **ID:** `CAMB-PRIN-004`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El mundo exterior solo observa contratos bloqueados en cadenas públicas. Quién verifica, qué condición del mundo real se pidió y por qué se liberó permanecen fuera de la cadena pública. En cambio, las dos partes del trato ven el estado en tiempo real y sin ambigüedades.

---

## CAMB-PRIN-005 — Verificación del mundo real clara y binaria
- **ID:** `CAMB-PRIN-005`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El verificador se identifica con su wallet y emite una respuesta firmada estrictamente binaria: «aprobado» o «rechazado». Para el MVP no existen condiciones difusas ni evaluaciones parciales.

---

## CAMB-PRIN-006 — Sin rastro al terminar
- **ID:** `CAMB-PRIN-006`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cuando el trato se cierra o se cancela, la infraestructura temporal que ejecutó el acuerdo se destruye (`delete(self)`).

**Implicación para la demo:** Es el aporte más distintivo del artículo AHB; debe hacerse visible en vivo (por ejemplo, contenedores apagándose y eliminándose en directo).

---

## CAMB-PRIN-007 — Lenguaje humano, no criptografía
- **ID:** `CAMB-PRIN-007`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

La interfaz muestra mensajes humanos de negocio («Esperando al mecánico») y nunca jerga criptográfica («preimage pendiente de reveal»). Toda la complejidad vive debajo y la experiencia se siente como cerrar un trato cotidiano.

---

## CAMB-PRIN-008 — Honestidad técnica
- **ID:** `CAMB-PRIN-008`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

- **Enmendado:** `2026-12-09` (por indicación del usuario: el sitio no hace promesas de resistencia cuántica)

Prometer y documentar únicamente lo construido y verificable. El sitio y los materiales para personas usuarias NO DEBEN afirmar resistencia a ataques cuánticos: las firmas de las billeteras soportadas (incluida Tangem) no la ofrecen hoy, y prometerla generaría expectativas que el producto no puede cumplir. Lo que aún no está construido se presenta explícitamente como *en desarrollo* (WIP), nunca como capacidad actual. Explicar estos límites con claridad da credibilidad ante revisores y jueces técnicos.
