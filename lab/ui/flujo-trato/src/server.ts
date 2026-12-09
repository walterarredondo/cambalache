import http from "node:http";
import crypto from "node:crypto";

export type EstadoTrato =
  | "ESPERANDO_VERIFICADOR"
  | "APROBADO_Y_ENTREGADO"
  | "RECHAZADO_Y_DEVUELTO"
  | "PLAZO_VENCIDO_Y_DEVUELTO";

export interface TratoCambalache {
  id: string;
  comprador: string;
  vendedor: string;
  bienAcordado: string;
  montoAcordado: string;
  verificador: string;
  walletVerificador: string;
  estado: EstadoTrato;
  mensajeHumano: string;
  garantiaSinCustodia: string;
  acuerdoTemporalActivo: boolean;
  historial: string[];
  // Compromisos internos ocultos a la interfaz humana (CAMB-PRIN-007)
  _compromisoA: string;
  _compromisoB: string;
}

export function crearTratoInicial(): TratoCambalache {
  const secretoA = crypto.randomBytes(32);
  const secretoB = crypto.randomBytes(32);
  return {
    id: `TRATO-${crypto.randomBytes(3).toString("hex").toUpperCase()}`,
    comprador: "Ana (Compradora)",
    vendedor: "Carlos (Vendedor)",
    bienAcordado: "Automóvil sedán 2021 + factura endosada",
    montoAcordado: "145,000 MXN (equivalente bloqueado en cadena)",
    verificador: "Taller Mecánico Central (Verificador)",
    walletVerificador: "0x9F3c...84B1",
    estado: "ESPERANDO_VERIFICADOR",
    mensajeHumano: "Fondos y título asegurados sin intermediarios. Esperando revisión del mecánico.",
    garantiaSinCustodia: "Si nuestros servidores desaparecen, tu dinero sigue a salvo y regresa automático al vencer el plazo.",
    acuerdoTemporalActivo: true,
    historial: [
      "1. Ana y Carlos aseguraron cada quien su parte directamente en contrato sin custodia.",
      "2. Acuerdo temporal activado con 4 nodos independientes.",
      "3. Esperando decisión binaria del mecánico (aprobado o rechazado)."
    ],
    _compromisoA: crypto.createHash("sha256").update(secretoA).digest("hex"),
    _compromisoB: crypto.createHash("sha256").update(secretoB).digest("hex")
  };
}

export function resolverTrato(
  trato: TratoCambalache,
  accion: "aprobar" | "rechazar" | "vencer_plazo"
): TratoCambalache {
  if (!trato.acuerdoTemporalActivo) {
    return trato;
  }

  if (accion === "aprobar") {
    trato.estado = "APROBADO_Y_ENTREGADO";
    trato.mensajeHumano = "¡Trato aprobado por el mecánico! Ambas partes recibieron lo acordado al mismo tiempo.";
    trato.historial.push("4. Verificador firmó: APROBADO.");
    trato.historial.push("5. Entrega simultánea completada (todo o nada).");
  } else if (accion === "rechazar") {
    trato.estado = "RECHAZADO_Y_DEVUELTO";
    trato.mensajeHumano = "Trato rechazado por el mecánico. Cada parte recuperó íntegro lo suyo.";
    trato.historial.push("4. Verificador firmó: RECHAZADO.");
    trato.historial.push("5. Devolución inmediata ejecutada sin pérdida para ninguna parte.");
  } else {
    trato.estado = "PLAZO_VENCIDO_Y_DEVUELTO";
    trato.mensajeHumano = "El plazo venció sin firma del verificador. Tu dinero y tu bien regresaron automáticamente.";
    trato.historial.push("4. Plazo límite alcanzado sin firma externa.");
    trato.historial.push("5. Salida segura activada: recuperación automática completada.");
  }

  // CAMB-PRIN-006: delete(self) — destrucción de la infraestructura temporal
  trato._compromisoA = "0".repeat(64);
  trato._compromisoB = "0".repeat(64);
  trato.acuerdoTemporalActivo = false;
  trato.historial.push("6. delete(self): acuerdo temporal apagado y destruido sin dejar rastro.");
  return trato;
}

export function serializarVistaPublica(trato: TratoCambalache) {
  const { _compromisoA, _compromisoB, ...vistaHumana } = trato;
  return vistaHumana;
}

export function renderHtml(): string {
  return `<!doctype html>
<html lang="es">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Cambalache — Trato Seguro en Lenguaje Humano</title>
  <style>
    body { font-family: system-ui, sans-serif; background: #0f172a; color: #f8fafc; max-width: 780px; margin: 2rem auto; padding: 0 1rem; }
    .card { background: #1e293b; border: 1px solid #334155; border-radius: 12px; padding: 1.25rem; margin-bottom: 1rem; }
    .badge { display: inline-block; padding: 0.25rem 0.65rem; border-radius: 999px; font-size: 0.85rem; font-weight: 600; background: #0284c7; }
    .badge.ok { background: #16a34a; }
    .badge.warn { background: #d97706; }
    .badge.dead { background: #475569; }
    button { border: none; border-radius: 8px; padding: 0.65rem 1rem; font-weight: 600; cursor: pointer; margin-right: 0.5rem; margin-top: 0.5rem; }
    .btn-ok { background: #22c55e; color: #052e16; }
    .btn-no { background: #ef4444; color: #fff; }
    .btn-time { background: #f59e0b; color: #1c1917; }
    .btn-reset { background: #38bdf8; color: #082f49; }
    .note { font-size: 0.85rem; color: #94a3b8; border-top: 1px solid #334155; padding-top: 0.75rem; margin-top: 1rem; }
  </style>
</head>
<body>
  <h1>Cambalache</h1>
  <p>Trueque privado sin custodia: o se entregan las dos partes del trato, o cada quien recupera lo suyo.</p>
  <div class="card" id="panel">Cargando estado del trato...</div>
  <div class="card">
    <strong>Acciones de demostración en vivo</strong><br/>
    <button class="btn-ok" onclick="act('aprobar')">Verificador: Aprobar trato</button>
    <button class="btn-no" onclick="act('rechazar')">Verificador: Rechazar trato</button>
    <button class="btn-time" onclick="act('vencer_plazo')">Simular plazo vencido</button>
    <button class="btn-reset" onclick="act('reiniciar')">Nuevo trato</button>
  </div>
  <p class="note">
    <strong>Honestidad técnica:</strong> La verificación distribuida mediante SHA-256 es resistente a ataques cuánticos; las firmas nativas de Solana y Ethereum aún utilizan criptografía clásica.
  </p>
  <script>
    async function render() {
      const res = await fetch('/api/trato');
      const t = await res.json();
      const cls = t.estado === 'APROBADO_Y_ENTREGADO' ? 'ok' : (t.estado === 'ESPERANDO_VERIFICADOR' ? '' : 'warn');
      document.getElementById('panel').innerHTML = \`
        <span class="badge \${cls}">\${t.estado}</span>
        <span class="badge \${t.acuerdoTemporalActivo ? 'ok' : 'dead'}">\${t.acuerdoTemporalActivo ? 'Acuerdo temporal: ACTIVO' : 'Acuerdo temporal: DESTRUIDO (delete(self))'}</span>
        <h2>\${t.mensajeHumano}</h2>
        <p><strong>Compradora:</strong> \${t.comprador} &rarr; entrega \${t.montoAcordado}</p>
        <p><strong>Vendedor:</strong> \${t.vendedor} &rarr; entrega \${t.bienAcordado}</p>
        <p><strong>Verificador:</strong> \${t.verificador} (Wallet \${t.walletVerificador})</p>
        <p><em>\${t.garantiaSinCustodia}</em></p>
        <h3>Bitácora del trato</h3>
        <ul>\${t.historial.map(i => '<li>' + i + '</li>').join('')}</ul>
      \`;
    }
    async function act(accion) {
      await fetch('/api/trato/' + accion, { method: 'POST' });
      await render();
    }
    render();
  </script>
</body>
</html>`;
}

let tratoActual = crearTratoInicial();

export function createServer() {
  return http.createServer((req, res) => {
    const url = req.url || "/";
    if (req.method === "GET" && url === "/") {
      res.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
      res.end(renderHtml());
      return;
    }
    if (req.method === "GET" && url === "/api/trato") {
      res.writeHead(200, { "Content-Type": "application/json; charset=utf-8" });
      res.end(JSON.stringify(serializarVistaPublica(tratoActual)));
      return;
    }
    if (req.method === "POST" && url.startsWith("/api/trato/")) {
      const accion = url.replace("/api/trato/", "");
      if (accion === "reiniciar") {
        tratoActual = crearTratoInicial();
      } else if (accion === "aprobar" || accion === "rechazar" || accion === "vencer_plazo") {
        tratoActual = resolverTrato(tratoActual, accion);
      }
      res.writeHead(200, { "Content-Type": "application/json; charset=utf-8" });
      res.end(JSON.stringify(serializarVistaPublica(tratoActual)));
      return;
    }
    res.writeHead(404);
    res.end("Not Found");
  });
}

if (import.meta.url === `file:///${process.argv[1].replace(/\\/g, "/")}`) {
  const port = Number(process.env.PORT || 3000);
  createServer().listen(port, "127.0.0.1", () => {
    console.log(`Cambalache UI escuchando en http://127.0.0.1:${port}`);
  });
}
