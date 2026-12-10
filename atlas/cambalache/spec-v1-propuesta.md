# Propuesta de Especificación v1 — Cambalache

**ID:** `ATLAS-CAMB-SPEC-V1-PROPUESTA`  
**Estado:** `aprobado` (módulos registrados en `law/` y `atlas/` vía `ADR-CAMB-0002`; ítems de `inbox.md` pendientes de cierre formal por el usuario conforme a `CAMB-AGENT-008`)  
**Fecha:** `2026-12-09`  
**Ley correspondiente:** [law/cambalache/index.md](../../law/cambalache/index.md) · **Ítems de inbox:** `INBOX-CAMB-20261209-01`, `INBOX-CAMB-20261209-03` en [inbox.md](./inbox.md)

> **Nota para el agente implementador:** Este documento es una **propuesta autorizada de diseño en `atlas/`**. Antes de crear cualquier archivo en `law/` o promover módulos fuera de `lab/`, verifica siempre la aprobación explícita del usuario (`CAMB-AGENT-001`, `CAMB-LAB-005`).

---

## Índice

1. [Objetivo y alcance de v1](#1-objetivo-y-alcance-de-v1)
2. [Marco normativo y trazabilidad de principios](#2-marco-normativo-y-trazabilidad-de-principios)
3. [Arquitectura general de dos planos](#3-arquitectura-general-de-dos-planos)
4. [Protocolo completo de trueque de bienes y servicios](#4-protocolo-completo-de-trueque-de-bienes-y-servicios)
5. [Especificación detallada de los 6 módulos de v1](#5-especificación-detallada-de-los-6-módulos-de-v1)
   - [5.1 Módulo `mpc` — XSS y MPC de SHA-256](#51-módulo-mpc--xss-y-mpc-de-sha-256)
   - [5.2 Módulo `contracts` — HTLC sin custodia y adaptador de cadena](#52-módulo-contracts--htlc-sin-custodia-y-adaptador-de-cadena)
   - [5.3 Módulo `wallet` — Integración con Tangem Wallet y conectores sin custodia](#53-módulo-wallet--integración-con-tangem-wallet-y-conectores-sin-custodia)
   - [5.4 Módulo `ahb` — Nodos efímeros AHB, Verificador y `delete(self)`](#54-módulo-ahb--nodos-efímeros-ahb-verificador-y-deleteself)
   - [5.5 Módulo `server` — Servidor Cambalache autoalojado y autenticación](#55-módulo-server--servidor-cambalache-autoalojado-y-autenticación)
   - [5.6 Módulo `ui` — Interfaz web en lenguaje humano y recuperación sin servidor](#56-módulo-ui--interfaz-web-en-lenguaje-humano-y-recuperación-sin-servidor)
6. [Especificación de despliegue en servidor propio (Self-Hosting)](#6-especificación-de-despliegue-en-servidor-propio-self-hosting)
7. [Plan de implementación en `lab/` (PoCs aisladas)](#7-plan-de-implementación-en-lab-pocs-aisladas)
8. [Compuerta de aprobación e integración al proyecto principal](#8-compuerta-de-aprobación-e-integración-al-proyecto-principal)
9. [Pruebas integradas End-to-End (criterios de aceptación v1)](#9-pruebas-integradas-end-to-end-criterios-de-aceptación-v1)
10. [Guía operativa y reglas obligatorias para el agente implementador](#10-guía-operativa-y-reglas-obligatorias-para-el-agente-implementador)
11. [Estructura propuesta para `law/` tras aprobación](#11-estructura-propuesta-para-law-tras-aprobación)
12. [Decisiones abiertas para confirmar con el usuario](#12-decisiones-abiertas-para-confirmar-con-el-usuario)

---

## 1. Objetivo y alcance de v1

El objetivo de **Cambalache v1** es permitir que cualquier persona o comunidad despliegue **su propio servidor de Cambalache** y ofrezca un flujo completo y sin custodia de:

1. **Autenticación básica por wallet (SIWE / EIP-4361):** iniciar sesión sin contraseñas ni custodia de llaves, asignar un alias humano legible y operar de forma autenticada como Comprador, Vendedor o **Verificador**.
2. **Trueque privado de bienes, servicios o activos siguiendo el protocolo AHB:**
   - Negociación privada fuera de cadena entre dos partes y selección de un **Verificador**.
   - Generación local de `preimages` en el navegador, división mediante **XSS** ($n$ fragmentos) y cifrado extremo a extremo hacia los $n$ nodos de un **AHB** efímero levantado dinámicamente para ese trato.
   - Verificación distribuida mediante **MPC de SHA-256** sin reconstruir los `preimages`.
   - Bloqueo sin custodia en contratos **HTLC** en una cadena pública EVM (Anvil local para pruebas / testnet EVM o RPC propio en despliegue real).
   - Decisión estrictamente binaria (`aprobado` o `rechazado`) firmada con la wallet del **Verificador**.
   - Liberación atómica y simultánea de ambos `preimages` si fue `aprobado`, o recuperación garantizada por `timelock` si fue `rechazado`, si el Verificador no responde o si el servidor desaparece.
   - Destrucción real y verificable en vivo de la infraestructura temporal del trato (`delete(self)`).

### Incluido en v1

- Despliegue autoalojado reproducible (`docker compose` + entorno Nix reproducible).
- Autenticación SIWE con cookies `HttpOnly`, soporte dedicado para **Tangem Wallet** (hardware cold wallet NFC vía WalletConnect v2) y wallets EIP-1193, modo de cuentas de prueba estrictamente protegido por bandera explícita para desarrollo local (`CAMBALACHE_DEV_WALLETS=true`), y lista blanca opcional de wallets para servidores privados.
- Módulo independiente **`wallet`** (`lab/wallet/tangem-connector/` → `packages/cambalache-wallet/`) dedicado a verificar y abstraer la integración con **Tangem Wallet** (SIWE, EIP-712 del Verificador, `lockNative`, `approve` + `lockERC20`, `claim` y `refund` con ergonomía NFC), reutilizado tanto por la UI principal como por `/recuperar`.
- Tres tipos de trato en lenguaje humano: **`bien`**, **`servicio`** y **`activo_por_activo`**, respaldados por un único contrato **HTLC** en EVM (ETH nativo y ERC-20) con 3 modalidades de bloqueo (`intercambio`, `pago_con_garantia`, `garantia_mutua`).
- Implementación real en Rust de **XSS** ($n$-de-$n$) y circuito booleano completo de **MPC de SHA-256** (FIPS 180-4) con poda de estados intermedios y borrado seguro en memoria (`zeroize`).
- Clúster **AHB** efímero por trato ($n = 3$ nodos independientes) con soporte de driver `docker` (contenedores reales observables en `docker ps` durante `delete(self)`) y driver `process` (procesos locales aislados para pruebas sin daemon Docker).
- Interfaz web TypeScript en español y lenguaje cotidiano, incluyendo herramienta autónoma de recuperación directa on-chain sin servidor (`/recuperar`).
- Flujo modular estricto: 6 **PoC** aisladas en `lab/` con pruebas manuales y evidencia en `evidencia/`, compuerta de aprobación explícita del usuario y posterior integración con doble verificación end-to-end.

### Explícitamente fuera de alcance en v1 (documentado bajo `CAMB-PRIN-008`)

- Contrato **HTLC** en Solana/Anchor e intercambios cross-chain EVM ↔ Solana (en v1 el backend expone el trait `HtlcPort` listo para conectar un adaptador Solana en v2 sin rediseñar esquemas).
- Distribución multi-servidor del **AHB** entre operadores independientes en internet pública (en v1 los 3 nodos AHB se lanzan en el servidor propio con cifrado E2EE por nodo; la arquitectura de red y protocolos ya soporta URLs remotas por nodo para v2).
- Generación de triples de Beaver mediante Oblivious Transfer post-cuántico (ML-KEM + IKNP OT Extension): en v1 la fase offline de triples está abstraída tras el trait `TripleProvider` con un proveedor offline aislado (`OfflineDealerTripleProvider`), documentando con transparencia esta frontera criptográfica.
- Reputación, disputas arbitrales complejas, pagos parciales, hitos múltiples o mensajería/chat libre persistente.
- Soporte para tokens con comisiones en transferencia (*fee-on-transfer*) o *rebasing* en el contrato HTLC.
- Comunicación Web NFC directa navegador ↔ tarjeta Tangem sin app móvil (Tangem no publica SDK Web NFC de navegador para firmas en frío; la integración web soportada y oficial es vía WalletConnect v2 hacia la app móvil Tangem + toque físico NFC).
- Uso de testnets EVM (Sepolia) o redes locales (Anvil) dentro de la app comercial estándar de Tangem (la app oficial de Tangem soporta exclusivamente mainnets y no permite añadir RPCs personalizados; ver estrategia de verificación en sección 5.3).

---

## 2. Marco normativo y trazabilidad de principios

Todas las reglas vigentes de `law/cambalache/` gobiernan esta especificación. A continuación se citan literalmente las reglas aplicables (`CAMB-AGENT-003`):

| ID | Texto literal de la regla en `law/` | Cómo se garantiza en Cambalache v1 |
|---|---|---|
| `CAMB-PRIN-001` | «Ni el equipo ni la aplicación pueden tocar ni mover el dinero en ningún momento. Los fondos se bloquean en un contrato HTLC y solo los libera el preimage correcto.» | El servidor Cambalache nunca custodia llaves privadas, nunca firma transacciones de fondos y nunca recibe `preimages` ni los $n$ fragmentos XSS en claro. `CambalacheHTLC.sol` carece de `owner`, `admin` o `pause`. La página `/recuperar` y el CLI permiten reembolso directo contra el RPC si el servidor desaparece. |
| `CAMB-PRIN-002` | «O se entregan las dos partes del trato o no se entrega ninguna. Nunca puede ocurrir que una parte reciba el activo y la otra no. Los preimages de comprador y vendedor se liberan juntos.» | Todos los tratos usan dos compromisos (`H_A`, `H_B`) verificados por MPC de SHA-256 antes del bloqueo y liberados simultáneamente por los $n$ nodos AHB únicamente cuando ambos HTLCs están fondeados dentro de la ventana segura y el Verificador firma `aprobado`. El AHB no ejecuta `delete(self)` tras `RELEASED` hasta confirmar ambos `Claimed` on-chain, ambos ACKs firmados o el vencimiento del `timelock`. |
| `CAMB-PRIN-003` | «Si el verificador nunca firma o el trato se cae, cada parte recupera lo suyo cuando vence el plazo (timelock). Ningún escenario puede dejar fondos atrapados.» | Todo bloqueo en `CambalacheHTLC.sol` exige un `timelock` finito; al cumplirse `block.timestamp >= timelock`, `refund(lockId)` devuelve el 100% al `sender` original sin permiso de nadie. Se descarga `respaldo-trato.json` para recuperación autónoma. |
| `CAMB-PRIN-004` | «El mundo exterior solo observa contratos bloqueados en cadenas públicas. Quién verifica, qué condición del mundo real se pidió y por qué se liberó permanecen fuera de la cadena pública. En cambio, las dos partes del trato ven el estado en tiempo real y sin ambigüedades.» | `CambalacheHTLC.sol` solo almacena y emite `(lockId, sender, recipient, token, amount, hashlock, timelock)`. Nunca escribe `dealId`, tipo de bien/servicio ni dirección del Verificador en cadena. Las partes ven el progreso en vivo vía SSE autenticado y restringido exclusivamente a las partes del trato. |
| `CAMB-PRIN-005` | «El verificador se identifica con su wallet y emite una respuesta firmada estrictamente binaria: «aprobado» o «rechazado». Para el MVP no existen condiciones difusas ni evaluaciones parciales.» | El Verificador se autentica con su wallet (SIWE) y firma un mensaje estructurado EIP-712 `Verdict` cuyo campo `decision` solo acepta `1` (`aprobado`) o `2` (`rechazado`). La UI del Verificador muestra exclusivamente dos acciones. |
| `CAMB-PRIN-006` | «Cuando el trato se cierra o se cancela, la infraestructura temporal que ejecutó el acuerdo se destruye (`delete(self)`).» | Cada trato levanta su propio clúster efímero de 3 nodos AHB sin volúmenes persistentes. Al cerrar o cancelar, los nodos aplican `zeroize` en RAM, emiten el evento de cierre y se apagan y eliminan (`docker rm -f` + eliminación de red efímera del trato), visible en la UI y en `docker ps`. |
| `CAMB-PRIN-007` | «La interfaz muestra mensajes humanos de negocio («Esperando al mecánico») y nunca jerga criptográfica («preimage pendiente de reveal»). Toda la complejidad vive debajo y la experiencia se siente como cerrar un trato cotidiano.» | Tabla normativa de traducciones UI en la sección 5.6 (incluidos mensajes claros de toque NFC para Tangem) y prueba automatizada que falla si aparecen palabras técnicas prohibidas en las vistas principales. |
| `CAMB-PRIN-008` | «Prometer y documentar únicamente lo construido y verificable. En particular: la capa de MPC con SHA-256 es resistente a ataques cuánticos, mientras que las firmas nativas de Solana y Ethereum no lo son. Explicar este límite con claridad da credibilidad ante revisores y jueces técnicos.» | Matriz explícita de propiedades criptográficas y límites de v1 (fase online de MPC de SHA-256 post-cuántica; firmas EVM ECDSA/EIP-712 incluso en chip EAL6+ de Tangem no post-cuánticas; transporte X25519, relay WalletConnect v2 cifrado E2EE, restricción de mainnets de la app Tangem y generación offline de triples documentados con precisión; bienes físicos/servicios dependientes del Verificador). |
| `CAMB-AGENT-001` | «`law/` es la fuente autoritativa de especificaciones y reglas del proyecto. Un agente NO DEBE crear, modificar ni eliminar archivos dentro de `law/` sin permiso explícito del usuario en la conversación actual.» | Esta propuesta vive en `atlas/` y solicita permiso explícito vía `inbox.md` antes de crear cualquier archivo en `law/`. |
| `CAMB-AGENT-009` | «Todo módulo o componente nuevo se desarrolla y prueba manualmente primero de forma aislada en `lab/<modulo>/<slug>/`. Solo se integra al proyecto principal cuando el PoC está verificado y el usuario aprueba la integración.» | El plan exige implementar y verificar las 6 PoCs aisladas en `lab/` (incluyendo `wallet` para Tangem por separado) con evidencia manual en `evidencia/` antes de la compuerta de aprobación. |
| `CAMB-LAB-004` | «Ningún módulo pasa al proyecto principal sin haberse probado manualmente de forma aislada dentro de su propia PoC en `lab/`, dejando pasos reproducibles y resultados en `README.md` y `evidencia/`.» | Cada PoC en la sección 7 define un plan reproducible de pruebas manuales y los archivos exactos esperados en `evidencia/`. |
| `CAMB-LAB-005` | «Integrar una PoC requiere: (1) aprobación explícita del usuario (o ADR aceptado), (2) integración limpia en el destino del proyecto principal, (3) nueva ejecución de pruebas tras la integración completa para confirmar que funciona en conjunto con el resto del sistema, y (4) actualización de `atlas/`.» | La sección 8 y la sección 9 formalizan la compuerta de aprobación y la segunda ronda de pruebas E2E post-integración. |
| `CAMB-BUILD-001` | «**Rust:** seguridad, primitivas criptográficas (secret sharing XOR, MPC de SHA-256) y backend / coordinación efímera de nodos AHB. **TypeScript:** interfaz de usuario (UI) en lenguaje humano y clientes web. **Nix flakes:** definición reproducible de entornos de desarrollo y verificaciones del repositorio.» | `mpc`, `ahb`, `server` y adaptador `htlc` en Rust; `wallet` y `ui` en TypeScript; contratos en Solidity/Foundry (shell `.#contracts`); entornos y checks declarados en `flake.nix`. |

---

## 3. Arquitectura general de dos planos

Para conciliar el objetivo de **desplegar un servidor propio** con **cero custodia (`CAMB-PRIN-001`)** y **`delete(self)` (`CAMB-PRIN-006`)**, Cambalache v1 separa estrictamente el sistema en dos planos de ejecución más la cadena pública:

```mermaid
flowchart TB
    subgraph Clientes["Navegadores + Módulo wallet (Control de llaves y secretos)"]
        Buyer["Comprador / Parte A<br/>cambalache-wallet (Tangem WC v2 / EIP-1193)<br/>+ XSS local + E2EE"]
        Seller["Vendedor / Parte B<br/>cambalache-wallet (Tangem WC v2 / EIP-1193)<br/>+ XSS local + E2EE"]
        Verifier["Verificador<br/>cambalache-wallet (Tangem WC v2 / EIP-1193)<br/>+ Firma EIP-712 binaria"]
        Tangem["Tangem Wallet App + Tarjeta NFC<br/>(Chip EAL6+, firma física fuera del navegador)"]
        Buyer -. "WalletConnect v2 E2EE" .-> Tangem
        Seller -. "WalletConnect v2 E2EE" .-> Tangem
        Verifier -. "WalletConnect v2 E2EE" .-> Tangem
    end

    subgraph PlanoPortal["Plano 1 — Servidor Cambalache Autoalojado (Persistente, Sin Custodia)"]
        WebUI["UI estática TypeScript<br/>(Lenguaje humano + /recuperar)"]
        API["cambalache-server (Rust / Axum)<br/>Auth SIWE · Tratos · SSE · Proxy cifrado"]
        DB["SQLite local<br/>Usuarios, sesiones, metadatos mínimos"]
        Orch["Orquestador AHB<br/>(Docker API o subprocesos)"]
        API --> DB
        API --> Orch
        WebUI -. servida por .-> API
    end

    subgraph PlanoAHB["Plano 2 — Instancia AHB Efímera por Trato (Se destruye con delete(self))"]
        N1["Nodo AHB 1<br/>Share X_A,1 · X_B,1"]
        N2["Nodo AHB 2<br/>Share X_A,2 · X_B,2"]
        N3["Nodo AHB 3<br/>Share X_A,3 · X_B,3"]
        N1 <-->|"MPC de SHA-256 + Consenso"| N2
        N2 <-->|"MPC de SHA-256 + Consenso"| N3
        N3 <-->|"MPC de SHA-256 + Consenso"| N1
    end

    subgraph Cadena["Plano 3 — Cadena Pública EVM (Anvil local / Testnet / RPC propio)"]
        HTLC["CambalacheHTLC.sol<br/>(Inmutable, sin admin, SHA-256 + Timelock)"]
    end

    Buyer <-->|"HTTPS / SSE + Shares cifrados E2EE"| API
    Seller <-->|"HTTPS / SSE + Shares cifrados E2EE"| API
    Verifier <-->|"HTTPS / Firma EIP-712"| API

    API -->|"Reenvío opaco de payloads E2EE"| N1
    API -->|"Reenvío opaco de payloads E2EE"| N2
    API -->|"Reenvío opaco de payloads E2EE"| N3

    Orch -. "Crear / observar / delete(self)" .-> PlanoAHB

    Buyer -->|"lock / claim / refund directo"| HTLC
    Seller -->|"lock / claim / refund directo"| HTLC
    N1 -. "Lectura RPC (verificar HTLCs)" .-> HTLC
    N2 -. "Lectura RPC (verificar HTLCs)" .-> HTLC
    N3 -. "Lectura RPC (verificar HTLCs)" .-> HTLC
```

### Fronteras de confianza y propiedades de seguridad

1. **El servidor Cambalache nunca custodia dinero ni conoce `preimages`:**
   - Los `preimages` ($X_A, X_B$) se generan exclusivamente en el navegador (Web Crypto CSPRNG).
   - El navegador divide cada `preimage` en $n = 3$ fragmentos XSS ($X = X_1 \oplus X_2 \oplus X_3$) y **cifra cada fragmento $X_i$ con la clave pública efímera X25519 del nodo AHB $N_i$** antes de enviarlo.
   - El servidor Cambalache enruta los paquetes cifrados hacia los contenedores AHB en la red privada interna (así el operador solo expone un puerto HTTPS/HTTP hacia afuera), pero **nunca posee las claves privadas efímeras de los nodos AHB**.
   - **Honestidad técnica (`CAMB-PRIN-008`):** En v1 autoalojado en una sola máquina host, el administrador root del host podría inspeccionar memoria de los contenedores locales si actuara de forma maliciosa; la separación criptográfica por nodo y el transporte E2EE dejan la arquitectura lista para distribuir $N_1, N_2, N_3$ en servidores de distintas partes en v2, y en todos los casos el administrador del servidor **jamás puede mover fondos bloqueados en los HTLC** (solo el `recipient` inmutable puede reclamar con el `preimage`, y solo el `sender` puede reembolsar tras el `timelock`).
2. **Privacidad en cadena pública (`CAMB-PRIN-004`):**
   - La cadena pública nunca recibe descripciones del bien o servicio, alias, direcciones de Verificador ni identificadores de trato.
3. **Independencia operativa ante caída del servidor (`CAMB-PRIN-001`, `CAMB-PRIN-003`):**
   - Si el servidor propio se apaga o se borra por completo después de fondear los HTLCs, cada parte recupera el 100% de sus fondos llamando `refund(lockId)` directamente contra cualquier RPC de la cadena pública usando `/recuperar` o el CLI de recuperación.

---

## 4. Protocolo completo de trueque de bienes y servicios

### 4.1 Tipos de trato y modalidades HTLC

Cambalache v1 cubre tanto bienes físicos, servicios verificables como intercambio directo de activos usando **exactamente dos compromisos SHA-256 (`H_A`, `H_B`) y dos bloqueos en `CambalacheHTLC.sol`**:

| Tipo de trato en UI (`deal_kind`) | Modalidad HTLC (`settlement_mode`) | Bloqueo A (`HTLC_A`) | Bloqueo B (`HTLC_B`) | Quién genera `X_A` y `X_B` | Resultado si Verificador firma `aprobado` | Resultado si `rechazado` o vencimiento |
|---|---|---|---|---|---|---|
| `activo_por_activo` | `intercambio` | `sender=A`, `recipient=B`, Activo A, `H_A`, `T_A = T` | `sender=B`, `recipient=A`, Activo B, `H_B`, `T_B = T` | Parte A genera `X_A`; Parte B genera `X_B` | AHB libera `X_A` y `X_B` juntos: B reclama Activo A y A reclama Activo B | A reembolsa Activo A en `T`; B reembolsa Activo B en `T` |
| `bien` o `servicio` (contra pago) | `pago_con_garantia` | `sender=A (Comprador)`, `recipient=B (Vendedor)`, Pago acordado, `H_A`, `T_A = T` | `sender=B (Vendedor)`, `recipient=B (Vendedor)`, Garantía de cumplimiento, `H_B`, `T_B = T + Δ_garantia` | Comprador (Parte A) genera `X_A` y `X_B` | AHB libera `X_A` y `X_B` juntos: Vendedor cobra el pago (`HTLC_A`) **y** desbloquea de inmediato su garantía (`HTLC_B`) | Comprador recupera su pago en `T`; garantía del Vendedor queda inmovilizada hasta `T + Δ_garantia` y luego vuelve íntegramente a B (`CAMB-PRIN-003`) |
| `bien` o `servicio` (trueque mutuo sin pago en activo) | `garantia_mutua` | `sender=A`, `recipient=A`, Garantía A, `H_A`, `T_A = T` | `sender=B`, `recipient=B`, Garantía B, `H_B`, `T_B = T` | Parte B genera `X_A`; Parte A genera `X_B` | AHB libera `X_A` y `X_B` juntos: ambas partes desbloquean sus garantías al instante tras confirmar cumplimiento mutuo | Ambas garantías quedan inmovilizadas hasta `T` y luego cada parte recupera el 100% (`CAMB-PRIN-003`) |

> **Justificación de seguridad (por qué ningún participante puede hacer trampa antes de tiempo):**
> - En **`intercambio`**: B no conoce `X_A` (no puede robar `HTLC_A`) y A no conoce `X_B` (no puede robar `HTLC_B`).
> - En **`pago_con_garantia`**: B no conoce `X_A` (no puede cobrar el pago antes de la aprobación) ni `X_B` (no puede retirar su garantía antes de la aprobación o de `T_B`). Aunque A conoce `X_A` y `X_B`, A no obtiene ningún beneficio robando fondos ajenos porque `recipient` de ambos HTLCs es B; y si A desaparece después de fondear y enviar los shares, el AHB ya posee shares verificados por MPC de SHA-256 para liberar ambos a B cuando el Verificador apruebe.
> - En **`garantia_mutua`**: A no conoce `X_A` (no puede retirar su propia garantía antes del veredicto) y B no conoce `X_B` (no puede retirar su propia garantía antes del veredicto).
> - **Honestidad técnica (`CAMB-PRIN-008`):** Para bienes físicos y servicios fuera de cadena, la cadena pública no inspecciona la realidad física; la garantía de cumplimiento depende de la verificación binaria honesta del **Verificador** (`CAMB-PRIN-005`) y del incentivo económico/temporal de la garantía.

### 4.2 Flujo paso a paso (máquina de estados de extremo a extremo)

```text
1. DRAFT            Parte A crea propuesta (tipo, descripción, condición binaria, montos, plazos, contraparte B, Verificador V).
2. ACCEPTED         Parte B acepta los términos. El servidor solicita al Orquestador lanzar el clúster AHB efímero (3 nodos).
3. AHB_READY        Los 3 nodos AHB arrancan en memoria/tmpfs, generan sus pares X25519 + Ed25519 efímeros y publican sus claves públicas.
4. SHARES_PENDING   Los navegadores generan los preimages (32 bytes CSPRNG) según la tabla 4.1, calculan H_A = SHA256(X_A) y H_B = SHA256(X_B),
                    dividen cada secreto por XSS (X = X_1 ⊕ X_2 ⊕ X_3) y envían cada X_i cifrado E2EE al nodo N_i (junto con H_A, H_B públicos).
5. MPC_VERIFYING    Al recibir ambos conjuntos de 3 fragmentos, los 3 nodos ejecutan MPC de SHA-256 sobre (X_A,1..3) y (X_B,1..3),
                    podando estados intermedios y zeroizando triples consumidos. Verifican digest_A == H_A y digest_B == H_B.
                    - Si falla la igualdad: transición inmediata a ABORTED -> delete(self).
6. FUNDING_PENDING  El AHB firma un certificado efímero `MpcVerified(deal_hash, H_A, H_B)` visible para A y B.
                    Solo AHORA las wallets de A y B bloquean fondos on-chain en `CambalacheHTLC.sol`:
                    - Parte A ejecuta lock(...) para HTLC_A con hashlock = H_A, timelock = T_A.
                    - Parte B ejecuta lock(...) para HTLC_B con hashlock = H_B, timelock = T_B.
                    Ambos descargan su `respaldo-trato.json` local.
                    Los 3 nodos AHB consultan independientemente el RPC EVM y verifican parámetros exactos (sender, recipient, token,
                    amount, hashlock, timelock, estado=LOCKED) y margen de seguridad: min(T_A, T_B) - now >= Δ_safety.
7. AWAITING_VERIFIER Ambos HTLCs están confirmados on-chain. El trato muestra "Esperando al verificador".
                    El Verificador inicia sesión con su wallet, inspecciona el bien o servicio en el mundo real y firma EIP-712:
                    - `decision = 1 (aprobado)` -> pasa a 8A.
                    - `decision = 2 (rechazado)` -> pasa a 8B.
                    - Si se alcanza `min(T_A, T_B) - Δ_safety` sin veredicto -> pasa a 8C (`EXPIRED`).
8A. APPROVED / RELEASED
                    Cada nodo AHB verifica independientemente:
                    (i) firma EIP-712 == verifier_address, (ii) decision == 1, (iii) ambos HTLCs siguen LOCKED on-chain,
                    (iv) min(T_A, T_B) - now >= Δ_safety.
                    Los 3 nodos intercambian `NodeVote(APPROVE)` firmado; al alcanzar unanimidad (3/3), liberan simultáneamente
                    los fragmentos de X_A y X_B para reconstruir (X_A, X_B) y entregarlos a las partes autorizadas.
                    Las partes ejecutan `claim(lockId, preimage)` desde su wallet en `CambalacheHTLC.sol`.
                    Condición de cierre antes de `delete(self)` (invariante `CAMB-PRIN-002`):
                    El AHB dispara `delete(self)` en cuanto ocurre CUALQUIERA de:
                    (a) ambos eventos on-chain `Claimed(lockIdA)` y `Claimed(lockIdB)` están confirmados, O
                    (b) ambas partes confirman recepción firmada (`ack_a` y `ack_b`) + ha pasado la ventana corta de seguridad, O
                    (c) venció el timelock `max(T_A, T_B)` (en cuyo caso ambos HTLCs son reembolsables).
8B. REJECTED        Los 3 nodos verifican firma EIP-712 (`decision == 2`), registran el cierre sin revelar ningún fragmento
                    y disparan `delete(self)` de inmediato. Las partes ejecutan `refund(lockId)` al vencer T_A / T_B.
8C. EXPIRED / ABORTED
                    Se supera la ventana segura o se cancela antes de fondear: nunca se revelan fragmentos y se dispara `delete(self)`
                    de inmediato. Si algún HTLC fue fondeado, su remitente ejecuta `refund(lockId)` al vencer el timelock.
9. DESTROYED        Los 3 nodos aplican `zeroize` a toda memoria sensible, emiten el evento `AHB_DESTROYED`, se apagan y el
                    Orquestador elimina sus contenedores (`docker rm -f`) y la red efímera del trato (`docker network rm`).
```

### 4.3 Reglas temporales (`timelock` y margen de seguridad $\Delta_{\text{safety}}$)

| Parámetro | Perfil desarrollo / Anvil (`dev`) | Perfil testnet / producción (`prod`) | Propósito |
|---|---|---|---|
| `MIN_TIMELOCK_SECS` | `180` s (3 min) | `7200` s (2 h) | Tiempo mínimo desde creación hasta `T_A` |
| `SAFETY_MARGIN_SECS` ($\Delta_{\text{safety}}$) | `60` s (1 min) | `1800` s (30 min) | Ventana mínima que debe restar antes de `min(T_A, T_B)` para aceptar un veredicto `aprobado` y liberar preimages |
| `GUARANTEE_EXTRA_SECS` ($\Delta_{\text{garantia}}$) | `120` s (2 min) | `86400` s (24 h) | Tiempo adicional de `T_B = T_A + Δ_garantia` en modalidad `pago_con_garantia` |
| `AHB_SETUP_TIMEOUT_SECS` | `600` s (10 min) | `3600` s (1 h) | Si las partes no completan shares + fondeo en este plazo, el AHB aborta y ejecuta `delete(self)` |

---

## 5. Especificación detallada de los 6 módulos de v1

### 5.1 Módulo `mpc` — XSS y MPC de SHA-256

- **Lenguaje:** Rust (`CAMB-BUILD-001`)
- **PoC en `lab/`:** `lab/mpc/sha256-xss-mpc/` (`ID: LAB-MPC-SHA256-XSS-MPC`)
- **Destino integrado:** `crates/cambalache-mpc/`
- **Principios que valida:** `CAMB-PRIN-002`, `CAMB-PRIN-008`, `TERM-XSS`, `TERM-MPC-SHA256`

#### Especificación criptográfica exacta

1. **Representación de secretos y XSS ($n$-de-$n$):**
   - Un `Preimage` tiene longitud fija de **32 bytes (256 bits)**, envuelto en un tipo `Preimage([u8; 32])` con `Zeroize` y `ZeroizeOnDrop` (crate `zeroize`), **sin** implementar `Display` ni `Debug` que impriman bytes (solo imprime `Preimage([REDACTED])` — refuerzo en código de `CAMB-LAYOUT-005`).
   - Un `XssShare` tiene `party_id: u8` (`0..n-1`), `total_parties: u8` ($n \ge 2$, por defecto $n = 3$) y `bytes: [u8; 32]` con `ZeroizeOnDrop`.
   - `split_xss(secret: &Preimage, n: u8, rng: &mut impl CryptoRngCore) -> Result<Vec<XssShare>, MpcError>`:
     - Genera $n - 1$ fragmentos uniformemente aleatorios $X_0, \dots, X_{n-2} \leftarrow \{0,1\}^{256}$.
     - Calcula $X_{n-1} = X \oplus X_0 \oplus \dots \oplus X_{n-2}$.
   - `reconstruct_xss(shares: &[XssShare]) -> Result<Preimage, MpcError>`:
     - Verifica que estén presentes exactamente todos los `party_id` de `0..n-1` sin duplicados y calcula $\bigoplus_{i=0}^{n-1} X_i$.

2. **Evaluación distribuida de SHA-256 (FIPS 180-4) sobre $\mathbb{F}_2$ (XSS):**
   - **Padding determinista para preimage de 32 bytes (256 bits):**
     - Un mensaje de 32 bytes cabe en **exactamente 1 bloque SHA-256 de 512 bits (16 palabras `u32` big-endian)**:
       - `W[0..8]`: las 8 palabras secret-shared del `preimage` (256 bits).
       - `W[8] = 0x8000_0000` (constante pública).
       - `W[9..15] = 0x0000_0000` (constantes públicas).
       - `W[15] = 0x0000_0100` (longitud = 256 bits, constante pública).
     - Al ser `W[8..15]` públicos, los nodos solo comparten los 256 bits del secreto y asignan las constantes públicas únicamente a `party_id == 0` (`party_id > 0` recibe `0`).
   - **Puertas locales (0 rondas de red):**
     - `xor(a, b)`: `a_i ^ b_i`
     - `xor_const(a, k)`: si `party_id == 0` -> `a_0 ^ k`, si no -> `a_i`
     - `not(a)`: si `party_id == 0` -> `!a_0`, si no -> `a_i`
     - `rotr(a, r)` y `shr(a, r)`: operación bit a bit local sobre `a_i`
     - Por tanto $\Sigma_0(a)$, $\Sigma_1(e)$, $\sigma_0(w)$ y $\sigma_1(w)$ son **100% locales**.
   - **Puerta AND vectorizada de 32 bits mediante triples de Beaver sobre $\mathbb{F}_2$:**
     - Dado un triple de Beaver vectorizado $(a_i, b_i, c_i) \in (\mathbb{F}_2^{32})^3$ tal que $\bigoplus c_i = (\bigoplus a_i) \land (\bigoplus b_i)$:
       1. Cada nodo $i$ calcula localmente $d_i = x_i \oplus a_i$ y $e_i = y_i \oplus b_i$.
       2. Ronda de intercambio: los nodos intercambian `(d_i, e_i)` y reconstruyen $d = \bigoplus d_i$ y $e = \bigoplus e_i$.
       3. Cada nodo $i$ calcula $z_i = c_i \oplus (d \land b_i) \oplus (e \land a_i) \oplus (\mathbb{I}_{i=0} \cdot (d \land e))$.
       4. **Poda inmediata:** inmediatamente tras calcular $z_i$, el nodo hace `zeroize` de $(a_i, b_i, c_i, d_i, e_i, d, e)$ y descarta el estado de la ronda previa (optimización de poda de estados del artículo AHB).
   - **Operaciones no lineales de SHA-256:**
     - `ch(e, f, g) = g ^ and32(e, f ^ g)` — **1 ronda AND de 32 bits**.
     - `maj(a, b, c) = a ^ and32(a ^ b, a ^ c)` — **1 ronda AND de 32 bits**.
     - `add32(x, y)` (suma modular $\bmod 2^{32}$): implementar **sumador paralelo de prefijos Kogge-Stone** sobre $\mathbb{F}_2$:
       - Propagate inicial `p = x ^ y` (local), Generate inicial `g = and32(x, y)` (1 ronda).
       - 5 pasos paralelos para desplazamientos `shift` $\in \{1, 2, 4, 8, 16\}$:
         - Evaluar en **una sola ronda vectorizada** (2 palabras de 32 bits en lote = 1 mensaje):
           `g_next = g ^ and32(p, g << shift)` y `p_next = and32(p, p << shift)` (para `shift = 16`, `p_next` no es necesario -> solo 1 AND).
       - Resultado: `sum = p_0 ^ (g << 1)` (local).
       - Profundidad multiplicativa fija = **6 rondas por suma**, evaluando además `Ch` y `Maj` en paralelo dentro de la misma ronda de red cuando las dependencias lo permiten.
     - **Compresión y apertura exclusiva del digest:**
       - Tras las 64 rondas y la suma final con el vector inicial `IV` (`H0..H7` de FIPS 180-4), cada nodo abre **únicamente** sus 8 palabras finales de estado `digest_share_i: [u32; 8]`.
       - Cada nodo reconstruye `digest = ⊕ digest_share_i` y verifica `digest == expected_hashlock`.
       - En ningún punto del protocolo se reconstruye `W[0..8]` ni ningún valor intermedio desenmascarado del `preimage`.

3. **Abstracción de red y de triples (traits Rust):**
   ```rust
   #[async_trait::async_trait]
   pub trait MpcTransport: Send + Sync {
       fn party_id(&self) -> u8;
       fn total_parties(&self) -> u8;
       /// Difunde `payload` de este nodo al resto y devuelve el vector ordenado [0..n-1].
       async fn broadcast_round(&mut self, round_id: u32, payload: Vec<u8>) -> Result<Vec<Vec<u8>>, MpcError>;
   }

   pub struct BeaverTriple32 {
       pub a: u32,
       pub b: u32,
       pub c: u32,
   } // implementa Zeroize + ZeroizeOnDrop

   pub trait TripleProvider: Send {
       fn next_triple32(&mut self) -> Result<BeaverTriple32, MpcError>;
       fn next_batch(&mut self, count: usize) -> Result<Vec<BeaverTriple32>, MpcError>;
   }
   ```
   - `OfflineDealerTripleProvider`: genera el lote exacto de triples para los $n$ nodos antes de la ejecución online usando CSPRNG (`OsRng` o `ChaCha20Rng` con semilla solo en tests deterministas).
   - Se incluye una implementación de transporte en memoria (`InMemoryMeshTransport`) para pruebas unitarias rápidas y un transporte autenticado por red (`SignedTcpTransport` / HTTP-framed) para la ejecución multi-proceso en el módulo `ahb`.

4. **Pruebas obligatorias del módulo `mpc`:**
   - Coincidencia bit a bit contra `sha2::Sha256` para: preimage todo ceros, todo `0xFF`, vectores conocidos y 50 preimages aleatorios con $n \in \{2, 3, 5\}$.
   - Propiedad de privacidad: inspeccionar los mensajes capturados en el transporte y verificar que los valores `(d, e)` no contienen el preimage ni permiten reconstruirlo con $< n$ shares.
   - Detección de trampa: alterar 1 solo bit en 1 solo share -> `verify_preimage_hash` devuelve `Ok(false)` (digest != `expected_hashlock`).
   - Verificación de poda: el estado interno del motor MPC mantiene tamaño acotado constante $O(1)$ (sin historial de rondas acumuladas) y zeroiza todos los triples consumidos.

---

### 5.2 Módulo `contracts` — HTLC sin custodia y adaptador de cadena

- **Lenguaje:** Solidity `^0.8.24` (Foundry) + adaptador en Rust (`alloy`)
- **PoC en `lab/`:** `lab/contracts/htlc-evm/` (`ID: LAB-CONTRACTS-HTLC-EVM`)
- **Destino integrado:** `contracts/evm/` y `crates/cambalache-htlc/`
- **Principios que valida:** `CAMB-PRIN-001`, `CAMB-PRIN-002`, `CAMB-PRIN-003`, `CAMB-PRIN-004`, `CAMB-PRIN-008`, `TERM-HTLC`

#### Especificación de `CambalacheHTLC.sol`

El contrato es **totalmente sin custodia, inmutable, sin `owner`, sin `admin`, sin `pause` y sin `upgradeability`**.

```solidity
// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

interface ICambalacheHTLC {
    enum LockStatus {
        NONE,
        LOCKED,
        CLAIMED,
        REFUNDED
    }

    struct Lock {
        address sender;
        address recipient;
        address token;      // address(0) para ETH nativo; dirección ERC-20 en caso contrario
        uint256 amount;
        bytes32 hashlock;   // sha256(abi.encodePacked(preimage))
        uint64 timelock;    // Unix timestamp en segundos
        LockStatus status;
    }

    // Privacidad on-chain (CAMB-PRIN-004): CERO campos de negocio, dealId ni verificador.
    event Locked(
        bytes32 indexed lockId,
        address indexed sender,
        address indexed recipient,
        address token,
        uint256 amount,
        bytes32 hashlock,
        uint64 timelock
    );

    event Claimed(bytes32 indexed lockId, bytes32 preimage);
    event Refunded(bytes32 indexed lockId);

    error InvalidRecipient();
    error InvalidAmount();
    error InvalidHashlock();
    error InvalidTimelock();
    error LockAlreadyExists();
    error LockNotActive();
    error NotRecipient();
    error NotSender();
    error InvalidPreimage();
    error TimelockExpired();
    error TimelockNotReached();
    error NativeTransferFailed();
    error TokenTransferFailed();

    /// Bloquea ETH nativo. `salt` permite múltiples bloqueos con el mismo hashlock/partes sin colisión.
    function lockNative(
        address recipient,
        bytes32 hashlock,
        uint64 timelock,
        bytes32 salt
    ) external payable returns (bytes32 lockId);

    /// Bloquea un token ERC-20 (requiere `approve` previo).
    function lockERC20(
        address recipient,
        address token,
        uint256 amount,
        bytes32 hashlock,
        uint64 timelock,
        bytes32 salt
    ) external returns (bytes32 lockId);

    /// Libera los fondos al `recipient` al presentar el `preimage` de 32 bytes cuyo sha256 == hashlock.
    function claim(bytes32 lockId, bytes32 preimage) external;

    /// Devuelve el 100% de los fondos al `sender` cuando `block.timestamp >= timelock`.
    function refund(bytes32 lockId) external;

    function getLock(bytes32 lockId) external view returns (Lock memory);
}
```

#### Invariantes obligatorias del contrato

1. **Cálculo determinista de `lockId`:**
   `lockId = sha256(abi.encode(block.chainid, address(this), msg.sender, recipient, token, amount, hashlock, timelock, salt))`.
   Si `locks[lockId].status != LockStatus.NONE`, revertir con `LockAlreadyExists()`.
2. **Validaciones en `lockNative` y `lockERC20`:**
   - `recipient != address(0)` (nota: `recipient == msg.sender` SÍ está permitido porque sustenta `pago_con_garantia` y `garantia_mutua`).
   - `amount > 0` (`msg.value > 0` en `lockNative`).
   - `hashlock != bytes32(0)`.
   - `timelock > uint64(block.timestamp)`.
   - En `lockERC20`: verificar el balance antes y después de `transferFrom` para rechazar tokens *fee-on-transfer* (`actualReceived == amount`), usando transferencia segura compatible con tokens que no retornan `bool` (como USDT).
3. **Validaciones en `claim(lockId, preimage)`:**
   - `lock.status == LockStatus.LOCKED`.
   - `msg.sender == lock.recipient` (previene front-running de terceros; solo el destinatario legítimo reclama).
   - `uint64(block.timestamp) < lock.timelock` (límite estricto para evitar ambigüedad con `refund`).
   - `sha256(abi.encodePacked(preimage)) == lock.hashlock` (usa el precompilado estándar SHA-256 de EVM).
   - **Checks-Effects-Interactions + ReentrancyGuard:** actualizar `lock.status = LockStatus.CLAIMED` **antes** de transferir ETH/ERC-20.
4. **Validaciones en `refund(lockId)`:**
   - `lock.status == LockStatus.LOCKED`.
   - `msg.sender == lock.sender`.
   - `uint64(block.timestamp) >= lock.timelock`.
   - Actualizar `lock.status = LockStatus.REFUNDED` **antes** de devolver fondos al `sender`.
5. **Conservación total de fondos:** el balance del contrato siempre es $\ge$ la suma de todos los bloqueos en estado `LOCKED`, y el contrato no tiene función `receive()` ni `fallback()` (rechaza ETH enviado por accidente fuera de `lockNative`).

#### Adaptador Rust (`crates/cambalache-htlc/`)

Define el puerto agnóstico de cadena (preparado para conectar Solana en v2):

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainKind {
    Evm { chain_id: u64 },
    // Futuro v2: Solana { cluster: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OnChainLockStatus {
    None,
    Locked,
    Claimed,
    Refunded,
}

#[derive(Debug, Clone)]
pub struct OnChainLock {
    pub lock_id: [u8; 32],
    pub sender: String,
    pub recipient: String,
    pub token: Option<String>, // None = moneda nativa
    pub amount_wei: String,    // decimal exacto sin pérdida de precisión
    pub hashlock: [u8; 32],
    pub timelock_unix: u64,
    pub status: OnChainLockStatus,
}

#[async_trait::async_trait]
pub trait HtlcReader: Send + Sync {
    async fn get_lock(&self, lock_id: [u8; 32]) -> Result<OnChainLock, HtlcError>;
    async fn current_block_timestamp(&self) -> Result<u64, HtlcError>;
}
```

> **Nota de cero custodia:** Los nodos AHB y el servidor Cambalache solo utilizan `HtlcReader` (lectura RPC). Las transacciones de escritura (`lock`, `claim`, `refund`) las firman **exclusivamente** las wallets de los usuarios (en navegador o mediante el CLI de recuperación local).

#### Token de prueba para desarrollo local

Incluir un contrato `MockERC20.sol` (p. ej. `TestUSDC`, 6 decimales, función `mint` abierta **solo** para Anvil / testnets locales, nunca desplegado en mainnet) para probar tanto pagos en ETH nativo como pagos/garantías en ERC-20.

---

### 5.3 Módulo `wallet` — Integración con Tangem Wallet y conectores sin custodia

- **Lenguaje:** TypeScript (`CAMB-BUILD-001`) — paquete independiente reutilizable
- **PoC en `lab/`:** `lab/wallet/tangem-connector/` (`ID: LAB-WALLET-TANGEM-CONNECTOR`)
- **Destino integrado:** `packages/cambalache-wallet/` (paquete del workspace `pnpm` consumido por `apps/web/` y `/recuperar`)
- **Principios que valida:** `CAMB-PRIN-001`, `CAMB-PRIN-003`, `CAMB-PRIN-005`, `CAMB-PRIN-007`, `CAMB-PRIN-008`

#### Por qué es un módulo separado

La firma con hardware cold wallet (**Tangem Wallet** con chip seguro EAL6+ y toque físico NFC vía app móvil) introduce requisitos propios de sesión, timeouts largos, flujos de doble toque NFC en ERC-20, serialización estricta EIP-712 y restricciones de redes soportadas. Separarlo en el módulo `wallet` permite **desarrollarlo y verificarlo manualmente de forma aislada con una tarjeta Tangem real en `lab/wallet/tangem-connector/`** (`CAMB-LAB-004`) antes de acoplarlo a la interfaz web completa.

#### Contrato de interfaz unificada (`WalletAdapter`)

Todo el acceso a firmas y transacciones crypto desde `ui` y `/recuperar` pasa exclusivamente por esta interfaz:

```typescript
export type WalletProviderKind = "tangem_wc" | "injected_eip1193" | "dev_anvil";

export type WalletInteractionState =
  | { status: "disconnected" }
  | { status: "connecting"; provider: WalletProviderKind; qrUri?: string; tangemDeepLink?: string }
  | { status: "connected"; address: `0x${string}`; chainId: number; provider: WalletProviderKind }
  | {
      status: "awaiting_nfc_tap";
      provider: WalletProviderKind;
      humanPrompt: string;
      step?: { current: number; total: number };
      startedAtMs: number;
      timeoutMs: number;
    }
  | { status: "broadcasting"; txHash: `0x${string}` };

export interface HtlcTarget {
  contractAddress: `0x${string}`;
  chainId: number;
  rpcUrl: string;
}

export interface VerdictTypedData {
  domain: {
    name: "CambalacheAHB";
    version: "1";
    chainId: number;
    verifyingContract: `0x${string}`;
  };
  message: {
    dealCommitment: `0x${string}`;
    hashlockA: `0x${string}`;
    hashlockB: `0x${string}`;
    decision: 1 | 2;
    issuedAt: bigint;
    expiresAt: bigint;
  };
}

export interface WalletAdapter {
  readonly kind: WalletProviderKind;
  getState(): WalletInteractionState;
  subscribe(listener: (state: WalletInteractionState) => void): () => void;
  connect(opts: { chainId: number; rpcUrl: string; walletConnectProjectId?: string }): Promise<{
    address: `0x${string}`;
    chainId: number;
  }>;
  disconnect(): Promise<void>;
  ensureChain(chainId: number): Promise<void>;

  // 1. Autenticación SIWE (personal_sign)
  signSiweMessage(message: string): Promise<`0x${string}`>;

  // 2. Firma binaria del Verificador (eth_signTypedData_v4)
  signVerdict(payload: VerdictTypedData): Promise<`0x${string}`>;

  // 3. Operaciones on-chain sobre CambalacheHTLC.sol (eth_sendTransaction)
  lockNative(params: HtlcTarget & {
    recipient: `0x${string}`;
    hashlock: `0x${string}`;
    timelock: bigint;
    salt: `0x${string}`;
    amountWei: bigint;
  }): Promise<{ txHash: `0x${string}`; lockId: `0x${string}` }>;

  lockERC20(params: HtlcTarget & {
    recipient: `0x${string}`;
    token: `0x${string}`;
    amount: bigint;
    hashlock: `0x${string}`;
    timelock: bigint;
    salt: `0x${string}`;
  }): Promise<{ approveTxHash?: `0x${string}`; txHash: `0x${string}`; lockId: `0x${string}` }>;

  claim(params: HtlcTarget & {
    lockId: `0x${string}`;
    preimage: `0x${string}`;
  }): Promise<{ txHash: `0x${string}` }>;

  refund(params: HtlcTarget & {
    lockId: `0x${string}`;
  }): Promise<{ txHash: `0x${string}` }>;
}
```

#### Requisitos obligatorios de `TangemWalletConnectAdapter`

1. **Transporte WalletConnect v2 (Reown / `@walletconnect/ethereum-provider` + `viem`):**
   - Genera un código QR estándar de WalletConnect v2 (`wc:...`) para escritorio y un enlace directo móvil (`tangem://wc?uri=<uri_encoded>`) para dispositivos móviles.
   - Configura namespaces CAIP-2/CAIP-10 bajo `eip155` solicitando exactamente los métodos:
     - `personal_sign` (SIWE / EIP-4361)
     - `eth_signTypedData_v4` (veredicto binario EIP-712 del **Verificador**)
     - `eth_sendTransaction` (`lockNative`, `approve`, `lockERC20`, `claim`, `refund`)
     - `wallet_switchEthereumChain`
     y eventos `["chainChanged", "accountsChanged"]`.
   - Usa `optionalNamespaces` para cadenas EVM adicionales soportadas para no romper la negociación si el usuario solo tiene activada la cadena objetivo del servidor en su app Tangem.
   - Verifica estrictamente que el `chainId` activo de la sesión coincida con `target.chainId` antes de cualquier firma o envío de transacción.
2. **Ergonomía de firma física NFC (`awaiting_nfc_tap`) y timeouts largos:**
   - Tiempo máximo de espera por solicitud de firma/transacción: **180 segundos** (configurable, nunca menor a 120 s), con cancelación limpia por el usuario.
   - Emite `awaiting_nfc_tap` antes de cada solicitud remota hacia Tangem, con mensaje humano (`CAMB-PRIN-007`) como *"Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar"*.
   - **Flujo ERC-20 seguro en 2 pasos secuenciales:**
     1. Lee `allowance(owner, htlcContract)` vía RPC público (`viem` `publicClient`).
     2. Si `allowance < amount`, emite `step: { current: 1, total: 2 }` y envía `approve(htlcContract, amount)` (**monto exacto**, nunca aprobación ilimitada `MaxUint256`), esperando `waitForTransactionReceipt` confirmado en cadena.
     3. Emite `step: { current: 2, total: 2 }` y envía `lockERC20(...)`, esperando recibo confirmado y extrayendo `lockId` del evento `Locked` (verificando además que coincida con el `sha256` determinista esperado).
3. **Compatibilidad estricta EIP-712 y análisis de seguridad de Tangem (Blockaid):**
   - `eth_signTypedData_v4` envía `[checksumAddress, JSON.stringify(fullEip712Object)]` incluyendo explícitamente `types.EIP712Domain` y `types.Verdict`, sin objetos sin serializar ni enteros `BigInt` sin convertir a string/número JSON válido.
   - El contrato `CambalacheHTLC.sol` desplegado en mainnet L2 debe verificarse en el explorador (Sourcify / Basescan / Polygonscan) para que la simulación en la app de Tangem muestre el nombre y parámetros legibles sin alertas falsas.
4. **Resiliencia de sesión móvil:**
   - Escucha `session_delete`, `session_expire`, `disconnect` y cambios de cuenta/red; limpia el estado local y expone una acción explícita `resetSession()` para destrabar sesiones antiguas de WalletConnect v2.
   - **Cero custodia garantizada (`CAMB-PRIN-001`):** el módulo `wallet` nunca recibe ni almacena claves privadas, ni toca `preimages` fuera del argumento explícito de `claim()` cuando la parte legítima ya decidió reclamar sus propios fondos.

#### Otros dos adaptadores incluidos en `packages/cambalache-wallet/`

- **`InjectedEip1193Adapter`:** soporte complementario para wallets de navegador (MetaMask, Rabby) — útil en Sepolia/Anvil o para contrapartes que no tengan tarjeta Tangem.
- **`DevAnvilAdapter`:** únicamente habilitado cuando `CAMBALACHE_DEV_WALLETS=true` y `chainId === 31337` (Anvil local), firmando localmente en el navegador con las cuentas deterministas de prueba de Anvil (`#0`, `#1`, `#2`).

#### Límites reales de Tangem y honestidad técnica (`CAMB-PRIN-008`)

1. **Sin Web NFC directo en navegador:** Tangem no ofrece SDK Web NFC para navegadores; la integración web oficial funciona mediante **WalletConnect v2** hacia la app móvil Tangem + toque físico NFC en el teléfono.
2. **Solo mainnets en la app comercial de Tangem (sin Sepolia ni Anvil):** La app oficial de Tangem (iOS/Android) soporta exclusivamente mainnets (Ethereum `1`, Base `8453`, Polygon `137`, Arbitrum `42161`, Optimism `10`, etc.) y no permite configurar RPCs personalizados ni testnets como Sepolia o Anvil (`31337`).
   - **Consecuencia en pruebas:** las pruebas automatizadas en CI/local validan el código real de `TangemWalletConnectAdapter` contra un **respondedor simulado WalletConnect v2 headless** conectado a Anvil, mientras que la **prueba manual con tarjeta física Tangem en `lab/wallet/tangem-connector/`** se ejecuta sobre una **L2 EVM mainnet de costo mínimo** (recomendado: **Base Mainnet `eip155:8453`** o **Polygon `eip155:137`**, donde SIWE y EIP-712 cuestan **$0** y `lockNative`/`claim`/`refund` con montos simbólicos cuestan centavos), o con una build de desarrollo de `tangem-app-android`/`tangem-app-ios` si el equipo compila una versión con testnet.
3. **Relay de WalletConnect v2 (`WALLETCONNECT_PROJECT_ID`):** conectar la app oficial de Tangem requiere configurar una variable `WALLETCONNECT_PROJECT_ID` (gratuita en Reown Cloud) para el relay cifrado E2EE `wss://relay.walletconnect.com`. El relay jamás ve claves privadas, `preimages` ni fragmentos `XSS`. Si el operador deja `WALLETCONNECT_PROJECT_ID` vacío, el servidor sigue 100% operativo en modo autosuficiente con EIP-1193/Anvil.
4. **Frontera post-cuántica (`CAMB-PRIN-008`):** aunque el chip EAL6+ de la tarjeta Tangem brinda seguridad física de grado hardware contra extracción de claves, las firmas EVM `secp256k1` emitidas por Tangem **no** son post-cuánticas (a diferencia del `MPC de SHA-256` del AHB).

---

### 5.4 Módulo `ahb` — Nodos efímeros AHB, Verificador y `delete(self)`

- **Lenguaje:** Rust (`CAMB-BUILD-001`)
- **PoC en `lab/`:** `lab/ahb/ephemeral-cluster/` (`ID: LAB-AHB-EPHEMERAL-CLUSTER`)
- **Destino integrado:** `crates/cambalache-ahb-node/` (binario `cambalache-ahb-node`) y `crates/cambalache-ahb-orchestrator/`
- **Principios que valida:** `CAMB-PRIN-002`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`, `TERM-AHB`, `TERM-VERIFICADOR`, `TERM-DELETE-SELF`

#### Arquitectura de un nodo AHB (`cambalache-ahb-node`)

Cada instancia de trato levanta **$n = 3$ nodos independientes** (`party_id` `0`, `1`, `2`) con almacenamiento estrictamente en memoria RAM (sin base de datos en disco, sin volúmenes montados, sistema de archivos raíz de solo lectura en Docker `--read-only`).

1. **Identidad efímera al arrancar:**
   - Al iniciar, cada nodo genera en memoria:
     - Par `Ed25519` efímero para firmar mensajes entre nodos AHB y certificados de estado.
     - Par `X25519` efímero para recibir fragmentos XSS cifrados E2EE desde el navegador del usuario (el sobre E2EE usa `X25519` efímero del cliente + `HKDF-SHA256` con contexto `"cambalache-ahb-share-v1|" || deal_id || party_id` + `ChaCha20-Poly1305`).
   - Cada nodo recibe por variables de entorno únicamente la configuración pública e inmutable del trato:
     - `DEAL_ID`, `PARTY_ID`, `TOTAL_PARTIES=3`, `PEER_URLS`, `CHAIN_ID`, `RPC_URL`, `HTLC_CONTRACT`, `PARTY_A_ADDR`, `PARTY_B_ADDR`, `VERIFIER_ADDR`, `SETTLEMENT_MODE`, `EXPECTED_TOKEN_A`, `EXPECTED_AMOUNT_A`, `EXPECTED_TOKEN_B`, `EXPECTED_AMOUNT_B`, `TIMELOCK_A`, `TIMELOCK_B`, `SAFETY_MARGIN_SECS`, `CALLBACK_EVENT_URL`, `CALLBACK_HMAC_SECRET`.
2. **Endpoints HTTP internos del nodo AHB:**
   - `GET /node/info`: devuelve `{ party_id, deal_id, state, x25519_pubkey, ed25519_pubkey, hashlock_a, hashlock_b, mpc_verified }`.
   - `POST /node/shares`: recibe `{ leg: "A" | "B", hashlock_hex, sender_address, sender_signature_eip191, e2ee_ephemeral_pubkey, nonce, ciphertext }` -> verifica firma del remitente autorizado según la tabla 4.1, descifra el fragmento XSS de 32 bytes en memoria (`ZeroizeOnDrop`) y dispara automáticamente el **MPC de SHA-256** cuando los 3 nodos poseen los fragmentos de la pierna correspondiente.
   - `POST /node/mpc/round`: canal peer-to-peer firmado con `Ed25519` entre los 3 nodos para intercambiar rondas del `MPC de SHA-256` y votos de consenso (`NodeVote`).
   - `POST /node/htlcs/register`: recibe `{ lock_id_a, lock_id_b }` -> cada nodo consulta independientemente el RPC EVM vía `HtlcReader` y valida los 7 campos exactos de ambos HTLCs + margen $\Delta_{\text{safety}}$.
   - `POST /node/verdict`: recibe la firma **EIP-712** binaria del **Verificador**.
   - `GET /node/release`: disponible **únicamente** en estado `RELEASED` con prueba autenticada de pertenencia al trato (`Parte A` o `Parte B`); entrega el fragmento liberado de este nodo (o el paquete reconstruible) para su reclamo on-chain.
   - `POST /node/ack-received`: permite a Parte A / Parte B enviar confirmación firmada de haber recibido su `preimage`.
   - `POST /node/delete-self` (interno o auto-disparado): dispara borrado seguro y terminación ordenada (`exit(0)`).

3. **Formato exacto EIP-712 del veredicto binario del Verificador (`CAMB-PRIN-005`):**
   - Dominio EIP-712:
     - `name`: `"CambalacheAHB"`
     - `version`: `"1"`
     - `chainId`: `<u64>`
     - `verifyingContract`: `<htlc_contract_address>`
   - Tipo primario `Verdict`:
     - `dealCommitment: bytes32` (`sha256("cambalache-verdict-v1" || deal_id_bytes || hashlock_a || hashlock_b || party_a || party_b || verifier)`)
     - `hashlockA: bytes32`
     - `hashlockB: bytes32`
     - `decision: uint8` (`1` = `aprobado`, `2` = `rechazado`; cualquier otro valor se rechaza con HTTP 400)
     - `issuedAt: uint64`
     - `expiresAt: uint64`
   - Cada nodo verifica `ecrecover` contra `VERIFIER_ADDR`, unicidad (la primera firma válida congela el veredicto), vigencia temporal y estado on-chain de ambos HTLCs.

4. **Consenso y liberación atómica (`CAMB-PRIN-002`):**
   - Si el veredicto es `1` (`aprobado`), cada nodo valida on-chain que ambos HTLCs estén `LOCKED` y que `min(timelock_a, timelock_b) - block_timestamp >= SAFETY_MARGIN_SECS`.
   - Cada nodo firma y difunde `NodeVote { deal_id, party_id, verdict_hash, action: Release }`.
   - Solo al recibir las 3 firmas válidas (3/3 unanimidad), los nodos transicionan a `RELEASED` y exponen sus fragmentos de `X_A` y `X_B` simultáneamente.
   - Un bucle vigilante en cada nodo consulta periódicamente el RPC EVM (cada 2 s en dev / 5 s en prod). Cuando observa ambos HTLCs en estado `CLAIMED` (o recibe ambos `ack` firmados + gracia corta, o vence `max(timelock_a, timelock_b)`), inicia automáticamente **`delete(self)`**.

5. **Protocolo `delete(self)` verificable en vivo (`CAMB-PRIN-006`):**
   - Al entrar en `DELETING_SELF`:
     1. Ejecuta `zeroize()` explícito sobre: fragmentos `X_A,i`, `X_B,i`, claves efímeras `X25519` y `Ed25519`, y cualquier caché de triples de Beaver.
     2. Envía un webhook firmado `AHB_NODE_SELF_DESTRUCTING` al servidor Cambalache (propagado por SSE a la UI en tiempo real).
     3. Cierra el socket HTTP y termina el proceso con código `0`.
   - El **Orquestador AHB (`cambalache-ahb-orchestrator`)** implementa un trait `AhbRuntimeDriver` con dos drivers:
     - **`DockerAhbDriver` (predeterminado en despliegue propio y demo en vivo):**
       - Usa el crate `bollard` contra el socket Docker (idealmente protegido por un proxy de socket restringido — ver sección 6).
       - Crea una red Docker efímera aislada `cambalache-ahb-<deal_short>` con etiqueta `cambalache.deal_id=<deal_id>`.
       - Lanza 3 contenedores con nombres visibles `cambalache-ahb-<deal_short>-n0`, `...-n1`, `...-n2`, `--read-only`, `--tmpfs /tmp:noexec,nosuid,size=16m`, límites de CPU/RAM (`--memory=64m`), sin volúmenes.
       - Al ejecutarse `delete(self)`, espera la salida limpia (máx. 5 s), fuerza eliminación (`remove_container(force=true, v=true)`), elimina la red efímera `cambalache-ahb-<deal_short>` y emite `AHB_CLUSTER_DESTROYED` con los IDs de contenedores destruidos (verificable con `docker ps -a --filter label=cambalache.deal_id=...` devolviendo 0 filas!).
     - **`ProcessAhbDriver` (para pruebas rápidas en CI y entornos sin Docker daemon):**
       - Lanza 3 subprocesos `cambalache-ahb-node` en puertos efímeros locales `127.0.0.1:0`, supervisa su salida, verifica `exit(0)` / `kill` y limpia directorios temporales.

---

### 5.5 Módulo `server` — Servidor Cambalache autoalojado y autenticación

- **Lenguaje:** Rust (`Axum` + `Tokio` + `SQLite` vía `sqlx` o `rusqlite`)
- **PoC en `lab/`:** `lab/server/selfhost-api/` (`ID: LAB-SERVER-SELFHOST-API`)
- **Destino integrado:** `crates/cambalache-server/`
- **Principios que valida:** `CAMB-PRIN-001`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`, `CAMB-PRIN-007`

#### 1. Workflow de autenticación (SIWE — EIP-4361)

- **Sin contraseñas, sin custodia, sin proveedores externos.**
- Endpoints:
  - `GET /api/v1/config`: configuración pública del servidor (nombre de instancia, `chainId`, `chainName`, `rpcPublicUrl`, `htlcContractAddress`, tokens soportados con alias legibles, `walletConnectProjectId` opcional para habilitar Tangem Wallet, `tangemEnabled`, `devWalletsEnabled`, versión).
  - `POST /api/v1/auth/nonce`: genera un nonce CSPRNG de 16 bytes en hex (TTL 300 s, de un solo uso), devuelve `{ nonce, domain, uri, chainId, statement }`.
    - `statement` en lenguaje humano (`CAMB-PRIN-007`): `"Inicia sesión en Cambalache. Esta firma solo comprueba tu identidad y no mueve dinero ni tiene costo."`
  - `POST /api/v1/auth/verify`: recibe `{ message, signature }`:
    1. Parsea el mensaje EIP-4361 y verifica `domain`, `uri`, `chainId`, `nonce` (existente, no expirado, no consumido — se marca consumido atómicamente) y `expirationTime`.
    2. Verifica la firma EIP-191 y extrae `address` normalizada en minúsculas + EIP-55.
    3. Si `ALLOWED_WALLETS` está configurado en el servidor propio (servidor privado comunitario), valida membresía.
    4. Crea o actualiza el usuario en SQLite (`users`) y crea una sesión con token opaco de 256 bits (almacenado hasheado con SHA-256 en `sessions`, TTL configurable por defecto 24 h).
    5. Devuelve `Set-Cookie: cambalache_session=<token>; HttpOnly; SameSite=Strict; Path=/` (+ `Secure` cuando `APP_ORIGIN` es `https://`).
  - `GET /api/v1/auth/me`: devuelve `{ address, displayName, createdAt }` (o `401`).
  - `PATCH /api/v1/auth/profile`: permite fijar o editar `displayName` (p. ej. `"Ana"`, `"Taller Mecánico Carlos"`, máx. 40 caracteres UTF-8 limpios).
  - `POST /api/v1/auth/logout`: revoca la sesión actual y expira la cookie.
- **Modo pruebas locales (`CAMBALACHE_DEV_WALLETS=true`):**
  - Apagado por defecto (`false`). Si está activo **y** la cadena es local (p. ej. `chainId == 31337` Anvil), `GET /api/v1/config` indica `devWalletsEnabled: true` para que la UI muestre un selector de wallets locales de prueba (las cuentas deterministas de Anvil #0 Comprador, #1 Vendedor, #2 Verificador) que firman localmente en el navegador con `viem` — ¡el servidor nunca firma por el usuario!

#### 2. Contrato completo de API de trueques

Todos los endpoints `/api/v1/deals*` requieren sesión autenticada válida y **control de acceso estricto (RBAC por trato)**: solo `party_a`, `party_b` y `verifier` del trato pueden leer su estado o suscribirse a sus eventos (`CAMB-PRIN-004`). Cualquier otra wallet recibe `404 Not Found` (evitando filtrar siquiera la existencia de un trato).

| Método y Ruta | Actor autorizado | Propósito y payload clave |
|---|---|---|
| `POST /api/v1/deals` | Cualquier usuario autenticado (`party_a`) | Crea propuesta de trato: `{ kind: "bien"\|"servicio"\|"activo_por_activo", settlementMode: "intercambio"\|"pago_con_garantia"\|"garantia_mutua", title, description, verificationCondition, partyBAddress, verifierAddress, legA: { token, amountWei }, legB: { token, amountWei }, timelockDurationSecs, guaranteeExtraSecs? }`. Valida que `partyA`, `partyB` y `verifier` sean 3 direcciones distintas (excepto en pruebas explícitamente documentadas? **No: siempre 3 direcciones distintas** para preservar independencia del Verificador!). |
| `GET /api/v1/deals` | Usuario autenticado | Lista únicamente los tratos donde el usuario es `party_a`, `party_b` o `verifier`, con su rol y estado humano. |
| `GET /api/v1/deals/{id}` | `party_a`, `party_b`, `verifier` | Detalle completo del trato, estado actual, claves públicas efímeras de los 3 nodos AHB (si está activo), `lockIdA`/`lockIdB` (si existen) y estado vivo de cada nodo AHB (`running`/`destroyed`). |
| `POST /api/v1/deals/{id}/accept` | `party_b` | Acepta la propuesta (en estado `DRAFT`). Dispara al Orquestador para levantar los 3 nodos AHB y transiciona a `AHB_READY`. |
| `POST /api/v1/deals/{id}/cancel` | `party_a` o `party_b` | Cancela un trato antes de la confirmación de ambos HTLCs (`DRAFT`, `AHB_READY`, `SHARES_PENDING`, `MPC_VERIFYING`, `FUNDING_PENDING`). Si existe AHB activo, dispara inmediatamente `delete(self)`. |
| `POST /api/v1/deals/{id}/ahb/node/{party_id}/shares` | `party_a` o `party_b` | **Proxy opaco:** reenvía el sobre cifrado E2EE al nodo AHB `{party_id}` sin inspeccionar ni registrar el `ciphertext`. |
| `POST /api/v1/deals/{id}/htlcs` | `party_a` o `party_b` | Registra `{ leg: "A"\|"B", lockId, txHash }`. Cuando ambas piernas están registradas, el servidor notifica a los 3 nodos AHB (`/node/htlcs/register`) para que verifiquen independientemente on-chain. |
| `POST /api/v1/deals/{id}/verdict` | `verifier` | Reenvía la firma EIP-712 binaria (`aprobado` o `rechazado`) a los 3 nodos AHB. |
| `GET /api/v1/deals/{id}/release` | `party_a` o `party_b` | Solo en estado `RELEASED`: recolecta los fragmentos liberados por los 3 nodos AHB para que el cliente reconstruya localmente el `preimage` y firme `claim()` con su wallet. **El servidor jamás persiste estos datos en SQLite ni en logs.** |
| `POST /api/v1/deals/{id}/ack-release` | `party_a` o `party_b` | Reenvía el ACK firmado de recepción de preimage a los 3 nodos AHB. |
| `GET /api/v1/deals/{id}/events` | `party_a`, `party_b`, `verifier` | Flujo **SSE (Server-Sent Events)** en tiempo real con cambios de estado del trato, progreso del MPC, confirmación de fondos, veredicto y eventos en vivo de destrucción de cada contenedor AHB (`delete(self)`). |
| `POST /api/v1/internal/ahb-events` | Solo nodos AHB (firmado HMAC) | Webhook interno por el que los nodos AHB reportan transiciones (`MPC_VERIFIED`, `HTLCS_LOCKED`, `RELEASED`, `REJECTED`, `AHB_NODE_SELF_DESTRUCTING`, `AHB_CLUSTER_DESTROYED`). |
| `GET /api/v1/health` | Público | Salud del servidor, conectividad RPC EVM y disponibilidad del runtime AHB (`docker` / `process`). |

#### 3. Esquema SQLite y política de retención mínima (`CAMB-PRIN-006`)

Tablas en SQLite (migraciones embebidas con `sqlx::migrate!`):
- `users (address PRIMARY KEY, display_name, created_at, updated_at)`
- `auth_nonces (nonce PRIMARY KEY, domain, expires_at, consumed_at)`
- `sessions (token_hash PRIMARY KEY, address, expires_at, created_at)`
- `deals (id PRIMARY KEY, kind, settlement_mode, title, description, verification_condition, party_a, party_b, verifier, token_a, amount_a, token_b, amount_b, timelock_a, timelock_b, hashlock_a, hashlock_b, lock_id_a, lock_id_b, state, ahb_cluster_ref, verdict_decision, created_at, updated_at, destroyed_at)`

**Política configurable `RETENTION_MODE`:**
- `ephemeral` (predeterminado en demo de máxima privacidad): al completarse `delete(self)`, el servidor sobreescribe/purga `description`, `verification_condition`, `verifier`, `hashlock_a`, `hashlock_b` del registro en SQLite (dejando solo un comprobante local mínimo `id`, `state`, `destroyed_at` o eliminando la fila tras confirmación).
- `minimal`: conserva el resumen de estado histórico para el tablero del usuario, garantizando siempre que **nunca** existan columnas ni logs con `preimages`, fragmentos XSS ni claves privadas efímeras.

---

### 5.6 Módulo `ui` — Interfaz web en lenguaje humano y recuperación sin servidor

- **Lenguaje:** TypeScript + React 19 + Vite + `packages/cambalache-wallet` (`viem` + WalletConnect v2) + `@noble/curves` + `@noble/ciphers`
- **PoC en `lab/`:** `lab/ui/web-app/` (`ID: LAB-UI-WEB-APP`)
- **Destino integrado:** `apps/web/` (los archivos compilados `dist/` se sirven desde `cambalache-server` en el despliegue propio)
- **Principios que valida:** `CAMB-PRIN-001`, `CAMB-PRIN-003`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`, `CAMB-PRIN-007`, `CAMB-PRIN-008`

#### 1. Rutas y pantallas de v1

1. **`/ingresar` — Autenticación sin custodia:**
   - Dos opciones claras (consumiendo `packages/cambalache-wallet`):
     - **"Conectar Tangem Wallet (tarjeta física)"** (visible cuando `tangemEnabled: true`): abre modal con código QR de WalletConnect v2 y enlace móvil, guía paso a paso en lenguaje cotidiano (*"Abre la app de Tangem, escanea el código y acerca tu tarjeta"*) y firma SIWE.
     - **"Conectar billetera del navegador"** (`InjectedEip1193Adapter`: MetaMask, Rabby, etc.) + flujo SIWE de 1 clic.
   - Si el servidor anuncia `devWalletsEnabled: true`, bloque claramente etiquetado **"Modo de pruebas local (Anvil)"** con 3 botones rápidos: *"Entrar como Ana (Compradora)"*, *"Entrar como Beto (Vendedor)"*, *"Entrar como Carlos (Verificador)"* para probar el flujo completo sin hardware ni extensiones.
   - Campo opcional **"¿Cómo quieres que te llamen en tus tratos?"** (alias humano).
2. **`/` — Panel "Mis tratos":**
   - Pestañas: **Activos**, **Pendientes de revisar** (si eres Verificador en algún trato), **Finalizados**.
   - Botón **"Crear nuevo trato"** y enlace visible en el pie de página **"Recuperar fondos sin servidor (`/recuperar`)"**.
3. **`/tratos/nuevo` — Asistente para crear un trueque (3 pasos simples):**
   - Paso 1: Elegir qué vas a intercambiar: **Un bien** (ej. auto, bicicleta, equipo), **Un servicio** (ej. reparación, diseño, asesoría) o **Intercambio directo de activos**.
   - Paso 2: Describir en palabras simples el trato y la **condición clara de sí/no** que revisará la persona verificadora (ej. *"El mecánico revisó el coche y se entregaron llaves y factura"*).
   - Paso 3: Indicar la billetera de la otra parte, la billetera de quien verifica, los montos (pago / garantía / activo) y el **plazo máximo** (selector humano: *3 min (prueba)*, *2 horas*, *24 horas*, *3 días*).
4. **`/tratos/:id` — Sala del trato en tiempo real (Comprador y Vendedor):**
   - **Línea de tiempo humana (6 estados):**
     1. *Acuerdo entre las partes*
     2. *Preparando cámara privada del trato* (lanzamiento de los 3 nodos AHB + envío automático de llaves de seguridad divididas + verificación distribuida)
     3. *Protegiendo los fondos* (botón **"Proteger mis fondos ahora"** que abre la wallet para firmar `lockNative`/`lockERC20` y ofrece descargar `respaldo-trato.json`)
     4. *Esperando al verificador* (p. ej. *"Esperando a Carlos (Verificador)"*)
     5. *Cierre del trato* (si aprobado: botón **"Cobrar / liberar ahora"** -> `claim()`; si rechazado o vencido: contador regresivo + botón **"Recuperar mis fondos"** -> `refund()`)
     6. *Sin rastro al terminar* — **Panel visual en vivo de `delete(self)` (`CAMB-PRIN-006`)**: muestra las 3 tarjetas de la infraestructura temporal (`Nodo temporal 1`, `Nodo temporal 2`, `Nodo temporal 3`) pasando en tiempo real de `Activo` -> `Borrando memoria` -> `Destruido y eliminado`.
   - **Acordeón colapsado (cerrado por defecto) "Detalles técnicos y honestidad técnica":** destinado únicamente a revisores técnicos (`CAMB-PRIN-008`), muestra identificadores de contenedor destruidos, estado del MPC de SHA-256 (post-cuántico) vs firmas EVM/Tangem `secp256k1` (no post-cuánticas), enlaces de transacción y hash del contrato.
   - **Indicador de toque NFC (`awaiting_nfc_tap`):** cuando el usuario opera con Tangem Wallet, cada acción de firma o transacción muestra un aviso claro con cuenta regresiva de 180 s, número de paso (*"Paso 1 de 2"* / *"Paso 2 de 2"* en tokens ERC-20) y opción de cancelar/reintentar sin perder el avance del trato.
5. **`/tratos/:id/verificar` — Pantalla del Verificador (`CAMB-PRIN-005`):**
   - Muestra únicamente: quién compra, quién vende, qué bien o servicio se acordó, la condición exacta de verificación y el tiempo restante.
   - Exactamente **dos botones**: **"Aprobar entrega"** (verde) y **"Rechazar trato"** (rojo), con confirmación explícita antes de pedir la firma (compatible con toque físico NFC en Tangem Wallet o billetera de navegador).
6. **`/recuperar` — Herramienta autónoma de recuperación sin servidor (`CAMB-PRIN-001`, `CAMB-PRIN-003`):**
   - Funciona 100% en el navegador conectándose directamente al RPC de la cadena (sin hacer llamadas al backend de Cambalache), utilizando `packages/cambalache-wallet` para permitir recuperar fondos tanto con **Tangem Wallet** (si se ingresó o conservó el `projectId`) como con billetera de navegador.
   - Permite subir `respaldo-trato.json` (o pegar `lockId` + dirección del contrato + URL RPC), consulta el estado directamente en `CambalacheHTLC.sol`, muestra cuenta regresiva del plazo y habilita el botón **"Recuperar mis fondos ahora"** (`refund`) o **"Completar cobro"** (`claim` si el usuario tiene su código de liberación).

#### 2. Tabla normativa de lenguaje humano (`CAMB-PRIN-007`)

| Estado / concepto interno | Texto visible obligatorio en UI | Jerga prohibida en pantallas principales |
|---|---|---|
| `Preimage` | *(No se nombra)* / "autorización de entrega" | `preimage`, `reveal`, `secret` |
| `HTLC` | "depósito protegido" / "fondos protegidos" | `HTLC`, `hashlock`, `smart contract lock` |
| `Timelock` | "plazo límite" / "fecha límite de protección" | `timelock`, `unix timestamp`, `block.timestamp` |
| `XSS` + `MPC de SHA-256` | "verificación privada automática entre nodos temporales" | `XSS`, `XOR share`, `Beaver triple`, `MPC`, `SHA-256` |
| `AWAITING_VERIFIER` | "Esperando a `<alias del verificador>`" | `verdict pending`, `EIP-712` |
| `AWAITING_NFC_TAP` | "Revisa la app de Tangem en tu teléfono y acerca tu tarjeta para confirmar" | `personal_sign`, `eth_sendTransaction`, `APDU`, `CAIP-10` |
| `APPROVED / RELEASED` | "¡Trato aprobado! Ya puedes completar tu cobro" | `preimage released`, `claim calldata` |
| `REJECTED` | "El verificador rechazó el trato. Recuperarás lo tuyo al vencer el plazo" | `verdict=2`, `refund timelock` |
| `delete(self)` | "Borrando infraestructura temporal... sin rastro" | `zeroize`, `docker rm -f` |

> **Prueba automatizada obligatoria en `ui`:** Un test en Vitest/Playwright recorre las vistas principales (con el acordeón de detalles técnicos cerrado) y falla si el texto visible del DOM coincide con la expresión regular `/\b(preimage|hashlock|htlc|timelock|beaver|xss|mpc|eip-712|bytes32|keccak|sha-256|personal_sign|eth_sendtransaction|caip-10|apdu)\b/i`.

---

## 6. Especificación de despliegue en servidor propio (Self-Hosting)

El despliegue propio de v1 debe levantarse en cualquier máquina Linux (VPS o servidor local) con **Docker + Docker Compose** en menos de 5 minutos, sin servicios SaaS externos.

### 6.1 Topología de contenedores (`deploy/docker-compose.yml`)

```text
Internet / Red local
        │
        ▼ (opcional: Caddy TLS automático :80/:443 o directo :8080 en LAN)
┌───────────────────────────────────────────────────────────┐
│  cambalache-server (Rust + UI estática embebida/montada)  │
│  - Puerto interno: 8080                                   │
│  - Volumen persistente mínimo: ./data (SQLite)            │
└───────────────┬───────────────────────┬───────────────────┘
                │                       │
                ▼                       ▼
┌────────────────────────────┐  ┌──────────────────────────────────────┐
│ docker-socket-proxy        │  │ Red efímera por trato (creada y      │
│ (tecnativa/docker-socket-  │  │ eliminada dinámicamente por el       │
│ proxy: solo CONTAINERS +   │  │ Orquestador):                        │
│ NETWORKS + POST; sin       │  │   cambalache-ahb-<id>-n0             │
│ privilegios host)          │  │   cambalache-ahb-<id>-n1             │
└────────────────────────────┘  │   cambalache-ahb-<id>-n2             │
                                └──────────────────────────────────────┘
                │
                ▼ (RPC EVM configurable)
  [ Perfil `local`: servicio `anvil` + despliegue automático de CambalacheHTLC ]
  [ Perfil `testnet`/`prod`: RPC EVM externo configurado en `EVM_RPC_URL` ]
```

### 6.2 Variables de entorno del servidor propio (`deploy/.env.example`)

```dotenv
# Identidad del servidor propio
APP_NAME=Mi Cambalache
APP_ORIGIN=http://localhost:8080
SIWE_DOMAIN=localhost
BIND_ADDR=0.0.0.0:8080

# Almacenamiento y privacidad
DATABASE_URL=sqlite:///data/cambalache.db?mode=rwc
RETENTION_MODE=ephemeral             # ephemeral | minimal
SESSION_TTL_SECS=86400
ALLOWED_WALLETS=                     # Vacío = público; o lista CSV de direcciones EVM para comunidad privada

# Cadena EVM y contrato HTLC (sin custodia)
EVM_CHAIN_ID=31337                   # Para Tangem Wallet real usar L2 mainnet soportada (ej. 8453 Base o 137 Polygon)
EVM_CHAIN_NAME=Anvil Local
EVM_RPC_URL=http://anvil:8545        # RPC interno usado por servidor y nodos AHB
EVM_RPC_PUBLIC_URL=http://localhost:8545  # RPC consultado por el navegador y /recuperar
HTLC_CONTRACT_ADDRESS=0x...          # Dirección inmutable de CambalacheHTLC desplegado
SUPPORTED_TOKENS_JSON=[]             # Ej: [{"symbol":"USDC","address":"0x...","decimals":6}]

# Integración con Tangem Wallet (WalletConnect v2)
WALLETCONNECT_PROJECT_ID=            # Opcional; obligatorio para habilitar conexión QR/NFC con Tangem Wallet

# Reglas temporales y AHB efímero
AHB_DRIVER=docker                    # docker | process
AHB_NODE_IMAGE=cambalache-ahb-node:v1
DOCKER_HOST=http://docker-socket-proxy:2375
MIN_TIMELOCK_SECS=180
SAFETY_MARGIN_SECS=60
GUARANTEE_EXTRA_SECS=120
AHB_SETUP_TIMEOUT_SECS=600

# Solo para pruebas locales con Anvil (DEBE ser false en producción)
CAMBALACHE_DEV_WALLETS=false
```

### 6.3 Modos de arranque para el operador

1. **Modo prueba local todo-en-uno (sin necesidad de testnet ni MetaMask):**
   ```bash
   docker compose --profile local up --build
   ```
   Levanta `anvil`, despliega automáticamente `CambalacheHTLC.sol` + `MockERC20.sol`, inyecta la dirección del contrato, levanta `docker-socket-proxy` + `cambalache-server` con `CAMBALACHE_DEV_WALLETS=true` en `http://localhost:8080`.
2. **Modo servidor propio en red real / L2 compatible con Tangem (Base `8453`, Polygon `137`, Arbitrum `42161` o testnet EVM con MetaMask):**
   ```bash
   cp deploy/.env.example deploy/.env
   # Configurar APP_ORIGIN (https://mi-dominio), SIWE_DOMAIN, EVM_CHAIN_ID, EVM_RPC_URL, EVM_RPC_PUBLIC_URL, HTLC_CONTRACT_ADDRESS
   # Para habilitar Tangem Wallet físico: configurar WALLETCONNECT_PROJECT_ID y una red mainnet EVM soportada por Tangem (p. ej. Base 8453 o Polygon 137)
   docker compose --profile tls up -d --build
   ```
   Incluye `Caddy` con TLS automático (Let's Encrypt) y `CAMBALACHE_DEV_WALLETS=false`.
3. **Verificación post-deploy:**
   - `curl -s http://localhost:8080/api/v1/health | jq` devuelve `{"status":"ok","rpc_connected":true,"ahb_driver":"docker","contract_verified":true}`.

---

## 7. Plan de implementación en `lab/` (PoCs aisladas)

En estricto cumplimiento de `CAMB-AGENT-009` y `CAMB-LAB-001` a `CAMB-LAB-007`, **ningún módulo se crea directamente en el proyecto integrado**. El agente implementador debe construir y verificar primero cada uno de los 6 módulos como PoC aislada en `lab/<modulo>/<slug>/`, avanzando su estado de `borrador` -> `activo` -> `verificado`.

### Prerrequisito técnico (Fase 0 — tras aprobación del usuario)

1. Con permiso explícito del usuario, crear los directorios espejo `law/<modulo>/` y `atlas/<modulo>/` para `mpc`, `contracts`, `wallet`, `ahb`, `server` y `ui` (sección 11) y actualizar `law/index.md` y `atlas/index.md` (`CAMB-LAYOUT-002`).
2. Actualizar `.gitignore` para cumplir `CAMB-BUILD-005`: ignorar `target/`, `dist/`, `result`, `out/`, `cache/`, `broadcast/`, `.anchor/`, `*.db`, `*.db-wal`, `*.db-shm`.
3. Verificar `./scripts/check-repo.sh` y `nix flake check` en verde antes de abrir la primera PoC.

### Orden de implementación y ficha de cada PoC

```mermaid
flowchart LR
    P1["PoC 1: lab/mpc/sha256-xss-mpc"] --> P4["PoC 4: lab/ahb/ephemeral-cluster"]
    P2["PoC 2: lab/contracts/htlc-evm"] --> P3["PoC 3: lab/wallet/tangem-connector"]
    P2 --> P4
    P4 --> P5["PoC 5: lab/server/selfhost-api"]
    P2 --> P5
    P3 --> P6["PoC 6: lab/ui/web-app"]
    P5 --> P6
    P6 --> GATE{"Compuerta de Aprobación<br/>del Usuario (CAMB-LAB-005)"}
    GATE --> INT["Integración + E2E + Self-Host"]
```

---

#### PoC 1 — `LAB-MPC-SHA256-XSS-MPC`

- **Ruta:** `lab/mpc/sha256-xss-mpc/`
- **Shell Nix:** `nix develop .#rust`
- **Ley validada:** `CAMB-PRIN-002`, `CAMB-PRIN-008`, `TERM-XSS`, `TERM-MPC-SHA256`, `CAMB-BUILD-001`
- **Destino al integrar:** `crates/cambalache-mpc/`
- **Estructura requerida (`CAMB-LAB-001`):**
  - `README.md` (desde plantilla oficial `poc-readme.md`)
  - `src/` (crate Rust con librería + binario CLI `mpc-demo`)
  - `evidencia/`
- **Criterios de verificación automatizada (`cargo test`):**
  - Vectores SHA-256 oficiales (vacío/ceros, 0xFF, 50 aleatorios) para $n = 2, 3, 5$.
  - Detección de corrupción de 1 bit en cualquier fragmento.
  - Verificación de que `Debug`/`Display` nunca imprime bytes del `Preimage` ni de `XssShare`.
  - Verificación de tamaño acotado de estado (poda de rondas previas).
- **Plan de pruebas manuales obligatorias (`CAMB-LAB-004`):**
  1. Ejecutar `cargo run -- verify --parties 3` (genera preimage, divide por XSS, ejecuta MPC de SHA-256 por 3 nodos aislados, imprime solo el hash público y `VERIFIED=true`, confirmando que ningún nodo individual reconstruyó el secreto).
  2. Ejecutar `cargo run -- verify --parties 3 --tamper-party 1` (confirma `VERIFIED=false`).
  3. Ejecutar `cargo run -- benchmark --parties 3 --iterations 10` (registra latencia y bytes transferidos por verificación).
  4. Guardar salidas reproducibles en `lab/mpc/sha256-xss-mpc/evidencia/pruebas-manuales.md` (sin secretos reales, usando solo ejemplos desechables de prueba).

---

#### PoC 2 — `LAB-CONTRACTS-HTLC-EVM`

- **Ruta:** `lab/contracts/htlc-evm/`
- **Shell Nix:** `nix develop .#contracts`
- **Ley validada:** `CAMB-PRIN-001`, `CAMB-PRIN-002`, `CAMB-PRIN-003`, `CAMB-PRIN-004`, `CAMB-PRIN-008`, `TERM-HTLC`
- **Destino al integrar:** `contracts/evm/` y `crates/cambalache-htlc/`
- **Estructura requerida:**
  - `README.md`
  - `src/` (proyecto Foundry con `CambalacheHTLC.sol`, `MockERC20.sol`, tests unitarios/fuzz/invariantes, scripts `Deploy.s.sol` y `Recover.s.sol`, más pequeño crate Rust de prueba del `EvmHtlcAdapter` leyendo desde Anvil)
  - `evidencia/`
- **Criterios de verificación automatizada (`forge test -vvv` + `cargo test`):**
  - `lockNative` + `claim` correcto (ETH).
  - `lockERC20` + `claim` correcto (MockERC20), incluyendo rechazo de token *fee-on-transfer*.
  - Modalidades `intercambio`, `pago_con_garantia` (`recipient == sender`) y `garantia_mutua`.
  - Rechazo de `claim` con `preimage` erróneo, por un tercero no `recipient`, o tras `timelock`.
  - `refund` exitoso únicamente por `sender` cuando `block.timestamp >= timelock`; rechazo antes del plazo.
  - Protección contra reentrancy en `claim` y `refund`.
  - Fuzzing de preimages y montos + invariante de conservación de saldo.
  - Auditoría de eventos emitidos: confirmar ausencia de metadatos privados (`CAMB-PRIN-004`).
- **Plan de pruebas manuales obligatorias (`CAMB-LAB-004`):**
  1. Levantar `anvil` local y desplegar `CambalacheHTLC` + `MockERC20` con `forge script`.
  2. Ejecutar flujo manual completo con `cast` (bloqueo bilateral + `claim` con preimage válido).
  3. Ejecutar flujo de recuperación por vencimiento: bloquear, avanzar reloj (`cast rpc evm_increaseTime 300 && cast rpc evm_mine`) y recuperar con `refund` vía script independiente (`CAMB-PRIN-003`).
  4. Leer ambos estados con el binario Rust `htlc-reader` contra `http://127.0.0.1:8545`.
  5. Guardar transcripción y resultados en `lab/contracts/htlc-evm/evidencia/pruebas-manuales.md`.

---

#### PoC 3 — `LAB-WALLET-TANGEM-CONNECTOR`

- **Ruta:** `lab/wallet/tangem-connector/`
- **Shell Nix:** `nix develop .#ui` (y `.#contracts` para `anvil` en pruebas automatizadas)
- **Ley validada:** `CAMB-PRIN-001`, `CAMB-PRIN-003`, `CAMB-PRIN-005`, `CAMB-PRIN-007`, `CAMB-PRIN-008`, `CAMB-BUILD-001`
- **Destino al integrar:** `packages/cambalache-wallet/`
- **Estructura requerida (`CAMB-LAB-001`):**
  - `README.md` (desde plantilla oficial `poc-readme.md`)
  - `src/` (librería TypeScript `WalletAdapter` + `TangemWalletConnectAdapter` + `InjectedEip1193Adapter` + `DevAnvilAdapter` + aplicación mínima aislada de verificación manual con QR/deep link y paneles de prueba para SIWE, EIP-712, `lockNative`, `lockERC20`, `claim` y `refund`)
  - `evidencia/`
- **Criterios de verificación automatizada (`pnpm test` + `pnpm build`):**
  - Pruebas de protocolo WalletConnect v2 contra un **respondedor simulado WalletConnect v2 headless** conectado a `anvil`: `connect`, `personal_sign` (verificando recuperación de dirección), `eth_signTypedData_v4` (verificando compatibilidad exacta con el verificador EIP-712 de `ahb`), `lockNative`, `approve` + `lockERC20` (2 pasos secuenciales con monto exacto), `claim` y `refund`.
  - Pruebas de manejo de errores y resiliencia: timeout configurable (sin colgar UI), rechazo del usuario en la app móvil, `session_delete` / desconexión súbita, cambio inesperado de `chainId` y `resetSession()`.
  - Verificación de emisión del estado `awaiting_nfc_tap` con mensaje humano (sin jerga prohibida) antes de cada operación de firma/envío.
- **Plan de pruebas manuales obligatorias con Tangem Wallet real (`CAMB-LAB-004`):**
  1. Configurar `VITE_WALLETCONNECT_PROJECT_ID` en un `.env.local` sin versionar (`CAMB-LAYOUT-005`) y levantar la app de prueba aislada con `pnpm dev`.
  2. Escanear el QR desde la app oficial de **Tangem Wallet** en el teléfono (o abrir enlace móvil) y confirmar que la dirección y red se muestran correctamente.
  3. **Verificación sin costo de gas ($0):**
     - Ejecutar prueba **"Firmar acceso (SIWE)"**, acercar la tarjeta física Tangem al teléfono y comprobar `SIGNATURE_VALID = true`.
     - Ejecutar prueba **"Firmar veredicto binario (Aprobado / Rechazado)"** (EIP-712), comprobar que la app Tangem muestra los datos sin errores de parseo ni alertas falsas, acercar la tarjeta física y verificar `VERDICT_SIGNATURE_VALID = true`.
  4. **Verificación de transacciones HTLC con tarjeta física Tangem** (sobre L2 EVM mainnet económica soportada por Tangem, p. ej. Base `8453` o Polygon `137` con `CambalacheHTLC.sol` desplegado y verificado, y monto simbólico mínimo):
     - Ejecutar `lockNative` (toque NFC) y comprobar `lockId` emitido en el recibo.
     - Ejecutar `claim` con el `preimage` de prueba (toque NFC) y comprobar recepción de fondos.
     - Ejecutar un segundo `lockNative` con `timelock` corto (~120 s), esperar vencimiento y ejecutar `refund` (toque NFC) comprobando devolución íntegra (`CAMB-PRIN-003`).
     - *(Opcional recomendado)* Repetir con `lockERC20` confirmando el flujo secuencial *"Paso 1 de 2 (autorizar monto exacto)"* -> *"Paso 2 de 2 (proteger fondos)"*.
  5. Guardar resultados (hashes públicos de tx en L2, verificación de firmas y captura/registro de estados — **nunca** claves privadas ni `WALLETCONNECT_PROJECT_ID`) en `lab/wallet/tangem-connector/evidencia/pruebas-manuales.md`.

---

#### PoC 4 — `LAB-AHB-EPHEMERAL-CLUSTER`

- **Ruta:** `lab/ahb/ephemeral-cluster/`
- **Shell Nix:** `nix develop .#rust` (y `.#contracts` para `anvil`, más Docker en host para el driver `docker` conforme a `CAMB-BUILD-004`)
- **Ley validada:** `CAMB-PRIN-002`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`, `TERM-AHB`, `TERM-VERIFICADOR`, `TERM-DELETE-SELF`
- **Destino al integrar:** `crates/cambalache-ahb-node/` y `crates/cambalache-ahb-orchestrator/`
- **Estructura requerida:**
  - `README.md`
  - `src/` (binario `cambalache-ahb-node`, `Dockerfile.ahb-node`, librería orquestador con `DockerAhbDriver` y `ProcessAhbDriver`, cliente CLI de simulación)
  - `evidencia/`
- **Criterios de verificación automatizada (`cargo test`):**
  - Ciclo completo con `ProcessAhbDriver` contra `anvil`: arranque de 3 nodos -> envío E2EE de shares XSS -> MPC de SHA-256 -> validación on-chain de HTLCs -> firma EIP-712 `aprobado` del Verificador -> liberación simultánea de `X_A` y `X_B` -> `claim` on-chain -> `delete(self)`.
  - Firma EIP-712 `rechazado` -> cero liberación de shares -> `delete(self)` inmediato -> `refund` on-chain tras `timelock`.
  - Firma de una wallet NO autorizada como Verificador -> rechazada (`403`).
  - Firma válida con `decision = 3` (no binario) -> rechazada (`400`, `CAMB-PRIN-005`).
  - Veredicto tardío dentro de la ventana prohibida `< SAFETY_MARGIN_SECS` -> rechazado (`EXPIRED`) -> `delete(self)` inmediato.
  - Verificación de invariante `CAMB-PRIN-002`: tras `RELEASED`, los nodos NO se destruyen mientras solo una de las partes haya ejecutado `claim`.
- **Plan de pruebas manuales obligatorias (`CAMB-LAB-004`):**
  1. Construir la imagen `cambalache-ahb-node:lab` y correr el demo en modo `DockerAhbDriver` contra `anvil`.
  2. Observar en vivo `docker ps --filter label=cambalache.deal_id=...` mostrando los **3 contenedores en ejecución** durante el trato.
  3. Firmar veredicto `aprobado`, ejecutar ambos `claim`, observar la secuencia `delete(self)` y confirmar que `docker ps -a --filter label=cambalache.deal_id=...` y `docker network ls --filter label=cambalache.deal_id=...` devuelven **0 elementos** (`CAMB-PRIN-006`).
  4. Repetir con veredicto `rechazado` verificando destrucción inmediata.
  5. Guardar logs y capturas de texto de `docker ps` antes/durante/después en `lab/ahb/ephemeral-cluster/evidencia/pruebas-manuales.md`.

---

#### PoC 5 — `LAB-SERVER-SELFHOST-API`

- **Ruta:** `lab/server/selfhost-api/`
- **Shell Nix:** `nix develop .#rust`
- **Ley validada:** `CAMB-PRIN-001`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`, `CAMB-PRIN-007`
- **Destino al integrar:** `crates/cambalache-server/` y `deploy/`
- **Estructura requerida:**
  - `README.md`
  - `src/` (servidor Axum + SQLite + auth SIWE + API de tratos + SSE + proxy opaco E2EE hacia AHB + `Dockerfile` + `docker-compose.yml` de prueba)
  - `evidencia/`
- **Criterios de verificación automatizada (`cargo test`):**
  - Flujo SIWE completo: nonce de un solo uso (replay rechazado), firma inválida rechazada, cookie `HttpOnly` emitida, `/auth/me`, actualización de alias, `/auth/logout`.
  - Allowlist de wallets (si está configurada, rechaza wallets externas).
  - RBAC estricto: un 4.º usuario autenticado recibe `404` al consultar `GET /api/v1/deals/{id}` o `GET /api/v1/deals/{id}/events` (`CAMB-PRIN-004`).
  - Rechazo de tratos donde `party_a`, `party_b` y `verifier` no sean 3 direcciones distintas.
  - Verificación de SQLite y logs tras `delete(self)`: cero apariciones de `preimage` ni fragmentos XSS, y purga efectiva en modo `RETENTION_MODE=ephemeral`.
- **Plan de pruebas manuales obligatorias (`CAMB-LAB-004`):**
  1. Levantar el servidor propio y ejecutar el script reproducible con 3 identidades (Comprador, Vendedor, Verificador) autenticándose por SIWE.
  2. Crear un trato de tipo `bien` (`pago_con_garantia`) y un trato de tipo `servicio` (`garantia_mutua`), aceptar, observar eventos SSE en vivo y recorrer hasta `DESTROYED`.
  3. Inspeccionar la base SQLite con `sqlite3` / query de diagnóstico demostrando ausencia total de secretos y purga post-cierre.
  4. Verificar `GET /api/v1/health`.
  5. Guardar logs y resultados en `lab/server/selfhost-api/evidencia/pruebas-manuales.md`.

---

#### PoC 6 — `LAB-UI-WEB-APP`

- **Ruta:** `lab/ui/web-app/`
- **Shell Nix:** `nix develop .#ui`
- **Ley validada:** `CAMB-PRIN-001`, `CAMB-PRIN-003`, `CAMB-PRIN-004`, `CAMB-PRIN-005`, `CAMB-PRIN-006`, `CAMB-PRIN-007`, `CAMB-PRIN-008`
- **Destino al integrar:** `apps/web/`
- **Estructura requerida:**
  - `README.md`
  - `src/` (proyecto Vite + React + TypeScript consumiendo el conector `wallet` + criptografía local XSS/E2EE en navegador + pruebas Vitest)
  - `evidencia/`
- **Criterios de verificación automatizada (`pnpm test` + `pnpm build`):**
  - Interoperabilidad criptográfica navegador ↔ Rust: el cifrado E2EE (X25519 + ChaCha20-Poly1305) y el XSS generado en TypeScript se descifra y reconstruye idénticamente con vectores de `cambalache-mpc`/`cambalache-ahb-node`.
  - Test automático de lenguaje humano (`CAMB-PRIN-007`): ninguna vista principal (incluyendo estados de espera NFC de Tangem) renderiza términos criptográficos prohibidos.
  - Test de pantalla del Verificador: existen exactamente 2 botones de decisión (`Aprobar entrega` y `Rechazar trato`).
  - Test de la página `/recuperar`: funciona con backend simulado caído (`500` / red desconectada) conectándose solo al RPC, ofreciendo tanto Tangem Wallet como billetera de navegador.
- **Plan de pruebas manuales obligatorias (`CAMB-LAB-004`):**
  1. Levantar la UI con `pnpm dev` conectada al servidor/Anvil local en modo `CAMBALACHE_DEV_WALLETS=true`.
  2. Abrir 3 pestañas/perfiles (Ana Compradora, Beto Vendedor, Carlos Verificador), iniciar sesión, crear un trueque de **bien** (p. ej. *"Bicicleta de ruta revisada por taller"*), proteger fondos, descargar `respaldo-trato.json`, aprobar como Verificador, cobrar/liberar y observar el panel en vivo de `delete(self)`.
  3. Verificar en `/ingresar` que el flujo visual de **"Conectar Tangem Wallet"** muestra el QR de WalletConnect v2 y los mensajes humanos de espera NFC (`awaiting_nfc_tap`).
  4. Apagar el servidor backend, abrir `/recuperar` con un trato vencido, cargar `respaldo-trato.json` y recuperar los fondos directamente desde la cadena (`CAMB-PRIN-001`, `CAMB-PRIN-003`).
  5. Guardar capturas / registro paso a paso en `lab/ui/web-app/evidencia/pruebas-manuales.md`.

---

## 8. Compuerta de aprobación e integración al proyecto principal

> **Regla bloqueante (`CAMB-LAB-004` y `CAMB-LAB-005`):** El agente implementador **DEBE DETENERSE** al terminar las 6 PoCs en estado `verificado` y **NO integrar nada al proyecto principal** hasta recibir aprobación explícita del usuario.

### 8.1 Qué entrega el agente al llegar a la compuerta

1. Las 6 PoCs en estado `verificado` en sus respectivos `lab/<modulo>/<slug>/README.md` y registradas en `lab/index.md` y `atlas/<modulo>/index.md`.
2. Evidencia reproducible completa en `lab/<modulo>/<slug>/evidencia/` para las 6 PoCs (incluyendo la verificación aislada del conector Tangem Wallet).
3. Instrucciones exactas de 1 comando por PoC para que el usuario pueda probar cada módulo manualmente (incluyendo su tarjeta física Tangem) antes de aprobar.
4. Informe conciso indicando: resultados de pruebas, cualquier `DERIVA`, `AMBIGUEDAD` o ajuste detectado en `inbox.md`, y solicitud explícita de aprobación para integrar (`aceptado`).

### 8.2 Estructura del proyecto integrado (solo tras aprobación del usuario)

Una vez que el usuario aprueba las PoCs (pasando a estado `aceptado`), el agente ejecuta el skill `lab/.agents/skills/integrar-poc/SKILL.md` para cada módulo y consolida el workspace integrado:

```text
.
├── Cargo.toml                         # Cargo workspace raíz
├── pnpm-workspace.yaml                # Workspace TypeScript (packages/ + apps/)
├── crates/
│   ├── cambalache-mpc/                # Integrado desde lab/mpc/sha256-xss-mpc
│   ├── cambalache-htlc/               # Integrado desde lab/contracts/htlc-evm (adaptador Rust)
│   ├── cambalache-ahb-node/           # Integrado desde lab/ahb/ephemeral-cluster
│   ├── cambalache-ahb-orchestrator/   # Integrado desde lab/ahb/ephemeral-cluster
│   ├── cambalache-server/             # Integrado desde lab/server/selfhost-api
│   └── cambalache-recover-cli/        # CLI autónomo de recuperación sin servidor
├── contracts/
│   └── evm/                           # Integrado desde lab/contracts/htlc-evm (Foundry)
├── packages/
│   └── cambalache-wallet/             # Integrado desde lab/wallet/tangem-connector (Tangem WC v2 + EIP-1193)
├── apps/
│   └── web/                           # Integrado desde lab/ui/web-app (TypeScript)
├── deploy/
│   ├── Dockerfile.server              # Multi-stage: compila packages/ + apps/web + cambalache-server
│   ├── Dockerfile.ahb-node            # Imagen mínima distroless/scratch para nodos AHB
│   ├── docker-compose.yml             # Perfiles: local (con Anvil) y tls (con Caddy)
│   ├── Caddyfile.example
│   └── .env.example
└── tests/
    └── e2e/                           # Suite reproducible de integración completa
```

### 8.3 Pasos obligatorios tras la integración (`CAMB-LAB-005`, `CAMB-LAB-006`)

1. Ejecutar la batería completa de pruebas E2E de la sección 9 sobre el sistema ya integrado (no basta con que las PoCs hayan pasado aisladas).
2. Marcar cada PoC en `lab/<modulo>/<slug>/README.md` como `integrado` con la fecha y resumen de pruebas post-integración, y **congelar su carpeta en `lab/`** (`CAMB-LAB-006`).
3. Actualizar `lab/index.md` y sincronizar `atlas/cambalache/index.md` y cada `atlas/<modulo>/index.md` (`atlas/.agents/skills/sincronizar-atlas/SKILL.md`).
4. Ejecutar `./scripts/check-repo.sh` y `nix flake check` confirmando 0 errores.

---

## 9. Pruebas integradas End-to-End (criterios de aceptación v1)

Cambalache v1 se considera **completado y aceptable** únicamente cuando pasan **los 7 escenarios E2E** sobre el sistema integrado (E2E-1 a E2E-6 automatizados en `docker compose --profile local up`, más E2E-7 verificado por protocolo WalletConnect v2 automatizado y manualmente con tarjeta física Tangem en L2 mainnet):

| # | Escenario E2E | Principios verificados | Criterio exacto de éxito |
|---|---|---|---|
| **E2E-1** | **Camino feliz — Trueque de bien (`bien` + `pago_con_garantia`)** | `CAMB-PRIN-001`, `002`, `004`, `005`, `006`, `007` | Comprador (ETH/ERC-20) y Vendedor (garantía) autentican con SIWE, lanzan AHB (3 contenedores visibles), MPC de SHA-256 valida, ambos bloquean HTLC, Verificador firma `aprobado`, Vendedor cobra pago + desbloquea garantía, los 3 contenedores AHB y su red se destruyen (`docker ps -a` = 0). |
| **E2E-2** | **Camino feliz — Trueque de servicio (`servicio` + `garantia_mutua` o `pago_con_garantia`)** | `CAMB-PRIN-002`, `005`, `006`, `007` | Dos partes intercambian un servicio verificable con fianza mutua; tras firma `aprobado`, ambas garantías se desbloquean simultáneamente y el AHB ejecuta `delete(self)`. |
| **E2E-3** | **Camino feliz — Intercambio directo de activos (`activo_por_activo` + `intercambio`)** | `CAMB-PRIN-002`, `004`, `006` | Parte A bloquea ETH y Parte B bloquea MockERC20; tras `aprobado`, B recibe ETH y A recibe MockERC20; inspección de eventos on-chain confirma 0 metadatos privados. |
| **E2E-4** | **Camino de rechazo del Verificador** | `CAMB-PRIN-003`, `005`, `006` | Verificador firma `rechazado`; el AHB nunca revela fragmentos y ejecuta `delete(self)` de inmediato; al vencer `T_A` (y `T_B`), cada parte ejecuta `refund()` y recupera el 100% de sus fondos. |
| **E2E-5** | **Verificador desaparece (vencimiento / `timelock`)** | `CAMB-PRIN-003`, `006` | El Verificador nunca firma; al cruzar `min(T_A, T_B) - Δ_safety`, el AHB transiciona a `EXPIRED`, ejecuta `delete(self)` y ambas partes recuperan el 100% de sus fondos al vencer sus plazos. |
| **E2E-6** | **Desaparición total del servidor Cambalache (`CAMB-PRIN-001`)** | `CAMB-PRIN-001`, `003` | Con ambos HTLCs fondeados, se detiene y destruye `cambalache-server` + base SQLite (`docker compose down -v`). Ambas partes usan `/recuperar` (estático) o `cambalache-recover-cli` con `respaldo-trato.json` contra Anvil y recuperan el 100% de sus fondos al vencer el plazo. |
| **E2E-7** | **Integración real con Tangem Wallet (WalletConnect v2 + NFC)** | `CAMB-PRIN-001`, `003`, `005`, `007`, `008` | Automatizado: flujo completo SIWE + `lock` + veredicto EIP-712 + `claim`/`refund` mediante cliente simulador WalletConnect v2 contra el servidor integrado. Manual (con tarjeta física Tangem en L2 mainnet, p. ej. Base/Polygon): inicio de sesión SIWE, bloqueo HTLC, firma binaria EIP-712 y cobro/reembolso mediante toque físico NFC sin errores de parseo ni pérdida de sesión. |

---

## 10. Guía operativa y reglas obligatorias para el agente implementador

El agente que ejecute esta especificación DEBE seguir este protocolo operativo:

1. **Lectura obligatoria al iniciar:** leer `AGENTS.md`, `law/index.md`, `law/cambalache/principles.md`, `law/cambalache/governance.md`, `law/cambalache/lab.md`, `law/cambalache/build.md`, `law/cambalache/dictionary.md`, y este archivo (`atlas/cambalache/spec-v1-propuesta.md`).
2. **Autoridad de `law/` (`CAMB-AGENT-001`):** nunca crear ni editar archivos dentro de `law/` sin permiso explícito del usuario en esa conversación. Si el usuario ya aprobó esta propuesta, confirmar el permiso para crear `law/<modulo>/` antes de escribir.
3. **Glosario estricto (`CAMB-AGENT-004`):** usar exclusivamente los términos de `law/cambalache/dictionary.md` (`Cambalache`, `AHB`, `HTLC`, `Preimage`, `XSS`, `MPC de SHA-256`, `Verificador`, `delete(self)`, `Ley`, `Atlas`, `Lab`, `Módulo`, `PoC`).
4. **Citación literal (`CAMB-AGENT-003`):** al invocar reglas de `law/`, citar su ID y texto literal.
5. **Seguridad y secretos (`CAMB-LAYOUT-005`):** jamás imprimir ni versionar claves privadas reales, preimages reales, archivos `.env` con secretos ni rutas absolutas locales de máquinas personales.
6. **Manejo de anomalías (`CAMB-AGENT-002`, `005`, `006`, `008`):**
   - Si encuentras conflicto con una regla vigente, detente, informa al usuario y cita el ID.
   - Si encuentras una deriva o ambigüedad, regístrala en `atlas/<modulo>/inbox.md` con el skill `anotar-inbox`. Nunca cierres ni borres ítems de `inbox.md`.
7. **Entorno Nix (`CAMB-BUILD-003`, `004`, `005`):**
   - Ejecutar compilaciones y pruebas dentro de `nix develop`, `.#rust`, `.#ui` o `.#contracts`.
   - Si una PoC crea su propio `flake.nix`, heredar `nixpkgs` del flake raíz (`inputs.cambalache.url = "path:../../.."; inputs.nixpkgs.follows = "cambalache/nixpkgs";`).
   - Recordar agregar archivos nuevos con `git add` antes de correr `nix flake check`.
8. **Enlace simbólico y verificación continua:**
   - Si se agrega un `AGENTS.md` en algún módulo o subdirectorio nuevo, crear obligatoriamente el symlink relativo `CLAUDE.md -> AGENTS.md` (`CAMB-AGENT-010`, `CAMB-LAYOUT-006`).
   - Correr `./scripts/check-repo.sh` tras cada hito estructural.
9. **Respeto absoluto de la compuerta de aprobación (`CAMB-LAB-004`, `CAMB-LAB-005`):**
   - Completar PoC 1 -> PoC 2 -> PoC 3 (`wallet` / Tangem) -> PoC 4 -> PoC 5 -> PoC 6 hasta estado `verificado` con pruebas manuales documentadas en `evidencia/`.
   - **Detenerse y pedir aprobación explícita al usuario** antes de integrar al proyecto principal.

---

## 11. Estructura propuesta para `law/` tras aprobación

Cuando el usuario apruebe esta propuesta (y otorgue permiso explícito conforme a `CAMB-AGENT-001`), se crearán los 6 módulos espejo en `law/<modulo>/` y `atlas/<modulo>/` (`CAMB-LAYOUT-002`), manteniendo cada archivo de `law/` enfocado en un solo tema y por debajo de ~200 líneas (`CAMB-LAYOUT-004`):

| Módulo | Archivos propuestos en `law/<modulo>/` | Archivos espejo en `atlas/<modulo>/` |
|---|---|---|
| `mpc` | `index.md`, `xss-sha256.md`, `security-bounds.md` | `index.md`, `inbox.md`, `pending.md`, `log.md` |
| `contracts` | `index.md`, `htlc-evm.md`, `chain-adapter.md` | `index.md`, `inbox.md`, `pending.md`, `log.md` |
| `wallet` | `index.md`, `tangem-walletconnect.md`, `adapter-contract.md` | `index.md`, `inbox.md`, `pending.md`, `log.md` |
| `ahb` | `index.md`, `lifecycle.md`, `verifier-eip712.md`, `delete-self.md` | `index.md`, `inbox.md`, `pending.md`, `log.md` |
| `server` | `index.md`, `auth-siwe.md`, `deals-api.md`, `self-hosting.md` | `index.md`, `inbox.md`, `pending.md`, `log.md` |
| `ui` | `index.md`, `human-language.md`, `workflows.md`, `recovery.md` | `index.md`, `inbox.md`, `pending.md`, `log.md` |

Adicionalmente se propondrá un ADR (`law/cambalache/decisions/0002-especificacion-v1.md`, `ADR-CAMB-0002`) registrando la arquitectura de dos planos, los 6 módulos de v1 (incluyendo la integración de Tangem Wallet vía WalletConnect v2) y la estrategia EVM-first con puerto agnóstico para Solana.

---

## 12. Decisiones abiertas para confirmar con el usuario

Antes de dar luz verde al agente implementador y autorizar la escritura en `law/`, se recomienda confirmar estas 5 decisiones:

1. **Cadena objetivo de v1 y red para pruebas físicas con Tangem:** ¿Confirmas **EVM-first** (`CambalacheHTLC.sol` en Anvil local para desarrollo/CI + puerto `HtlcReader` listo para Solana en v2) y elegir una L2 EVM mainnet económica soportada por la app oficial de Tangem (recomendada: **Base `8453`** o **Polygon `137`**) para la prueba manual real con tarjeta física Tangem? YES
2. **WalletConnect v2 Project ID para Tangem:** Dado que la app móvil oficial de Tangem se conecta mediante WalletConnect v2 (Reown Cloud), ¿confirmas usar la variable opcional `WALLETCONNECT_PROJECT_ID` en el servidor propio (sin custodia; si queda vacía el servidor sigue operando con wallets EIP-1193/Anvil)? YES
3. **Autenticación del servidor propio:** ¿Confirmas **autenticación exclusiva por wallet (SIWE / EIP-4361)** (compatible con Tangem Wallet y EIP-1193) + alias humano + modo opcional `CAMBALACHE_DEV_WALLETS=true` para pruebas locales (y lista blanca opcional `ALLOWED_WALLETS`), sin contraseñas tradicionales? YES
4. **Permiso explícito para crear los 6 módulos en `law/`:** ¿Autorizas crear `law/mpc/`, `law/contracts/`, `law/wallet/`, `law/ahb/`, `law/server/`, `law/ui/` y `ADR-CAMB-0002` (junto con sus espejos en `atlas/`), y actualizar `.gitignore` conforme a `CAMB-BUILD-005`? YES
5. **Política de retención predeterminada en el servidor propio (`RETENTION_MODE`):** ¿Prefieres `ephemeral` por defecto (purgar descripción y metadatos del trato tras `delete(self)` para máxima alineación con `CAMB-PRIN-006`) o `minimal` (conservar historial resumido de tratos cerrados en el panel, siempre sin secretos)? minimal
