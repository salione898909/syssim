use bincode::Options;
fn bounded<T: serde::de::DeserializeOwned>(b: &mut &[u8]) -> bincode::Result<T> {
    bincode::DefaultOptions::new()
        .with_fixint_encoding()
        .with_limit(b.len() as u64)
        .deserialize_from(b)
}
use serde::{Deserialize, Serialize};
pub type SimTimeUs = u64;
pub type HostId = u32;
pub type LinkId = u32;
pub type NodeId = u32;
pub type EndpointId = u32;
pub type ReqId = u32;
macro_rules! record {($name:ident {$($(#[$attribute:meta])* $field:ident:$ty:ty),*})=>{
#[derive(Debug,Clone,Default,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
pub struct $name {$($(#[$attribute])* pub $field:$ty),*}
}}
fn estimate() -> String {
    "catalog_estimate".into()
}
impl SysSimIr {
    pub fn badge(&self) -> &'static str {
        match self.provenance.as_str() {
            "empirical_calibrated" => "CALIBRATED",
            "telemetry_ingested" => "TELEMETRY",
            _ => "ESTIMATE",
        }
    }
    pub fn confidence(&self) -> &'static str {
        match self.badge() {
            "CALIBRATED" => "CALIBRATED (empirical)",
            "TELEMETRY" => "INGESTED_TELEMETRY (ingested)",
            _ => "ESTIMATE (uncalibrated catalog defaults - run 'syssim blind-test' to calibrate)",
        }
    }
}
record!(SysSimIr{#[serde(default="estimate")] provenance:String,cluster_name:String,hosts:Vec<HostIr>,nodes:Vec<NodeIr>,links:Vec<LinkIr>,endpoints:Vec<EndpointIr>,scenarios:Vec<ScenarioIr>});
record!(HostIr {
    #[serde(default)]
    mesh: String,
    id: HostId,
    cloud: String,
    region: String,
    #[serde(default)]
    zone: String,
    name: String,
    ram_bytes: u64,
    swap_bytes: u64,
    cpu_cores: u32,
    disk_iops: u32,
    swappiness: u32,
    page_cache_bps: u32,
    oom_killer: bool
});
record!(EngineIr{spec:Option<syssim_catalog::EngineSpec>,runtime:String,framework:String,ssr:bool,bundle_kb:u32,cdn_cache_hit:u32,api_calls_per_visit:u32,shards:u32,consistency:String,scan_cost_us:u64,eviction_policy:String,topics:u32,replication_factor:u32,consumer_groups:u32,batch_size:u32,retention_gb:u32,ttft_ms:u32,tokens_per_sec:u32,vram_gb:u32,max_batch_size:u32,cost_per_1m_tokens:f64});
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OutageMode {
    #[default]
    FailOpen,
    FailClosed,
}
record!(BreakerIr {
    failure_threshold: u32,
    window: u64,
    min_requests: u32,
    open_duration: u64,
    half_open_probes: u32
});
record!(Tokens {
    endpoint: u32,
    prompt: u32,
    output: u32,
    prompt_max: u32,
    output_max: u32
});
record!(Durability {
    sync: bool,
    critical: bool,
    replay_iops: u32,
    election_ms: u32,
    handshake_us: u32,
    delay_us: u64
});
record!(WriteProfile{endpoint:u32,ratio:Option<u32>,wal_bytes:u64});
record!(Billing{link:u32,tier:String,alternative:Option<String>});
record!(GpuInferenceCluster{#[serde(default)]prefill_gpus:u32,#[serde(default)]prefix_bps:u64,#[serde(default)]interconnect:String,gpu:String,gpu_count:u32,model_weights:u64,kv_bytes_per_token:u64,continuous:bool,max_batch_tokens:u32,max_batch_seqs:u32,prefill_tok_per_sec:u32,decode_hbm_efficiency:f64,usd_hour:f64,calls:Vec<Tokens>});
record!(Hpa {
    sync_period: u64,
    metric_delay: u64,
    startup_time: u64,
    scale_down_stabilization: u64,
    max_scale_up_step: u32
});
record!(Cells {
    cells: u32,
    shuffle_shard: u32,
    tenants: u32
});
record!(AgentTool {
    node: u32,
    call: u32,
    retry: u32,
    timeout: u64
});
record!(AgentWorkflow{gpu:Option<u32>,tools:Vec<AgentTool>,input:f64,output:f64,cached:f64,latency:u64,base:u64,growth:u64,tokens:u64,avg:u32,loop_bps:u32,max_steps:u32,max_tokens_per_task:u64,max_usd_per_task:f64,max_wall_ms:u64});
record!(Provider {
    name: String,
    rpm_limit: u64,
    tpm_limit: u64,
    input_usd_per_1m: f64,
    output_usd_per_1m: f64,
    ttft_ms: u64,
    tpot_ms: u64,
    overload_529_prob: f64
});
record!(LaneCall {
    endpoint: u32,
    batch: bool,
    prompt: u32,
    output: u32
});
record!(LlmGateway{providers:Vec<Provider>,semantic_cache_hit_rate:f64,cache_hit_ms:u64,honor_retry_after:bool,full_jitter:bool,deadline_ms:u64,max_retries:u32,interactive_reserve_pct:f64,calls:Vec<LaneCall>});
record!(SpotPool {
    spot_ratio: f64,
    spot_discount_pct: f64,
    reclaim_notice_ms: u64,
    node_provision_ms: u64,
    pod_drain_ms: u64,
    pdb_min_available: u32,
    pdb_percent: bool,
    on_demand_fallback: bool,
    instance_diversity: u32
});
record!(PolicyIr{#[serde(default,skip_serializing_if="Option::is_none")]llm_gateway:Option<LlmGateway>,#[serde(default,skip_serializing_if="Option::is_none")]spot_pool:Option<SpotPool>,#[serde(default)]agent:Option<AgentWorkflow>,#[serde(default)]durability:Option<Durability>,#[serde(default)]writes:Vec<WriteProfile>,#[serde(default)]billing:Vec<Billing>,#[serde(default)]gpu:Option<GpuInferenceCluster>,#[serde(default)]hpa:Option<Hpa>,#[serde(default)]cells:Option<Cells>,#[serde(default)]vpa_auto:bool,#[serde(default)]outage_mode:OutageMode,#[serde(default)]max_inflight:u32,#[serde(default)]message_ttl:u64,#[serde(default)]breaker:Option<BreakerIr>});
impl PolicyIr {
    fn empty(&self) -> bool {
        *self == Self::default()
    }
}
record!(NodeIr {#[serde(default,skip_serializing_if="PolicyIr::empty")]policy:PolicyIr,#[serde(default)]engine:EngineIr,
    id: NodeId,
    name: String,
    host_id: HostId,
    kind: NodeKindIr,
 image:Option<String>,
    max_requests: Option<u32>,
    usl_alpha: f32,
    usl_beta: f32
});
record!(AutoscaleIr {
    min: u32,
    max: u32,
    target_load_bps: u32,
    scale_up_delay_us: u64,
    scale_down_delay_us: u64
});
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PoolDiscipline {
    #[default]
    Fifo,
    Random,
    Lifo,
}
// Bincode is positional. Decode untagged historical nodes without the appended fields.
macro_rules! kinds { ($kind:ident $(,$attr:meta)*) => {
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub enum $kind {
    Cdn {
        hit_rate_bps: u32,
        edge_latency_us: u64,
        bandwidth_gbps: u64,
        origin_shield: bool,
    },
    ObjectStore {
        get_latency_us: u64,
        put_latency_us: u64,
        max_rps: u32,
        storage_gb: u32,
        egress_per_gb_cents: u32,
    },
    ExternalApi {
        base_latency_us: u64,
        tail_latency_us: u64,
        rate_limit_rps: u32,
        error_rate_bps: u32,
        cost_per_1k_calls_cents: u32,
    },
    Gateway {
        max_rps: u32,
        timeout_us: u64,
        circuit_breaker: bool,
        cb_err_threshold_bps: u32,
        cb_open_duration_us: u64,
    },
    Service {
        #[serde(default)]
        min_replicas: Option<u32>,
        #[serde(default)]
        autoscale: Option<AutoscaleIr>,
        replicas: u32,
        workers_per_replica: u32,
        timeout_us: u64,
        max_retries: u32,
        #[serde(default = "default_retry_budget_bps")]
        retry_budget_bps: u32,
        exponential_backoff: bool,
        base_mem_bytes: u64,
        oom_score_adj: i32,
 $(#[$attr])* #[serde(default)] max_in_flight:u32,
    },
    Redis {
        maxmemory_bytes: u64,
        hit_rate_bps: u32,
        base_latency_us: u64,
        max_clients: u32,
        eviction_lru: bool,
        #[serde(default)]
        offline_latency_us: u64,
    },
    PostgresCluster {
        primary_count: u32,
        replica_count: u32,
        pool_max: u32,
        max_iops: u32,
        wal_bytes_per_sec: u64,
        lock_contention_bps: u32,
        read_from_replicas: bool,
        #[serde(default)]
        pool_acquire_timeout_us: u64,
 $(#[$attr])* #[serde(default)] pool_discipline:PoolDiscipline,
 $(#[$attr])* #[serde(default)] pool_reconnect_us:u64,
    },
    Queue {
        max_depth: u32,
        partitions: u32,
        ack_latency_us: u64,
    },
}
}}
kinds!(NodeKindIr);
kinds!(OldKind, serde(skip));
impl Default for NodeKindIr {
    fn default() -> Self {
        Self::Service {
            min_replicas: None,
            autoscale: None,
            replicas: 1,
            workers_per_replica: 32,
            timeout_us: 1000000,
            max_retries: 0,
            retry_budget_bps: default_retry_budget_bps(),
            exponential_backoff: false,
            base_mem_bytes: 0,
            oom_score_adj: 0,
            max_in_flight: 0,
        }
    }
}
record!(LinkIr {
    #[serde(default)]
    protocol: String,
    id: LinkId,
    name: String,
    from: NodeId,
    to: NodeId,
    base_latency_us: u64,
    jitter_us: u64,
    bandwidth_bytes_per_sec: u64,
    loss_bps: u32,
    buffer_pkts: u32
});
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub enum Call {
    #[default]
    Sync,
    OnMiss,
    Async,
    Failover,
    Canary(u32),
    Shadow,
}
record!(StepIr{node:NodeId,link:Option<LinkId>,call:Call});
record!(EndpointIr{#[serde(default)]service_sigma:f32,#[serde(default)]base_err_bps:u32,id:EndpointId,path:String,steps:Vec<StepIr>,cpu_cost_us:u64,ram_alloc_bytes:u64,ram_leak_on_err_bytes:u64,payload_in_bytes:u64,payload_out_bytes:u64,redis_ops:u32,db_reads:u32,db_writes:u32});
record!(ScenarioIr{name:String,seed:u64,duration_us:u64,workloads:Vec<WorkloadIr>,chaos_events:Vec<ChaosEventIr>,assertions:Vec<AssertionIr>});
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub enum Pattern {
    #[default]
    Constant,
    Ramp,
    Spike,
    Poisson,
}
record!(WorkloadIr {
    target: EndpointId,
    pattern: Pattern,
    rps: u32,
    peak: u32,
    start_us: SimTimeUs,
    end_us: SimTimeUs,
    hold_us: SimTimeUs
});
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub enum Fault {
    #[default]
    Kill,
    Delay,
    Loss,
    Leak,
    Partition,
    CpuThrottle,
    KillHost,
    KillRegion,
    Noisy,
    Primary,
    SpotReclaim,
}
record!(ChaosEventIr {
    at: u64,
    end: u64,
    target: u32,
    fault: Fault,count:Option<u32>,
    value: u64
});
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub enum Metric {
    #[default]
    P50,
    P95,
    P99,
    ErrorRate,
    MonthlyCost,
    SpofCount,
    Oom(HostId),
    MaxRam(HostId),
    Lag(NodeId),
    MaxReplicas(NodeId),
    MaxLag(NodeId),
    PoolTimeouts,
    QueueDepth,
    ConsumerLag,
    DlqCount,
    Ttft,
    Tpot,
    Rpo,
    Blackout,
    WalLag,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
pub enum Op {
    Lt,
    Le,
    #[default]
    Eq,
    Ne,
    Ge,
    Gt,
}
record!(AssertionIr {
    metric: Metric,
    op: Op,
    value: u64
});
impl SysSimIr {
    pub fn binary(&self) -> bincode::Result<Vec<u8>> {
        if self.nodes.iter().any(|n| !n.policy.empty()) {
            let mut data = b"SS17".to_vec();
            serde_json::to_writer(&mut data, self)
                .map_err(|e| Box::new(bincode::ErrorKind::Custom(e.to_string())))?;
            return Ok(data);
        }
        if self.nodes.iter().any(|n| {
            matches!(
                n.kind,
                NodeKindIr::PostgresCluster {
                    pool_reconnect_us: 1..,
                    ..
                }
            )
        }) {
            let mut bytes = b"SS16".to_vec();
            bincode::serialize_into(&mut bytes, self)?;
            return Ok(bytes);
        }
        if self.nodes.iter().any(|n| match n.kind {
            NodeKindIr::Service { max_in_flight, .. } => max_in_flight != 0,
            NodeKindIr::PostgresCluster {
                pool_discipline, ..
            } => pool_discipline != PoolDiscipline::Fifo,
            _ => false,
        }) {
            let mut bytes = b"SS15".to_vec();
            bytes.extend(self.historical(15)?);
            Ok(bytes)
        } else {
            self.historical(14)
        }
    }
    pub fn from_binary(b: &[u8]) -> bincode::Result<Self> {
        if let Some(data) = b.strip_prefix(b"SS15") {
            return Self::read_old(data, 15);
        }
        if let Some(data) = b.strip_prefix(b"SS16") {
            return Self::read_old(data, 16);
        }
        if let Some(data) = b.strip_prefix(b"SS17") {
            return serde_json::from_slice(data)
                .map_err(|e| Box::new(bincode::ErrorKind::Custom(e.to_string())));
        }
        for version in [14, 13, 12] {
            if let Ok(ir) = Self::read_old(b, version) {
                return Ok(ir);
            }
        }
        Err(Box::new(bincode::ErrorKind::Custom(
            "invalid historical model".into(),
        )))
    }
    fn read_old(mut b: &[u8], version: u8) -> bincode::Result<Self> {
        let (provenance, cluster_name, hosts, count): (String, String, Vec<HostIr>, u64) =
            bounded(&mut b)?;
        let mut nodes = Vec::new();
        for _ in 0..count {
            let (engine, id, name, host_id) = bounded(&mut b)?;
            let mut kind_bytes = Vec::new();
            let mut tag = [0; 4];
            std::io::Read::read_exact(&mut b, &mut tag)?;
            kind_bytes.extend(tag);
            let extra = match u32::from_le_bytes(tag) {
                5 if version < 14 => 8,
                6 if version == 12 => 8,
                _ => 0,
            };
            // Redis and Postgres each gained a trailing u64 in earlier releases.
            if extra > 0 {
                let len = if tag[0] == 5 {
                    8 + 4 + 8 + 4 + 1
                } else {
                    4 * 4 + 8 + 4 + 1
                };
                if b.len() < len {
                    return Err(Box::new(bincode::ErrorKind::Custom("short node".into())));
                }
                kind_bytes.extend(&b[..len]);
                kind_bytes.extend([0; 8]);
                b = &b[len..];
            } else {
                let mut input = std::io::Read::chain(&tag[..], &mut b);
                let old: OldKind = bincode::deserialize_from(&mut input)?;
                kind_bytes = bincode::serialize(&old)?;
            }
            if matches!(tag[0], 4 | 6) {
                if version >= 15 {
                    let field: u32 = bounded(&mut b)?;
                    kind_bytes.extend(field.to_le_bytes());
                } else {
                    kind_bytes.extend([0; 4]);
                }
                if tag[0] == 6 {
                    let us: u64 = if version == 16 { bounded(&mut b)? } else { 0 };
                    kind_bytes.extend(us.to_le_bytes());
                }
            }
            let kind = bincode::deserialize(&kind_bytes)?;
            let (image, max_requests, usl_alpha, usl_beta) = bounded(&mut b)?;
            nodes.push(NodeIr {
                policy: PolicyIr::default(),
                engine,
                id,
                name,
                host_id,
                kind,
                image,
                max_requests,
                usl_alpha,
                usl_beta,
            });
        }
        let (links, endpoints, scenarios) = bounded(&mut b)?;
        if !b.is_empty() {
            return Err(Box::new(bincode::ErrorKind::Custom(
                "trailing bytes".into(),
            )));
        }
        Ok(Self {
            provenance,
            cluster_name,
            hosts,
            nodes,
            links,
            endpoints,
            scenarios,
        })
    }
    pub fn json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self)
    }
}

pub const INPUT_LIMIT: usize = 16 * 1024 * 1024;
pub fn check_input(src: &str, yaml: bool) -> Result<(), String> {
    if src.len() > INPUT_LIMIT {
        return Err("E013 input exceeds 16 MiB".into());
    }
    let mut depth = 0usize;
    let mut quoted = false;
    let mut escaped = false;
    for c in src.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if quoted && c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' {
            quoted = !quoted;
            continue;
        }
        if quoted {
            continue;
        }
        if c == '{' || c == '[' {
            depth += 1;
            if depth > 64 {
                return Err("E013 nesting exceeds 64".into());
            }
        } else if c == '}' || c == ']' {
            depth = depth.saturating_sub(1)
        }
    }
    if yaml {
        let mut levels = vec![];
        for l in src.lines() {
            let t = l.trim_start();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            let indent = l.len() - t.len();
            while levels.last().is_some_and(|x| *x >= indent) {
                levels.pop();
            }
            levels.push(indent);
            if levels.len() > 64
                || t.matches("- ").count() > 64
                || t.split_whitespace().any(|s| s.starts_with(['*', '&']))
            {
                return Err("E013 YAML depth or alias unsupported".into());
            }
        }
    }
    Ok(())
}
#[cfg(not(target_arch = "wasm32"))]
pub fn read_text(p: impl AsRef<std::path::Path>) -> std::io::Result<String> {
    use std::io::Read;
    let f = std::fs::File::open(p)?;
    let mut text = String::new();
    f.take(INPUT_LIMIT as u64 + 1).read_to_string(&mut text)?;
    if text.len() > INPUT_LIMIT {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "E013 input exceeds 16 MiB",
        ));
    }
    Ok(text)
}
pub fn default_retry_budget_bps() -> u32 {
    10000
}
impl SysSimIr {
    pub fn audit_binary(&self, v12: bool) -> bincode::Result<Vec<u8>> {
        self.historical(if v12 { 12 } else { 13 })
    }
    fn historical(&self, version: u8) -> bincode::Result<Vec<u8>> {
        let mut bytes = bincode::serialize(&(
            &self.provenance,
            &self.cluster_name,
            &self.hosts,
            self.nodes.len() as u64,
        ))?;
        for n in &self.nodes {
            let mut node = bincode::serialize(n)?;
            let mut end =
                bincode::serialized_size(&(&n.engine, n.id, &n.name, n.host_id, &n.kind))? as usize;
            if let NodeKindIr::PostgresCluster {
                pool_reconnect_us, ..
            } = n.kind
            {
                if pool_reconnect_us != 0 {
                    return Err(Box::new(bincode::ErrorKind::Custom(
                        "legacy model lacks reconnect".into(),
                    )));
                }
                node.drain(end - 8..end);
                end -= 8;
            }
            if version == 15 {
                bytes.extend(node);
                continue;
            }
            match n.kind {
                NodeKindIr::Service {
                    max_in_flight: 0, ..
                }
                | NodeKindIr::PostgresCluster {
                    pool_discipline: PoolDiscipline::Fifo,
                    ..
                } => {
                    node.drain(end - 4..end);
                }
                NodeKindIr::Service { .. } | NodeKindIr::PostgresCluster { .. } => {
                    return Err(Box::new(bincode::ErrorKind::Custom(
                        "legacy model lacks admission or discipline".into(),
                    )))
                }
                _ => {}
            }
            if version == 14 {
                bytes.extend(node);
                continue;
            }
            if let NodeKindIr::Redis {
                offline_latency_us, ..
            } = n.kind
            {
                if offline_latency_us != 0 {
                    return Err(Box::new(bincode::ErrorKind::Custom(
                        "historical model lacks offline latency".into(),
                    )));
                }
                let end = bincode::serialized_size(&(&n.engine, n.id, &n.name, n.host_id, &n.kind))?
                    as usize;
                node.drain(end - 8..end);
            }
            if let NodeKindIr::PostgresCluster {
                pool_acquire_timeout_us,
                ..
            } = n.kind
            {
                if version != 12 {
                    bytes.extend(node);
                    continue;
                }
                if pool_acquire_timeout_us != 0 {
                    return Err(Box::new(bincode::ErrorKind::Custom(
                        "v1.2 lacks pool timeout".into(),
                    )));
                }
                let end = bincode::serialized_size(&(&n.engine, n.id, &n.name, n.host_id, &n.kind))?
                    as usize;
                node.drain(end - 20..end - 12);
            }
            bytes.extend(node);
        }
        bytes.extend(bincode::serialize(&(
            &self.links,
            &self.endpoints,
            &self.scenarios,
        ))?);
        Ok(bytes)
    }
}
