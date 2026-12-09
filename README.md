# Cambalache

**Cambalache** es una prueba de concepto (PoC/MVP) de trueque privado del mundo real con liquidación atómica sin custodia, inspirada en el artículo *AHB: Post-Quantum Ad Hoc Blockchain for Private Barter (Extended Abstract)* (Avni, Buchner, Dolev y Yung, ApPLIED '25).

## Principios fundamentales

Los ocho principios normativos viven en [law/cambalache/principles.md](./law/cambalache/principles.md):

1. **Cero custodia (`CAMB-PRIN-001`):** los fondos se bloquean en contratos HTLC y solo se liberan con el preimage correcto. Si los servidores desaparecen, el dinero sigue a salvo.
2. **Todo o nada (`CAMB-PRIN-002`):** ambas partes reciben o ninguna recibe; los preimages se liberan juntos.
3. **Siempre hay salida (`CAMB-PRIN-003`):** al vencer el plazo (timelock), cada parte recupera lo suyo; ningún escenario deja fondos atrapados.
4. **Privado hacia afuera, transparente hacia adentro (`CAMB-PRIN-004`):** las cadenas públicas solo ven contratos bloqueados; las condiciones reales y el verificador permanecen fuera de cadena, mientras las partes ven el estado en tiempo real.
5. **Verificación clara y binaria (`CAMB-PRIN-005`):** el verificador se identifica con su wallet y firma únicamente «aprobado» o «rechazado».
6. **Sin rastro al terminar (`CAMB-PRIN-006`):** al cerrarse o cancelarse el trato, la infraestructura temporal se destruye en vivo (`delete(self)`).
7. **Lenguaje humano, no criptografía (`CAMB-PRIN-007`):** la interfaz muestra mensajes cotidianos («Esperando al mecánico») en lugar de jerga criptográfica.
8. **Honestidad técnica (`CAMB-PRIN-008`):** la capa de MPC con SHA-256 es resistente a ataques cuánticos; las firmas nativas de Solana y Ethereum no lo son.

## Estructura del repositorio

```text
.
├── AGENTS.md                  # Instrucciones fundamentales raíz (CLAUDE.md -> AGENTS.md)
├── flake.nix                  # Entornos reproducibles (default, rust, ui, contracts)
├── .agents/skills/            # Skills transversales (.claude/skills -> ../.agents/skills)
├── .claude/settings.json      # Pide permiso al usuario antes de editar law/ o skills
├── law/                       # Especificaciones autoritativas por módulo (solo lectura para agentes)
│   ├── index.md
│   └── cambalache/            # Principios, gobernanza, layout, lab, skills, build, glosario, ADRs, plantillas
├── atlas/                     # Mapa vivo y estado actual mantenido por agentes
│   ├── index.md
│   ├── .agents/skills/        # Skills anidados de atlas (sincronizar-atlas, anotar-inbox)
│   └── cambalache/            # index.md, inbox.md, pending.md, log.md
├── lab/                       # PoCs aislados por módulo con pruebas manuales antes de integrar
│   ├── index.md
│   └── .agents/skills/        # Skills anidados de lab (nuevo-poc, integrar-poc)
├── scripts/
│   └── check-repo.sh          # Verifica symlinks, espejo law/ <-> atlas/ y estructura de skills
└── docs/                      # Material de referencia local (ignorado en git)
```

## Flujo de trabajo modular

1. **Diseñar / especificar** el módulo en `law/<modulo>/` (con permiso del usuario).
2. **Desarrollar y probar manualmente por separado** en una PoC aislada en `lab/<modulo>/<slug>/`, registrando evidencia reproducible en `evidencia/`.
3. **Integrar al proyecto principal** tras aprobación del usuario y **volver a probar** el sistema en conjunto.
4. **Sincronizar `atlas/`** para que el mapa del repositorio siempre refleje la realidad.

## Stack y entorno de desarrollo (Nix)

- **Rust:** seguridad, primitivas criptográficas y backend.
- **TypeScript:** interfaz de usuario.
- **Nix flakes:** configuración reproducible del entorno.

```bash
# Entorno ligero por defecto (Rust + Node.js 22 + pnpm)
nix develop

# Entornos especializados por área
nix develop .#rust
nix develop .#ui
nix develop .#contracts

# Verificar invariantes del repositorio
./scripts/check-repo.sh
# o con Nix:
nix flake check
```
