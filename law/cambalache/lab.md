# Laboratorio, PoCs e integración modular

**ID:** `LAW-CAMB-LAB`  
Volver a [law/cambalache/index.md](./index.md).

Cambalache se construye desarrollando módulos independientes, probándolos manualmente por separado con su propia PoC y luego integrándolos por completo al PoC/MVP principal con una nueva ronda de pruebas.

---

## CAMB-LAB-001 — Ubicación de cada PoC
- **ID:** `CAMB-LAB-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cada módulo en fase exploratoria o de validación aislada vive en `lab/<modulo>/<slug>/`, con al menos:

- `README.md` (desde [templates/poc-readme.md](./templates/poc-readme.md))
- `src/` (código aislado de la PoC)
- `evidencia/` (registro de pruebas manuales, salidas o capturas que demuestran que funciona)
- `flake.nix` (cuando la PoC requiere dependencias propias; sigue el `nixpkgs` del `flake.nix` raíz)

---

## CAMB-LAB-002 — Metadatos obligatorios del PoC
- **ID:** `CAMB-LAB-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El `README.md` de cada PoC declara en su encabezado: `ID` (`LAB-<MOD>-<SLUG>`), `Estado`, `Ley` (IDs de reglas o principios que valida) y `Destino` (ubicación prevista al integrarse).

---

## CAMB-LAB-003 — Ciclo de vida de un PoC
- **ID:** `CAMB-LAB-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Los estados válidos son:

`borrador` -> `activo` -> `verificado` -> `aceptado` -> `integrado` (o `abandonado`).

- `borrador`: estructura inicial creada, aún sin ejecución completa.
- `activo`: en desarrollo y pruebas.
- `verificado`: las pruebas manuales y automatizadas del módulo aislado pasaron y su evidencia está registrada en `evidencia/`.
- `aceptado`: el usuario/equipo aprobó integrar el módulo al proyecto principal.
- `integrado`: el código fue integrado al proyecto principal y volvió a pasar pruebas end-to-end.
- `abandonado`: descartado; se conserva como referencia histórica con la razón del cierre.

---

## CAMB-LAB-004 — Prueba manual obligatoria antes de integrar
- **ID:** `CAMB-LAB-004`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Ningún módulo pasa al proyecto principal sin haberse probado manualmente de forma aislada dentro de su propia PoC en `lab/`, dejando pasos reproducibles y resultados en `README.md` y `evidencia/`.

---

## CAMB-LAB-005 — Doble verificación al integrar
- **ID:** `CAMB-LAB-005`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Integrar una PoC requiere: (1) aprobación explícita del usuario (o ADR aceptado), (2) integración limpia en el destino del proyecto principal, (3) nueva ejecución de pruebas tras la integración completa para confirmar que funciona en conjunto con el resto del sistema, y (4) actualización de `atlas/`.

---

## CAMB-LAB-006 — PoCs integrados quedan congelados
- **ID:** `CAMB-LAB-006`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Una vez que una PoC pasa a estado `integrado`, su carpeta en `lab/` queda congelada como referencia histórica. Evoluciones posteriores ocurren en el código integrado o en una nueva PoC.

---

## CAMB-LAB-007 — Registro en `atlas/`
- **ID:** `CAMB-LAB-007`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Toda PoC creada en `lab/` se enlaza desde el índice de `atlas/` correspondiente (`atlas/<modulo>/index.md`, o `atlas/cambalache/index.md` si el módulo aún no está registrado en `law/`) bajo la sección **PoCs en lab/**.
