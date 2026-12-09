---
name: integrar-poc
description: Integrar una PoC verificada y aprobada de lab/<modulo>/<slug>/ al proyecto principal, ejecutar pruebas de integración end-to-end, sincronizar atlas/ y congelar la PoC como integrada.
---

# integrar-poc

## Pasos
1. Lee `lab/<modulo>/<slug>/README.md` y verifica que:
   - Existen pruebas manuales documentadas con evidencia real en `lab/<modulo>/<slug>/evidencia/`.
   - El usuario aprobó explícitamente la integración (estado `aceptado` o instrucción directa verificada en la conversación; si existe ADR, verificar que esté `aceptado`).
   - Si falta evidencia manual o aprobación, detente e informa al usuario.
2. Integra el código del módulo en la ruta indicada en `Destino` del proyecto principal.
3. Ejecuta las pruebas del módulo ya integrado y las pruebas de conjunto del proyecto principal (manuales y automatizadas) para confirmar que funciona integrado sin romper ningún principio de `law/cambalache/principles.md`.
4. Sincroniza `atlas/` usando `atlas/.agents/skills/sincronizar-atlas/SKILL.md` y actualiza la tabla en `lab/index.md`.
5. Cambia el estado en `lab/<modulo>/<slug>/README.md` a `integrado` y agrega una nota con la fecha y resumen de pruebas post-integración. No vuelvas a modificar la PoC después de esto.

## Ley
`CAMB-AGENT-009`, `CAMB-LAB-003`, `CAMB-LAB-004`, `CAMB-LAB-005`, `CAMB-LAB-006`.

## Invariantes
- Detenerse si faltan pruebas manuales en `evidencia/` o aprobación explícita del usuario.
- Volver a probar el módulo después de integrarlo al proyecto principal.
- Una vez marcada como `integrado`, la carpeta de la PoC en `lab/` queda congelada.
- Nunca modificar `law/` sin permiso explícito del usuario.
