# Evidencia de pruebas — LAB-UI-FLUJO-TRATO

- **Fecha:** 2026-12-09
- **Comando ejecutado:** `node lab/ui/flujo-trato/src/test.ts`
- **Resultado:**

```text
OK: todas las pruebas de LAB-UI-FLUJO-TRATO pasaron (aprobaci├│n, rechazo, vencimiento, delete(self) y lenguaje humano).
```

## Casos validados
1. Creación de trato sin custodia con estado inicial `ESPERANDO_VERIFICADOR`.
2. Firma binaria `aprobado` del Verificador -> transición a `APROBADO_Y_ENTREGADO` y destrucción temporal `delete(self)`.
3. Firma binaria `rechazado` y simulación de plazo vencido -> devolución automática sin fondos atrapados (`CAMB-PRIN-003`).
4. Inspección automatizada de HTML y JSON público confirmando ausencia de jerga criptográfica (`CAMB-PRIN-007`).
