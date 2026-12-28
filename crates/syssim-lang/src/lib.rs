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
        let mut breaker = None;
        let mut block = None;
        let mut tools = vec![];
        let mut providers = vec![];
        while !self.eat("}") {
            let k = self.take()?;
            if matches!(k.v, "spot_pool" | "priority_lanes" | "retry_policy") {
                self.eat(":");
                self.need("{")?;
                while !self.eat("}") {
                    let key = self.take()?;
                    self.need(":")?;
                    if map.insert(key.v, self.take()?).is_some() {
                        return Err(key.err("E002", "duplicate setting"));
                    }
                }
                continue;
            }
            if k.v == "providers" {
                self.eat(":");
                self.need("[")?;
                while !self.eat("]") {
                    let mut id = if self.peek().v == "{" {
                        None
                    } else {
                        Some(self.take()?)
                    };
                    self.need("{")?;
                    let mut f = HashMap::new();
                    while !self.eat("}") {
                        let key = self.take()?;
                        self.need(":")?;
                        let value = self.take()?;
                        if key.v == "name" {
                            if id.replace(value).is_some() {
                                return Err(key.err("E002", "duplicate name"));
                            }
                        } else if f.insert(key.v, value).is_some() {
                            return Err(key.err("E002", "duplicate provider attribute"));
                        }
                    }
                    providers.push((id.ok_or("provider name required")?, f));
                    if providers.len() > 16 {
                        return Err("max 16 providers".into());
                    }
                }
                continue;
            }
            if k.v == "tools" {
                self.need(":")?;
                self.need("[")?;
                while !self.eat("]") {
                    let id = self.take()?;
                    self.need("{")?;
                    let mut fields = HashMap::new();
                    while !self.eat("}") {
                        let key = self.take()?;
                        self.need(":")?;
                        if fields.insert(key.v, self.take()?).is_some() {
                            return Err(key.err("E002", "duplicate tool setting"));
                        }
                    }
                    tools.push((id, fields));
                    if tools.len() > 32 {
                        return Err(k.err("E013", "too many tools"));
                    }
                }
                continue;
            }
            if matches!(k.v, "cell_pool" | "call") {
                if block.is_some() {
                    return Err(k.err("E002", "duplicate nested block"));
                }
                let id = if k.v == "call" { self.take()? } else { k };
                self.need("{")?;
                let mut fields = HashMap::new();
                while !self.eat("}") {
                    let key = self.take()?;
                    self.need(":")?;
                    if fields.insert(key.v, self.take()?).is_some() {
                        return Err(key.err("E002", "duplicate field"));
                    }
                }
                block = Some((id, fields));
                continue;
            }
            if k.v == "circuit_breaker" && self.eat("{") {
                if breaker.is_some() {
                    return Err(k.err("E002", "duplicate circuit breaker"));
                }
                let mut a = HashMap::new();
                while !self.eat("}") {
                    let key = self.take()?;
                    self.need(":")?;
                    if a.insert(key.v, self.take()?).is_some() {
                        return Err(key.err("E002", "duplicate breaker field"));
                    }
                }
                breaker = Some(a);
                continue;
            }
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
        Ok(Fields(map, auto, breaker, block, tools, providers))
    }
    fn eof(&self) -> R<()> {
        if self.peek().v.is_empty() {
            Ok(())
        } else {
            Err(self.peek().err("E000", "unexpected input"))
        }
    }
}
mod enterprise;
type Nested<'a> = (Token<'a>, HashMap<&'a str, Token<'a>>);
struct Fields<'a>(
    HashMap<&'a str, Token<'a>>,
    Option<HashMap<&'a str, Token<'a>>>,
    Option<HashMap<&'a str, Token<'a>>>,
    Option<Nested<'a>>,
    Vec<Nested<'a>>,
    Vec<Nested<'a>>,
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
        if !self.5.is_empty() || !self.4.is_empty() || self.3.is_some() {
            return Err("unexpected nested block".into());
        }
        if self.2.is_some() {
            return Err("E012 breaker requires service or gateway".into());
        }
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
fn write_profile(f: &mut Fields, endpoint: u32) -> R<WriteProfile> {
    let ratio =
        f.0.remove("write_ratio")
            .map(|x| x.quantity("pct").map(|n| n as u32))
            .transpose()?;
    let wal_bytes =
        f.0.remove("wal_bytes_per_write")
            .map(|x| x.quantity("bytes").or_else(|_| x.quantity("count")))
            .transpose()?
            .unwrap_or(0);
    Ok(WriteProfile {
        endpoint,
        ratio,
        wal_bytes,
    })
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
                let colon = p.eat(":");
                let mut kind = p.take()?;
                let gateway = kind.v == "llm_gateway";
                let agent = kind.v == "agent_workflow";
                if agent || gateway {
                    kind.v = "service";
                }
                let gpu = matches!(
                    kind.v,
                    "gpu_cluster" | "pd_cluster" | "GpuInferenceCluster" | "gpu_inference"
                );
                let pg = kind.v == "PostgresCluster";
                if pg {
                    kind.v = "postgres";
                }
                if colon && !gateway && !agent && !gpu && !pg {
                    return Err(kind.err("E003", "expected GpuInferenceCluster"));
                }
                if gpu {
                    kind.v = "service";
                }
                let host_id = if (gateway || agent || gpu || pg) && p.peek().v == "{" {
                    if ir.hosts.is_empty() {
                        ir.hosts.push(HostIr {
                            name: "gpu_host".into(),
                            cloud: "aws".into(),
                            cpu_cores: 8,
                            ram_bytes: 16 << 30,
                            ..Default::default()
                        });
                        mem.push(0);
                    }
                    0
                } else {
                    p.need("on")?;
                    lookup(&names.hosts, p.take()?)?
                };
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
                let mut policy = PolicyIr::default();
                if gateway {
                    policy.llm_gateway = Some(f.gateway()?);
                }
                if f.0.contains_key("spot_ratio") {
                    if kind.v != "service" || gpu || agent || gateway {
                        return Err("spot_pool requires service".into());
                    }
                    policy.spot_pool = Some(f.spot()?);
                }

                if agent {
                    let gpu = match f.0.remove("llm_cluster") {
                        None => None,
                        Some(t) if t.v == "hosted" => None,
                        Some(t) => {
                            let j = lookup(&names.nodes, t)?;
                            if ir.nodes[j as usize].policy.gpu.is_none() {
                                return Err(t.err("E003", "expected GPU cluster"));
                            }
                            Some(j)
                        }
                    };
                    let mut tools = vec![];
                    for (id, fields) in f.4.drain(..) {
                        let node = lookup(&names.nodes, id)?;
                        if ir.nodes[node as usize].policy.agent.is_some()
                            || ir.nodes[node as usize].policy.gpu.is_some()
                        {
                            return Err(id.err("E003", "use ordinary tool nodes"));
                        }
                        let mut a = Fields(fields, None, None, None, vec![], vec![]);
                        tools.push(AgentTool {
                            node,
                            call: a.num("call_prob", "pct", 10000)? as u32,
                            retry: a.num("retry_on_error_prob", "pct", 0)? as u32,
                            timeout: a.count("tool_timeout_ms", 1000, 1, 86400000)? as u64 * 1000,
                        });
                        a.done()?;
                    }
                    let mut price = |key, d| -> R<f64> {
                        match f.0.remove(key) {
                            None => Ok(d),
                            Some(t) => {
                                t.v.parse::<f64>()
                                    .ok()
                                    .filter(|v| (0.0..=1e9).contains(v))
                                    .ok_or_else(|| t.err("E003", "invalid USD"))
                            }
                        }
                    };
                    let input = price("input_usd_per_1m", if gpu.is_some() { 0. } else { 3. })?;
                    policy.agent = Some(AgentWorkflow {
                        gpu,
                        tools,
                        input,
                        output: price("output_usd_per_1m", if gpu.is_some() { 0. } else { 12. })?,
                        cached: price("cached_input_usd_per_1m", input)?,
                        max_usd_per_task: price("max_usd_per_task", 0.)?,
                        latency: f.count("llm_latency_ms", 100, 1, 86400000)? as u64 * 1000,
                        base: f.count("base_prompt_tokens", 1000, 1, 10000000)? as u64,
                        growth: f.count("tokens_per_step_growth", 250, 0, 1000000)? as u64,
                        tokens: f.count("output_tokens_per_step", 100, 1, 10000000)? as u64,
                        avg: f.count("avg_steps", 2, 1, 10000)?,
                        loop_bps: f.num("loop_probability", "pct", 0)? as u32,
                        max_steps: f.count("max_steps", 0, 0, 10000)?,
                        max_tokens_per_task: f.num("max_tokens_per_task", "count", 0)?,
                        max_wall_ms: f.count("max_wall_ms", 60000, 1, 86400000)? as u64,
                    });
                }
                if gpu {
                    let id = f.0.remove("gpu").map_or("nvidia_h100_sxm", |x| x.v);
                    let hw =
                        syssim_catalog::gpu(id).ok_or_else(|| name.err("E003", "unknown GPU"))?;
                    let disagg = match f.0.remove("pd_mode").map(|t| t.v) {
                        None | Some("aggregated") => false,
                        Some("disaggregated") => true,
                        _ => return Err("invalid pd_mode".into()),
                    };
                    let (prefill_gpus, gpu_count, interconnect) = if disagg {
                        let ic = f.0.remove("kv_interconnect").map_or("rdma_400g", |t| t.v);
                        if !matches!(ic, "rdma_400g" | "tcp_25g" | "nvlink") {
                            return Err("unknown kv_interconnect".into());
                        }
                        (
                            f.count("prefill_gpus", 1, 1, 512)?,
                            f.count("decode_gpus", 1, 1, 512)?,
                            ic.to_owned(),
                        )
                    } else {
                        (0, f.count("gpu_count", 1, 1, 512)?, String::new())
                    };
                    let model_weights = f.num("model_weights", "bytes", 14 << 30)?;
                    let kv_bytes_per_token = f.num("kv_bytes_per_token", "bytes", 128 << 10)?;
                    let continuous = match f.0.remove("batching").map(|x| x.v) {
                        None | Some("continuous") => true,
                        Some("static") => false,
                        _ => return Err(name.err("E003", "expected static or continuous")),
                    };
                    let efficiency =
                        f.0.remove("decode_hbm_efficiency")
                            .map_or(Some(0.75), |t| t.v.parse::<f64>().ok())
                            .filter(|x| *x >= 0.001 && *x <= 1.)
                            .ok_or("E003 invalid decode efficiency")?;
                    if (disagg && model_weights >= (hw.memory_gb * prefill_gpus as u64) << 30)
                        || model_weights == 0
                        || model_weights >= (hw.memory_gb * gpu_count as u64) << 30
                        || kv_bytes_per_token == 0
                    {
                        return Err("E003 invalid weights or no KV memory".into());
                    }
                    policy.gpu = Some(GpuInferenceCluster {
                        gpu: id.into(),
                        prefill_gpus,
                        interconnect,
                        prefix_bps: f.num("prefix_cache_hit_rate", "pct", 0)?,
                        gpu_count,
                        model_weights,
                        kv_bytes_per_token,
                        continuous,
                        max_batch_tokens: f.count("max_batch_tokens", 8192, 1, 10000000)?,
                        max_batch_seqs: f.count("max_batch_seqs", 64, 1, 65536)?,
                        prefill_tok_per_sec: f.count("prefill_tok_per_sec", 12000, 1, 100000000)?,
                        decode_hbm_efficiency: efficiency,
                        usd_hour: f.num(
                            "gpu_hourly_usd",
                            "usd",
                            (hw.usd_hour * 100.).round() as u64,
                        )? as f64
                            / 100.,
                        calls: vec![],
                    });
                }
                if matches!(kind.v, "service" | "gateway") {
                    if let Some((key, fields)) = f.3.take() {
                        if key.v != "cell_pool" {
                            return Err("expected cell_pool".into());
                        }
                        let mut a = Fields(fields, None, None, None, vec![], vec![]);
                        let cells = a.count("cells", 1, 1, 4096)?;
                        if gpu || ir.nodes.iter().any(|n| n.policy.cells.is_some()) {
                            return Err("expected one cell_pool on a gateway or service".into());
                        }
                        policy.cells = Some(Cells {
                            cells,
                            shuffle_shard: a.count("shuffle_shard", 1, 1, cells.min(64))?,
                            tenants: a.count("tenants", 100, 1, 100000)?,
                        });
                        a.done()?;
                    }
                }
                if kind.v == "service" {
                    policy.vpa_auto = match f.0.remove("vpa_mode").map(|t| t.v) {
                        None | Some("off" | "recommend") => false,
                        Some("auto") => true,
                        _ => return Err("invalid vpa_mode".into()),
                    };
                }
                if kind.v == "redis" {
                    policy.outage_mode = match f.0.remove("outage_mode") {
                        None => OutageMode::FailOpen,
                        Some(t) => match t.v {
                            "fail_open" => OutageMode::FailOpen,
                            "fail_closed" => OutageMode::FailClosed,
                            _ => return Err(t.err("E003", "expected fail_open or fail_closed")),
                        },
                    }
                }
                if kind.v == "queue" {
                    policy.message_ttl = f.num("message_ttl", "us", 0)?;
                }
                if matches!(kind.v, "gateway" | "service") {
                    if f.0.contains_key("max_inflight") {
                        policy.max_inflight = f.count("max_inflight", 1, 1, u32::MAX)?;
                    }
                    if let Some(map) = f.2.take() {
                        if f.0.contains_key("circuit_breaker") {
                            return Err(name.err("E002", "duplicate breaker"));
                        }
                        let mut b = Fields(map, None, None, None, vec![], vec![]);
                        let cb = BreakerIr {
                            failure_threshold: b.num("failure_threshold", "pct", 5000)? as u32,
                            window: b.num("window", "us", 5000000)?,
                            min_requests: b.count("min_requests", 20, 1, u32::MAX)?,
                            open_duration: b.num("open_duration", "us", 10000000)?,
                            half_open_probes: b.count("half_open_probes", 3, 1, 65535)?,
                        };
                        if cb.window == 0 || cb.open_duration == 0 || cb.failure_threshold == 0 {
                            return Err(name.err("E003", "positive breaker parameters required"));
                        }
                        b.done()?;
                        policy.breaker = Some(cb);
                    }
                }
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
                            let mut a = Fields(fields, None, None, None, vec![], vec![]);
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
                            if a.0.contains_key("sync_period") {
                                let sync_period = a.num("sync_period", "us", 15000000)?;
                                if sync_period < 1000 {
                                    return Err(bad());
                                }
                                policy.hpa = Some(Hpa {
                                    sync_period,
                                    metric_delay: a.num("metric_delay", "us", 30_000_000)?,
                                    startup_time: a.num("startup_time", "us", 45_000_000)?,
                                    scale_down_stabilization: a.num(
                                        "scale_down_stabilization",
                                        "us",
                                        300_000_000,
                                    )?,
                                    max_scale_up_step: a.count("max_scale_up_step", 4, 1, 65535)?,
                                });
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
                            timeout_us: f.num(
                                "timeout",
                                "us",
                                if gpu { 60_000_000 } else { 1_000_000 },
                            )?,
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
                        if [
                            "replication",
                            "critical_writes",
                            "wal_replay_iops",
                            "failover_election_ms",
                            "reconnect_handshake_us",
                            "replication_delay",
                        ]
                        .iter()
                        .any(|k| f.0.contains_key(k))
                        {
                            let sync = match f.0.remove("replication").map(|t| t.v) {
                                Some("sync_quorum") => true,
                                None | Some("async") => false,
                                _ => return Err("unknown replication".into()),
                            };
                            policy.durability = Some(Durability {
                                sync,
                                critical: f.flag("critical_writes", false)?,
                                replay_iops: f.count("wal_replay_iops", 1000, 1, 1000000)?,
                                election_ms: f.count("failover_election_ms", 4000, 0, 3600000)?,
                                handshake_us: f.count(
                                    "reconnect_handshake_us",
                                    3500,
                                    0,
                                    60000000,
                                )?,
                                delay_us: f.num("replication_delay", "us", 0)?,
                            });
                        }
                        if policy.durability.as_ref().is_some_and(|d| d.sync)
                            && f.0
                                .get("replica_count")
                                .is_some_and(|t| t.quantity("count") == Ok(0))
                        {
                            return Err("sync_quorum requires a standby".into());
                        }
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
                    policy,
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
                if let Some(t) = f.0.remove("link_billing") {
                    let tier = |x: Token| -> R<String> {
                        match x.v {
                            "same_az" | "cross_az" | "cross_region" | "nat_gateway"
                            | "internet_egress" | "cdn_egress" => Ok(x.v.to_owned()),
                            _ => Err(x.err("E003", "unknown link billing tier")),
                        }
                    };
                    ir.nodes[from as usize].policy.billing.push(Billing {
                        link: id,
                        tier: tier(t)?,
                        alternative: f.0.remove("billing_alternative").map(tier).transpose()?,
                    });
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
                            && ir.nodes[node as usize].policy.gpu.is_none()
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
                if let Some(a) = ir.nodes[e.steps[0].node as usize].policy.agent.as_ref() {
                    if e.steps.len() != 1 {
                        return Err(name.err("E003", "route only to the workflow root"));
                    }
                    for node in a.gpu.into_iter().chain(a.tools.iter().map(|t| t.node)) {
                        let link = ir
                            .links
                            .iter()
                            .find(|l| l.from == e.steps[0].node && l.to == node)
                            .map(|l| l.id);
                        e.steps.push(StepIr {
                            node,
                            link,
                            ..Default::default()
                        });
                    }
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
                if let Some((target, fields)) = f.3.take() {
                    let j = lookup(&n.nodes, target)?;
                    if !e.steps.iter().any(|s| s.node == j) {
                        return Err("GPU call outside route".into());
                    }
                    if let Some(g) = &mut ir.nodes[j as usize].policy.llm_gateway {
                        let mut a = Fields(fields, None, None, None, vec![], vec![]);
                        let lane =
                            a.0.remove("lane")
                                .or_else(|| a.0.remove("priority"))
                                .map_or(
                                    if id.v.contains("batch") {
                                        "batch"
                                    } else {
                                        "interactive"
                                    },
                                    |t| t.v,
                                );
                        if !matches!(lane, "interactive" | "batch") {
                            return Err("invalid gateway lane".into());
                        }
                        g.calls.push(LaneCall {
                            endpoint: *i,
                            batch: lane == "batch",
                            prompt: a.count("prompt_tokens", 512, 1, 10000000)?,
                            output: a.count("output_tokens", 128, 1, 1000000)?,
                        });
                        a.done()?;
                    } else if matches!(ir.nodes[j as usize].kind, PostgresCluster { .. }) {
                        let mut a = Fields(fields, None, None, None, vec![], vec![]);
                        ir.nodes[j as usize]
                            .policy
                            .writes
                            .push(write_profile(&mut a, *i)?);
                        a.done()?;
                    } else {
                        let gpu = ir.nodes[j as usize]
                            .policy
                            .gpu
                            .as_mut()
                            .ok_or("expected GPU call")?;
                        let mut a = Fields(fields, None, None, None, vec![], vec![]);
                        let prompt = a.count("prompt_tokens", 512, 1, 10000000)?;
                        let output = a.count("output_tokens", 128, 1, 1000000)?;
                        gpu.calls.push(Tokens {
                            endpoint: *i,
                            prompt,
                            output,
                            prompt_max: a.count("prompt_tokens_max", prompt, prompt, 10000000)?,
                            output_max: a.count("output_tokens_max", output, output, 1000000)?,
                        });
                        a.done()?;
                    }
                }
                if f.0.contains_key("write_ratio") || f.0.contains_key("wal_bytes_per_write") {
                    let w = write_profile(&mut f, *i)?;
                    let mut found = false;
                    for step in &e.steps {
                        let node = &mut ir.nodes[step.node as usize];
                        if matches!(node.kind, PostgresCluster { .. }) {
                            found = true;
                            node.policy.writes.push(w.clone())
                        }
                    }
                    if !found {
                        return Err("write profile needs a DB route".into());
                    }
                }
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
                for (alias, k) in [
                    ("request_bytes", "payload_in"),
                    ("response_bytes", "payload_out"),
                ] {
                    if let Some(t) = f.0.remove(alias) {
                        if f.0.contains_key(k) {
                            return Err("duplicate payload".into());
                        }
                        let size = t.quantity("bytes").or_else(|_| t.quantity("count"))?;
                        if size > 1 << 50 {
                            return Err("payload too large".into());
                        }
                        if k == "payload_in" {
                            e.payload_in_bytes = size
                        } else {
                            e.payload_out_bytes = size
                        }
                    }
                }
                e.payload_in_bytes = f.num("payload_in", "bytes", e.payload_in_bytes)?;
                e.payload_out_bytes = f.num("payload_out", "bytes", e.payload_out_bytes)?;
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
fn reclaim(p: &mut Parser, n: &Names, ir: &SysSimIr, s: &mut ScenarioIr, at: Option<u64>) -> R<()> {
    let target = lookup(&n.nodes, p.take()?)?;
    if ir.nodes[target as usize].policy.spot_pool.is_none() {
        return Err("spot_reclaim_wave needs a spot pool".into());
    }
    let mut f = p.fields()?;
    let when = match at {
        Some(t) => t,
        None => f.count("at_ms", 0, 0, 86400000)? as u64 * 1000,
    };
    let fraction = f.number("reclaim_fraction", 1., 1.)?;
    f.done()?;
    s.chaos_events.push(ChaosEventIr {
        fault: Fault::SpotReclaim,
        at: when,
        target,
        value: (fraction * 1000000.).round() as u64,
        ..Default::default()
    });
    Ok(())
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
                "spot_reclaim_wave" => reclaim(&mut p, n, ir, &mut s, None)?,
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
                "at" => {
                    let at = p.take()?.quantity("us")?;
                    if p.eat("spot_reclaim_wave") {
                        reclaim(&mut p, n, ir, &mut s, Some(at))?;
                        continue;
                    }
                    if p.eat("kill") {
                        times.push(k);
                        p.need("primary")?;
                        let target = lookup(&n.nodes, p.take()?)?;
                        let db = &mut ir.nodes[target as usize];
                        if !matches!(
                            db.kind,
                            PostgresCluster {
                                replica_count: 1..,
                                ..
                            }
                        ) {
                            return Err("primary failover requires standby".into());
                        }
                        let d = db.policy.durability.get_or_insert(Durability {
                            replay_iops: 1000,
                            election_ms: 4000,
                            handshake_us: 3500,
                            ..Default::default()
                        });
                        s.chaos_events.push(ChaosEventIr {
                            at,
                            target,
                            end: at + d.election_ms as u64 * 1000,
                            fault: Fault::Primary,
                            ..Default::default()
                        });
                        continue;
                    }
                    times.push(k);
                    p.need("noisy_neighbor")?;
                    p.need("tenant")?;
                    let tenant = p.take()?.quantity("count")?;
                    let pool = ir
                        .nodes
                        .iter()
                        .find(|n| n.policy.cells.is_some())
                        .ok_or("cell_pool required")?;
                    if tenant >= pool.policy.cells.as_ref().unwrap().tenants as u64 {
                        return Err("unknown tenant".into());
                    }
                    p.need("multiplier")?;
                    let value = p
                        .take()?
                        .v
                        .strip_suffix('x')
                        .and_then(|x| x.parse::<u64>().ok())
                        .filter(|v| (2..=1000).contains(v))
                        .ok_or("invalid multiplier")?;
                    p.need("duration")?;
                    let end = at
                        .checked_add(p.take()?.quantity("us")?)
                        .ok_or("duration overflow")?;
                    s.chaos_events.push(ChaosEventIr {
                        at,
                        end,
                        target: pool.id,
                        fault: Fault::Noisy,
                        count: Some(tenant as u32),
                        value,
                    });
                }
                "chaos" => {
                    p.need("at")?;
                    let t = p.take()?;
                    times.push(t);
                    let at = t.quantity("us")?;
                    let f = p.take()?;
                    if f.v == "spot_reclaim_wave" {
                        reclaim(&mut p, n, ir, &mut s, Some(at))?;
                        continue;
                    }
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
                        "rpo_lost_writes" => (Metric::Rpo, "count"),
                        "failover_blackout_ms" => (Metric::Blackout, "count"),
                        "max_replication_lag" => (Metric::WalLag, "us"),
                        "ttft_p99" => (Metric::Ttft, "us"),
                        "tpot_p99" => (Metric::Tpot, "us"),
                        "max_queue_depth" => (Metric::QueueDepth, "count"),
                        "max_consumer_lag" => (Metric::ConsumerLag, "us"),
                        "dlq_count" => (Metric::DlqCount, "count"),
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
    let decl = if field == "link_billing" {
        "link"
    } else {
        "node"
    };
    let i = tokens
        .windows(2)
        .position(|w| w[0].v == decl && w[1].v == name)?;
    let brace = i + tokens[i..].iter().position(|t| t.v == "{")?;
    let mut out = src.to_owned();
    let mut j = brace + 1;
    while tokens.get(j)?.v != "}" {
        if matches!(tokens[j].v, "autoscale" | "circuit_breaker" | "cell_pool")
            && tokens.get(j + 1)?.v == "{"
        {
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

pub fn documents(src: &str) -> R<(&str, Option<&str>, &str)> {
    let tokens = Parser::new(("blueprint", src))?.tokens;
    let at = |key| tokens.iter().find(|t| t.v == key).map(|t| t.pos);
    let op = at("scenario").ok_or("missing scenario")?;
    let profile = at("profile").filter(|p| *p < op);
    Ok((
        &src[..profile.unwrap_or(op)],
        profile.map(|p| &src[p..op]),
        &src[op..],
    ))
}
pub fn blueprint(src: &str) -> R<SysSimIr> {
    let (i, p, o) = documents(src)?;
    compile(
        ("infra", i),
        p.map(|x| ("profile", x)),
        Some(("scenario", o)),
    )
}
