# Glosario de Cambalache

**ID:** `LAW-CAMB-DICT`  
Volver a [law/cambalache/index.md](./index.md).

Usa exactamente estos términos en especificaciones, código visible, atlas y conversaciones (`CAMB-AGENT-004`).

---

## Términos del dominio (AHB / Cambalache)

### `TERM-CAMBALACHE` — Cambalache
Aplicación PoC/MVP de trueque privado del mundo real con liquidación atómica sin custodia, inspirada en el protocolo AHB.

### `TERM-AHB` — AHB (Ad Hoc Blockchain)
Infraestructura efímera y mutuamente acordada entre las partes de un trato para validar compromisos mediante MPC de SHA-256, evaluar la condición privada del mundo real, liberar los preimages simultáneamente y autodestruirse al finalizar.

### `TERM-HTLC` — HTLC (Hash Time-Lock Contract)
Contrato inteligente en una cadena pública (p. ej. Solana o Ethereum) que bloquea fondos o activos de una parte y solo los libera al recibir el `preimage` cuyo hash SHA-256 coincide con el compromiso pactado, o los devuelve al remitente al vencer el `timelock`.

### `TERM-PREIMAGE` — Preimage
Secreto aleatorio cuya imagen bajo SHA-256 bloquea un HTLC y que funciona como firma de un solo uso para liberar los activos. En la UI nunca se muestra este término al usuario final (`CAMB-PRIN-007`).

### `TERM-XSS` — XSS (XOR-based Secret Sharing)
Esquema de compartición de secretos donde un secreto $X$ se divide en $n$ partes tales que $X = X_1 \oplus X_2 \oplus \dots \oplus X_n$. Ningún subconjunto menor a $n$ revela información sobre $X$.

### `TERM-MPC-SHA256` — MPC de SHA-256
Cómputo multiparte seguro sobre fragmentos XSS que permite a los nodos AHB calcular y verificar de forma distribuida el hash SHA-256 de un `preimage` sin reconstruir ni revelar el `preimage` antes de tiempo. Esta primitiva es resistente a ataques cuánticos (`CAMB-PRIN-008`).

### `TERM-VERIFICADOR` — Verificador
Tercero de confianza del mundo real (p. ej. un mecánico o inspector) identificado por su wallet pública, cuya única acción en el MVP es firmar una decisión binaria: `aprobado` o `rechazado` (`CAMB-PRIN-005`).

### `TERM-DELETE-SELF` — `delete(self)`
Fase terminal del ciclo de vida de un AHB en la que los nodos y contenedores temporales se apagan y destruyen permanentemente al cerrarse o cancelarse el trato, eliminando trazas de la lógica de negocio (`CAMB-PRIN-006`).

---

## Términos del repositorio

### `TERM-LEY` — Ley (`law/`)
Directorio que alberga principios, especificaciones por módulo, reglas, glosario, ADRs y plantillas. Es la fuente autoritativa; los agentes no la editan sin permiso explícito del usuario.

### `TERM-ATLAS` — Atlas (`atlas/`)
Directorio mantenido por los agentes para describir el estado real del repositorio, navegar sus componentes y registrar `DERIVA`, `AMBIGUEDAD`, `CONFLICTO`, `PROPUESTA` y trabajo pendiente.

### `TERM-LAB` — Lab (`lab/`)
Directorio donde cada módulo se desarrolla y prueba manualmente de forma aislada como una PoC antes de integrarse al proyecto principal.

### `TERM-MODULO` — Módulo
Unidad funcional bien delimitada del sistema registrada en espejo dentro de `law/<modulo>/` y `atlas/<modulo>/`.

### `TERM-POC` — PoC (Prueba de Concepto)
Implementación aislada en `lab/<modulo>/<slug>/` creada para validar hipótesis técnicas y pruebas manuales de un módulo antes de su integración.

### `TERM-DERIVA` — Deriva (`DERIVA`)
Discrepancia objetiva entre lo que dicta `law/` y lo que actualmente existe en el código o en `atlas/`.

### `TERM-AMBIGUEDAD` — Ambigüedad (`AMBIGUEDAD`)
Redacción en `law/` que admite más de una interpretación razonable y requiere decisión del usuario.

### `TERM-CONFLICTO` — Conflicto (`CONFLICTO`)
Contradicción directa entre una tarea solicitada y una regla vigente en `law/`, o entre dos reglas de `law/`.

### `TERM-PROPUESTA` — Propuesta (`PROPUESTA`)
Solicitud documentada en `atlas/<modulo>/inbox.md` para crear o modificar una regla, módulo o especificación en `law/`.
