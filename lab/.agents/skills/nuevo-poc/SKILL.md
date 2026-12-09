---
name: nuevo-poc
description: Crear una PoC aislada en lab/<modulo>/<slug>/ desde la plantilla oficial, con estructura para pruebas manuales, flake opcional enlazado al nixpkgs raíz y registro en lab/index.md y atlas/.
---

# nuevo-poc

## Pasos
1. Obtén `<modulo>` y `<slug>` del usuario. Si faltan, pregunta; no adivines.
2. Crea el directorio `lab/<modulo>/<slug>/` con:
   - `README.md` (copiado de `law/cambalache/templates/poc-readme.md` con `ID: LAB-<MOD>-<SLUG>`, `Estado: borrador`, `Ley` y `Destino`).
   - `src/` (código aislado del módulo).
   - `evidencia/` (con `.gitkeep` o archivo inicial para registrar pruebas manuales).
3. Si la PoC necesita dependencias adicionales fuera de los shells raíz, crea `lab/<modulo>/<slug>/flake.nix` siguiendo el `nixpkgs` del flake raíz (`inputs.cambalache.url = "path:../../.."; inputs.nixpkgs.follows = "cambalache/nixpkgs";`). Si basta un shell raíz (`nix develop .#rust` / `.#ui` / `.#contracts`), indícalo en el `README.md`.
4. Registra la nueva PoC en `lab/index.md` y en la sección **PoCs en `lab/`** de `atlas/<modulo>/index.md` (o `atlas/cambalache/index.md` si el módulo aún no está registrado en `law/`).
5. Recuerda al usuario agregar a git (`git add`) los archivos nuevos que necesite evaluar Nix.

## Ley
`CAMB-AGENT-009`, `CAMB-BUILD-003`, `CAMB-LAB-001`, `CAMB-LAB-002`, `CAMB-LAB-003`, `CAMB-LAB-004`, `CAMB-LAB-007`.

## Invariantes
- Toda PoC inicia en estado `borrador`.
- Siempre solicitar `<modulo>` y `<slug>` si no fueron especificados.
- Todo `flake.nix` de PoC reutiliza el `nixpkgs` del repositorio raíz.
- Nunca modificar `law/` al crear una PoC.
