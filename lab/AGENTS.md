# AGENTS.md — lab

`lab/` aloja las PoCs aisladas por módulo. Reglas: `law/cambalache/lab.md` (`CAMB-LAB-001` a `CAMB-LAB-007`).

## Reglas fundamentales
- Todo módulo nuevo se desarrolla y prueba manualmente aquí antes de integrarse al proyecto principal (`CAMB-LAB-004`).
- Flujo de estados: `borrador` -> `activo` -> `verificado` -> `aceptado` -> `integrado` (o `abandonado`).
- Integra una PoC solo tras aprobarla con el usuario y vuelve a probar el sistema completo tras integrarla (`CAMB-LAB-005`).
- Una vez en estado `integrado`, la PoC queda congelada (`CAMB-LAB-006`).
- Si agregas archivos nuevos que deba evaluar Nix, recuérdale al usuario agregarlos a git (`git add`).

## Skills locales
- `lab/.agents/skills/nuevo-poc/SKILL.md`
- `lab/.agents/skills/integrar-poc/SKILL.md`
