# Ley — Cambalache (sistema raíz)

**ID:** `LAW-CAMB`  
Volver a [law/index.md](../index.md) · Estado actual en [atlas/cambalache/index.md](../../atlas/cambalache/index.md).

## Propósito

**Cambalache** es una prueba de concepto (PoC/MVP) inspirada en el artículo *AHB: Post-Quantum Ad Hoc Blockchain for Private Barter (Extended Abstract)* (Avni, Buchner, Dolev y Yung, ApPLIED '25). Su objetivo es permitir a personas realizar transacciones del mundo real mediante protocolos criptográficos modernos —bloqueo sin custodia (HTLC), cómputo multiparte (MPC) de SHA-256 sobre secretos compartidos por XOR, verificación binaria fuera de cadena y autodestrucción de infraestructura efímera (`delete(self)`)— envueltos en una experiencia en lenguaje humano.

## Documentos normativos

| Tema | Archivo | ID |
|---|---|---|
| Principios del producto | [principles.md](./principles.md) | `LAW-CAMB-PRINCIPLES` |
| Gobernanza de agentes | [governance.md](./governance.md) | `LAW-CAMB-AGENTS` |
| Estructura del repositorio | [layout.md](./layout.md) | `LAW-CAMB-LAYOUT` |
| Laboratorio, PoCs e integración | [lab.md](./lab.md) | `LAW-CAMB-LAB` |
| Skills anidados | [skills.md](./skills.md) | `LAW-CAMB-SKILLS` |
| Stack y entorno Nix | [build.md](./build.md) | `LAW-CAMB-BUILD` |
| Glosario de términos | [dictionary.md](./dictionary.md) | `LAW-CAMB-DICT` |

## Decisiones (ADRs)

- [0001-arquitectura-base.md](./decisions/0001-arquitectura-base.md) (`ADR-CAMB-0001`) — Estructura inicial del repositorio y flujo modular.
- [0002-especificacion-v1.md](./decisions/0002-especificacion-v1.md) (`ADR-CAMB-0002`) — Especificación v1 de Cambalache y registro de los 6 módulos base.

## Plantillas

- [templates/rule.md](./templates/rule.md)
- [templates/adr.md](./templates/adr.md)
- [templates/inbox-item.md](./templates/inbox-item.md)
- [templates/pending-item.md](./templates/pending-item.md)
- [templates/poc-readme.md](./templates/poc-readme.md)
