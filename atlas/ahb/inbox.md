# Inbox — Módulo `ahb`

**ID:** `ATLAS-AHB-INBOX`  
Ley correspondiente: [law/ahb/index.md](../../law/ahb/index.md) · Plantilla: [law/cambalache/templates/inbox-item.md](../../law/cambalache/templates/inbox-item.md).

Registra aquí `DERIVA`, `AMBIGUEDAD`, `CONFLICTO` y `PROPUESTA`. Solo el usuario/equipo cierra ítems y los mueve a [log.md](./log.md) (`CAMB-AGENT-008`).

---

## DERIVA — División del crate y pruebas de ciclo de vida sensibles a la carga

- **ID:** `INBOX-AHB-20261209-01`
- **Tipo:** `DERIVA`
- **Abierto:** `2026-12-09`
- **Autor:** `agente (Claude Code)`
- **Ley:** `CAMB-LAB-005`

### Observación
1. Al integrar, el crate `cambalache-ahb` de lab se dividió en `crates/cambalache-ahb-node/` (biblioteca y
   binario del nodo, sin dependencias de Docker) y `crates/cambalache-ahb-orchestrator/` (driver Docker y
   de procesos, `ahb-demo`, pruebas de clúster), según los destinos de `law/ahb/index.md`.
2. Se agregó `DockerNodeAccess::ExtraNetwork` (`AHB_DOCKER_NODE_ACCESS=network`): con el servidor dentro de
   Docker, `127.0.0.1:<puerto publicado>` no alcanza los nodos; ahora se usa el nombre del contenedor en la
   red `cambalache-net`.
3. `tests/cluster_lifecycle.rs`: con alta carga de CPU, 7/8 pruebas exceden el plazo de MPC si corren en
   paralelo (igual en la PoC original de lab). En serie (`--test-threads=1`) pasan 8/8. El plazo se subió de
   30 s a 120 s.

### Pregunta
¿Se acepta la división y el nuevo modo de acceso? ¿Se fija `--test-threads=1` para esa suite en CI?
