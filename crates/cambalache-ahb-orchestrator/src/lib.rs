//! # `cambalache-ahb-orchestrator` — Orquestador del clúster efímero AHB ($n = 3$)
//!
//! Integrado desde `LAB-AHB-EPHEMERAL-CLUSTER`. Arranca los 3 nodos efímeros de un trato con
//! `ProcessAhbDriver` (3 subprocesos en `127.0.0.1:0`) o `DockerAhbDriver` (3 contenedores
//! `--read-only` + red efímera) y los destruye al terminar (`delete(self)`, `AHB-DEL-001..002`).
//!
//! Reexporta toda la API pública de `cambalache-ahb-node` para que los consumidores
//! (p. ej. `cambalache-server`) dependan de un único crate.

pub use cambalache_ahb_node::*;
pub use cambalache_ahb_node::{e2ee, error, node, peer_transport, types, verdict};

pub mod orchestrator;

pub use orchestrator::{
    AhbClusterHandle, AhbClusterSpec, AhbDestroyReport, AhbNodeEndpoint, AhbRuntimeDriver,
    DockerAhbConfig, DockerAhbDriver, DockerNodeAccess, ProcessAhbDriver,
    DOCKER_NODE_INTERNAL_PORT, NODE_LISTENING_PREFIX,
};
