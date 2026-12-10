# Cambalache

**Cierra tratos del mundo real en privado, sin que nadie custodie tu dinero y sin dejar rastro al terminar.**

Cambalache te permite comprar un bien, contratar un servicio o intercambiar activos directamente con otra persona —por ejemplo, comprar un coche usado con la revisión de un mecánico de confianza— usando contratos sin custodia y una infraestructura temporal que se destruye al cerrarse el acuerdo.

> [Cómo funciona](#cómo-funciona) · [Ventajas](#por-qué-usar-cambalache) · [Qué puedes intercambiar](#qué-puedes-intercambiar) · [Pruébalo hoy](#cómo-probarlo-y-usarlo-hoy) · [Documentación](#documentación-y-arquitectura)

---

## ¿Qué es Cambalache?

Cuando haces un trato con alguien fuera de una plataforma centralizada, siempre aparece la misma pregunta: *¿quién entrega primero?* Si recurres a un intermediario tradicional, tienes que confiarle tu dinero, asumir comisiones y dejar un rastro permanente de tus acuerdos.

**Cambalache** resuelve esto combinando contratos **HTLC** (bloqueos directos en blockchain sin administrador), un **Verificador** elegido por ambas partes para validar el mundo real y una red efímera (**AHB**) que coordina el cierre y se destruye por completo al terminar (`delete(self)`).

Todo funciona detrás de una interfaz en **lenguaje humano cotidiano** —con mensajes como *«Esperando al mecánico»* en lugar de jerga técnica— y está diseñado para que cualquier persona o comunidad pueda alojar su propio servidor.

---

## Qué puedes intercambiar

Cambalache cubre tres situaciones cotidianas con la misma protección:

- **Un bien físico** (p. ej., un vehículo, equipo electrónico o artículo de colección): el comprador protege el pago y el vendedor deposita una garantía; cuando el **Verificador** confirma la entrega en buen estado, el vendedor cobra y libera su garantía al mismo tiempo.
- **Un servicio verificable** (p. ej., desarrollo, diseño, asesoría o reparación): el pago queda protegido hasta que el **Verificador** confirma que el servicio se completó según lo acordado.
- **Intercambio directo de activos:** dos personas bloquean sus activos y los reciben de forma simultánea («todo o nada»).

En todos los casos participan únicamente tres roles:

1. **Parte A y Parte B:** quienes acuerdan el trato y mantienen en todo momento el control de sus propias wallets.
2. **Verificador:** una persona de confianza elegida por ambos (como un mecánico o inspector) identificada con su wallet, cuya única acción es firmar **«Aprobar entrega»** o **«Rechazar trato»**.

---

## Cómo funciona

```mermaid
flowchart LR
    A["1. Acuerdan el trato"] --> B["2. Protegen fondos en HTLC"]
    B --> C["3. El Verificador revisa"]
    C -->|"Aprobado"| D["4a. Ambas partes cobran juntas"]
    C -->|"Rechazado o vence el plazo"| E["4b. Cada quien recupera el 100 %"]
    D --> F["5. delete(self) sin rastro"]
    E --> F
```

1. **Acuerdan los términos en privado:** definen qué se intercambia, la condición clara para aprobar, el plazo límite y la wallet del **Verificador**. Ninguno de estos datos se publica en la blockchain.
2. **Protegen los fondos sin ceder custodia:** cada parte firma desde su propia wallet (compatible con **Tangem Wallet** vía NFC/WalletConnect v2 o wallets de navegador) para bloquear los fondos en un contrato **HTLC** inmutable. Ni el servidor de Cambalache ni el **Verificador** pueden mover ese dinero. Además, puedes descargar un respaldo local del trato.
3. **Verificación clara en el mundo real:** el **Verificador** revisa la entrega física o el servicio y firma una única decisión binaria: **Aprobar entrega** o **Rechazar trato**.
4. **Liquidación «todo o nada» — o salida garantizada:**
   - Si fue **aprobado**, ambas partes quedan habilitadas para cobrar simultáneamente.
   - Si fue **rechazado**, el **Verificador** nunca responde o vence el plazo, cada parte recupera el 100 % de sus fondos directamente desde la cadena pública —incluso si el servidor de Cambalache desaparece— usando la herramienta autónoma `/recuperar`.
5. **Sin rastro al terminar (`delete(self)`):** al cerrarse o cancelarse el trato, los nodos temporales (**AHB**) creados exclusivamente para ese acuerdo limpian su memoria y se eliminan en vivo.

---

## Por qué usar Cambalache

| Ventaja | Qué significa para ti |
|---|---|
| **Cero custodia** | Ni el equipo, ni el servidor ni el **Verificador** pueden tocar o congelar tu dinero. El contrato **HTLC** no tiene dueño ni botón de pausa. |
| **Todo o nada** | O ambas partes reciben lo pactado o ninguna recibe nada. Nadie puede quedarse con el dinero y el bien a la vez. |
| **Siempre hay salida** | Todo bloqueo tiene un plazo límite. Si algo falla o el servidor se apaga, recuperas el 100 % directamente contra la cadena pública con `/recuperar`. |
| **Privado hacia afuera, claro hacia adentro** | Hacia el exterior, la cadena pública solo ve bloqueos genéricos: nunca se expone qué compraste, cuál era la condición ni quién fue tu **Verificador**. Adentro, ambas partes ven el avance en tiempo real. |
| **Sin rastro al terminar** | Cada trato usa una infraestructura temporal (**AHB**) que se autodestruye (`delete(self)`) en cuanto finaliza o se cancela. |
| **Lenguaje humano, sin jerga** | La interfaz habla en español cotidiano y oculta la complejidad criptográfica; si usas una tarjeta física como **Tangem Wallet**, te guía paso a paso en cada toque NFC. |
| **Autoalojable y sin contraseñas** | Pensado para correr en tu propio servidor con acceso directo por wallet, sin cuentas centralizadas ni contraseñas que custodiar. |

---

## Cómo probarlo y usarlo hoy

> **Estado actual:** **Cambalache** es una **PoC/MVP** en desarrollo modular. Cada componente se construye y valida primero de forma aislada en [`lab/`](./lab/index.md) antes de integrarse al servidor completo. Hoy ya puedes probar la aplicación web interactiva, el contrato **HTLC**, el motor **MPC de SHA-256** y el conector de **Tangem Wallet**.

### Opción rápida: recorre la aplicación web en modo demostración

La forma más rápida de ver Cambalache en acción (sin levantar blockchain ni servidor) es iniciar la **PoC** de la interfaz web en [`lab/ui/web-app/`](./lab/ui/web-app/README.md). Incluye perfiles locales de prueba (*Ana*, *Beto* y *Carlos*), el flujo completo de creación y verificación binaria, el panel en vivo de `delete(self)` y la vista `/recuperar` sin servidor.

Requisitos: Node.js 22+ y `pnpm` (o `npm`), o bien el entorno reproducible con Nix (`nix develop .#ui`).

```bash
cd lab/ui/web-app
pnpm install
pnpm dev
```

*(Con `npm`: `npm install --no-package-lock && npm run dev`.)*

Al abrir la dirección local que muestra Vite podrás:

1. Entrar con un perfil de prueba (*Ana*, *Beto* o *Carlos*) o probar el acceso con wallet de navegador / **Tangem Wallet**.
2. Crear un nuevo trato en `/tratos/nuevo` (bien, servicio o intercambio directo de activos).
3. Seguir el progreso del trato, firmar como **Verificador** y observar cómo se destruyen en vivo los 3 nodos temporales al cerrarse el acuerdo.
4. Descargar el archivo de respaldo del trato y probar `/recuperar` sin depender del servidor.

### Explora los módulos del proyecto

| Módulo | Qué aporta | Estado actual | Dónde verlo |
|---|---|---|---|
| **Interfaz web (`ui`)** | Flujos en lenguaje humano, panel `delete(self)` y `/recuperar` sin servidor | `verificado` en `lab/` | [lab/ui/web-app/](./lab/ui/web-app/README.md) |
| **Contratos (`contracts`)** | Contrato **HTLC** inmutable en EVM (ETH y ERC-20) y lector en Rust | `verificado` en `lab/` | [lab/contracts/htlc-evm/](./lab/contracts/htlc-evm/README.md) |
| **Criptografía (`mpc`)** | Motor **XSS** y **MPC de SHA-256** en Rust con borrado seguro en memoria | `verificado` en `lab/` | [lab/mpc/sha256-xss-mpc/](./lab/mpc/sha256-xss-mpc/README.md) |
| **Wallet (`wallet`)** | Conector **Tangem Wallet** (WalletConnect v2 + NFC) y wallets de navegador | `activo` en `lab/` (pruebas locales en verde; pendiente prueba con tarjeta física) | [lab/wallet/tangem-connector/](./lab/wallet/tangem-connector/README.md) |
| **Clúster efímero (`ahb`)** | Nodos temporales por trato, veredicto del **Verificador** y `delete(self)` | `verificado` en `lab/` | [lab/ahb/ephemeral-cluster/](./lab/ahb/ephemeral-cluster/README.md) |
| **Servidor (`server`)** | Servidor autoalojado en Rust, acceso por wallet y despliegue propio | `verificado` en `lab/` | [lab/server/selfhost-api/](./lab/server/selfhost-api/README.md) |

### Entorno reproducible con Nix (opcional)

Si usas Nix con flakes habilitados, puedes entrar a un entorno listo con todas las herramientas sin instalar dependencias globales:

```bash
# Entorno ligero por defecto (Rust + Node.js 22 + pnpm)
nix develop

# Entornos especializados por área
nix develop .#ui
nix develop .#rust
nix develop .#contracts
```

---

## Transparencia técnica

Preferimos explicar con claridad lo que hace el sistema y dónde están sus límites reales:

- **Resistencia cuántica acotada:** la capa de **MPC de SHA-256** es resistente a ataques cuánticos, mientras que las firmas nativas de Ethereum/EVM (incluidas las de **Tangem Wallet**) y Solana no lo son.
- **Mundo físico:** la blockchain protege los fondos y los plazos, pero no inspecciona objetos ni servicios físicos; la comprobación de la entrega depende del **Verificador** elegido por ambas partes.
- **Base de investigación:** Cambalache está inspirado en *AHB: Post-Quantum Ad Hoc Blockchain for Private Barter (Extended Abstract)* (Avni, Buchner, Dolev y Yung, ApPLIED '25).

---

## Documentación y arquitectura

Los principios normativos, especificaciones técnicas y el estado interno del repositorio se mantienen en `law/` y `atlas/`:

- **Principios y especificaciones (`law/`):** [Principios de Cambalache](./law/cambalache/principles.md) · [Índice de especificaciones](./law/index.md) · [Glosario oficial](./law/cambalache/dictionary.md) · [Arquitectura v1 (ADR-0002)](./law/cambalache/decisions/0002-especificacion-v1.md)
- **Estado vivo del repositorio (`atlas/`):** [Mapa de módulos](./atlas/index.md) · [Estado general](./atlas/cambalache/index.md)
- **Laboratorio de pruebas (`lab/`):** [Registro de PoCs](./lab/index.md) · [Flujo modular](./law/cambalache/lab.md)
- **Guía de trabajo y verificación:** [AGENTS.md](./AGENTS.md) · valida los invariantes del repositorio con `./scripts/check-repo.sh` o `nix flake check`
