# ADR-CAMB-0001 — Arquitectura base del repositorio Cambalache

- **ID:** `ADR-CAMB-0001`
- **Estado:** `aceptado`
- **Fecha:** `2026-12-09`
- **Reemplazado por:** —

## Contexto

Cambalache es una PoC/MVP inspirada en el artículo *AHB: Post-Quantum Ad Hoc Blockchain for Private Barter (Extended Abstract)*. Necesitamos una estructura de repositorio que permita a humanos y agentes trabajar de forma ordenada, desarrollar y validar módulos por separado antes de integrarlos al MVP, y mantener intactos los 8 principios del producto sin añadir burocracia pesada (como firmas criptográficas de la ley).

## Decisión

Adoptamos una arquitectura de repositorio en Markdown en español organizada en tres pilares:

1. **`law/` (especificación autoritativa):** principios, reglas y especificaciones por módulo. Los agentes no editan `law/` sin permiso explícito del usuario (reforzado con `.claude/settings.json`). No utiliza firmas criptográficas.
2. **`atlas/` (mapa vivo del repositorio):** mantenido por agentes en espejo con `law/` para reflejar el estado real, registrar `DERIVA`, `AMBIGUEDAD`, `CONFLICTO` y `PROPUESTA` en `inbox.md`, y seguir pendientes.
3. **`lab/` (laboratorio modular):** cada módulo nuevo se construye y prueba manualmente de manera aislada con su propia PoC antes de integrarse al proyecto principal y volverse a probar end-to-end.

Adicionalmente:
- Cada directorio relevante tiene un `AGENTS.md` conciso con únicamente instrucciones fundamentales, y un enlace simbólico relativo `CLAUDE.md -> AGENTS.md`.
- Los skills se organizan de forma anidada en `.agents/skills/` por alcance (raíz, `atlas/`, `lab/` y futuros módulos), cada uno con su symlink `.claude/skills -> ../.agents/skills`.
- El entorno reproducible se define con Nix flakes (`flake.nix`) usando un `devShell` ligero por defecto (Rust + Node/pnpm) y shells dedicados (`rust`, `ui`, `contracts`).
- Los módulos funcionales del producto no se fijan prematuramente; se registrarán conforme el equipo defina su alcance.

## Consecuencias

- Todo agente comienza leyendo `AGENTS.md`, `law/index.md` y `atlas/index.md`.
- Un script de verificación (`scripts/check-repo.sh`, expuesto también en `nix flake check`) valida los enlaces simbólicos, la correspondencia `law/` <-> `atlas/` y la estructura de skills.
- Cualquier nuevo módulo pasa primero por diseño en `law/<modulo>/` (con permiso del usuario) o PoC aislada en `lab/<modulo>/<slug>/`.
