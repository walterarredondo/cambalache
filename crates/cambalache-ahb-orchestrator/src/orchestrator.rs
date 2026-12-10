use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use alloy::primitives::Address;
use async_trait::async_trait;
use bollard::container::{
    Config as ContainerConfig, CreateContainerOptions, RemoveContainerOptions,
    StartContainerOptions, WaitContainerOptions,
};
use bollard::models::{EndpointSettings, HostConfig, PortBinding};
use bollard::network::{ConnectNetworkOptions, CreateNetworkOptions};
use bollard::Docker;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;
use zeroize::Zeroize;

use crate::error::AhbError;
use crate::peer_transport::generate_offline_deal_triples_hex;
use crate::types::{
    compute_hmac_hex, short_deal_slug, AhbWebhookEvent, BootstrapNodeRequest, NodeConfig,
    NodeInfoResponse, NodeState, SettlementMode, WebhookEventKind,
};

/// Prefijo impreso por `cambalache-ahb-node` en stdout al enlazar su puerto TCP efímero.
pub const NODE_LISTENING_PREFIX: &str = "AHB_NODE_LISTENING=";

/// Puerto HTTP interno estándar del contenedor `cambalache-ahb-node`.
pub const DOCKER_NODE_INTERNAL_PORT: u16 = 9100;

/// Especificación pública e inmutable para levantar un clúster efímero **AHB** de $n = 3$ nodos.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AhbClusterSpec {
    pub deal_id: String,
    pub chain_id: u64,
    pub rpc_url: String,
    pub htlc_contract: Address,
    pub party_a: Address,
    pub party_b: Address,
    pub verifier: Address,
    pub settlement_mode: SettlementMode,
    pub expected_token_a: Option<Address>,
    pub expected_amount_a: String,
    pub expected_token_b: Option<Address>,
    pub expected_amount_b: String,
    pub timelock_a: u64,
    pub timelock_b: u64,
    pub safety_margin_secs: u64,
    pub callback_event_url: Option<String>,
    pub callback_hmac_secret: String,
    pub watcher_poll_ms: u64,
    pub ack_grace_ms: u64,
}

impl AhbClusterSpec {
    /// Construye la configuración individual de uno de los 3 nodos del clúster.
    pub fn to_node_config(
        &self,
        party_id: u8,
        total_parties: u8,
        bind_addr: String,
        peer_urls: Vec<String>,
        rpc_url_override: Option<&str>,
        callback_url_override: Option<&str>,
    ) -> NodeConfig {
        NodeConfig {
            deal_id: self.deal_id.clone(),
            party_id,
            total_parties,
            bind_addr,
            peer_urls,
            chain_id: self.chain_id,
            rpc_url: rpc_url_override
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| self.rpc_url.clone()),
            htlc_contract: self.htlc_contract,
            party_a: self.party_a,
            party_b: self.party_b,
            verifier: self.verifier,
            settlement_mode: self.settlement_mode,
            expected_token_a: self.expected_token_a,
            expected_amount_a: self.expected_amount_a.clone(),
            expected_token_b: self.expected_token_b,
            expected_amount_b: self.expected_amount_b.clone(),
            timelock_a: self.timelock_a,
            timelock_b: self.timelock_b,
            safety_margin_secs: self.safety_margin_secs,
            callback_event_url: callback_url_override
                .map(ToOwned::to_owned)
                .or_else(|| self.callback_event_url.clone()),
            callback_hmac_secret: self.callback_hmac_secret.clone(),
            watcher_poll_ms: self.watcher_poll_ms,
            ack_grace_ms: self.ack_grace_ms,
        }
    }
}

/// Información de conexión y claves públicas efímeras de un nodo del clúster **AHB**.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AhbNodeEndpoint {
    pub party_id: u8,
    pub runtime_id: String,
    pub name: String,
    /// URL accesible desde el host / servidor Cambalache.
    pub host_url: String,
    /// URL utilizada por los nodos pares entre sí.
    pub peer_url: String,
    pub x25519_pubkey: String,
    pub ed25519_pubkey: String,
}

/// Manejador de un clúster efímero **AHB** activo (`n = 3` nodos).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AhbClusterHandle {
    pub deal_id: String,
    pub deal_short: String,
    pub driver_kind: String,
    pub network_name: Option<String>,
    pub nodes: Vec<AhbNodeEndpoint>,
    pub callback_hmac_secret: String,
}

/// Resultado auditable de la destrucción completa (`delete(self)`) del clúster (`AHB-DEL-002`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AhbDestroyReport {
    pub deal_id: String,
    pub driver_kind: String,
    pub destroyed_nodes: Vec<String>,
    pub removed_network: Option<String>,
    pub clean_exit_count: usize,
    pub forced_kill_count: usize,
}

/// Interfaz del orquestador de instancias efímeras **AHB** (sección 5.4, `AHB-DEL-002`).
#[async_trait]
pub trait AhbRuntimeDriver: Send + Sync {
    fn driver_kind(&self) -> &'static str;

    /// Levanta los 3 nodos efímeros, entrega triples de Beaver offline en RAM y devuelve sus claves públicas.
    async fn spawn_cluster(&self, spec: &AhbClusterSpec) -> Result<AhbClusterHandle, AhbError>;

    /// Espera la salida limpia tras `delete(self)` (máx. `graceful_timeout`), fuerza la limpieza
    /// de cualquier recurso residual y emite el evento firmado `AHB_CLUSTER_DESTROYED`.
    async fn wait_and_cleanup(
        &self,
        handle: &AhbClusterHandle,
        callback_event_url: Option<&str>,
        graceful_timeout: Duration,
    ) -> Result<AhbDestroyReport, AhbError>;

    /// Destrucción inmediata (p. ej. cancelación o rollback por error).
    async fn force_destroy(
        &self,
        handle: &AhbClusterHandle,
        callback_event_url: Option<&str>,
    ) -> Result<AhbDestroyReport, AhbError>;
}

fn build_http_client() -> Result<reqwest::Client, AhbError> {
    reqwest::Client::builder()
        .tcp_nodelay(true)
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| AhbError::Http(format!("no se pudo construir cliente HTTP del orquestador: {e}")))
}

async fn wait_for_node_info(
    http: &reqwest::Client,
    host_url: &str,
    timeout: Duration,
) -> Result<NodeInfoResponse, AhbError> {
    let endpoint = format!("{}/node/info", host_url.trim_end_matches('/'));
    let deadline = tokio::time::Instant::now() + timeout;
    let mut last_err = String::new();

    while tokio::time::Instant::now() < deadline {
        match http.get(&endpoint).send().await {
            Ok(resp) if resp.status().is_success() => {
                return resp.json::<NodeInfoResponse>().await.map_err(|e| {
                    AhbError::Http(format!("JSON inválido en /node/info ({endpoint}): {e}"))
                });
            }
            Ok(resp) => last_err = format!("HTTP {}", resp.status()),
            Err(e) => last_err = e.to_string(),
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    Err(AhbError::Orchestrator(format!(
        "tiempo agotado esperando /node/info en {endpoint}: {last_err}"
    )))
}

async fn provision_triples_and_peers(
    http: &reqwest::Client,
    host_urls: &[String],
    peer_urls: Option<Vec<String>>,
    hmac_secret: &str,
) -> Result<(), AhbError> {
    let total = host_urls.len() as u8;
    let (mut triples_a_hex, mut triples_b_hex) = generate_offline_deal_triples_hex(total)?;

    for (idx, host_url) in host_urls.iter().enumerate() {
        let endpoint = format!("{}/node/internal/bootstrap", host_url.trim_end_matches('/'));
        let req = BootstrapNodeRequest {
            peer_urls: peer_urls.clone(),
            triples_a_hex: std::mem::take(&mut triples_a_hex[idx]),
            triples_b_hex: std::mem::take(&mut triples_b_hex[idx]),
        };
        let mut body = serde_json::to_vec(&req)
            .map_err(|e| AhbError::Internal(format!("no se pudo serializar bootstrap: {e}")))?;
        drop(req);

        let sig = compute_hmac_hex(hmac_secret, &body)?;
        let resp = http
            .post(&endpoint)
            .header("content-type", "application/json")
            .header("x-cambalache-hmac", sig)
            .body(body.clone())
            .send()
            .await
            .map_err(|e| AhbError::Http(format!("falló bootstrap en {endpoint}: {e}")))?;
        body.zeroize();

        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            for s in &mut triples_a_hex {
                s.zeroize();
            }
            for s in &mut triples_b_hex {
                s.zeroize();
            }
            return Err(AhbError::Orchestrator(format!(
                "bootstrap rechazado en nodo {idx} ({status}): {text}"
            )));
        }
    }

    for s in &mut triples_a_hex {
        s.zeroize();
    }
    for s in &mut triples_b_hex {
        s.zeroize();
    }

    Ok(())
}

async fn emit_cluster_destroyed_webhook(
    http: &reqwest::Client,
    callback_event_url: Option<&str>,
    hmac_secret: &str,
    report: &AhbDestroyReport,
) {
    let Some(url) = callback_event_url else {
        return;
    };

    let event = AhbWebhookEvent {
        event: WebhookEventKind::AhbClusterDestroyed,
        deal_id: report.deal_id.clone(),
        party_id: None,
        state: NodeState::Destroyed,
        reason: format!(
            "cluster_destroyed(clean_exit={}, forced_kill={})",
            report.clean_exit_count, report.forced_kill_count
        ),
        zeroized: true,
        destroyed_nodes: report.destroyed_nodes.clone(),
        removed_network: report.removed_network.clone(),
        timestamp_unix: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    };

    let Ok(body) = serde_json::to_vec(&event) else {
        return;
    };
    let Ok(sig) = compute_hmac_hex(hmac_secret, &body) else {
        return;
    };

    let _ = http
        .post(url)
        .timeout(Duration::from_secs(3))
        .header("content-type", "application/json")
        .header("x-cambalache-hmac", sig)
        .body(body)
        .send()
        .await;
}

/// Driver de subprocesos locales reales `cambalache-ahb-node` en puertos efímeros `127.0.0.1:0` (`AHB-DEL-002`).
pub struct ProcessAhbDriver {
    node_binary: PathBuf,
    http: reqwest::Client,
    clusters: Arc<Mutex<HashMap<String, Vec<Child>>>>,
}

impl ProcessAhbDriver {
    /// Crea el driver especificando la ruta explícita al binario `cambalache-ahb-node`.
    pub fn new(node_binary: impl Into<PathBuf>) -> Result<Self, AhbError> {
        Ok(Self {
            node_binary: node_binary.into(),
            http: build_http_client()?,
            clusters: Arc::new(Mutex::new(HashMap::new())),
        })
    }

    /// Ruta del binario `cambalache-ahb-node` utilizado por este driver.
    pub fn node_binary_path(&self) -> &std::path::Path {
        &self.node_binary
    }

    /// Resuelve automáticamente el binario `cambalache-ahb-node` junto al ejecutable actual o en `PATH`.
    pub fn discover() -> Result<Self, AhbError> {
        if let Ok(explicit) = std::env::var("CAMBALACHE_AHB_NODE_BIN") {
            let p = PathBuf::from(explicit);
            if p.exists() {
                return Self::new(p);
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let candidate = dir.join("cambalache-ahb-node");
                if candidate.exists() {
                    return Self::new(candidate);
                }
                // Cuando se corre desde tests en target/debug/deps/
                if let Some(parent) = dir.parent() {
                    let candidate = parent.join("cambalache-ahb-node");
                    if candidate.exists() {
                        return Self::new(candidate);
                    }
                }
            }
        }
        Self::new("cambalache-ahb-node")
    }
}

impl Drop for ProcessAhbDriver {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.clusters.try_lock() {
            for children in guard.values_mut() {
                for child in children.iter_mut() {
                    let _ = child.start_kill();
                }
            }
            guard.clear();
        }
    }
}

#[async_trait]
impl AhbRuntimeDriver for ProcessAhbDriver {
    fn driver_kind(&self) -> &'static str {
        "process"
    }

    async fn spawn_cluster(&self, spec: &AhbClusterSpec) -> Result<AhbClusterHandle, AhbError> {
        crate::verdict::validate_distinct_roles(spec.party_a, spec.party_b, spec.verifier)?;

        let total_parties: u8 = 3;
        let deal_short = short_deal_slug(&spec.deal_id);
        let mut children: Vec<Child> = Vec::with_capacity(total_parties as usize);
        let mut urls: Vec<String> = Vec::with_capacity(total_parties as usize);
        let mut pids: Vec<String> = Vec::with_capacity(total_parties as usize);

        for party_id in 0..total_parties {
            let node_cfg = spec.to_node_config(
                party_id,
                total_parties,
                "127.0.0.1:0".to_string(),
                Vec::new(),
                None,
                None,
            );

            let mut cmd = Command::new(&self.node_binary);
            cmd.stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::inherit())
                .kill_on_drop(true);
            for (k, v) in node_cfg.to_env_pairs() {
                cmd.env(k, v);
            }

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    for mut prev in children {
                        let _ = prev.kill().await;
                    }
                    return Err(AhbError::Orchestrator(format!(
                        "no se pudo lanzar subproceso cambalache-ahb-node ({}): {e}",
                        self.node_binary.display()
                    )));
                }
            };

            let pid = child
                .id()
                .map(|p| format!("pid:{p}"))
                .unwrap_or_else(|| format!("proc-n{party_id}"));

            let stdout = child.stdout.take().ok_or_else(|| {
                AhbError::Orchestrator("stdout del subproceso no capturado".to_string())
            })?;
            let mut lines = BufReader::new(stdout).lines();

            let listen_res = tokio::time::timeout(Duration::from_secs(10), async {
                while let Some(line) = lines.next_line().await.map_err(|e| {
                    AhbError::Orchestrator(format!("error leyendo stdout de nodo {party_id}: {e}"))
                })? {
                    if let Some(addr) = line.strip_prefix(NODE_LISTENING_PREFIX) {
                        return Ok(format!("http://{}", addr.trim()));
                    }
                }
                Err(AhbError::Orchestrator(format!(
                    "el subproceso del nodo {party_id} cerró stdout antes de anunciar su puerto"
                )))
            })
            .await;

            match listen_res {
                Ok(Ok(url)) => {
                    // Drenar stdout restante en background para evitar SIGPIPE si escribe logs
                    tokio::spawn(async move {
                        while let Ok(Some(_)) = lines.next_line().await {}
                    });
                    urls.push(url);
                    pids.push(pid);
                    children.push(child);
                }
                Ok(Err(err)) => {
                    let _ = child.kill().await;
                    for mut prev in children {
                        let _ = prev.kill().await;
                    }
                    return Err(err);
                }
                Err(_) => {
                    let _ = child.kill().await;
                    for mut prev in children {
                        let _ = prev.kill().await;
                    }
                    return Err(AhbError::Orchestrator(format!(
                        "tiempo agotado esperando puerto efímero del nodo {party_id}"
                    )));
                }
            }
        }

        // Provisionar peer_urls + triples de Beaver offline estrictamente en RAM
        if let Err(err) = provision_triples_and_peers(
            &self.http,
            &urls,
            Some(urls.clone()),
            &spec.callback_hmac_secret,
        )
        .await
        {
            for mut child in children {
                let _ = child.kill().await;
            }
            return Err(err);
        }

        let mut nodes = Vec::with_capacity(total_parties as usize);
        for party_id in 0..total_parties {
            let idx = party_id as usize;
            let info = match wait_for_node_info(&self.http, &urls[idx], Duration::from_secs(5)).await
            {
                Ok(info) => info,
                Err(err) => {
                    for mut child in children {
                        let _ = child.kill().await;
                    }
                    return Err(err);
                }
            };
            nodes.push(AhbNodeEndpoint {
                party_id,
                runtime_id: pids[idx].clone(),
                name: format!("cambalache-ahb-{deal_short}-n{party_id}"),
                host_url: urls[idx].clone(),
                peer_url: urls[idx].clone(),
                x25519_pubkey: info.x25519_pubkey,
                ed25519_pubkey: info.ed25519_pubkey,
            });
        }

        self.clusters
            .lock()
            .await
            .insert(spec.deal_id.clone(), children);

        Ok(AhbClusterHandle {
            deal_id: spec.deal_id.clone(),
            deal_short,
            driver_kind: self.driver_kind().to_string(),
            network_name: None,
            nodes,
            callback_hmac_secret: spec.callback_hmac_secret.clone(),
        })
    }

    async fn wait_and_cleanup(
        &self,
        handle: &AhbClusterHandle,
        callback_event_url: Option<&str>,
        graceful_timeout: Duration,
    ) -> Result<AhbDestroyReport, AhbError> {
        let children = self
            .clusters
            .lock()
            .await
            .remove(&handle.deal_id)
            .unwrap_or_default();

        let mut clean_exit_count = 0usize;
        let mut forced_kill_count = 0usize;
        let mut destroyed_nodes = Vec::with_capacity(handle.nodes.len());

        for (idx, mut child) in children.into_iter().enumerate() {
            let label = handle
                .nodes
                .get(idx)
                .map(|n| format!("{} ({})", n.name, n.runtime_id))
                .unwrap_or_else(|| format!("node-{idx}"));

            match tokio::time::timeout(graceful_timeout, child.wait()).await {
                Ok(Ok(status)) if status.success() => {
                    clean_exit_count += 1;
                }
                _ => {
                    let _ = child.kill().await;
                    let _ = child.wait().await;
                    forced_kill_count += 1;
                }
            }
            destroyed_nodes.push(label);
        }

        let report = AhbDestroyReport {
            deal_id: handle.deal_id.clone(),
            driver_kind: self.driver_kind().to_string(),
            destroyed_nodes,
            removed_network: None,
            clean_exit_count,
            forced_kill_count,
        };

        emit_cluster_destroyed_webhook(
            &self.http,
            callback_event_url,
            &handle.callback_hmac_secret,
            &report,
        )
        .await;

        Ok(report)
    }

    async fn force_destroy(
        &self,
        handle: &AhbClusterHandle,
        callback_event_url: Option<&str>,
    ) -> Result<AhbDestroyReport, AhbError> {
        self.wait_and_cleanup(handle, callback_event_url, Duration::from_millis(50))
            .await
    }
}

/// Cómo alcanza el orquestador a los nodos efímeros creados por `DockerAhbDriver`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DockerNodeAccess {
    /// El orquestador corre en el host: cada nodo publica un puerto efímero en `127.0.0.1`.
    #[default]
    HostPort,
    /// El orquestador corre en un contenedor conectado a `extra_network` (p. ej. Docker Compose):
    /// alcanza cada nodo por su nombre de contenedor y no se publica ningún puerto en el host.
    ExtraNetwork,
}

/// Opciones de configuración de `DockerAhbDriver` (`AHB-LIFE-001`, `AHB-DEL-002`).
#[derive(Debug, Clone)]
pub struct DockerAhbConfig {
    pub image: String,
    /// Red Docker adicional opcional (p. ej. la red de `anvil` / `cambalache-server` en Docker Compose).
    /// Jamás es eliminada por `delete(self)`; únicamente se elimina la red efímera `cambalache-ahb-<deal_short>`.
    pub extra_network: Option<String>,
    /// URL RPC visible desde dentro de los contenedores (si difiere del `rpc_url` del host).
    pub container_rpc_url: Option<String>,
    /// URL de webhook visible desde dentro de los contenedores (si difiere del host).
    pub container_callback_url: Option<String>,
    /// Límite de memoria en bytes por contenedor (predeterminado: 64 MiB).
    pub memory_limit_bytes: i64,
    /// Ruta de acceso del orquestador a los nodos (requiere `extra_network` para `ExtraNetwork`).
    pub node_access: DockerNodeAccess,
}

impl Default for DockerAhbConfig {
    fn default() -> Self {
        Self {
            image: "cambalache-ahb-node:v1".to_string(),
            extra_network: None,
            container_rpc_url: None,
            container_callback_url: None,
            memory_limit_bytes: 64 * 1024 * 1024,
            node_access: DockerNodeAccess::HostPort,
        }
    }
}

/// Driver real Docker vía `bollard` (`--read-only`, `--tmpfs /tmp:noexec,nosuid,size=16m`,
/// `--memory=64m`, red efímera aislada y limpieza verificable `docker ps -a` = 0) (`AHB-DEL-002`).
pub struct DockerAhbDriver {
    docker: Docker,
    config: DockerAhbConfig,
    http: reqwest::Client,
}

impl DockerAhbDriver {
    /// Conecta al daemon Docker (socket Unix local o `DOCKER_HOST`) negociando automáticamente la versión de API.
    pub async fn connect(config: DockerAhbConfig) -> Result<Self, AhbError> {
        let docker = Docker::connect_with_defaults()
            .map_err(|e| AhbError::Orchestrator(format!("no se pudo inicializar cliente Docker: {e}")))?
            .negotiate_version()
            .await
            .map_err(|e| {
                AhbError::Orchestrator(format!(
                    "no se pudo conectar ni negociar API con el daemon Docker: {e}"
                ))
            })?;

        Ok(Self {
            docker,
            config,
            http: build_http_client()?,
        })
    }

    async fn cleanup_raw(
        &self,
        container_ids: &[String],
        network_name: Option<&str>,
    ) -> (Vec<String>, Option<String>) {
        let mut removed_ids = Vec::with_capacity(container_ids.len());
        for cid in container_ids {
            let _ = self
                .docker
                .remove_container(
                    cid,
                    Some(RemoveContainerOptions {
                        force: true,
                        v: true,
                        ..Default::default()
                    }),
                )
                .await;
            removed_ids.push(cid.clone());
        }

        let mut removed_net = None;
        if let Some(net) = network_name {
            if self.docker.remove_network(net).await.is_ok() {
                removed_net = Some(net.to_string());
            }
        }
        (removed_ids, removed_net)
    }
}

#[async_trait]
impl AhbRuntimeDriver for DockerAhbDriver {
    fn driver_kind(&self) -> &'static str {
        "docker"
    }

    async fn spawn_cluster(&self, spec: &AhbClusterSpec) -> Result<AhbClusterHandle, AhbError> {
        crate::verdict::validate_distinct_roles(spec.party_a, spec.party_b, spec.verifier)?;

        let total_parties: u8 = 3;
        let deal_short = short_deal_slug(&spec.deal_id);
        let network_name = format!("cambalache-ahb-{deal_short}");

        let mut net_labels = HashMap::new();
        net_labels.insert("cambalache.deal_id".to_string(), spec.deal_id.clone());
        net_labels.insert(
            "cambalache.managed_by".to_string(),
            "cambalache-ahb-orchestrator".to_string(),
        );

        self.docker
            .create_network(CreateNetworkOptions {
                name: network_name.clone(),
                driver: "bridge".to_string(),
                labels: net_labels,
                ..Default::default()
            })
            .await
            .map_err(|e| {
                AhbError::Orchestrator(format!(
                    "no se pudo crear red efímera Docker '{network_name}': {e}"
                ))
            })?;

        let container_names: Vec<String> = (0..total_parties)
            .map(|pid| format!("cambalache-ahb-{deal_short}-n{pid}"))
            .collect();
        let peer_urls: Vec<String> = container_names
            .iter()
            .map(|name| format!("http://{name}:{DOCKER_NODE_INTERNAL_PORT}"))
            .collect();

        let mut created_ids: Vec<String> = Vec::with_capacity(total_parties as usize);
        let mut host_urls: Vec<String> = Vec::with_capacity(total_parties as usize);

        for party_id in 0..total_parties {
            let idx = party_id as usize;
            let cname = container_names[idx].clone();

            let node_cfg = spec.to_node_config(
                party_id,
                total_parties,
                format!("0.0.0.0:{DOCKER_NODE_INTERNAL_PORT}"),
                peer_urls.clone(),
                self.config.container_rpc_url.as_deref(),
                self.config.container_callback_url.as_deref(),
            );
            let env_list: Vec<String> = node_cfg
                .to_env_pairs()
                .into_iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();

            let mut labels = HashMap::new();
            labels.insert("cambalache.deal_id".to_string(), spec.deal_id.clone());
            labels.insert("cambalache.party_id".to_string(), party_id.to_string());
            labels.insert(
                "cambalache.managed_by".to_string(),
                "cambalache-ahb-orchestrator".to_string(),
            );

            let mut tmpfs = HashMap::new();
            tmpfs.insert(
                "/tmp".to_string(),
                "rw,noexec,nosuid,size=16m".to_string(),
            );

            let port_key = format!("{DOCKER_NODE_INTERNAL_PORT}/tcp");
            let mut exposed_ports: HashMap<String, HashMap<(), ()>> = HashMap::new();
            exposed_ports.insert(port_key.clone(), HashMap::new());

            let reach_by_network = self.config.node_access == DockerNodeAccess::ExtraNetwork
                && self.config.extra_network.is_some();
            let mut port_bindings = HashMap::new();
            if !reach_by_network {
                port_bindings.insert(
                    port_key.clone(),
                    Some(vec![PortBinding {
                        host_ip: Some("127.0.0.1".to_string()),
                        host_port: Some(String::new()), // Puerto efímero asignado por Docker
                    }]),
                );
            }

            let host_config = HostConfig {
                readonly_rootfs: Some(true),
                tmpfs: Some(tmpfs),
                memory: Some(self.config.memory_limit_bytes),
                memory_swap: Some(self.config.memory_limit_bytes),
                network_mode: Some(network_name.clone()),
                port_bindings: Some(port_bindings),
                extra_hosts: Some(vec!["host.docker.internal:host-gateway".to_string()]),
                security_opt: Some(vec!["no-new-privileges:true".to_string()]),
                cap_drop: Some(vec!["ALL".to_string()]),
                ..Default::default()
            };

            let container_cfg = ContainerConfig {
                image: Some(self.config.image.clone()),
                env: Some(env_list),
                labels: Some(labels),
                exposed_ports: Some(exposed_ports),
                host_config: Some(host_config),
                ..Default::default()
            };

            let created = match self
                .docker
                .create_container(
                    Some(CreateContainerOptions {
                        name: cname.clone(),
                        platform: None,
                    }),
                    container_cfg,
                )
                .await
            {
                Ok(c) => c,
                Err(e) => {
                    let _ = self.cleanup_raw(&created_ids, Some(&network_name)).await;
                    return Err(AhbError::Orchestrator(format!(
                        "no se pudo crear contenedor '{cname}' (imagen '{}'): {e}",
                        self.config.image
                    )));
                }
            };

            created_ids.push(created.id.clone());

            // Si se especificó una red adicional (p. ej. donde corre `anvil` en contenedor), conectarla
            if let Some(extra_net) = &self.config.extra_network {
                if let Err(e) = self
                    .docker
                    .connect_network(
                        extra_net,
                        ConnectNetworkOptions {
                            container: created.id.clone(),
                            endpoint_config: EndpointSettings::default(),
                        },
                    )
                    .await
                {
                    let _ = self.cleanup_raw(&created_ids, Some(&network_name)).await;
                    return Err(AhbError::Orchestrator(format!(
                        "no se pudo conectar '{cname}' a la red auxiliar '{extra_net}': {e}"
                    )));
                }
            }

            if let Err(e) = self
                .docker
                .start_container(&created.id, None::<StartContainerOptions<String>>)
                .await
            {
                let _ = self.cleanup_raw(&created_ids, Some(&network_name)).await;
                return Err(AhbError::Orchestrator(format!(
                    "no se pudo iniciar contenedor '{cname}': {e}"
                )));
            }

            if reach_by_network {
                // Orquestador dentro de la red compartida: se alcanza el nodo por nombre de contenedor.
                host_urls.push(peer_urls[idx].clone());
                continue;
            }

            // Descubrir puerto efímero asignado en 127.0.0.1
            let inspect = match self.docker.inspect_container(&created.id, None).await {
                Ok(info) => info,
                Err(e) => {
                    let _ = self.cleanup_raw(&created_ids, Some(&network_name)).await;
                    return Err(AhbError::Orchestrator(format!(
                        "no se pudo inspeccionar contenedor '{cname}': {e}"
                    )));
                }
            };

            let host_port = inspect
                .network_settings
                .and_then(|ns| ns.ports)
                .and_then(|mut ports| ports.remove(&port_key))
                .flatten()
                .and_then(|bindings| bindings.into_iter().next())
                .and_then(|b| b.host_port)
                .ok_or_else(|| {
                    AhbError::Orchestrator(format!(
                        "Docker no asignó puerto host efímero para '{cname}'"
                    ))
                });

            let host_port = match host_port {
                Ok(p) => p,
                Err(e) => {
                    let _ = self.cleanup_raw(&created_ids, Some(&network_name)).await;
                    return Err(e);
                }
            };

            host_urls.push(format!("http://127.0.0.1:{host_port}"));
        }

        // Esperar salud HTTP en los 3 contenedores y recolectar claves públicas efímeras
        let mut infos = Vec::with_capacity(total_parties as usize);
        for url in &host_urls {
            match wait_for_node_info(&self.http, url, Duration::from_secs(10)).await {
                Ok(info) => infos.push(info),
                Err(err) => {
                    let _ = self.cleanup_raw(&created_ids, Some(&network_name)).await;
                    return Err(err);
                }
            }
        }

        // Entregar triples de Beaver offline estrictamente en RAM (nunca en variables de entorno ni disco)
        if let Err(err) =
            provision_triples_and_peers(&self.http, &host_urls, None, &spec.callback_hmac_secret)
                .await
        {
            let _ = self.cleanup_raw(&created_ids, Some(&network_name)).await;
            return Err(err);
        }

        let mut nodes = Vec::with_capacity(total_parties as usize);
        for party_id in 0..total_parties {
            let idx = party_id as usize;
            nodes.push(AhbNodeEndpoint {
                party_id,
                runtime_id: created_ids[idx].clone(),
                name: container_names[idx].clone(),
                host_url: host_urls[idx].clone(),
                peer_url: peer_urls[idx].clone(),
                x25519_pubkey: infos[idx].x25519_pubkey.clone(),
                ed25519_pubkey: infos[idx].ed25519_pubkey.clone(),
            });
        }

        Ok(AhbClusterHandle {
            deal_id: spec.deal_id.clone(),
            deal_short,
            driver_kind: self.driver_kind().to_string(),
            network_name: Some(network_name),
            nodes,
            callback_hmac_secret: spec.callback_hmac_secret.clone(),
        })
    }

    async fn wait_and_cleanup(
        &self,
        handle: &AhbClusterHandle,
        callback_event_url: Option<&str>,
        graceful_timeout: Duration,
    ) -> Result<AhbDestroyReport, AhbError> {
        let mut clean_exit_count = 0usize;
        let mut forced_kill_count = 0usize;
        let mut container_ids = Vec::with_capacity(handle.nodes.len());

        // Esperar en paralelo salida limpia (`exit_code == 0`) de los 3 contenedores tras delete(self)
        let mut wait_set = tokio::task::JoinSet::new();
        for node in &handle.nodes {
            container_ids.push(node.runtime_id.clone());
            let docker = self.docker.clone();
            let cid = node.runtime_id.clone();
            wait_set.spawn(async move {
                let wait_fut = async {
                    let mut stream = docker.wait_container(
                        &cid,
                        Some(WaitContainerOptions {
                            condition: "not-running",
                        }),
                    );
                    if let Some(Ok(resp)) = stream.next().await {
                        return resp.status_code == 0;
                    }
                    // Si ya estaba detenido antes de abrir stream, inspeccionar código de salida
                    if let Ok(inspect) = docker.inspect_container(&cid, None).await {
                        if let Some(state) = inspect.state {
                            return !state.running.unwrap_or(true)
                                && state.exit_code.unwrap_or(-1) == 0;
                        }
                    }
                    false
                };
                tokio::time::timeout(graceful_timeout, wait_fut)
                    .await
                    .unwrap_or(false)
            });
        }

        while let Some(res) = wait_set.join_next().await {
            if matches!(res, Ok(true)) {
                clean_exit_count += 1;
            } else {
                forced_kill_count += 1;
            }
        }

        // Eliminación forzada de los 3 contenedores + volúmenes efímeros + red efímera (AHB-DEL-002)
        let (destroyed_nodes, removed_network) = self
            .cleanup_raw(&container_ids, handle.network_name.as_deref())
            .await;

        let report = AhbDestroyReport {
            deal_id: handle.deal_id.clone(),
            driver_kind: self.driver_kind().to_string(),
            destroyed_nodes,
            removed_network,
            clean_exit_count,
            forced_kill_count,
        };

        emit_cluster_destroyed_webhook(
            &self.http,
            callback_event_url,
            &handle.callback_hmac_secret,
            &report,
        )
        .await;

        Ok(report)
    }

    async fn force_destroy(
        &self,
        handle: &AhbClusterHandle,
        callback_event_url: Option<&str>,
    ) -> Result<AhbDestroyReport, AhbError> {
        let container_ids: Vec<String> = handle
            .nodes
            .iter()
            .map(|n| n.runtime_id.clone())
            .collect();
        let (destroyed_nodes, removed_network) = self
            .cleanup_raw(&container_ids, handle.network_name.as_deref())
            .await;

        let report = AhbDestroyReport {
            deal_id: handle.deal_id.clone(),
            driver_kind: self.driver_kind().to_string(),
            destroyed_nodes,
            removed_network,
            clean_exit_count: 0,
            forced_kill_count: handle.nodes.len(),
        };

        emit_cluster_destroyed_webhook(
            &self.http,
            callback_event_url,
            &handle.callback_hmac_secret,
            &report,
        )
        .await;

        Ok(report)
    }
}
