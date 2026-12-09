# Stack tecnológico y entorno Nix

**ID:** `LAW-CAMB-BUILD`  
Volver a [law/cambalache/index.md](./index.md).

---

## CAMB-BUILD-001 — Stack por capa
- **ID:** `CAMB-BUILD-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

- **Rust:** seguridad, primitivas criptográficas (secret sharing XOR, MPC de SHA-256) y backend / coordinación efímera de nodos AHB.
- **TypeScript:** interfaz de usuario (UI) en lenguaje humano y clientes web.
- **Nix flakes:** definición reproducible de entornos de desarrollo y verificaciones del repositorio.

---

## CAMB-BUILD-002 — Flake raíz con shells ligeros y modulares
- **ID:** `CAMB-BUILD-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El `flake.nix` en la raíz provee:
- `devShells.default`: entorno ligero con Rust, Node.js, `pnpm` y utilidades base.
- Shells especializados por área: `.#rust`, `.#ui` y `.#contracts`.
- `checks.<system>.repo-invariants`: verificación automática de la estructura del repositorio.

---

## CAMB-BUILD-003 — PoCs siguen el `nixpkgs` del flake raíz
- **ID:** `CAMB-BUILD-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cuando una PoC en `lab/<modulo>/<slug>/` define su propio `flake.nix`, reutiliza el `nixpkgs` fijado por el repositorio raíz (o declara `inputs.cambalache.url = "path:../../.."; inputs.nixpkgs.follows = "cambalache/nixpkgs";`) para evitar versiones divergentes entre módulos.

---

## CAMB-BUILD-004 — Sin dependencias ocultas fuera del flake
- **ID:** `CAMB-BUILD-004`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Toda herramienta necesaria para compilar, probar o verificar un módulo DEBE declararse en el `flake.nix` correspondiente. No asumir binarios instalados manualmente en la máquina host (excepto demonios del sistema como Docker cuando se demuestren contenedores en vivo).

---

## CAMB-BUILD-005 — Salidas de compilación fuera del código fuente y sin versionar
- **ID:** `CAMB-BUILD-005`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Los artefactos generados (`target/`, `node_modules/`, `dist/`, `result`, caché de Foundry/Anchor) permanecen ignorados en `.gitignore`. Para compilaciones Nix usar `nix build --no-link` o enlaces fuera de directorios fuente.
