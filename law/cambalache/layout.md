# Estructura del repositorio

**ID:** `LAW-CAMB-LAYOUT`  
Volver a [law/cambalache/index.md](./index.md).

---

## CAMB-LAYOUT-001 — Propósito único por directorio raíz
- **ID:** `CAMB-LAYOUT-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cada directorio de primer nivel cumple un propósito claro y único:

| Ruta | Propósito | Acceso de agentes |
|---|---|---|
| `law/` | Especificaciones del sistema por módulo, principios, ADRs y plantillas | Solo lectura (edición solo con permiso explícito del usuario) |
| `atlas/` | Estado actual, mapa de navegación, `inbox.md`, `pending.md` y `log.md` por módulo | Lectura y escritura |
| `lab/` | PoCs aislados por módulo y su evidencia de pruebas manuales antes de integrar | Lectura y escritura |
| `.agents/skills/` | Skills canónicos de alcance raíz | Lectura (edición con permiso del usuario) |
| `.claude/` | Configuración local de agente y enlace simbólico `.claude/skills -> ../.agents/skills` | Lectura |
| `scripts/` | Scripts de verificación y utilidades reproducibles del repositorio | Lectura y escritura |
| `docs/` | Material de referencia local (p. ej. PDFs de artículos); excluido de git | Solo lectura |

Los directorios de código integrado del MVP (p. ej. crates de Rust, aplicaciones web o contratos) se incorporan aquí conforme se aprueban y promueven módulos desde `lab/`.

---

## CAMB-LAYOUT-002 — Espejo exacto entre `law/` y `atlas/`
- **ID:** `CAMB-LAYOUT-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

`law/` y `atlas/` mantienen exactamente el mismo conjunto de subdirectorios de módulo (`law/<modulo>/` <-> `atlas/<modulo>/`). Toda página en `atlas/<modulo>/` enlaza a su correspondiente índice en `law/<modulo>/`.

---

## CAMB-LAYOUT-003 — Documentación exclusivamente en Markdown
- **ID:** `CAMB-LAYOUT-003`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Toda la documentación del repositorio (`law/`, `atlas/`, `lab/`, `AGENTS.md`, skills y `README.md`) se escribe en Markdown (`.md`) y en español.

---

## CAMB-LAYOUT-004 — Un tema por archivo
- **ID:** `CAMB-LAYOUT-004`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Cada archivo en `law/<modulo>/` cubre un solo tema. Si un archivo supera ~200 líneas, se divide por subtema para facilitar la lectura por humanos y agentes.

---

## CAMB-LAYOUT-005 — Sin firmas criptográficas en `law/` ni información personal
- **ID:** `CAMB-LAYOUT-005`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

El repositorio no usa sellado criptográfico en `law/` y nunca debe contener rutas absolutas locales de máquinas personales, nombres privados, secretos ni referencias a repositorios personales externos.

---

## CAMB-LAYOUT-006 — Enlaces simbólicos relativos
- **ID:** `CAMB-LAYOUT-006`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Todos los enlaces simbólicos versionados en git (`CLAUDE.md -> AGENTS.md` y `.claude/skills -> ../.agents/skills`) DEBEN ser relativos, para funcionar de forma idéntica en cualquier máquina del equipo.
