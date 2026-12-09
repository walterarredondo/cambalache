# LAB-UI-FLUJO-TRATO — Interfaz en lenguaje humano del flujo de trato Cambalache

- **ID:** `LAB-UI-FLUJO-TRATO`
- **Estado:** `verificado`
- **Ley:** `CAMB-PRIN-001`, `CAMB-PRIN-002`, `CAMB-PRIN-003`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`, `CAMB-PRIN-007`, `CAMB-PRIN-008`, `CAMB-BUILD-001`, `CAMB-LAB-001`, `CAMB-LAB-002`
- **Destino:** `ui/`

> Estados válidos: `borrador` | `activo` | `verificado` | `aceptado` | `integrado` | `abandonado`.

## Objetivo

Validar la experiencia de usuario en lenguaje humano (TypeScript) para un trueque privado del mundo real (compraventa de vehículo con inspección mecánica), ocultando toda jerga criptográfica (`CAMB-PRIN-007`) y demostrando en vivo: bloqueo sin custodia, decisión binaria del Verificador (`aprobado` / `rechazado`), recuperación por vencimiento de plazo y autodestrucción del acuerdo temporal (`delete(self)`).

## Enfoque

- Servidor web ligero en TypeScript (`src/server.ts`) sin dependencias externas, compatible tanto con `nix develop .#ui` como con Node.js 22+ / 26+.
- Máquina de estados que representa el ciclo completo del trato:
  1. **Acuerdo creado y fondos asegurados sin intermediarios** (`CAMB-PRIN-001`).
  2. **Esperando revisión del Verificador** con decisión estrictamente binaria: `aprobado` o `rechazado` (`CAMB-PRIN-005`).
  3. **Liquidación simultánea** (`CAMB-PRIN-002`) o **devolución automática por plazo vencido** (`CAMB-PRIN-003`).
  4. **Destrucción del acuerdo temporal (`delete(self)`)** sin dejar rastro (`CAMB-PRIN-006`).
- Verificación automatizada en `src/test.ts` que comprueba los tres flujos (aprobación, rechazo y vencimiento) y garantiza que la interfaz nunca exponga términos criptográficos prohibidos.

## Plan de pruebas manuales

1. Ejecutar las pruebas automatizadas de flujo y lenguaje humano:
   `node lab/ui/flujo-trato/src/test.ts`
2. Levantar la interfaz web interactiva:
   `node lab/ui/flujo-trato/src/server.ts`
3. Abrir `http://127.0.0.1:3000` en el navegador y probar:
   - Crear trato -> aprobar como Verificador -> confirmar entrega simultánea y destrucción `delete(self)`.
   - Reiniciar -> rechazar o simular vencimiento de plazo -> confirmar devolución íntegra a ambas partes.
4. Validar invariantes del repositorio:
   `bash ./scripts/check-repo.sh`

## Evidencia

- Registro de ejecución y validación automática en [evidencia/prueba-manual.md](./evidencia/prueba-manual.md).

## Notas de estado

- `2026-12-09`: creada e implementada en TypeScript; verificada con pruebas automatizadas de flujo y de invariantes del repositorio.
