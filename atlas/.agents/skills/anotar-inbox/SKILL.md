---
name: anotar-inbox
description: Agregar un ítem de DERIVA, AMBIGUEDAD, CONFLICTO o PROPUESTA al final de atlas/<modulo>/inbox.md usando la plantilla oficial y el siguiente ID diario libre.
---

# anotar-inbox

## Pasos
1. Confirma el `<modulo>` y el tipo del ítem: `DERIVA`, `AMBIGUEDAD`, `CONFLICTO` o `PROPUESTA`.
2. Lee la plantilla en `law/cambalache/templates/inbox-item.md`.
3. Calcula el siguiente ID libre del día con formato `INBOX-<MOD>-<YYYYMMDD>-<NN>` buscando el mayor `<NN>` existente en `atlas/<modulo>/inbox.md` y `atlas/<modulo>/log.md`:
   ```bash
   rg -o 'INBOX-<MOD>-<YYYYMMDD>-[0-9]+' atlas/<modulo>/inbox.md atlas/<modulo>/log.md
   ```
4. Completa la plantilla:
   - `Observación`: solo hechos verificables y rutas de archivo.
   - `Cita`: texto literal exacto de `law/` (obligatorio para `AMBIGUEDAD` y `CONFLICTO`).
   - `Pregunta`: decisión concreta que requiere el usuario.
   - `Propuesta`: cambio sugerido (solo para `PROPUESTA`).
5. Añade el ítem al final de `atlas/<modulo>/inbox.md` (si tenía el marcador `_Sin ítems abiertos._`, reemplázalo al agregar el primer ítem).
6. Informa al usuario el ID asignado y la pregunta pendiente.

## Ley
`CAMB-AGENT-005`, `CAMB-AGENT-006`, `CAMB-AGENT-007`, `CAMB-AGENT-008`.

## Invariantes
- Nunca cerrar, mover ni borrar ítems existentes del inbox.
- Incluir solo hechos verificables en `Observación`.
- Nunca reutilizar un ID ya asignado en `inbox.md` o `log.md`.
