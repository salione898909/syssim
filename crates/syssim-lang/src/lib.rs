use std::collections::{HashMap, HashSet};
use syssim_ir::{NodeKindIr::*, *};
type R<T> = Result<T, String>;
#[derive(Clone, Copy)]
struct Token<'a> {
    v: &'a str,
    file: &'a str,
    src: &'a str,
    pos: usize,
}
impl Token<'_> {
    fn err(self, code: &str, msg: &str) -> String {
        let prev = &self.src[..self.pos];
        let col = prev.rsplit('\n').next().unwrap().chars().count();
        let line = prev.bytes().filter(|&c| c == 10).count() + 1;
        format!(
            "{}:{}:{} {code} {msg}\n{}\n{}^",
            self.file,
            line,
            col + 1,
            self.src.lines().nth(line - 1).unwrap_or(""),
            " ".repeat(col)
        )
    }
    fn quantity(self, unit: &str) -> R<u64> {
        let bad = || self.err("E003", &format!("invalid {unit} quantity or bound"));
        let s = self.v.replace('_', "");
        let i = s
            .find(|c: char| !c.is_ascii_digit() && c != '.')
            .unwrap_or(s.len());
        let (num, suf) = s.split_at(i);
        let factor: u128 = match (unit, suf) {
            ("us", "us") | ("bytes", "B") | ("count", "") | ("rate", "rps") => 1,
            ("us", "ms") => 1000,
            ("us", "s") => 1000000,
            ("us", "m") => 60000000,
            ("us", "h") => 3600000000,
            ("bytes", "KB") => 1024,
            ("bytes", "MB") => 1 << 20,
            ("bytes", "GB") => 1 << 30,
            ("bytes", "TB") => 1 << 40,
            ("bw", "Kbps") => 125,
            ("bw", "Mbps") => 125000,
            ("bw", "Gbps") => 125000000,
            ("pct", "%") | ("usd", "") => 100,
            _ => return Err(bad()),
        };
        let (a, b) = num.split_once('.').unwrap_or((num, ""));
        if a.is_empty() || b.len() > 12 {
            return Err(bad());
        }
        let den = 10u128.pow(b.len() as u32);
        let x = format!("{a}{b}")
            .parse::<u128>()
            .ok()
            .and_then(|v| v.checked_mul(factor))
            .ok_or_else(bad)?;
        if x % den != 0
            || x / den
                > match unit {
                    "pct" => 10000,
                    "us" => 1 << 52,
                    "bytes" => 1 << 50,
                    "rate" => 1000000,
                    _ => u64::MAX as u128,
                }
        {
            return Err(bad());
        }
        Ok((x / den) as u64)
    }
}
struct Parser<'a> {
    tokens: Vec<Token<'a>>,
    p: usize,
}
impl<'a> Parser<'a> {
    fn new((file, src): (&'a str, &'a str)) -> R<Self> {
        check_input(src, false)?;
        let mut tokens = vec![];
        let mut it = src.char_indices().peekable();
        while let Some((pos, c)) = it.next() {
            if c.is_whitespace() || ",;".contains(c) {
                continue;
            }
            if src[pos..].starts_with("/*") {
                let end = src[pos + 2..].find("*/").ok_or_else(|| {
                    Token {
                        file,
                        src,
                        pos,
                        v: "/*",
                    }
                    .err("E000", "unterminated block comment")
                })? + pos
                    + 4;
                while it.next_if(|x| x.0 < end).is_some() {}
                continue;
            }
            if c == '#' || src[pos..].starts_with("//") {
                it.by_ref().take_while(|x| x.1 != '\n').count();
                continue;
            }
            let mut tok = Token {
                file,
                src,
                pos,
                v: "",
            };
            if c == '"' {
                let end = it
                    .find(|x| x.1 == '"')
                    .ok_or_else(|| tok.err("E000", "missing closing quote"))?
                    .0;
                tok.v = &src[pos + 1..end]
            } else {
                if src[pos..].starts_with("..") {
                    it.next();
                } else if "<>=!".contains(c) {
                    it.next_if(|x| x.1 == '=');
                } else if c == '-' && it.peek().is_some_and(|x| x.1 == '>') {
                    it.next();
                } else if !"{}:[]".contains(c) {
                    while it
                        .next_if(|x| {
                            !x.1.is_whitespace()
                                && !"#,;:{}[]<>=!".contains(x.1)
                                && !["..", "->", "/*", "//"]
                                    .iter()
                                    .any(|s| src[x.0..].starts_with(s))
                        })
                        .is_some()
                    {}
                }
                tok.v = &src[pos..it.peek().map_or(src.len(), |x| x.0)]
            }
            if tok.v.is_empty() {
                return Err(tok.err("E000", "empty token"));
            }
            if tokens.len() >= 1_200_000 || tok.v.len() > 8192 {
                return Err(tok.err("E013", "token budget exceeded"));
            }
            tokens.push(tok)
        }
        tokens.push(Token {
            file,
            src,
            pos: src.len(),
            v: "",
        });
        Ok(Self { tokens, p: 0 })
    }
    fn peek(&self) -> Token<'a> {
        self.tokens[self.p]
    }
    fn take(&mut self) -> R<Token<'a>> {
        let t = self.peek();
        if t.v.is_empty() {
            return Err(t.err("E000", "unexpected end of file"));
        }
        self.p += 1;
        Ok(t)
    }
    fn eat(&mut self, v: &str) -> bool {
        if self.peek().v == v {
            self.p += 1;
            true
        } else {
            false
        }
    }
    fn need(&mut self, v: &str) -> R<()> {
        if self.eat(v) {
            Ok(())
        } else {
            Err(self.peek().err("E000", &format!("expected {v}")))
        }
    }
    fn fields(&mut self) -> R<Fields<'a>> {
        self.need("{")?;
        let mut map = HashMap::new();
        let mut auto = None;
        while !self.eat("}") {
            let k = self.take()?;
            if k.v == "autoscale" {
                if auto.is_some() {
                    return Err(k.err("E012", "duplicate autoscale"));
                }
                self.need("{")?;
                let mut a = HashMap::new();
                while !self.eat("}") {
                    let key = self.take()?;
                    self.need(":")?;
                    if a.insert(key.v, self.take()?).is_some() {
                        return Err(key.err("E012", "duplicate scale field"));
                    }
                }
                auto = Some(a);
                continue;
            }
            self.need(":")?;
            if map.insert(k.v, self.take()?).is_some() {
                return Err(k.err("E002", "duplicate field"));
            }
        }
        Ok(Fields(map, auto))
    }
    fn eof(&self) -> R<()> {
        if self.peek().v.is_empty() {
            Ok(())
        } else {
            Err(self.peek().err("E000", "unexpected input"))
        }
    }
}
struct Fields<'a>(
    HashMap<&'a str, Token<'a>>,
    Option<HashMap<&'a str, Token<'a>>>,
);
impl<'a> Fields<'a> {
    fn num(&mut self, k: &str, u: &str, d: u64) -> R<u64> {
        self.0.remove(k).map_or(Ok(d), |x| x.quantity(u))
    }
    fn count(&mut self, k: &str, d: u32, min: u32, max: u32) -> R<u32> {
        if let Some(t) = self.0.remove(k) {
            let v = t.quantity("count")?;
            if v < min as u64 || v > max as u64 {
                return Err(t.err("E003", "out of bounds"));
            }
            Ok(v as u32)
        } else {
            Ok(d)
        }
    }
    fn flag(&mut self, k: &str, d: bool) -> R<bool> {
        match self.0.remove(k) {
            None => Ok(d),
            Some(t) => t.v.parse().map_err(|_| t.err("E003", "expected boolean")),
        }
    }
    fn done(self) -> R<()> {
        if self.1.is_some() {
            return Err("E012 autoscale requires service".into());
        }
        if let Some(t) = self.0.values().min_by_key(|t| t.pos) {
            Err(t.err("E000", "unknown field"))
        } else {
            Ok(())
        }
    }
}
#[derive(Default)]
struct Names {
    all: HashSet<String>,
    hosts: HashMap<String, u32>,
    nodes: HashMap<String, u32>,
    links: HashMap<String, u32>,
    routes: HashMap<String, u32>,
}
fn lookup(map: &HashMap<String, u32>, t: Token) -> R<u32> {
    map.get(t.v)
        .copied()
        .ok_or_else(|| t.err("E001", "undefined reference"))
}
fn timeout(k: &NodeKindIr) -> bool {
    match k {
        Gateway { timeout_us, .. } | Service { timeout_us, .. } => *timeout_us > 0,
        _ => false,
    }
}
fn protocol(k: &NodeKindIr) -> &'static str {
    match k {
        Redis { .. } => "redis",
        PostgresCluster { .. } => "postgres",
        Queue { .. } => "queue",
        _ => "http",
    }
}
pub fn compile(
    infra: (&str, &str),
    profile: Option<(&str, &str)>,
    op: Option<(&str, &str)>,
) -> R<SysSimIr> {
    let mut p = Parser::new(infra)?;
    p.need("cluster")?;
    let mut ir = SysSimIr {
        provenance: "catalog_estimate".into(),
        cluster_name: p.take()?.v.into(),
        ..Default::default()
    };
    p.need("{")?;
    let mut mesh = "none";
    let mut cloud = "aws";
    let mut region = "";
    let mut node_tokens = vec![];
    let mut names = Names::default();
    let mut mem = vec![];
    while !p.eat("}") {
        let decl = p.take()?;
        if decl.v == "mesh" {
            p.need(":")?;
            mesh = p.take()?.v;
            continue;
        }
        if matches!(decl.v, "cloud" | "region") {
            p.need(":")?;
            let x = p.take()?;
            if decl.v == "cloud" {
                if !matches!(x.v, "aws" | "gcp" | "azure") {
                    return Err(x.err("E003", "unknown cloud"));
                }
                cloud = x.v
            } else {
                region = x.v
            }
            continue;
        }
        let name = p.take()?;
        if (decl.v == "node" && ir.nodes.len() >= 1024)
            || (decl.v == "link" && ir.links.len() >= 4096)
            || (decl.v == "host" && ir.hosts.len() >= 1024)
            || name.v.len() > 256
        {
            return Err(name.err("E013", "entity limit exceeded"));
        }
        let key = name.v.to_owned();
        if !names.all.insert(key.clone()) {
            return Err(name.err("E002", "duplicate identifier"));
        }
        match decl.v {
            "host" => {
                let id = ir.hosts.len() as u32;
                names.hosts.insert(key.clone(), id);
                mem.push(0u128);
                let mut f = p.fields()?;
                let ram_bytes = f.num("ram", "bytes", 8 << 30)?;
                if ram_bytes == 0 {
                    return Err(name.err("E003", "zero RAM"));
                }
                let provider = f.0.remove("cloud").map_or(Ok(cloud), |x| {
                    if matches!(x.v, "aws" | "gcp" | "azure") {
                        Ok(x.v)
                    } else {
                        Err(x.err("E003", "unknown cloud"))
                    }
                })?;
                let mesh = f.0.remove("mesh").map_or(mesh, |t| t.v);
                if mesh != "none" && syssim_catalog::get(mesh).is_none_or(|x| x.category != "mesh")
                {
                    return Err(name.err(
                        "E016",
                        &format!(
                            "unknown mesh. Did you mean {}?",
                            syssim_catalog::suggest(mesh)
                        ),
                    ));
                }
                ir.hosts.push(HostIr {
                    mesh: mesh.into(),
                    cloud: provider.into(),
                    zone: f.0.remove("zone").map_or("", |t| t.v).into(),
                    region: f.0.remove("region").map_or(region, |x| x.v).into(),
                    id,
                    name: key,
                    ram_bytes,
                    swap_bytes: f.num("swap", "bytes", 0)?,
                    cpu_cores: f.count("cpu_cores", 4, 1, 65536)?,
                    disk_iops: f.count("disk_iops", 5000, 1, u32::MAX)?,
                    swappiness: f.count("swappiness", 60, 0, 100)?,
                    page_cache_bps: f.num("page_cache", "pct", 1000)? as u32,
                    oom_killer: f.flag("oom_killer", true)?,
                });
                f.done()?
            }
            "node" => {
                let kind = p.take()?;
                p.need("on")?;
                let host_id = lookup(&names.hosts, p.take()?)?;
                let mut f = p.fields()?;
                let mut engine = EngineIr::default();
                let runtime = f.0.remove("runtime").map_or("", |x| x.v);
                let framework = f.0.remove("framework").map_or("", |x| x.v);
                let requested = f.0.remove("engine").map_or("", |x| x.v);
                let default = match kind.v {
                    "frontend" => "vite",
                    "edge" => "cloudflare_workers",
                    "database" => "postgres",
                    "cache" => "redis",
                    "broker" => "kafka",
                    "realtime" => "websocket_gw",
                    "ai_inference" => "vllm",
                    _ => "",
                };
                let id = if !requested.is_empty() {
                    requested.into()
                } else if !runtime.is_empty()
                    && !framework.is_empty()
                    && !framework.starts_with(runtime)
                {
                    format!("{runtime}_{framework}")
                } else if !framework.is_empty() {
                    framework.into()
                } else if !runtime.is_empty() {
                    runtime.into()
                } else {
                    default.to_owned()
                };
                let mut alpha = 0.;
                let mut beta = 0.;
                let mut ram = 64 << 20;
                let mut workers = 32;
                let mut latency = 0;
                if !id.is_empty() {
                    let spec = syssim_catalog::get(&id).ok_or_else(|| {
                        kind.err(
                            "E016",
                            &format!(
                                "unknown engine {id}. Did you mean {}?",
                                syssim_catalog::suggest(&id)
                            ),
                        )
                    })?;
                    ram = spec.base_mem_bytes;
                    workers = spec.workers;
                    latency = spec.base_latency_us;
                    alpha = spec.usl_alpha;
                    beta = spec.usl_beta;
                    engine.spec = Some(spec.clone());
                    engine.runtime = runtime.into();
                    engine.framework = framework.into();
                    for (k, v) in [("usl_alpha", &mut alpha), ("usl_beta", &mut beta)] {
                        if let Some(t) = f.0.remove(k) {
                            *v =
                                t.v.parse::<f32>()
                                    .ok()
                                    .filter(|x| (0.0..=1.).contains(x))
                                    .ok_or_else(|| t.err("E003", "invalid USL"))?
                        }
                    }
                    engine.shards = f.count("shards", 1, 1, 65535)?;
                    engine.consistency = f.0.remove("consistency").map_or("strong", |t| t.v).into();
                    engine.scan_cost_us = f.num("scan_cost_us", "count", 0)?.min(60000000);
                    engine.eviction_policy =
                        f.0.remove("eviction_policy").map_or("lru", |t| t.v).into();
                    if kind.v == "frontend" {
                        engine.ssr = f.flag("ssr", false)?;
                        engine.bundle_kb = f.count("bundle_kb", 320, 1, 100000)?;
                        engine.cdn_cache_hit = f.num("cdn_cache_hit", "pct", 9000)? as u32;
                        engine.api_calls_per_visit = f.count("api_calls_per_visit", 1, 1, 1000)?;
                        if engine.ssr {
                            ram *= 2
                        }
                    }
                    if kind.v == "broker" {
                        engine.topics = f.count("topics", 1, 1, 65535)?;
                        engine.replication_factor = f.count("replication_factor", 1, 1, 32)?;
                        engine.consumer_groups = f.count("consumer_groups", 1, 1, 1024)?;
                        engine.batch_size = f.count("batch_size", 1, 1, 65535)?;
                        engine.retention_gb = f.count("retention_gb", 1, 0, 1000000)?
                    }
                    if kind.v == "ai_inference" {
                        engine.ttft_ms = f.count("ttft_ms", 80, 1, 60000)?;
                        engine.tokens_per_sec = f.count("tokens_per_sec", 100, 1, 1000000)?;
                        engine.vram_gb = f.count("vram_gb", 24, 1, 1024)?;
                        engine.max_batch_size = f.count("max_batch_size", 16, 1, 65535)?;
                        workers = engine.max_batch_size;
                        engine.cost_per_1m_tokens =
                            f.num("cost_per_1m_tokens", "usd", 0)? as f64 / 100.
                    }
                }
                let kind = Token {
                    v: match kind.v {
                        "frontend" | "realtime" | "ai_inference" => "service",
                        "edge" => "cdn",
                        "broker" => "queue",
                        "cache" => "redis",
                        "database" => "postgres",
                        x => x,
                    },
                    ..kind
                };
                let max_requests = if kind.v == "gateway" && f.0.contains_key("max_requests") {
                    Some(f.count("max_requests", 1, 1, u32::MAX)?)
                } else {
                    None
                };
                let image = if kind.v == "service" {
                    f.0.remove("image").map(|x| x.v.to_owned())
                } else {
                    None
                };
                let kind = match kind.v {
                    "cdn" => Cdn {
                        hit_rate_bps: f.num("hit_rate", "pct", 8500)? as u32,
                        edge_latency_us: f.num(
                            "edge_latency",
                            "us",
                            if latency == 0 { 15000 } else { latency },
                        )?,
                        bandwidth_gbps: (f.num("bandwidth", "bw", 12500000000)? / 125000000).max(1),
                        origin_shield: f.flag("origin_shield", false)?,
                    },
                    "object_store" => ObjectStore {
                        get_latency_us: f.num("get_latency", "us", 25000)?,
                        put_latency_us: f.num("put_latency", "us", 45000)?,
                        max_rps: f.num("max_rps", "rate", 5500)? as u32,
                        storage_gb: f.count("storage_gb", 100, 0, u32::MAX)?,
                        egress_per_gb_cents: f.count("egress_per_gb_cents", 9, 0, u32::MAX)?,
                    },
                    "external_api" => ExternalApi {
                        base_latency_us: f.num("base_latency", "us", 120000)?,
                        tail_latency_us: f.num("tail_latency", "us", 800000)?,
                        rate_limit_rps: f.num("rate_limit", "rate", 500)? as u32,
                        error_rate_bps: f.num("error_rate", "pct", 20)? as u32,
                        cost_per_1k_calls_cents: f.count(
                            "cost_per_1k_calls_cents",
                            1,
                            0,
                            u32::MAX,
                        )?,
                    },
                    "gateway" => Gateway {
                        max_rps: f.num("max_rps", "rate", 1000000)? as u32,
                        timeout_us: f.num("timeout", "us", 1000000)?,
                        circuit_breaker: f.flag("circuit_breaker", false)?,
                        cb_err_threshold_bps: f.num("cb_err_threshold", "pct", 5000)? as u32,
                        cb_open_duration_us: f.num("cb_open_duration", "us", 1000000)?,
                    },
                    "service" => {
                        let span =
                            f.0.get("replicas")
                                .or_else(|| f.0.get("min_replicas"))
                                .copied()
                                .unwrap_or(name);
                        let replicas = f.count("replicas", 1, 1, 65535)?;
                        let min_replicas = if f.0.contains_key("min_replicas") {
                            Some(f.count("min_replicas", 1, 1, 65535)?)
                        } else {
                            None
                        };
                        if let Some(floor) = min_replicas.filter(|&k| k > replicas) {
                            return Err(span.err(
                                "E011",
                                &format!(
                                    "service {} has {replicas} replicas below min_replicas {floor}",
                                    name.v
                                ),
                            ));
                        }
                        let base_mem_bytes = f.num("base_mem", "bytes", ram)?;
                        mem[host_id as usize] += replicas as u128 * base_mem_bytes as u128;
                        if mem[host_id as usize] > ir.hosts[host_id as usize].ram_bytes as u128 {
                            return Err(name.err("E004", "service memory exceeds RAM"));
                        }
                        let oom_score_adj = if let Some(t) = f.0.remove("oom_score_adj") {
                            t.v.parse::<i32>()
                                .ok()
                                .filter(|v| (-1000..=1000).contains(v))
                                .ok_or_else(|| t.err("E003", "invalid OOM score"))?
                        } else {
                            0
                        };
                        let autoscale = if let Some(fields) = f.1.take() {
                            let mut a = Fields(fields, None);
                            let bad = || {
                                name.err("E012", "invalid autoscale range, target or replica floor")
                            };
                            let min = a
                                .count("min", min_replicas.unwrap_or(1), 1, 65535)
                                .map_err(|_| bad())?;
                            let max = a.count("max", replicas, 1, 65535).map_err(|_| bad())?;
                            let target_load_bps =
                                a.num("target_load", "pct", 7000).map_err(|_| bad())? as u32;
                            if min > max
                                || min < min_replicas.unwrap_or(1)
                                || !(100..=9900).contains(&target_load_bps)
                                || !(min..=max).contains(&replicas)
                            {
                                return Err(bad());
                            }
                            let auto = AutoscaleIr {
                                min,
                                max,
                                target_load_bps,
                                scale_up_delay_us: a.num("scale_up_delay", "us", 10000000)?,
                                scale_down_delay_us: a.num("scale_down_delay", "us", 30000000)?,
                            };
                            a.done()?;
                            Some(auto)
                        } else {
                            None
                        };
                        let workers_per_replica =
                            f.count("workers_per_replica", workers, 1, 65535)?;
                        let max_in_flight = f.count("max_in_flight", 0, 0, u32::MAX)?;
                        if max_in_flight != 0 && max_in_flight < workers_per_replica {
                            return Err(name.err(
                                "E003",
                                "max_in_flight must be zero or at least workers_per_replica",
                            ));
                        }
                        Service {
                            autoscale,
                            min_replicas,
                            replicas,
                            base_mem_bytes,
                            workers_per_replica,
                            max_in_flight,
                            timeout_us: f.num("timeout", "us", 1000000)?,
                            max_retries: f.count("max_retries", 0, 0, 100)?,
                            retry_budget_bps: f.num("retry_budget", "pct", 10000)? as u32,
                            exponential_backoff: f.flag("exponential_backoff", false)?,
                            oom_score_adj,
                        }
                    }
                    "redis" => Redis {
                        offline_latency_us: {
                            let field = if f.0.contains_key("client_timeout") {
                                "client_timeout"
                            } else {
                                "offline_latency"
                            };
                            if f.0.get(field).is_some_and(|t| t.v == "0") {
                                f.0.remove(field);
                                0
                            } else {
                                f.num(field, "us", 0)?
                            }
                        },
                        maxmemory_bytes: f.num("maxmemory", "bytes", 1 << 30)?,
                        hit_rate_bps: f.num("hit_rate", "pct", 9000)? as u32,
                        base_latency_us: f.num(
                            "base_latency",
                            "us",
                            if latency == 0 { 200 } else { latency },
                        )?,
                        max_clients: f.count("max_clients", 1000, 1, 1000000)?,
                        eviction_lru: f
                            .flag("eviction_lru", engine.eviction_policy != "noeviction")?,
                    },
                    "postgres" => {
                        let wal_bytes_per_sec = f.num("wal", "bw", 125000000)?;
                        if wal_bytes_per_sec == 0 {
                            return Err(name.err("E003", "zero WAL bandwidth"));
                        }
                        PostgresCluster {
                            primary_count: f.count("primary_count", 1, 1, 10000)?,
                            replica_count: f.count("replica_count", 1, 0, 10000)?,
                            pool_reconnect_us: f.num("pool_reconnect", "us", 0)?,
                            pool_discipline: match f.0.remove("pool_discipline") {
                                None => PoolDiscipline::Fifo,
                                Some(t) => match t.v {
                                    "fifo" => PoolDiscipline::Fifo,
                                    "random" => PoolDiscipline::Random,
                                    "lifo" => PoolDiscipline::Lifo,
                                    _ => {
                                        return Err(t.err(
                                            "E003",
                                            "pool_discipline expects fifo, random, lifo",
                                        ))
                                    }
                                },
                            },
                            pool_acquire_timeout_us: f.num("pool_acquire_timeout", "us", 0)?,
                            pool_max: f.count("pool_max", 100, 1, 1000000)?,
                            max_iops: f.count("max_iops", 10000, 1, u32::MAX)?,
                            wal_bytes_per_sec,
                            lock_contention_bps: f.num("lock_contention", "pct", 0)? as u32,
                            read_from_replicas: f.flag("read_from_replicas", true)?,
                        }
                    }
                    "queue" => Queue {
                        max_depth: f.count("max_depth", 1024, 1, 1000000)?,
                        partitions: f.count("partitions", 1, 1, 65536)?,
                        ack_latency_us: f
                            .num(
                                "ack_latency",
                                "us",
                                if latency == 0 { 1000 } else { latency },
                            )?
                            .saturating_mul(engine.replication_factor.max(1) as u64)
                            .div_ceil(engine.batch_size.max(1) as u64),
                    },
                    _ => return Err(kind.err("E000", "unknown node kind")),
                };
                f.done()?;
                if let Redis {
                    maxmemory_bytes, ..
                } = kind
                {
                    mem[host_id as usize] += maxmemory_bytes as u128;
                    if mem[host_id as usize] > ir.hosts[host_id as usize].ram_bytes as u128 {
                        return Err(name.err("E004", "service and Redis memory exceed RAM"));
                    }
                }
                let id = ir.nodes.len() as u32;
                node_tokens.push(name);
                names.nodes.insert(key.clone(), id);
                ir.nodes.push(NodeIr {
                    engine,
                    usl_alpha: alpha,
                    usl_beta: beta,
                    id,
                    name: key,
                    host_id,
                    kind,
                    image,
                    max_requests,
                })
            }
            "link" => {
                let from = lookup(&names.nodes, p.take()?)?;
                p.need("->")?;
                let to = lookup(&names.nodes, p.take()?)?;
                let mut f = p.fields()?;
                let proto =
                    f.0.get("protocol")
                        .map(|x| x.v)
                        .or_else(|| {
                            ir.nodes[to as usize]
                                .engine
                                .spec
                                .as_ref()
                                .map(|x| x.default_protocol.as_str())
                        })
                        .unwrap_or_else(|| protocol(&ir.nodes[to as usize].kind))
                        .to_owned();
                if let Some(t) = f.0.remove("protocol") {
                    if !matches!(
                        t.v,
                        "tcp"
                            | "http2"
                            | "grpc"
                            | "ws"
                            | "kafka"
                            | "redis_resp"
                            | "postgres_wire"
                            | "https"
                            | "amqp"
                    ) && t.v != protocol(&ir.nodes[to as usize].kind)
                    {
                        return Err(t.err("E010", "protocol incompatible with destination"));
                    }
                }
                let id = ir.links.len() as u32;
                names.links.insert(key.clone(), id);
                let bandwidth_bytes_per_sec = f.num("bandwidth", "bw", 125000000)?;
                if bandwidth_bytes_per_sec == 0 {
                    return Err(name.err("E003", "zero bandwidth"));
                }
                ir.links.push(LinkIr {
                    protocol: proto,
                    name: key,
                    id,
                    from,
                    to,
                    base_latency_us: f.num("latency", "us", 100)?,
                    jitter_us: f.num("jitter", "us", 0)?,
                    bandwidth_bytes_per_sec,
                    loss_bps: f.num("loss", "pct", 0)? as u32,
                    buffer_pkts: f.count("buffer_pkts", 256, 1, 1000000)?,
                });
                f.done()?
            }
            "route" => {
                let colon = p.eat(":");
                let block = p.eat("{");
                if !colon && !block {
                    return Err(name.err("E000", "expected route body"));
                }
                let id = ir.endpoints.len() as u32;
                names.routes.insert(key.clone(), id);
                let mut e = EndpointIr {
                    id,
                    path: key,
                    cpu_cost_us: 500,
                    ram_alloc_bytes: 65536,
                    payload_in_bytes: 512,
                    payload_out_bytes: 1024,
                    redis_ops: 1,
                    db_reads: 1,
                    ..Default::default()
                };
                let mut reachable = HashSet::new();
                let mut cached = HashSet::new();
                let mut edges = vec![Vec::new(); ir.nodes.len()];
                loop {
                    let call = if p.eat("canary") {
                        let token = p.take()?;
                        let weight = token.quantity("pct").unwrap_or(0);
                        if !(100..=9900).contains(&weight) {
                            return Err(token.err("E015", "canary weight must be 1% through 99%"));
                        }
                        Call::Canary(weight as u32)
                    } else if p.eat("shadow") {
                        Call::Shadow
                    } else if p.eat("failover") {
                        Call::Failover
                    } else if p.eat("async") {
                        Call::Async
                    } else if p.eat("on_miss") {
                        Call::OnMiss
                    } else {
                        Call::Sync
                    };
                    let source = p.take()?;
                    let mut prev = lookup(&names.nodes, source)?;
                    if e.steps.is_empty() {
                        e.steps.push(StepIr {
                            node: prev,
                            ..Default::default()
                        });
                        reachable.insert(prev);
                    } else if !reachable.contains(&prev) {
                        return Err(source.err("E005", "caller not reached"));
                    }
                    if call == Call::OnMiss && !cached.contains(&prev) {
                        return Err(source.err(
                            "E005",
                            "on_miss requires an earlier cache call from this caller",
                        ));
                    }
                    if !p.eat("->") {
                        if !block && call == Call::Sync {
                            break;
                        }
                        return Err(p.peek().err("E000", "expected ->"));
                    }
                    loop {
                        let t = p.take()?;
                        let node = lookup(&names.nodes, t)?;
                        let l = ir
                            .links
                            .iter()
                            .find(|l| l.from == prev && l.to == node)
                            .ok_or_else(|| t.err("E005", "missing directed route link"))?;
                        if e.steps.len() >= 4096 {
                            return Err(t.err("E013", "route too long"));
                        }
                        if matches!(call, Call::Failover | Call::Canary(_))
                            && !e.steps.last().is_some_and(|st| {
                                st.call == Call::Sync
                                    && st.node != node
                                    && st.link.is_some_and(|id| ir.links[id as usize].from == prev)
                            })
                        {
                            return Err(t.err(
                                "E005",
                                "failover must immediately follow a primary from the same caller",
                            ));
                        }
                        if reachable.contains(&node) {
                            // A join is legal unless the destination already reaches its caller.
                            let mut todo = vec![node];
                            let mut seen = HashSet::new();
                            while let Some(x) = todo.pop() {
                                if x == prev {
                                    return Err(t.err("E006", "cycle in execution plan"));
                                }
                                if seen.insert(x) {
                                    todo.extend(edges[x as usize].iter().copied())
                                }
                            }
                        }
                        edges[prev as usize].push(node);
                        if call == Call::Async
                            && !matches!(ir.nodes[node as usize].kind, Queue { .. })
                        {
                            return Err(t.err("E010", "async requires a queue"));
                        }
                        if call == Call::OnMiss
                            && !matches!(ir.nodes[node as usize].kind, PostgresCluster { .. })
                        {
                            return Err(t.err("E010", "on_miss requires postgres"));
                        }
                        if matches!(ir.nodes[node as usize].kind, Redis { .. }) {
                            cached.insert(prev);
                        }
                        if !matches!(call, Call::Async | Call::Shadow) {
                            reachable.insert(node);
                        }
                        e.steps.push(StepIr {
                            node,
                            link: Some(l.id),
                            call,
                        });
                        prev = node;
                        if call != Call::Sync || !p.eat("->") {
                            break;
                        }
                    }
                    if block {
                        if p.eat("}") {
                            break;
                        }
                    } else if !matches!(p.peek().v, "async" | "on_miss" | "failover")
                        && p.tokens.get(p.p + 1).is_none_or(|t| t.v != "->")
                    {
                        break;
                    }
                }
                if e.steps
                    .iter()
                    .filter(|x| matches!(ir.nodes[x.node as usize].kind, Service { .. }))
                    .count()
                    > 8
                {
                    return Err(name.err("E003", "at most eight service stages per route"));
                }
                ir.endpoints.push(e)
            }
            _ => return Err(decl.err("E000", "unknown declaration")),
        }
    }
    p.eof()?;
    // Kahn's algorithm on the subgraph without timeout boundaries.
    let mut degree = vec![0; ir.nodes.len()];
    let mut edges = vec![vec![]; degree.len()];
    for l in &ir.links {
        if !timeout(&ir.nodes[l.from as usize].kind) && !timeout(&ir.nodes[l.to as usize].kind) {
            edges[l.from as usize].push(l.to as usize);
            degree[l.to as usize] += 1
        }
    }
    let mut roots: Vec<_> = (0..degree.len()).filter(|&i| degree[i] == 0).collect();
    while let Some(i) = roots.pop() {
        for &j in &edges[i] {
            degree[j] -= 1;
            if degree[j] == 0 {
                roots.push(j)
            }
        }
    }
    if let Some(i) = degree.iter().position(|&x| x > 0) {
        return Err(node_tokens[i].err("E006", "cycle without timeout"));
    }
    if let Some(src) = profile {
        parse_profile(Parser::new(src)?, &names, &mut ir)?
    }
    if let Some(src) = op {
        scenarios(Parser::new(src)?, &names, &mut ir)?
    }
    Ok(ir)
}
fn parse_profile(mut p: Parser, n: &Names, ir: &mut SysSimIr) -> R<()> {
    p.need("profile")?;
    p.take()?;
    p.need("{")?;
    while !p.eat("}") {
        let decl = p.take()?;
        if decl.v == "provenance" {
            p.need(":")?;
            let value = p.take()?;
            if !matches!(
                value.v,
                "empirical_calibrated" | "telemetry_ingested" | "catalog_estimate"
            ) {
                return Err(value.err("E003", "unknown calibration provenance"));
            }
            ir.provenance = value.v.to_owned();
            continue;
        }
        let id = p.take()?;
        let mut f = p.fields()?;
        match decl.v {
            "endpoint" => {
                let i = n
                    .routes
                    .get(id.v)
                    .ok_or_else(|| id.err("E009", "no matching route"))?;
                let e = &mut ir.endpoints[*i as usize];
                if let Some(t) = f.0.remove("service_sigma") {
                    e.service_sigma =
                        t.v.parse::<f32>()
                            .ok()
                            .filter(|v| (0.0..=1.5).contains(v))
                            .ok_or_else(|| t.err("E003", "expected service_sigma in 0..=1.5"))?
                }
                e.base_err_bps = f.count("base_err_bps", 0, 0, 10000)?;
                e.cpu_cost_us = f.num("cpu_cost", "us", e.cpu_cost_us)?;
                e.ram_alloc_bytes = f.num("ram_alloc", "bytes", e.ram_alloc_bytes)?;
                e.ram_leak_on_err_bytes = f.num("ram_leak_on_err", "bytes", 0)?;
                e.payload_in_bytes = f.num("payload_in", "bytes", 512)?;
                e.payload_out_bytes = f.num("payload_out", "bytes", 1024)?;
                e.redis_ops = f.count("redis_ops", 1, 0, 100000)?;
                e.db_reads = f.count("db_reads", 1, 0, 100000)?;
                e.db_writes = f.count("db_writes", 0, 0, 100000)?
            }
            "usl" => {
                let node = &mut ir.nodes[lookup(&n.nodes, id)? as usize];
                let mut param = |k: &str| -> R<f32> {
                    let t =
                        f.0.remove(k)
                            .ok_or_else(|| id.err("E000", "missing coefficient"))?;
                    let x =
                        t.v.parse::<f32>()
                            .map_err(|_| t.err("E003", "invalid coefficient"))?;
                    if !x.is_finite() || x < 0. {
                        return Err(t.err("E008", "expected nonnegative USL"));
                    }
                    Ok(x)
                };
                node.usl_alpha = param("alpha")?;
                node.usl_beta = param("beta")?;
                if let Some(t) = f.0.remove("r_squared") {
                    if !t.v.parse::<f32>().is_ok_and(f32::is_finite) {
                        return Err(t.err("E003", "invalid r_squared"));
                    }
                }
            }
            _ => return Err(decl.err("E000", "expected endpoint or usl")),
        }
        f.done()?
    }
    p.eof()
}
fn scenarios(mut p: Parser, n: &Names, ir: &mut SysSimIr) -> R<()> {
    let mut count_chaos = 0;
    while !p.peek().v.is_empty() {
        if ir.scenarios.len() >= 1024 {
            return Err("E013 scenario limit".into());
        }
        p.need("scenario")?;
        let name = p.take()?;
        p.need("{")?;
        let mut s = ScenarioIr {
            name: name.v.into(),
            seed: 42,
            ..Default::default()
        };
        let mut times = vec![];
        let mut windows = vec![];
        while !p.eat("}") {
            let k = p.take()?;
            p.eat(":");
            match k.v {
                "seed" => s.seed = p.take()?.quantity("count")?,
                "duration" => s.duration_us = p.take()?.quantity("us")?,
                "workload" => {
                    if s.workloads.len() >= 4096 {
                        return Err("E013 workload limit".into());
                    }
                    let path = p.take()?;
                    let target = *n
                        .routes
                        .get(path.v)
                        .ok_or_else(|| path.err("E005", "unreachable workload target"))?;
                    let bracket = p.eat("[");
                    let window = p.peek();
                    let (start_us, end_us) = if p.eat("window") {
                        let a = p.take()?.quantity("us")?;
                        p.need("..")?;
                        (a, p.take()?.quantity("us")?)
                    } else {
                        (0, u64::MAX)
                    };
                    if bracket {
                        p.need("]")?
                    }
                    let mode = p.take()?;
                    let pattern = match mode.v {
                        "constant" => Pattern::Constant,
                        "ramp" => Pattern::Ramp,
                        "spike" => Pattern::Spike,
                        "poisson" => Pattern::Poisson,
                        _ => return Err(mode.err("E000", "unknown workload")),
                    };
                    let rps = p.take()?.quantity("rate")? as u32;
                    let peak = if matches!(pattern, Pattern::Ramp | Pattern::Spike) {
                        p.take()?.quantity("rate")? as u32
                    } else {
                        rps
                    };
                    if rps == 0 || peak == 0 {
                        return Err(mode.err("E003", "zero request rate"));
                    }
                    let bracket = p.eat("[");
                    let hold = p.peek();
                    let hold_us = if pattern == Pattern::Spike && p.eat("hold") {
                        p.take()?.quantity("us")?
                    } else {
                        u64::MAX
                    };
                    if bracket {
                        p.need("]")?
                    }
                    windows.push((window, hold));
                    s.workloads.push(WorkloadIr {
                        start_us,
                        end_us,
                        hold_us,
                        target,
                        pattern,
                        rps,
                        peak,
                    })
                }
                "chaos" => {
                    p.need("at")?;
                    let t = p.take()?;
                    times.push(t);
                    let at = t.quantity("us")?;
                    let f = p.take()?;
                    let (fault, map, u) = match f.v {
                        "kill_host" => (Fault::KillHost, &n.hosts, ""),
                        "kill_region" => (Fault::KillRegion, &n.hosts, ""),
                        "kill" => (Fault::Kill, &n.nodes, ""),
                        "delay" => (Fault::Delay, &n.links, "us"),
                        "loss" => (Fault::Loss, &n.links, "pct"),
                        "leak" => (Fault::Leak, &n.nodes, "bytes"),
                        "partition" => (Fault::Partition, &n.links, ""),
                        "cpu_throttle" => (Fault::CpuThrottle, &n.nodes, "pct"),
                        _ => return Err(f.err("E001", "unknown fault")),
                    };
                    let dest = p.take()?;
                    let target = if fault == Fault::KillRegion {
                        ir.hosts
                            .iter()
                            .find(|h| h.region == dest.v)
                            .ok_or_else(|| dest.err("E001", "unknown region"))?
                            .id
                    } else {
                        lookup(map, dest)?
                    };
                    if matches!(fault, Fault::CpuThrottle | Fault::Leak)
                        && !matches!(ir.nodes[target as usize].kind, Service { .. })
                    {
                        return Err(dest.err("E001", "requires a service target"));
                    }
                    let value = if u.is_empty() {
                        0
                    } else {
                        p.take()?.quantity(u)?
                    };
                    let count = if fault == Fault::Kill && p.eat("count") {
                        let token = p.take()?;
                        let n = token.quantity("count")?;
                        if n == 0
                            || n > u32::MAX as u64
                            || !matches!(
                                ir.nodes[target as usize].kind,
                                Service { .. } | PostgresCluster { .. }
                            )
                        {
                            return Err(token.err("E003", "invalid replica count or target"));
                        }
                        Some(n as u32)
                    } else {
                        None
                    };
                    let end = if p.eat("for") {
                        at + p.take()?.quantity("us")?
                    } else {
                        u64::MAX
                    };
                    count_chaos += 1;
                    if count_chaos > 100000 {
                        return Err(f.err("E013", "too many chaos events"));
                    }
                    s.chaos_events.push(ChaosEventIr {
                        count,
                        at,
                        end,
                        target,
                        fault,
                        value,
                    })
                }
                "assert" => {
                    let t = p.take()?;
                    let (metric, u) = match t.v {
                        "p50" => (Metric::P50, "us"),
                        "p95" => (Metric::P95, "us"),
                        "p99" => (Metric::P99, "us"),
                        "error_rate" => (Metric::ErrorRate, "pct"),
                        v if v.ends_with(".max_lag") => {
                            let id = lookup(
                                &n.nodes,
                                Token {
                                    v: v.trim_end_matches(".max_lag"),
                                    ..t
                                },
                            )?;
                            if !matches!(ir.nodes[id as usize].kind, Queue { .. }) {
                                return Err(t.err("E001", "max_lag requires broker"));
                            }
                            (Metric::MaxLag(id), "count")
                        }
                        v if v.ends_with(".max_replicas") => {
                            let id = lookup(
                                &n.nodes,
                                Token {
                                    v: v.trim_end_matches(".max_replicas"),
                                    ..t
                                },
                            )?;
                            if !matches!(ir.nodes[id as usize].kind, Service { .. }) {
                                return Err(t.err("E001", "max_replicas needs service"));
                            }
                            (Metric::MaxReplicas(id), "count")
                        }
                        "pool_timeouts" => (Metric::PoolTimeouts, "count"),
                        "spof_count" => (Metric::SpofCount, "count"),
                        "monthly_cost" => (Metric::MonthlyCost, "usd"),
                        v if v.strip_suffix(".monthly_cost") == Some(ir.cluster_name.as_str()) => {
                            (Metric::MonthlyCost, "usd")
                        }
                        v if v.ends_with(".max_ram") => (
                            Metric::MaxRam(lookup(
                                &n.hosts,
                                Token {
                                    v: v.trim_end_matches(".max_ram"),
                                    ..t
                                },
                            )?),
                            "bytes",
                        ),
                        v if v.ends_with(".oom_kills") => (
                            Metric::Oom(lookup(
                                &n.hosts,
                                Token {
                                    v: v.trim_end_matches(".oom_kills"),
                                    ..t
                                },
                            )?),
                            "count",
                        ),
                        v if v.ends_with(".max_repl_lag") => (
                            Metric::Lag(lookup(
                                &n.nodes,
                                Token {
                                    v: v.trim_end_matches(".max_repl_lag"),
                                    ..t
                                },
                            )?),
                            "us",
                        ),
                        _ => return Err(t.err("E001", "unknown metric")),
                    };
                    let cmp = p.take()?;
                    let op = match cmp.v {
                        "<" => Op::Lt,
                        "<=" => Op::Le,
                        "==" => Op::Eq,
                        "!=" => Op::Ne,
                        ">=" => Op::Ge,
                        ">" => Op::Gt,
                        _ => return Err(cmp.err("E000", "invalid comparison")),
                    };
                    s.assertions.push(AssertionIr {
                        metric,
                        op,
                        value: p.take()?.quantity(u)?,
                    })
                }
                _ => return Err(k.err("E000", "unknown scenario declaration")),
            }
        }
        if s.duration_us == 0 || s.workloads.is_empty() {
            return Err(name.err("E003", "duration and workload required"));
        }
        for (w, (window, hold)) in s.workloads.iter_mut().zip(windows) {
            if w.end_us == u64::MAX {
                w.end_us = s.duration_us
            }
            if w.start_us >= w.end_us {
                return Err(window.err("E003", "empty or reversed window"));
            }
            if w.end_us > s.duration_us {
                return Err(window.err("E007", "window exceeds duration"));
            }
            let d = w.end_us - w.start_us;
            if w.hold_us == u64::MAX {
                w.hold_us = if w.pattern == Pattern::Spike {
                    d / 3
                } else {
                    0
                }
            }
            if w.hold_us > d {
                return Err(hold.err("E003", "hold exceeds window"));
            }
        }
        for (c, t) in s.chaos_events.iter().zip(times) {
            if c.at > s.duration_us {
                return Err(t.err("E007", "chaos after scenario"));
            }
        }
        ir.scenarios.push(s)
    }
    if ir.scenarios.is_empty() {
        return Err(p.peek().err("E000", "expected scenario"));
    }
    Ok(())
}

/// Edit a numeric or boolean field without rewriting comments, images or unrelated nodes.
pub fn patch_node(src: &str, name: &str, field: &str, value: &str) -> Option<String> {
    let tokens = Parser::new(("infra", src)).ok()?.tokens;
    let i = tokens
        .windows(6)
        .position(|w| w[0].v == "node" && w[1].v == name && w[3].v == "on" && w[5].v == "{")?;
    let mut out = src.to_owned();
    let mut j = i + 6;
    while tokens.get(j)?.v != "}" {
        if tokens[j].v == "autoscale" {
            while tokens.get(j)?.v != "}" {
                j += 1
            }
            j += 1;
            continue;
        }
        if tokens[j].v == field {
            let t = tokens.get(j + 2)?;
            out.replace_range(t.pos..t.pos + t.v.len(), value);
            return Some(out);
        }
        j += 3
    }
    out.insert_str(tokens[j].pos, &format!(" {field}: {value} "));
    Some(out)
}

mod project;
pub use project::*;
