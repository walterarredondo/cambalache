import assert from "node:assert/strict";
import { crearTratoInicial, resolverTrato, serializarVistaPublica, renderHtml } from "./server.ts";

// 1. Flujo feliz: Verificador aprueba -> entrega simultánea + delete(self)
const t1 = crearTratoInicial();
assert.equal(t1.acuerdoTemporalActivo, true);
resolverTrato(t1, "aprobar");
assert.equal(t1.estado, "APROBADO_Y_ENTREGADO");
assert.equal(t1.acuerdoTemporalActivo, false);

// 2. Flujo de rechazo: Verificador rechaza -> devolución íntegra + delete(self)
const t2 = crearTratoInicial();
resolverTrato(t2, "rechazar");
assert.equal(t2.estado, "RECHAZADO_Y_DEVUELTO");
assert.equal(t2.acuerdoTemporalActivo, false);

// 3. Flujo de salida segura (CAMB-PRIN-003): vencimiento de plazo -> recuperación automática
const t3 = crearTratoInicial();
resolverTrato(t3, "vencer_plazo");
assert.equal(t3.estado, "PLAZO_VENCIDO_Y_DEVUELTO");
assert.equal(t3.acuerdoTemporalActivo, false);

// 4. Regla CAMB-PRIN-007: La vista pública y HTML nunca exponen términos criptográficos prohibidos
const vista = JSON.stringify(serializarVistaPublica(t1)).toLowerCase();
const html = renderHtml().toLowerCase();
assert.equal(vista.includes("preimage"), false, "La API pública no debe exponer jerga criptográfica");
assert.equal(html.includes("preimage"), false, "El HTML no debe exponer jerga criptográfica");

console.log("OK: todas las pruebas de LAB-UI-FLUJO-TRATO pasaron (aprobación, rechazo, vencimiento, delete(self) y lenguaje humano).");
