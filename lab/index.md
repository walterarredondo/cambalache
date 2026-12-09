# Laboratorio de PoCs (`lab/`)

**ID:** `LAB-INDEX`  
Reglas: [law/cambalache/lab.md](../law/cambalache/lab.md) (`CAMB-LAB-001` a `CAMB-LAB-007`).

Aquí viven los módulos desarrollados de forma aislada como PoCs. Cada módulo se prueba manualmente aquí antes de integrarse al PoC/MVP principal y volver a probarse en conjunto.

## Registro de PoCs

| ID | Módulo | Ruta | Estado | Destino |
|---|---|---|---|---|
| _Ninguna todavía_ | — | — | — | — |

## Flujo de estados

`borrador` -> `activo` -> `verificado` -> `aceptado` -> `integrado` (o `abandonado`).

- Para iniciar una PoC: usa el skill local [nuevo-poc](./.agents/skills/nuevo-poc/SKILL.md).
- Para integrar una PoC aprobada: usa el skill local [integrar-poc](./.agents/skills/integrar-poc/SKILL.md).
- [LAB-UI-FLUJO-TRATO](./ui/flujo-trato/README.md) (`verificado`) — Interfaz web en TypeScript con lenguaje humano, decisión binaria del Verificador y destrucción `delete(self)`.
