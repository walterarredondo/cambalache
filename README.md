<p align="center">
  <img src="./assets/logo-480.png" alt="Cambalache" width="240" />
</p>

<h1 align="center">Cambalache</h1>

<p align="center">
  <strong>Cierra tratos del mundo real sin intermediarios.</strong><br />
  Tu dinero queda protegido hasta que alguien de confianza confirma la entrega.<br />
  Nadie lo custodia, ni siquiera Cambalache, y al terminar no queda rastro.
</p>

<p align="center">
  <a href="#pruébalo-en-5-minutos">Pruébalo</a> ·
  <a href="#cómo-funciona">Cómo funciona</a> ·
  <a href="#instálalo-en-tu-servidor">Instálalo en tu servidor</a> ·
  <a href="#preguntas-frecuentes">Preguntas</a> ·
  <a href="#para-desarrolladores">Desarrolladores</a>
</p>

---

## ¿Para qué sirve?

Imagina que Ana quiere comprarle un auto usado a Beto. ¿Quién paga primero? Si Ana paga y el auto
tiene fallas, pierde. Si Beto entrega y Ana no paga, pierde él.

Con Cambalache:

1. **Acuerdan** qué se entrega y eligen a **Carlos**, un mecánico de confianza, como **Verificador**.
2. **Depositan**: Ana pone el pago y Beto una pequeña garantía. El dinero queda en una caja fuerte
   pública de la red, que nadie puede abrir a su antojo.
3. **Carlos revisa** el auto en persona y responde **sí** o **no** desde su billetera.
4. **Se cierra**: con el sí, Beto cobra y recupera su garantía, todo a la vez. Con el no, o si nadie
   responde a tiempo, cada quien recupera **el 100 %** de lo suyo.
5. **Sin rastro**: la sala privada que coordinó el trato se destruye y los detalles se borran.

Sirve igual para **bienes** (un auto, una bici, un equipo), **servicios** (una reparación, un sitio
web) o un **intercambio directo** de activos digitales.

> Dentro de la app hay un recorrido animado de un minuto: **«Cómo funciona»**.

---

## Pruébalo en 5 minutos

Solo necesitas [Docker](https://docs.docker.com/engine/install/). Desde la carpeta del proyecto:

```bash
./deploy/cambalache.sh demo
```

Abre **http://localhost:8080**. La demo trae su propia red de prueba con dinero ficticio y tres
personas listas para usar: **Ana** (compra), **Beto** (vende) y **Carlos** (verifica).

**Un recorrido completo:**

1. En una ventana normal entra como **Ana** → **Nuevo trato** → «Usar un ejemplo» → **Crear trato**.
2. En una ventana de incógnito (u otro navegador) entra como **Beto** → abre el trato → **Aceptar**.
3. Como **Ana**: **Asegurar el trato** y luego **Depositar ahora**.
4. Como **Beto**: **Depositar ahora**.
5. En una tercera sesión entra como **Carlos** → **Revisar y decidir** → **Aprobar entrega**.
6. Como **Beto**: **Cobrar ahora**. Verás cómo la sala privada se borra en vivo.

Prueba también a **rechazar**: al vencer el plazo, cada persona pulsa **Recuperar mi depósito**.

Para detenerla: `./deploy/cambalache.sh down`.

---

## Cómo funciona

```mermaid
flowchart LR
    A["1 · Acuerdan"] --> B["2 · Aseguran el trato"]
    B --> C["3 · Depositan"]
    C --> D{"4 · El Verificador revisa"}
    D -- "Sí" --> E["5 · Cobro simultáneo"]
    D -- "No / sin respuesta" --> F["5 · Devolución del 100 %"]
    E --> G["6 · Sin rastro"]
    F --> G
```

- **Nadie custodia tu dinero.** Los depósitos quedan en un contrato público en la red. Cambalache
  no puede moverlos, ni siquiera si quisiera.
- **La llave nunca está completa en un solo lugar.** Tu navegador crea la llave que libera el pago,
  la parte en 3 pedazos y los envía cifrados a una sala privada temporal. Solo se arma si el
  Verificador dice que sí.
- **Siempre puedes recuperar lo tuyo.** Si el trato no se aprueba a tiempo, el contrato devuelve
  cada depósito. Con tu **archivo de respaldo** puedes hacerlo desde *Recuperar fondos sin
  servidor*, aunque Cambalache desaparezca.
- **Privado y sin rastro.** Los detalles del trato no se publican en la red. La sala temporal vive
  en memoria y se destruye al terminar.

---

## Instálalo en tu servidor

Cualquier persona o comunidad puede alojar su propio Cambalache. En un servidor Linux con Docker:

```bash
git clone <este-repositorio> cambalache && cd cambalache

# Demo accesible por IP (red de prueba, dinero ficticio)
./deploy/cambalache.sh demo --host 203.0.113.7       # abre http://203.0.113.7:8080

# Demo con HTTPS automático (apunta antes el dominio a tu servidor; puertos 80 y 443 abiertos)
./deploy/cambalache.sh demo --domain tratos.ejemplo.com
```

Comandos del asistente:

| Comando | Qué hace |
|---|---|
| `./deploy/cambalache.sh demo [--host IP \| --domain DOMINIO]` | Genera `deploy/.env`, compila e inicia todo |
| `./deploy/cambalache.sh up` | Inicia o actualiza usando tu `deploy/.env` |
| `./deploy/cambalache.sh status` | Muestra qué está corriendo |
| `./deploy/cambalache.sh logs [servicio]` | Muestra los registros en vivo |
| `./deploy/cambalache.sh down` | Detiene todo (conserva los datos) |
| `./deploy/cambalache.sh reset` | Borra tratos y red de prueba para empezar de cero |

**Con una red real** (dinero de verdad): despliega el contrato de [`contracts/evm/`](./contracts/evm)
en tu red, edita en `deploy/.env` los valores de *Red de pagos* (`EVM_CHAIN_ID`, `EVM_RPC_URL`,
`EVM_RPC_PUBLIC_URL`, `HTLC_CONTRACT_ADDRESS`), pon `COMPOSE_PROFILES=tls`,
`CAMBALACHE_DEV_WALLETS=false`, y ejecuta `./deploy/cambalache.sh up`. Todas las opciones están
explicadas en [`deploy/.env.example`](./deploy/.env.example).

> ⚠️ El contrato aún no tiene una auditoría externa. Úsalo con dinero real bajo tu propio riesgo.

**Qué se instala:** el servidor de Cambalache (que también sirve la página web), un proxy que le da
acceso mínimo a Docker para crear y destruir las salas temporales y, según el modo, una red de
prueba y Caddy para HTTPS.

---

## Preguntas frecuentes

**¿Necesito una billetera?** Para la demo, no: usa las personas de prueba. Con una red real,
cualquier billetera de navegador compatible con Ethereum (por ejemplo, MetaMask).

**¿Puede Cambalache quedarse con mi dinero?** No. El dinero está en un contrato público que solo
paga al destinatario si el Verificador aprueba, o devuelve cada depósito al vencer el plazo.

**¿Y si el Verificador no responde?** Al vencer el plazo, cada quien recupera el 100 %.

**¿Y si el servidor se cae?** Descarga tu archivo de respaldo después de depositar. Con él, la página
*Recuperar fondos sin servidor* habla directo con la red.

**¿Quién puede ser Verificador?** Cualquier persona en quien ambas partes confíen y que tenga una
billetera. Solo puede responder sí o no.

**¿Funciona con tarjeta Tangem?** La integración con Tangem está en desarrollo.

---

## Para desarrolladores

<details>
<summary><strong>Estructura del repositorio y entorno</strong></summary>

| Ruta | Contenido |
|---|---|
| [`apps/web/`](./apps/web) | Interfaz web (React 19 + Vite) |
| [`crates/cambalache-server/`](./crates/cambalache-server) | Servidor autoalojado (Rust, Axum, SQLite) |
| [`crates/cambalache-ahb-node/`](./crates/cambalache-ahb-node) · [`crates/cambalache-ahb-orchestrator/`](./crates/cambalache-ahb-orchestrator) | Nodo temporal y orquestador de salas (Docker o procesos) |
| [`crates/cambalache-mpc/`](./crates/cambalache-mpc) | División del secreto en 3 fragmentos y verificación privada distribuida |
| [`crates/cambalache-htlc/`](./crates/cambalache-htlc) · [`contracts/evm/`](./contracts/evm) | Contrato de depósitos con plazo (Solidity, Foundry) y su lector en Rust |
| [`deploy/`](./deploy) | Dockerfile, Compose, Caddy y asistente de despliegue |
| [`assets/`](./assets) | Logos e [identidad visual](./assets/identidad-visual.md) |
| [`law/`](./law) · [`atlas/`](./atlas) · [`lab/`](./lab) | Especificaciones, estado vivo y PoCs (ver [AGENTS.md](./AGENTS.md)) |

```bash
nix develop            # Rust + Node.js; también .#rust, .#ui, .#contracts
cargo test --workspace # pruebas Rust (las de salas temporales: --test-threads=1 en máquinas cargadas)
cd apps/web && npm install && npm test && npm run build
./scripts/check-repo.sh
```

Desarrollo local sin Docker: arranca una red de prueba (`anvil`), despliega el contrato con
`forge script script/Deploy.s.sol:DeployScript --broadcast --unlocked --sender <cuenta 0 de anvil>`
desde `contracts/evm/`, ejecuta `cargo run -p cambalache-server` con `CAMBALACHE_DEV_WALLETS=true` y
`npm run dev` en `apps/web` (Vite redirige `/api` al servidor en `:8080`).

</details>

<details>
<summary><strong>Honestidad técnica</strong></summary>

Solo prometemos lo que está construido y verificado.

**Funciona hoy:** fragmentación del secreto en el navegador y envío cifrado a 3 nodos temporales;
verificación privada distribuida de que los fragmentos corresponden al compromiso publicado;
contrato de depósitos sin custodia con reembolso por plazo; veredicto binario firmado por el
Verificador; destrucción de los nodos al cerrar; recuperación sin servidor.

**En desarrollo (WIP):** generación distribuida de los materiales auxiliares del cómputo privado
(hoy los aporta un generador local); firma con tarjeta Tangem mediante el servidor MCP oficial de
Tangem; auditoría externa del contrato.

**Límite del mundo físico:** la red protege el dinero y los plazos, pero no inspecciona objetos ni
servicios; eso depende del Verificador que ambas partes eligen.

**Base de investigación:** inspirado en *AHB: Post-Quantum Ad Hoc Blockchain for Private Barter
(Extended Abstract)* (Avni, Buchner, Dolev y Yung, ApPLIED '25). Cambalache no afirma resistencia
cuántica: las firmas de las billeteras actuales no la ofrecen.

</details>
