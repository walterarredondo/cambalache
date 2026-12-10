# Protocolo de autodestrucción `delete(self)`

**ID:** `LAW-AHB-DELETE`  
Volver a [law/ahb/index.md](./index.md).

---

## AHB-DEL-001 — Condición segura de disparo tras `RELEASED`
- **ID:** `AHB-DEL-001`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

En estados `REJECTED`, `EXPIRED`, `ABORTED` o cancelados, `delete(self)` se dispara de inmediato sin liberar ningún fragmento. En estado `RELEASED`, el **AHB** mantiene disponibles los fragmentos en memoria hasta que ocurra al menos una de las siguientes condiciones: (1) ambos eventos on-chain `Claimed` estén confirmados, (2) ambas partes envíen confirmación firmada (`ack_a` y `ack_b`) tras la ventana corta de gracia, o (3) haya vencido `max(T_A, T_B)`.

**Razón:** Evita destruir los fragmentos antes de que ambas partes puedan reclamar sus activos, preservando `CAMB-PRIN-002` junto a `CAMB-PRIN-006`.

---

## AHB-DEL-002 — Borrado de RAM, eliminación de contenedores y red efímera
- **ID:** `AHB-DEL-002`
- **Estado:** `vigente`
- **Desde:** `2026-12-09`

Al ejecutar `delete(self)`, cada nodo aplica `zeroize` sobre fragmentos **XSS**, claves efímeras y triples, emite `AHB_NODE_SELF_DESTRUCTING` y finaliza limpiamente. El orquestador (`DockerAhbDriver` en despliegue real; `ProcessAhbDriver` en CI/sandbox sin Docker) elimina los 3 contenedores (`remove_container(force=true, v=true)`) y la red efímera del trato, emitiendo `AHB_CLUSTER_DESTROYED` verificable en vivo (`docker ps -a` con 0 contenedores residuales).

**Razón:** Hace demostrable y verificable en vivo `TERM-DELETE-SELF` y `CAMB-PRIN-006`.
