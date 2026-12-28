mod forecast;
pub use forecast::{forecast, Forecast};
fn zero(v: &u64) -> bool {
    *v == 0
}
mod agent;
pub use agent::Economics;
mod gateway;
mod spot;
pub use gateway::GatewayMetrics;
pub use spot::SpotMetrics;
const GATEWAY_RETRY: u8 = 18;
mod scale;
const PRIMARY: u8 = 17;
#[derive(Default)]
struct Standby {
    blackout_until: u64,
    fresh: u32,
    unapplied: VecDeque<(u64, u64)>,
    replay: u64,
    epoch: u64,
}
impl Standby {
    fn drain(&mut self, t: u64) {
        while self.unapplied.front().is_some_and(|v| v.0 <= t) {
            self.unapplied.pop_front();
        }
    }
    fn apply(&mut self, t: u64, writes: u64, d: &Durability) -> u64 {
        let at = self
            .replay
            .max(t.saturating_add(d.delay_us))
            .saturating_add(transfer(writes, d.replay_iops as u64));
        self.replay = at;
        at
    }
}
#[derive(Debug, Clone, serde::Deserialize)]
pub struct Arrival {
    pub timestamp_us: u64,
    pub endpoint: String,
    pub prompt_tokens: Option<u32>,
    pub output_tokens: Option<u32>,
    pub tenant_id: Option<u32>,
    pub response_bytes: Option<u64>,
}
pub fn replay(ir: &SysSimIr, arrivals: &[Arrival]) -> Result<Report, String> {
    replay_observed(ir, arrivals, 42, |_| {})
}
pub fn replay_observed(
    ir: &SysSimIr,
    arrivals: &[Arrival],
    seed: u64,
    observe: impl FnMut(Observation),
) -> Result<Report, String> {
    if arrivals.is_empty() || arrivals.len() > 1_000_000 {
        return Err("expected 1..1000000 arrivals".into());
    }
    let start = arrivals[0].timestamp_us;
    let span = arrivals.last().unwrap().timestamp_us.saturating_sub(start);
    if span > 86_400 * SEC
        || arrivals
            .windows(2)
            .any(|x| x[0].timestamp_us > x[1].timestamp_us)
    {
        return Err("invalid trace interval or order".into());
    }
    let mut s = ScenarioIr {
        duration_us: (span + 1).max(SEC),
        seed,
        ..Default::default()
    };
    for e in &ir.endpoints {
        s.workloads.push(WorkloadIr {
            target: e.id,
            ..Default::default()
        })
    }
    for a in arrivals {
        if matches!(a.prompt_tokens, Some(0 | 10_000_001..))
            || matches!(a.output_tokens, Some(0 | 1_000_001..))
            || a.response_bytes.is_some_and(|b| b > 1 << 50)
            || !ir.endpoints.iter().any(|e| e.path == a.endpoint)
        {
            return Err("invalid trace fields or endpoint".into());
        }
    }
    simulate::<true>(
        ir,
        &s,
        s.seed,
        DEFAULT_MAX_INFLIGHT,
        DbExecution::Parallel,
        observe,
        arrivals,
    )
}
pub mod storm;
use hdrhistogram::Histogram;
use rand_core::{RngCore, SeedableRng};
use rand_pcg::Pcg64;
pub use scale::Metrics;
use scale::*;
use serde::Serialize;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, VecDeque},
};
use syssim_ir::{NodeKindIr::*, *};
const SEC: u64 = 1_000_000;
pub const DEFAULT_MAX_INFLIGHT: usize = 1_048_576;
const ASYNC: u8 = 5;
const EXPIRE: u8 = 6;
const WAKE: u8 = 7;
const RESIZE: u8 = 8;
const TICK: u8 = 9;
const BUFFER: u64 = 8 << 20;
const CONNECTION: u64 = 64 << 10;
macro_rules! add {
    ($x:expr,$v:expr) => {{
        $x = $x.checked_add($v).unwrap_or_else(|| $x.saturating_add($v));
    }};
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Debug)]
#[repr(C, align(32))]
pub struct Event {
    pub at: SimTimeUs,
    pub seq: u64,
    id: u32,
    action: u8,
}
const _: () = assert!(std::mem::size_of::<Event>() == 32);
const ARRIVE: u8 = 0;
const VISIT: u8 = 1;
const SEND: u8 = 2;
const FAIL: u8 = 3;
const RETRY: u8 = 4;
// Arrivals, visits and completions often form ordered streams. Merge their
// heads with the heap of out-of-order events, using the same (time, seq)
// order as a single heap. No assumptions about the workload or delays.
struct Calendar {
    streams: [VecDeque<Event>; 3],
    heap: BinaryHeap<Reverse<Event>>,
    count: usize,
}
impl Calendar {
    fn new(cap: usize) -> Self {
        Self {
            streams: std::array::from_fn(|_| VecDeque::with_capacity(cap)),
            heap: BinaryHeap::with_capacity(cap),
            count: 0,
        }
    }
    #[inline]
    fn push(&mut self, event: Event) {
        self.count += 1;
        if let Some(q) = self.streams.get_mut(event.action as usize) {
            if q.back().is_none_or(|last| last.at <= event.at) {
                q.push_back(event);
                return;
            }
        }
        self.heap.push(Reverse(event))
    }
    #[inline]
    fn pop(&mut self) -> Option<Event> {
        if self.count == 0 {
            return None;
        }
        self.count -= 1;
        let mut min = self
            .heap
            .peek()
            .map_or((u64::MAX, u64::MAX), |e| (e.0.at, e.0.seq));
        let mut best = 3;
        for (k, q) in self.streams.iter().enumerate() {
            if let Some(e) = q.front() {
                if (e.at, e.seq) < min {
                    best = k;
                    min = (e.at, e.seq)
                }
            }
        }
        if best == 3 {
            self.heap.pop().map(|e| e.0)
        } else {
            self.streams[best].pop_front()
        }
    }
}
#[derive(Default, Serialize, Debug)]
pub struct Bucket {
    pub consumer_lag: Vec<u64>,
    pub host_cpu_us: Vec<u64>,
    pub active_replicas: Vec<u32>,
    pub failover_requests: u64,
    #[serde(skip)]
    pub cumulative_oom: Vec<u64>,
    pub host_swap_bytes: Vec<u64>,
    pub node_load_pct: Vec<u64>,
    pub sec: u64,
    pub rps: u64,
    pub p99_us: u64,
    pub error_rate_bps: u64,
    pub host_ram_bytes: Vec<u64>,
    pub db_pool_pct: u64,
    pub repl_lag_us: u64,
}
#[derive(Default, Serialize, Debug)]
pub struct Memory {
    pub peak_ram_bytes: u64,
    pub anon_pages_bytes: u64,
    pub page_cache_bytes: u64,
    pub leaked_bytes: u64,
    pub swap_used_bytes: u64,
    pub oom_kill_count: u64,
}
#[derive(Default, Serialize, Debug)]
pub struct Report {
    #[serde(flatten)]
    pub scale: Option<Metrics>,
    #[serde(flatten)]
    pub agent: Option<Economics>,
    #[serde(flatten)]
    pub gateway: Option<GatewayMetrics>,
    #[serde(flatten)]
    pub spot: Option<SpotMetrics>,
    pub cost: syssim_cost::Cost,
    pub timeseries: Vec<Bucket>,
    pub async_accepted: u64,
    pub async_dropped: u64,
    #[serde(skip_serializing_if = "zero")]
    pub admission_rejects: u64,
    pub pool_waits: u64,
    #[serde(skip_serializing_if = "zero")]
    pub cache_offline_overhead_us: u64,
    pub db_busy_us: u64,
    pub db_zombie_slot_us: u64,
    pub db_zombie_pct: f64,
    pub pool_wakes: u64,
    pub victims: Vec<u64>,
    pub seed: u64,
    pub requests: u64,
    pub errors: u64,
    pub error_rate_bps: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub p999_us: u64,
    pub retries: u64,
    #[serde(skip_serializing_if = "zero")]
    pub retries_suppressed_by_budget: u64,
    #[serde(skip_serializing_if = "zero")]
    pub circuit_open_rejects: u64,
    #[serde(skip_serializing_if = "zero")]
    pub max_queue_depth: u64,
    #[serde(skip_serializing_if = "zero")]
    pub max_consumer_lag_us: u64,
    #[serde(skip_serializing_if = "zero")]
    pub dlq_count: u64,
    #[serde(skip_serializing_if = "zero")]
    pub cache_offline_errors: u64,
    pub shed: u64,
    pub http_429: u64,
    pub http_503: u64,
    pub drops: u64,
    pub pool_timeouts: u64,
    pub db_reads: u64,
    pub db_writes: u64,
    pub hits: u64,
    pub oom_kills: u64,
    pub max_repl_lag_us: u64,
    pub hosts: Vec<Memory>,
    pub bottleneck: String,
    pub assertions: Vec<(String, u64, bool)>,
    pub pass: bool,
}
#[derive(Default)]
struct Circuit {
    outcomes: VecDeque<(u64, bool)>,
    errors: u64,
    generation: u64,
    retry_at: Option<u64>,
    sent: u32,
    passed: u32,
    active: u32,
}
impl Circuit {
    fn admit(&mut self, t: u64, b: &BreakerIr) -> bool {
        if let Some(at) = self.retry_at {
            if t < at || self.sent >= b.half_open_probes {
                return false;
            }
            self.sent += 1;
        }
        true
    }
    fn finish(&mut self, b: &BreakerIr, generation: u64, t: u64, failed: bool) {
        if generation != self.generation {
            return;
        }
        if self.retry_at.is_some() {
            if !failed {
                self.passed += 1;
                if self.passed < b.half_open_probes {
                    return;
                }
            }
        } else {
            while self.outcomes.front().is_some_and(|x| t - x.0 >= b.window) {
                self.errors -= self.outcomes.pop_front().unwrap().1 as u64;
            }
            self.outcomes.push_back((t, failed));
            self.errors += failed as u64;
            let count = self.outcomes.len() as u64;
            if count < b.min_requests as u64
                || self.errors * 10000 < count * b.failure_threshold as u64
            {
                return;
            }
        }
        self.retry_at =
            (self.retry_at.is_none() || failed).then(|| t.saturating_add(b.open_duration));
        self.generation += 1;
        self.sent = 0;
        self.passed = 0;
        self.errors = 0;
        self.outcomes.clear();
    }
}
#[derive(Default)]
struct Node {
    budget: storm::Budget,
    replicas: u32,
    hot: u64,
    cold: u64,
    warming: u32,
    waiters: VecDeque<ReqId>,
    base: u64,
    oom: u64,
    busy: BinaryHeap<Reverse<u64>>,
    lanes: Vec<u64>,
    wal: u64,
    lag: u64,
    cost: u128,
    rss: u64,
    leak: u64,
    generation: u64,
    down: u64,
    in_flight: u32,
    workers: u32,
    discarded: u32,
    keys: u64,
    second: u64,
    count: u64,
    history: u64,
    samples: u32,
    open_until: u64,
    probe: bool,
    epoch: u64,
    alpha: u64,
    beta: u64,
}
#[derive(Default, Clone, Copy)]
struct Request {
    mirror: bool,
    start: u64,
    deadline: u64,
    wait_deadline: u64,
    db_acquired_at: u64,
    ep: u32,
    pos: usize,
    leases: [(u32, u64); 8],
    held: usize,
    retries: u32,
    hit: bool,
    cache: [Option<NodeId>; 9],
    waiting: Option<u64>,
    db: Option<(usize, u64)>,
    gateway: Option<usize>,
    epoch: u64,
}
impl Request {
    fn expiry(&self) -> u64 {
        if self.wait_deadline == 0 {
            self.deadline
        } else {
            self.wait_deadline
        }
    }
}
fn fraction(n: u64, x: u64, d: u64) -> u64 {
    if x == d && d != 0 {
        return n;
    }
    if let Some(product) = n.checked_mul(x) {
        return product / d;
    }
    ((n as u128 * x as u128) / d as u128).min(u64::MAX as u128) as u64
}
fn transfer(bytes: u64, rate: u64) -> u64 {
    if let Some(product) = bytes.checked_mul(SEC) {
        return product.div_ceil(rate);
    }
    (bytes as u128 * SEC as u128)
        .div_ceil(rate as u128)
        .min(u64::MAX as u128) as u64
}
// Box-Muller with portable elementary functions. Neutral profiles consume no draws.
#[inline]
fn service_time(rng: &mut Pcg64, median: u64, sigma: f32) -> u64 {
    if sigma == 0.0 {
        return median;
    }
    let mut uniform = || ((rng.next_u64() >> 12) as f64 + 0.5) / 4503599627370496.;
    let z = libm::sqrt(-2. * libm::log(uniform())) * libm::cos(std::f64::consts::TAU * uniform());
    libm::round(median as f64 * libm::exp(z * sigma as f64)) as u64
}
fn scaled(node: &Node, n: u64, t: u64) -> u64 {
    if node.alpha == 0 && node.beta == 0 {
        return t;
    }
    let k = n.saturating_sub(1);
    t.saturating_add(fraction(
        t,
        k.saturating_mul(node.alpha.saturating_add(node.beta.saturating_mul(n))),
        1_000_000_000,
    ))
}
fn chance(r: &mut Pcg64, bps: u32) -> bool {
    r.next_u32() % 10000 < bps
}
// Integer approximation of -ln(U) using a binary exponent and atanh series.
fn exponential(r: &mut Pcg64) -> u64 {
    let u = r.next_u64() | 1;
    let k = u.leading_zeros();
    let m = (u << k) >> 33;
    let z = ((1u64 << 31) - m) * SEC / ((1u64 << 31) + m);
    let mut p = z;
    let mut sum = 0u64;
    for i in (1..14).step_by(2) {
        sum += p / i;
        p = p * z / SEC * z / SEC
    }
    k as u64 * 693147 + 2 * sum
}
fn next(w: &WorkloadIr, t: u64, end: u64, carry: &mut u64, rng: &mut Pcg64) -> u64 {
    let d = end - w.start_us;
    let x = t - w.start_us;
    let mut boundary = end;
    let rate = match w.pattern {
        Pattern::Ramp => ((d - x) as u128 * w.rps as u128 + x as u128 * w.peak as u128)
            .checked_div(d as u128)
            .unwrap_or(1) as u64,
        Pattern::Spike if w.hold_us > 0 => {
            ({
                let a = w.start_us + (d - w.hold_us) / 2;
                let b = a + w.hold_us;
                if t < a {
                    boundary = a;
                    w.rps
                } else if t < b {
                    boundary = b;
                    w.peak
                } else {
                    w.rps
                }
            }) as u64
        }
        _ => w.rps as u64,
    }
    .max(1);
    let num = if w.pattern == Pattern::Poisson {
        exponential(rng)
    } else {
        SEC + *carry
    };
    let a = t.saturating_add((num / rate).max(1));
    *carry = if a >= boundary { 0 } else { num % rate };
    a.min(boundary)
}
fn live(s: &ScenarioIr, t: u64, key: u32, total: u32) -> u32 {
    let killed = s
        .chaos_events
        .iter()
        .filter(|c| c.fault == Fault::Kill && c.target == key && c.at <= t && t < c.end)
        .map(|c| c.count.unwrap_or(total))
        .max()
        .unwrap_or(0);
    total.saturating_sub(killed)
}
fn size(n: &mut Node, m: &mut Memory, bytes: u64) {
    m.anon_pages_bytes = m.anon_pages_bytes.saturating_sub(n.rss);
    n.rss = bytes;
    add!(m.anon_pages_bytes, bytes)
}
fn resize(ir: &SysSimIr, s: &ScenarioIr, i: usize, t: u64, nodes: &mut [Node], out: &mut Report) {
    let spec = &ir.nodes[i];
    let h = spec.host_id as usize;
    let n = &mut nodes[i];
    if n.down > t {
        return;
    }
    if matches!(spec.kind, Redis { .. }) {
        n.down = 0;
        return;
    }
    let base = match spec.kind {
        Service { base_mem_bytes, .. } => {
            base_mem_bytes.saturating_mul(live(s, t, spec.id, n.replicas) as u64)
        }
        PostgresCluster {
            primary_count,
            replica_count,
            ..
        } => BUFFER.saturating_mul(live(s, t, spec.id, primary_count + replica_count) as u64),
        _ => return,
    };
    let bytes = n.rss.saturating_sub(n.base).saturating_add(base);
    n.base = base;
    n.down = 0;
    size(n, &mut out.hosts[h], bytes);
    memory(ir, h, &mut out.hosts[h], nodes, t);
}
fn finish_bucket(
    out: &mut Report,
    hist: &mut Histogram<u64>,
    bucket: &mut Bucket,
    errors: &mut u64,
    ir: &SysSimIr,
    nodes: &[Node],
) {
    bucket.cumulative_oom = nodes.iter().map(|n| n.oom).collect();
    bucket.active_replicas = nodes.iter().map(|n| n.replicas).collect();
    bucket.p99_us = hist.value_at_quantile(0.99);
    bucket.error_rate_bps = fraction(*errors, 10000, hist.len().max(1));
    let next = Bucket {
        sec: bucket.sec + 1,
        host_ram_bytes: out.hosts.iter().map(resident).collect(),
        host_swap_bytes: out.hosts.iter().map(|h| h.swap_used_bytes).collect(),
        consumer_lag: vec![0; nodes.len()],
        host_cpu_us: vec![0; ir.hosts.len()],
        node_load_pct: vec![0; nodes.len()],
        db_pool_pct: nodes
            .iter()
            .zip(&ir.nodes)
            .filter_map(|(n, s)| {
                if let PostgresCluster { pool_max, .. } = s.kind {
                    Some(fraction(n.workers as u64, 100, pool_max as u64))
                } else {
                    None
                }
            })
            .max()
            .unwrap_or(0),
        repl_lag_us: nodes
            .iter()
            .map(|n| n.wal.saturating_sub((bucket.sec + 1) * SEC))
            .max()
            .unwrap_or(0),
        ..Default::default()
    };
    out.timeseries.push(std::mem::replace(bucket, next));
    *errors = 0;
    hist.reset();
}
fn resident(m: &Memory) -> u64 {
    m.anon_pages_bytes
        .saturating_add(m.leaked_bytes)
        .saturating_add(m.page_cache_bytes)
        .saturating_sub(m.swap_used_bytes)
}
fn effect(s: &ScenarioIr, t: u64, f: Fault, id: u32) -> Option<u64> {
    s.chaos_events
        .iter()
        .filter(|c| c.target == id && c.fault == f && c.at <= t && t < c.end)
        .map(|c| c.value)
        .max()
}
fn memory(ir: &SysSimIr, h: usize, m: &mut Memory, nodes: &mut [Node], t: u64) -> u64 {
    let host = &ir.hosts[h];
    let used = m.anon_pages_bytes.saturating_add(m.leaked_bytes);
    m.page_cache_bytes = fraction(host.ram_bytes, host.page_cache_bps as u64, 10000)
        .min(host.ram_bytes.saturating_sub(used));
    let total = used.saturating_add(m.page_cache_bytes);
    let pressure = total.saturating_sub(fraction(host.ram_bytes, 85, 100));
    let pages = pressure.div_ceil(4096);
    let spilled = pages
        .saturating_mul(host.swappiness as u64)
        .div_ceil(100)
        .max(used.saturating_sub(host.ram_bytes).div_ceil(4096));
    m.swap_used_bytes = spilled.saturating_mul(4096).min(host.swap_bytes);
    m.peak_ram_bytes = m.peak_ram_bytes.max(resident(m).min(host.ram_bytes));
    if used >= host.ram_bytes.saturating_add(host.swap_bytes) && host.oom_killer {
        let victim = ir
            .nodes
            .iter()
            .enumerate()
            .filter_map(|(i, spec)| {
                let adj = match spec.kind {
                    Service { oom_score_adj, .. } => oom_score_adj,
                    Redis { .. } | PostgresCluster { .. } => 0,
                    _ => return None,
                };
                let rss = nodes[i].rss.saturating_add(nodes[i].leak);
                (spec.host_id as usize == h && nodes[i].down <= t && rss > 0).then(|| {
                    (
                        adj as i128 + fraction(rss, 1000, host.ram_bytes.max(1)) as i128,
                        i,
                    )
                })
            })
            .max();
        if let Some((_, i)) = victim {
            let v = &mut nodes[i];
            add!(m.oom_kill_count, 1);
            add!(v.oom, 1);
            size(v, m, 0);
            m.leaked_bytes = m.leaked_bytes.saturating_sub(v.leak);
            v.leak = 0;
            v.base = 0;
            v.in_flight = 0;
            v.workers = 0;
            v.discarded = 0;
            v.keys = 0;
            v.wal = 0;
            v.lanes.fill(0);
            v.busy.clear();
            add!(v.generation, 1);
            v.down = t.saturating_add(SEC);
            m.swap_used_bytes = m
                .swap_used_bytes
                .min(m.anon_pages_bytes.saturating_add(m.leaked_bytes));
            return 0;
        }
    }
    if m.swap_used_bytes == 0 {
        return 0;
    }
    // A 128 MiB working set suffers rising random read/write faults as hot pages spill.
    let ratio = fraction(m.swap_used_bytes, 10000, host.ram_bytes.max(4096)).min(10000);
    let faults = 1 + fraction(65536, ratio * ratio, 100_000_000);
    transfer(faults.min(spilled.max(1)), host.disk_iops.max(1) as u64)
}
fn release(
    ir: &SysSimIr,
    r: &mut Request,
    ns: &mut [Node],
    out: &mut Report,
    failed: bool,
    t: u64,
) {
    while r.held > 0 {
        r.held = r.held.saturating_sub(1);
        let (key, gen) = r.leases[r.held];
        let i = key as usize;
        let n = &mut ns[i];
        if gen != n.generation {
            continue;
        }
        let h = ir.nodes[i].host_id as usize;
        let m = &mut out.hosts[h];
        let e = &ir.endpoints[r.ep as usize];
        if let Service {
            max_in_flight: 1.., ..
        } = ir.nodes[i].kind
        {
            n.in_flight -= 1;
        } else {
            n.workers = n.workers.saturating_sub(1);
        }
        n.rss = n.rss.saturating_sub(e.ram_alloc_bytes);
        m.anon_pages_bytes = m.anon_pages_bytes.saturating_sub(e.ram_alloc_bytes);
        if failed {
            add!(n.leak, e.ram_leak_on_err_bytes);
            add!(m.leaked_bytes, e.ram_leak_on_err_bytes);
        }
        memory(ir, h, m, ns, t);
    }
}
pub fn run(ir: &SysSimIr, s: &ScenarioIr, seed: u64) -> Result<Report, String> {
    run_with_limit(ir, s, seed, DEFAULT_MAX_INFLIGHT)
}
pub fn run_with_limit(
    ir: &SysSimIr,
    s: &ScenarioIr,
    seed: u64,
    limit: usize,
) -> Result<Report, String> {
    run_observed(ir, s, seed, limit, |_| {})
}

/// Event stream for offline deadline attribution. Slot IDs are reused, so join
/// by (slot, start_us, attempt, node) and consume events in order.
#[derive(Serialize, Debug)]
pub struct Observation {
    pub event: &'static str,
    pub slot: u32,
    pub start_us: u64,
    pub attempt: u32,
    pub node: u32,
    pub at_us: u64,
    pub deadline_us: u64,
    pub required_us: Option<u64>,
}

/// Archived locks predating v1.6.1 used one SQL lane per database instance.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DbExecution {
    Parallel,
    ArchivedSerial,
}

pub fn run_observed(
    ir: &SysSimIr,
    s: &ScenarioIr,
    seed: u64,
    limit: usize,
    observe: impl FnMut(Observation),
) -> Result<Report, String> {
    run_with_db_execution(ir, s, seed, limit, DbExecution::Parallel, observe)
}

pub fn run_with_db_execution(
    ir: &SysSimIr,
    s: &ScenarioIr,
    seed: u64,
    limit: usize,
    execution: DbExecution,
    observe: impl FnMut(Observation),
) -> Result<Report, String> {
    if ir.nodes.iter().any(|n| n.policy.agent.is_some()) {
        let mut out = simulate::<true>(ir, s, seed, limit, execution, observe, &[])?;
        if !s.chaos_events.is_empty() {
            let mut healthy = s.clone();
            healthy.chaos_events.clear();
            let base = simulate::<true>(ir, &healthy, seed, limit, execution, |_| {}, &[])?;
            if let (Some(a), Some(b)) = (&mut out.agent, base.agent) {
                a.runaway_cost_multiplier = (b.agent_avg_usd_per_task > 0.)
                    .then(|| a.agent_avg_usd_per_task / b.agent_avg_usd_per_task);
            }
        }
        return Ok(out);
    }
    let extended = ir.nodes.iter().any(|n| {
        n.policy.llm_gateway.is_some()
            || n.policy.spot_pool.is_some()
            || n.policy.gpu.is_some()
            || n.policy.hpa.is_some()
            || n.policy.cells.is_some()
            || n.policy.durability.is_some()
            || !n.policy.writes.is_empty()
            || !n.policy.billing.is_empty()
    });
    // Dispatch once so ordinary streams pay no per-event token or routing cost.
    if extended {
        simulate::<true>(ir, s, seed, limit, execution, observe, &[])
    } else {
        simulate::<false>(ir, s, seed, limit, execution, observe, &[])
    }
}

fn simulate<const EXTENDED: bool>(
    ir: &SysSimIr,
    s: &ScenarioIr,
    seed: u64,
    limit: usize,
    execution: DbExecution,
    mut observe: impl FnMut(Observation),
    trace: &[Arrival],
) -> Result<Report, String> {
    macro_rules! emit {
        ($r:expr,$id:expr,$time:expr,$node:expr,$event:expr,$work:expr) => {
            observe(Observation {
                event: $event,
                slot: $id,
                start_us: $r.start,
                attempt: $r.retries,
                node: $node,
                at_us: $time,
                deadline_us: $r.deadline,
                required_us: $work,
            })
        };
    }
    if limit == 0 || limit > u32::MAX as usize {
        return Err("max-inflight must be 1..=4294967295".into());
    }
    let lanes = ir
        .hosts
        .iter()
        .map(|h| h.cpu_cores as u64)
        .chain(ir.nodes.iter().map(|n| match n.kind {
            Queue { partitions, .. } => partitions as u64,
            PostgresCluster {
                primary_count,
                replica_count,
                ..
            } => primary_count as u64 + replica_count as u64,
            _ => 0,
        }))
        .sum::<u64>();
    let requests = s
        .workloads
        .iter()
        .map(|w| {
            let end = if w.end_us == 0 {
                s.duration_us
            } else {
                w.end_us
            };
            (end.saturating_sub(w.start_us) as u128 * w.rps.max(w.peak) as u128)
                .div_ceil(SEC as u128)
        })
        .sum::<u128>();
    if lanes > 1_000_000 || requests > 100_000_000 {
        return Err("E013 scenario work budget exceeded".into());
    }
    let limit = limit.min(DEFAULT_MAX_INFLIGHT);
    let buckets = s.duration_us.div_ceil(SEC);
    let width = ir.hosts.len() + ir.nodes.len() + 1;
    if buckets > 1_000_000 || buckets.saturating_mul(width as u64) > 4_000_000 {
        return Err("E013 telemetry budget exceeded".into());
    }
    let mut pools = spot::Plan::default();
    let mut gateways = gateway::Gateways::default();
    let has_spot = EXTENDED && ir.nodes.iter().any(|n| n.policy.spot_pool.is_some());
    let has_gw = EXTENDED && ir.nodes.iter().any(|n| n.policy.llm_gateway.is_some());
    let adjusted;
    let s = if has_spot {
        adjusted = pools.prepare(ir, s);
        &adjusted
    } else {
        s
    };
    let mut expanded;
    let s = if s
        .chaos_events
        .iter()
        .any(|c| matches!(c.fault, Fault::KillHost | Fault::KillRegion))
    {
        expanded = s.clone();
        expanded.chaos_events.clear();
        for c in &s.chaos_events {
            if matches!(c.fault, Fault::KillHost | Fault::KillRegion) {
                let host = ir
                    .hosts
                    .get(c.target as usize)
                    .ok_or("unknown outage host")?;
                for n in &ir.nodes {
                    if n.host_id == host.id
                        || (c.fault == Fault::KillRegion
                            && ir.hosts[n.host_id as usize].region == host.region)
                    {
                        expanded.chaos_events.push(ChaosEventIr {
                            target: n.id,
                            fault: Fault::Kill,
                            ..c.clone()
                        })
                    }
                }
            } else {
                expanded.chaos_events.push(c.clone())
            }
            if expanded.chaos_events.len() > 100000 {
                return Err("E013 too many expanded faults".into());
            }
        }
        &expanded
    } else {
        s
    };
    let autos: Vec<_> = ir
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(id, n)| match &n.kind {
            Service {
                autoscale: Some(config),
                ..
            } => Some((id, config)),
            _ => None,
        })
        .collect();
    let mut dbs: Vec<Standby> = ir.nodes.iter().map(|_| Standby::default()).collect();
    let mut traffic = vec![0u128; ir.links.len()];
    let explicit = ir.nodes.iter().any(|n| !n.policy.billing.is_empty());
    let mut per_slot = Vec::<usize>::new();
    let mut pending = std::collections::BTreeMap::<u32, (u64, u64, bool)>::new();
    let mut cursor = 0;
    let mut batches: Vec<Batch> = ir.nodes.iter().map(|_| Batch::default()).collect();
    let mut controllers: Vec<Controller> = ir.nodes.iter().map(|_| Controller::default()).collect();
    let mut token_stats = TokensStats::default();
    let mut done = Vec::new();
    let mut metrics = Metrics::default();
    let mut router = if EXTENDED {
        ir.nodes
            .iter()
            .find_map(|n| n.policy.cells.as_ref().map(|c| Router::new(n.id, c, seed)))
    } else {
        None
    };
    let mut usage = vec![(0u64, 0u64); ir.nodes.len()];
    let alternatives = ir
        .endpoints
        .iter()
        .any(|e| e.steps.iter().any(|st| st.call == Call::Failover));
    let initial = limit.min(1024);
    let mut egress = vec![0u64; ir.hosts.len()];
    let mut rng = Pcg64::seed_from_u64(seed);
    let mut ledger = agent::Ledger::default();
    let mut tasks = std::collections::BTreeMap::<u32, agent::Task>::new();
    let mut out = Report {
        seed,
        hosts: ir.hosts.iter().map(|_| Memory::default()).collect(),
        ..Default::default()
    };
    let mut nodes: Vec<Node> = ir
        .nodes
        .iter()
        .map(|n| {
            let mut v = Node {
                replicas: match n.kind {
                    Service { replicas, .. } => replicas,
                    _ => 0,
                },
                alpha: (n.usl_alpha * 1e9) as u64,
                beta: (n.usl_beta * 1e9) as u64,
                ..Default::default()
            };
            match n.kind {
                PostgresCluster {
                    primary_count,
                    replica_count,
                    ..
                } => {
                    v.lanes = vec![0; (primary_count + replica_count) as usize];
                    v.waiters = VecDeque::with_capacity(initial)
                }
                Redis { max_clients, .. } => v.busy.reserve(max_clients.min(1024) as usize),
                Queue {
                    max_depth,
                    partitions,
                    ..
                } => {
                    v.busy.reserve(max_depth.min(1024) as usize);
                    v.lanes = vec![0; partitions as usize]
                }
                _ => (),
            }
            v
        })
        .collect();
    let mut buffers: Vec<_> = ir
        .links
        .iter()
        .map(|l| VecDeque::<u64>::with_capacity(l.buffer_pkts.min(1024) as usize))
        .collect();
    let mut cpu: Vec<_> = ir
        .hosts
        .iter()
        .map(|h| vec![0u64; h.cpu_cores as usize])
        .collect();
    // One SQL execution budget per storage host, shared by primaries and replicas.
    // Connection admission is independent. Only reserved slots occupy heap entries.
    let mut sql: Vec<BinaryHeap<Reverse<u64>>> =
        ir.hosts.iter().map(|_| BinaryHeap::new()).collect();
    let mut queue = Calendar::new(initial + s.workloads.len());
    let mut seq = 0u64;
    macro_rules! schedule {
        ($time:expr,$id:expr,$action:expr) => {{
            seq = seq.checked_add(1).ok_or("event sequence overflow")?;
            if queue.count > 2_000_000 {
                return Err("E013 pending event budget exceeded".into());
            }
            queue.push(Event {
                at: $time,
                id: $id,
                seq,
                action: $action,
            });
        }};
    }
    for i in 0..ir.nodes.len() {
        resize(ir, s, i, 0, &mut nodes, &mut out)
    }
    for h in 0..ir.hosts.len() {
        memory(ir, h, &mut out.hosts[h], &mut nodes, 0);
    }
    for &(i, _) in &autos {
        if let Some(h) = &ir.nodes[i].policy.hpa {
            let ready = nodes[i].replicas;
            controllers[i].cpu.resize(ready as usize, 0);
            metrics.scale_timeline.push((0, i as u32, ready, 0));
            metrics.peak_replicas = metrics.peak_replicas.max(ready);
            let first = h.sync_period - h.metric_delay % h.sync_period;
            if first < s.duration_us {
                schedule!(first, i as u32, SAMPLE)
            }
        }
    }
    if !autos.is_empty() && s.duration_us > SEC {
        schedule!(SEC, 0, TICK)
    }
    for c in &s.chaos_events {
        if c.fault == Fault::Primary {
            schedule!(c.at, c.target, PRIMARY)
        }
        if c.fault == Fault::Kill {
            schedule!(c.at, c.target, RESIZE);
            if c.end <= s.duration_us {
                schedule!(c.end, c.target, RESIZE)
            }
        }
    }
    let mut bucket = Bucket {
        host_ram_bytes: out.hosts.iter().map(resident).collect(),
        host_swap_bytes: out.hosts.iter().map(|h| h.swap_used_bytes).collect(),
        consumer_lag: vec![0; nodes.len()],
        host_cpu_us: vec![0; ir.hosts.len()],
        node_load_pct: vec![0; nodes.len()],
        ..Default::default()
    };
    let mut interval = Histogram::<u64>::new_with_bounds(1, 1 << 56, 3).unwrap();
    let mut errors = 0u64;
    let mut carry = vec![0; s.workloads.len()];
    if EXTENDED && !trace.is_empty() {
        schedule!(0, 0, ARRIVE)
    } else {
        for i in 0..s.workloads.len() {
            schedule!(s.workloads[i].start_us, i as u32, ARRIVE)
        }
    }
    let policies = ir
        .nodes
        .iter()
        .any(|n| n.policy.max_inflight > 0 || n.policy.breaker.is_some());
    let mut circuits: Vec<Circuit> = ir.nodes.iter().map(|_| Circuit::default()).collect();
    let mut admissions = std::collections::BTreeMap::<u32, Vec<(usize, u64)>>::new();
    let mut arena = Vec::<Request>::with_capacity(initial);
    let mut free = Vec::with_capacity(initial);
    let mut hist = Histogram::<u64>::new_with_bounds(1, 1 << 56, 3).unwrap();
    // Keep only active faults in the hot path. Preserve declaration order,
    // including equal-time edges and events that jump over several boundaries.
    let mut active = ScenarioIr {
        chaos_events: Vec::with_capacity(s.chaos_events.len()),
        ..Default::default()
    };
    let mut edges = Vec::with_capacity(s.chaos_events.len() * 2);
    for (j, c) in s.chaos_events.iter().enumerate() {
        if c.end > c.at {
            edges.push((c.at, j, true));
            edges.push((c.end, j, false))
        }
    }
    edges.sort_unstable();
    let mut edges = edges.into_iter().peekable();
    let mut enabled = std::collections::BTreeSet::new();
    let mut next_edge = 0;
    'events: while let Some(Event {
        at: t,
        mut id,
        mut action,
        seq: ticket,
    }) = queue.pop()
    {
        if EXTENDED && action == TIMEOUT && arena[id as usize].waiting != Some(ticket) {
            continue;
        }
        // A slot may be reused before an old pool deadline fires.
        if action == EXPIRE && arena[id as usize].waiting != Some(ticket) {
            continue;
        }
        if t / SEC > 1_000_000 || (t / SEC).saturating_mul(width as u64) > 4_000_000 {
            return Err("telemetry budget exceeded".into());
        }
        while bucket.sec < t / SEC {
            finish_bucket(
                &mut out,
                &mut interval,
                &mut bucket,
                &mut errors,
                ir,
                &nodes,
            )
        }
        if t >= next_edge {
            while let Some((_, j, add)) = edges.next_if(|e| e.0 <= t) {
                if add {
                    enabled.insert(j);
                } else {
                    enabled.remove(&j);
                }
            }
            if enabled.len() > 4096 {
                return Err("E013 concurrent fault limit".into());
            }
            active.chaos_events.clear();
            active
                .chaos_events
                .extend(enabled.iter().map(|&j| s.chaos_events[j].clone()));
            next_edge = edges.peek().map_or(u64::MAX, |e| e.0);
        }
        if EXTENDED && action == PRIMARY {
            let i = id as usize;
            let d = ir.nodes[i]
                .policy
                .durability
                .as_ref()
                .ok_or("missing durability")?;
            let db = &mut dbs[i];
            db.drain(t);
            metrics.rpo_lost_writes += db.unapplied.drain(..).map(|x| x.1).sum::<u64>();
            db.replay = t;
            db.epoch += 1;
            db.blackout_until = t + d.election_ms as u64 * 1000;
            metrics.failover_blackout_ms += d.election_ms as u64;
            if let PostgresCluster { pool_max, .. } = ir.nodes[i].kind {
                db.fresh = pool_max;
            }
            continue;
        }
        if EXTENDED && action == GPU {
            let idx = id as usize;
            let gpu = ir.nodes[idx].policy.gpu.as_ref().unwrap();
            if let Some(at) =
                batches[idx].tick(gpu, t, &mut metrics, &mut token_stats, &mut done)?
            {
                schedule!(at, id, GPU)
            }
            for slot in done.drain(..) {
                arena[slot as usize].waiting = None;
                schedule!(t, slot, SEND)
            }
            continue;
        }
        if EXTENDED && action == TIMEOUT {
            let r = &mut arena[id as usize];
            r.waiting = None;
            let i = ir.endpoints[r.ep as usize].steps[r.pos].node as usize;
            if batches[i].expire(id) {
                metrics.kv_cache_oom_rejects += 1
            }
            action = FAIL;
        }
        if EXTENDED && matches!(action, SAMPLE | RECONCILE | READY) {
            let i = id as usize;
            let c = &mut controllers[i];
            let spec = &ir.nodes[i];
            let h = spec.policy.hpa.as_ref().unwrap();
            if action == SAMPLE {
                c.sample();
                let at = t.saturating_add(h.metric_delay);
                if at < s.duration_us {
                    schedule!(at, id, RECONCILE)
                }
                let next = t.saturating_add(h.sync_period);
                if next < s.duration_us {
                    schedule!(next, id, SAMPLE)
                }
            } else {
                if let Some(at) = c.update(
                    t,
                    spec,
                    &mut nodes[i].replicas,
                    &mut metrics,
                    action == RECONCILE,
                ) {
                    if at < s.duration_us {
                        schedule!(at, id, READY)
                    }
                }
                resize(ir, &active, i, t, &mut nodes, &mut out);
            }
            continue;
        }
        if action == TICK {
            for &(j, cfg) in &autos {
                if ir.nodes[j].policy.hpa.is_some() {
                    continue;
                }
                let n = &mut nodes[j];
                let before = n.replicas;
                let load = out
                    .timeseries
                    .last()
                    .ok_or("missing scale sample")?
                    .node_load_pct[j]
                    * 100;
                if n.warming > 0 {
                    n.replicas = n.warming;
                    n.warming = 0;
                    n.hot = 0;
                    n.cold = 0;
                } else if load > cfg.target_load_bps as u64 {
                    n.hot += SEC;
                    n.cold = 0;
                    if n.hot >= cfg.scale_up_delay_us && before < cfg.max {
                        // Capacity becomes available on the following tick, after one second of startup.
                        n.warming = (before as u64 * load)
                            .div_ceil(cfg.target_load_bps as u64)
                            .min(cfg.max as u64) as u32;
                        n.hot = 0;
                    }
                } else if load * 5 < (cfg.target_load_bps as u64) * 3 {
                    n.hot = 0;
                    n.cold += SEC;
                    if n.cold >= cfg.scale_down_delay_us {
                        n.replicas = before.saturating_sub(1).max(cfg.min);
                        n.cold = 0
                    }
                } else {
                    n.hot = 0;
                    n.cold = 0
                }
                if n.replicas != before {
                    resize(ir, &active, j, t, &mut nodes, &mut out)
                }
            }
            if t + SEC < s.duration_us {
                schedule!(t + SEC, 0, TICK)
            }
            continue;
        }
        if action == RESIZE {
            resize(ir, &active, id as usize, t, &mut nodes, &mut out);
            continue;
        }
        if action == ASYNC {
            let n = &mut nodes[id as usize];
            while n.busy.peek().is_some_and(|x| x.0 <= t) {
                n.busy.pop();
            }
            if let Queue {
                max_depth,
                ack_latency_us,
                ..
            } = ir.nodes[id as usize].kind
            {
                let ttl = ir.nodes[id as usize].policy.message_ttl;
                if n.busy.len() >= max_depth as usize || live(&active, t, id, 1) == 0 {
                    add!(out.dlq_count, 1);
                    add!(out.async_dropped, 1)
                } else {
                    let lane = n.lanes.iter_mut().min().unwrap();
                    let lag = lane.saturating_sub(t);
                    let age = lag.min(s.duration_us.saturating_sub(t));
                    let expired = ttl > 0 && lag >= ttl && age >= ttl;
                    out.max_consumer_lag_us =
                        out.max_consumer_lag_us.max(if expired { ttl } else { age });
                    if expired {
                        add!(out.dlq_count, 1);
                        add!(out.async_dropped, 1);
                        n.busy.push(Reverse(t.saturating_add(ttl)));
                    } else {
                        let start = (*lane).max(t);
                        // A queue-to-DB link models a dedicated consumer's synchronous write.
                        let work = ir
                            .links
                            .iter()
                            .filter(|l| l.from == id)
                            .filter_map(|l| {
                                if let PostgresCluster { max_iops, .. } =
                                    ir.nodes[l.to as usize].kind
                                {
                                    Some(
                                        SEC.div_ceil(max_iops.max(1) as u64)
                                            .saturating_add(l.base_latency_us)
                                            .saturating_add(
                                                effect(&active, start, Fault::Delay, l.id)
                                                    .unwrap_or(0),
                                            ),
                                    )
                                } else {
                                    None
                                }
                            })
                            .fold(ack_latency_us, u64::saturating_add);
                        *lane = start.saturating_add(work);
                        n.busy.push(Reverse(*lane));
                        add!(out.async_accepted, 1);
                    }
                    out.max_queue_depth = out.max_queue_depth.max(n.busy.len() as u64);
                    bucket.node_load_pct[id as usize] = bucket.node_load_pct[id as usize]
                        .max(fraction(n.busy.len() as u64, 100, max_depth as u64));
                    bucket.consumer_lag[id as usize] =
                        bucket.consumer_lag[id as usize].max(n.busy.len() as u64);
                }
            }
            continue;
        }
        if action == WAKE {
            let n = &mut nodes[id as usize];
            let PostgresCluster {
                pool_max,
                pool_discipline,
                ..
            } = ir.nodes[id as usize].kind
            else {
                continue;
            };
            if n.workers >= pool_max || n.waiters.is_empty() {
                continue;
            }
            let front = match pool_discipline {
                PoolDiscipline::Fifo => n.waiters.pop_front(),
                PoolDiscipline::Lifo => n.waiters.pop_back(),
                PoolDiscipline::Random => {
                    let idx = (rng.next_u64() % n.waiters.len() as u64) as usize;
                    n.waiters.swap_remove_back(idx)
                }
            }
            .expect("nonempty pool queue");
            if arena[front as usize].expiry() <= t && !n.waiters.is_empty() {
                schedule!(t, id, WAKE)
            }
            id = front;
            let w = &mut arena[id as usize];
            w.waiting = None;
            let exp = w.expiry();
            w.wait_deadline = 0;
            if exp <= t {
                emit!(
                    w,
                    id,
                    t,
                    ir.endpoints[w.ep as usize].steps[w.pos].node,
                    "queue_expired",
                    None
                );
                action = FAIL;
                add!(out.pool_timeouts, 1)
            } else {
                add!(out.pool_wakes, 1)
            }
        }
        if action == 10 {
            let slot = if let Some(x) = free.pop() {
                x
            } else if arena.len() < limit {
                arena.push(Request::default());
                arena.len() as u32 - 1
            } else {
                add!(out.async_dropped, 1);
                continue;
            };
            arena[slot as usize] = Request {
                mirror: true,
                ep: id >> 12,
                pos: (id & 4095) as usize,
                start: t,
                deadline: u64::MAX,
                ..Default::default()
            };
            id = slot;
            action = VISIT;
        }
        if action == ARRIVE || (EXTENDED && action == NOISE) {
            add!(bucket.rps, 1);
            let row = if EXTENDED { trace.get(cursor) } else { None };
            let w = if let Some(a) = row {
                &s.workloads[ir
                    .endpoints
                    .iter()
                    .position(|e| e.path == a.endpoint)
                    .ok_or("unknown endpoint")?]
            } else {
                &s.workloads[(id & 4095) as usize]
            };
            let end = if w.end_us == 0 {
                s.duration_us
            } else {
                w.end_us
            };
            let mut tenant = 0;
            if let Some(c) = router.as_mut() {
                if action == NOISE {
                    tenant = id >> 12;
                } else {
                    tenant = row
                        .and_then(|a| a.tenant_id)
                        .unwrap_or(c.next % c.cfg.tenants);
                    if tenant >= c.cfg.tenants {
                        return Err("tenant outside cell pool".into());
                    }
                    c.next += 1;
                    for fault in active
                        .chaos_events
                        .iter()
                        .filter(|x| x.fault == Fault::Noisy && x.count == Some(tenant))
                    {
                        for _ in 1..fault.value {
                            schedule!(t, id | (tenant << 12), NOISE)
                        }
                    }
                }
            }
            let a = if EXTENDED && (action == NOISE || row.is_some()) {
                end
            } else {
                next(w, t, end, &mut carry[id as usize], &mut rng)
            };
            if a < end {
                schedule!(a, id, ARRIVE)
            }
            id = if let Some(slot) = free.pop() {
                slot
            } else {
                if arena.len() >= limit {
                    return Err("in-flight request capacity exceeded".into());
                }
                arena.push(Request::default());
                arena.len() as u32 - 1
            };
            if let Some(c) = router.as_mut() {
                c.owners.insert(id, tenant);
            }
            if EXTENDED && row.is_some() {
                per_slot.resize(per_slot.len().max(id as usize + 1), 0);
                per_slot[id as usize] = cursor;
                cursor += 1;
                if let Some(a) = trace.get(cursor) {
                    schedule!(a.timestamp_us - trace[0].timestamp_us, 0, ARRIVE)
                }
            }
            arena[id as usize] = Request {
                start: t,
                deadline: u64::MAX,
                ep: w.target,
                ..Default::default()
            };
            action = VISIT;
            add!(out.requests, 1);
        }
        let r = &mut arena[id as usize];
        let e = &ir.endpoints[r.ep as usize];
        let workflow = if EXTENDED {
            ir.nodes[e.steps[0].node as usize].policy.agent.as_ref()
        } else {
            None
        };
        if let Some(a) = workflow {
            if r.pos == 0 && action == VISIT {
                r.deadline = r.start.saturating_add(1000 * a.max_wall_ms)
            }
        }
        let arrival = if EXTENDED && !trace.is_empty() {
            per_slot.get(id as usize).and_then(|&j| trace.get(j))
        } else {
            None
        };
        let response = arrival
            .and_then(|x| x.response_bytes)
            .unwrap_or(e.payload_out_bytes);
        if action == EXPIRE {
            if t < r.expiry() {
                continue;
            }
            emit!(r, id, t, e.steps[r.pos].node, "queue_expired", None);
            let n = &mut nodes[e.steps[r.pos].node as usize];
            if let Some(k) = n.waiters.iter().position(|&x| x == id) {
                n.waiters.remove(k);
            }
            add!(out.pool_timeouts, 1);
            r.waiting = None;
            r.wait_deadline = 0;
            if !n.waiters.is_empty() {
                schedule!(t, e.steps[r.pos].node, WAKE)
            }
            action = FAIL;
        }
        if let Some((i, gen)) = r.db.take() {
            if EXTENDED {
                if let Some((writes, epoch, reconnect)) = pending.remove(&id) {
                    let db = &mut dbs[i];
                    if epoch != db.epoch {
                        action = FAIL
                    }
                    if action == FAIL && reconnect {
                        metrics.reconnect_storm_errors += 1
                    }
                    if action == SEND && writes > 0 {
                        if let Some(d) = ir.nodes[i].policy.durability.as_ref().filter(|d| !d.sync)
                        {
                            db.drain(t);
                            let at = db.apply(t, writes, d);
                            db.unapplied.push_back((at, writes));
                            metrics.wal_lag_us = metrics.wal_lag_us.max(at - t);
                            bucket.repl_lag_us = bucket.repl_lag_us.max(at - t);
                            out.max_repl_lag_us = out.max_repl_lag_us.max(at - t);
                        }
                    }
                }
            }
            let held = t.saturating_sub(r.db_acquired_at);
            add!(out.db_busy_us, held);
            if action == FAIL {
                add!(out.db_zombie_slot_us, held)
            }
            emit!(r, id, t, i as u32, "release", None);
            let n = &mut nodes[i];
            let h = ir.nodes[i].host_id as usize;
            if gen == n.generation {
                if action == FAIL
                    && matches!(
                        ir.nodes[i].kind,
                        PostgresCluster {
                            pool_reconnect_us: 1..,
                            ..
                        }
                    )
                {
                    n.discarded += 1;
                }
                n.workers = n.workers.saturating_sub(1);
                let bytes = n.rss.saturating_sub(CONNECTION);
                size(n, &mut out.hosts[h], bytes);
                memory(ir, h, &mut out.hosts[h], &mut nodes, t);
                if live(&active, t, i as u32, nodes[i].lanes.len() as u32) == 0 {
                    action = FAIL
                }
            } else {
                action = FAIL
            }
            if !nodes[i].waiters.is_empty() {
                schedule!(t, i as u32, WAKE)
            }
        }
        if action == RETRY {
            r.cache.fill(None);
            r.pos = 0;
            r.hit = false;
            r.deadline = u64::MAX;
            r.gateway = None;
            action = VISIT
        }
        let killed = r.leases[..r.held].iter().any(|&(key, gen)| {
            nodes[key as usize].generation != gen
                || live(
                    &active,
                    t,
                    key,
                    match ir.nodes[key as usize].kind {
                        Service { .. } => nodes[key as usize].replicas,
                        PostgresCluster {
                            primary_count,
                            replica_count,
                            ..
                        } => primary_count + replica_count,
                        _ => 1,
                    },
                ) == 0
        });
        let mut failed = killed
            || action == FAIL
            || t > r.deadline
            || (e.base_err_bps > 0
                && action == VISIT
                && r.pos == 0
                && chance(&mut rng, e.base_err_bps));
        let mut shed = false;
        if !failed && action == SEND && workflow.is_none() {
            while !r.mirror && r.pos + 1 < e.steps.len() {
                add!(r.pos, 1);
                if matches!(e.steps[r.pos].call, Call::Canary(_)) {
                    continue;
                }
                if let Some(Call::Canary(weight)) = e.steps.get(r.pos + 1).map(|x| x.call) {
                    if chance(&mut rng, weight) {
                        r.pos += 1;
                    }
                }
                if alternatives {
                    let primary = &e.steps[r.pos];
                    if primary.call == Call::Failover {
                        continue;
                    }
                    if e.steps
                        .get(r.pos + 1)
                        .is_some_and(|alt| alt.call == Call::Failover)
                    {
                        let n = &nodes[primary.node as usize];
                        if r.gateway.is_none()
                            && primary.link.is_some_and(|l| {
                                let from = &nodes[ir.links[l as usize].from as usize];
                                from.open_until > t || from.probe
                            })
                            || n.down > t
                            || n.open_until > t
                            || n.probe
                            || live(&active, t, primary.node, n.replicas.max(1)) == 0
                        {
                            r.pos += 1;
                            add!(bucket.failover_requests, 1);
                        }
                    }
                }
                let step = &e.steps[r.pos];
                let li = step.link.ok_or("missing plan link")?;
                r.hit = step.call == Call::OnMiss
                    && r.cache.contains(&Some(ir.links[li as usize].from));
                if r.hit && e.db_writes == 0 {
                    continue;
                }
                let l = &ir.links[li as usize];
                let q = &mut buffers[li as usize];
                while q.front().is_some_and(|&x| x <= t) {
                    q.pop_front();
                }
                let loss = effect(&active, t, Fault::Loss, li).unwrap_or(0) as u32;
                if q.len() >= l.buffer_pkts as usize
                    || effect(&active, t, Fault::Partition, li).is_some()
                    || chance(&mut rng, loss.max(l.loss_bps))
                {
                    add!(out.drops, 1);
                    if matches!(step.call, Call::Async | Call::Shadow) {
                        add!(out.async_dropped, 1);
                        continue;
                    }
                    failed = true;
                    break;
                } else {
                    let end = q.back().copied().unwrap_or(t).saturating_add(transfer(
                        e.payload_in_bytes.saturating_add(response),
                        l.bandwidth_bytes_per_sec,
                    ));
                    q.push_back(end);
                    if EXTENDED && explicit {
                        traffic[li as usize] += e.payload_in_bytes as u128 + response as u128;
                    }
                    let a = end
                        .saturating_add(l.base_latency_us)
                        .saturating_add(rng.next_u64() % l.jitter_us.saturating_add(1))
                        .saturating_add(effect(&active, t, Fault::Delay, li).unwrap_or(0));
                    if step.call == Call::Async {
                        schedule!(a, step.node, ASYNC);
                        continue;
                    }
                    if step.call == Call::Shadow {
                        schedule!(a, (r.ep << 12) | r.pos as u32, 10);
                        continue;
                    }
                    if a > r.deadline {
                        schedule!(r.deadline, id, FAIL)
                    } else {
                        schedule!(a, id, VISIT)
                    }
                    continue 'events;
                }
            }
        }
        if !failed && (action == VISIT || action == WAKE || (EXTENDED && action == GATEWAY_RETRY)) {
            let step = &e.steps[r.pos];
            let key = step.node;
            let i = key as usize;
            let spec = &ir.nodes[i];
            let h = spec.host_id as usize;
            if nodes[i].down != 0 && nodes[i].down <= t {
                resize(ir, s, i, t, &mut nodes, &mut out)
            }
            let n = &mut nodes[i];
            let mut delay = 0;
            let dead = n.down > t
                || live(
                    &active,
                    t,
                    key,
                    match ir.nodes[key as usize].kind {
                        Service { .. } => n.replicas,
                        PostgresCluster {
                            primary_count,
                            replica_count,
                            ..
                        } => primary_count + replica_count,
                        _ => 1,
                    },
                ) == 0;
            while n.busy.peek().is_some_and(|x| x.0 <= t) {
                n.busy.pop();
            }
            let cache_caller = step.link.map(|li| ir.links[li as usize].from);
            if matches!(spec.kind, Redis { .. }) {
                for c in &mut r.cache {
                    if *c == cache_caller {
                        *c = None
                    }
                }
            }
            if EXTENDED && spec.policy.hpa.is_some() {
                controllers[i].demand = controllers[i].demand.saturating_add(e.cpu_cost_us);
            }
            if policies
                && action == VISIT
                && (spec.policy.max_inflight > 0 || spec.policy.breaker.is_some())
            {
                let c = &mut circuits[i];
                if spec.policy.max_inflight > 0 && c.active >= spec.policy.max_inflight {
                    failed = true;
                    shed = true;
                    add!(out.shed, 1);
                    add!(out.http_503, 1);
                } else if spec.policy.breaker.as_ref().is_some_and(|b| !c.admit(t, b)) {
                    failed = true;
                    shed = true;
                    add!(out.circuit_open_rejects, 1);
                    add!(out.http_503, 1);
                } else {
                    c.active += 1;
                    admissions.entry(id).or_default().push((i, c.generation));
                }
            }
            if shed {
                emit!(r, id, t, key, "rejected", None);
            } else if dead {
                if let Redis {
                    offline_latency_us, ..
                } = spec.kind
                {
                    if spec.policy.outage_mode == OutageMode::FailClosed {
                        let remaining = r.deadline.saturating_sub(t);
                        delay = if offline_latency_us == 0 {
                            if r.deadline == u64::MAX {
                                SEC
                            } else {
                                remaining
                            }
                        } else {
                            offline_latency_us.min(remaining)
                        };
                        add!(out.cache_offline_overhead_us, delay);
                        add!(out.cache_offline_errors, 1);
                        emit!(r, id, t, key, "cache_offline", Some(delay));
                        schedule!(t.saturating_add(delay), id, FAIL);
                        continue;
                    } else if offline_latency_us > 0 {
                        delay = offline_latency_us.min(r.deadline.saturating_sub(t));
                        add!(out.cache_offline_overhead_us, delay);
                        if t.saturating_add(offline_latency_us) >= r.deadline {
                            action = FAIL;
                        }
                    }
                } else {
                    failed = true;
                }
                r.hit = false
            } else if let Some(config) = spec.policy.llm_gateway.as_ref().filter(|_| EXTENDED) {
                match gateways.route(config, key, id, e, r, t, arrival, &mut rng) {
                    gateway::Decision::Retry(at) => {
                        schedule!(at, id, GATEWAY_RETRY);
                        add!(out.retries, 1);
                    }
                    gateway::Decision::Done(at, ok) => {
                        let next = if ok { SEND } else { FAIL };
                        schedule!(at, id, next);
                    }
                }
                continue;
            } else if let Some(gpu) = spec.policy.gpu.as_ref().filter(|_| EXTENDED) {
                if let Service { timeout_us, .. } = spec.kind {
                    if timeout_us > 0 {
                        r.deadline = r.deadline.min(t.saturating_add(timeout_us))
                    }
                }
                let override_tokens = workflow.map(|a| Arrival {
                    timestamp_us: t,
                    endpoint: String::new(),
                    prompt_tokens: Some(tasks[&id].prompt),
                    output_tokens: Some(a.tokens as u32),
                    response_bytes: None,
                    tenant_id: None,
                });
                let arrival = override_tokens.as_ref().or(arrival);
                if batches[i].enqueue(gpu, r, id, (seed, t), &mut token_stats, arrival) {
                    if r.deadline < u64::MAX {
                        schedule!(r.deadline, id, TIMEOUT);
                        r.waiting = Some(seq);
                    }
                    if !batches[i].scheduled {
                        batches[i].scheduled = true;
                        schedule!(t, key, GPU)
                    }
                    continue;
                }
                metrics.kv_cache_oom_rejects += 1;
                failed = true;
                shed = true;
            } else {
                match spec.kind {
                    Cdn {
                        hit_rate_bps,
                        edge_latency_us,
                        bandwidth_gbps,
                        origin_shield,
                    } => {
                        usage[i].0 += 1;
                        usage[i].1 = usage[i].1.saturating_add(e.payload_out_bytes);
                        delay = edge_latency_us
                            + transfer(
                                e.payload_out_bytes,
                                bandwidth_gbps.saturating_mul(125000000).max(1),
                            );
                        if chance(&mut rng, hit_rate_bps)
                            || origin_shield && chance(&mut rng, hit_rate_bps)
                        {
                            r.pos = e.steps.len() - 1
                        }
                    }
                    ObjectStore { max_rps, .. }
                    | ExternalApi {
                        rate_limit_rps: max_rps,
                        ..
                    } => {
                        if n.second != t / SEC {
                            n.second = t / SEC;
                            n.count = 0
                        }
                        n.count += 1;
                        usage[i].0 += 1;
                        if n.count > max_rps as u64 {
                            if matches!(spec.kind, ObjectStore { .. }) {
                                add!(out.http_503, 1)
                            } else {
                                add!(out.http_429, 1)
                            }
                            failed = true;
                            add!(out.shed, 1)
                        } else if let ObjectStore {
                            get_latency_us,
                            put_latency_us,
                            ..
                        } = spec.kind
                        {
                            delay = if e.db_writes > 0 {
                                put_latency_us
                            } else {
                                usage[i].1 = usage[i].1.saturating_add(e.payload_out_bytes);
                                get_latency_us
                            }
                        } else if let ExternalApi {
                            base_latency_us,
                            tail_latency_us,
                            error_rate_bps,
                            ..
                        } = spec.kind
                        {
                            delay = if chance(&mut rng, 200) {
                                tail_latency_us
                            } else {
                                base_latency_us
                            };
                            failed = chance(&mut rng, error_rate_bps)
                        }
                    }
                    Gateway {
                        max_rps,
                        timeout_us,
                        circuit_breaker,
                        ..
                    } => {
                        if n.second != t / SEC {
                            n.second = t / SEC;
                            n.count = 0
                        }
                        add!(n.count, 1);
                        if EXTENDED && spec.policy.cells.is_some() {
                            delay =
                                router
                                    .as_mut()
                                    .unwrap()
                                    .reserve(id, t, e.cpu_cost_us, r.deadline)
                                    - t;
                        }
                        let bypass = circuit_breaker
                            && (n.open_until > t || n.probe)
                            && alternatives
                            && e.steps
                                .get(r.pos + 2)
                                .is_some_and(|x| x.call == Call::Failover);
                        shed = n.count > max_rps as u64
                            || !bypass && circuit_breaker && (n.open_until > t || n.probe);
                        if shed {
                            add!(out.shed, 1);
                            failed = true
                        } else {
                            if !bypass && circuit_breaker && n.open_until != 0 {
                                n.probe = true
                            }
                            r.gateway = (!bypass).then_some(i);
                            r.epoch = n.epoch;
                            if timeout_us > 0 {
                                r.deadline = r.deadline.min(t.saturating_add(timeout_us))
                            }
                        }
                    }
                    Service {
                        workers_per_replica,
                        max_in_flight,
                        timeout_us,
                        retry_budget_bps,
                        ..
                    } => {
                        if retry_budget_bps < 10000 && r.retries == 0 {
                            n.budget.primary(t)
                        }
                        let replicas = live(&active, t, key, n.replicas);
                        let slots = workers_per_replica.saturating_mul(replicas);
                        let capped = max_in_flight != 0;
                        if capped && n.in_flight >= max_in_flight.saturating_mul(replicas) {
                            failed = true;
                            shed = true;
                            add!(out.admission_rejects, 1);
                        } else if (!capped && n.workers >= slots) || r.held == r.leases.len() {
                            failed = true
                        } else {
                            if timeout_us > 0 {
                                r.deadline = r.deadline.min(t.saturating_add(timeout_us))
                            }
                            let m = &mut out.hosts[h];
                            // The lease lasts through downstream work. Only CPU work reserves a worker.
                            let ready = if capped {
                                n.in_flight += 1;
                                let ready = if n.busy.len() >= slots as usize {
                                    n.busy.pop().unwrap().0
                                } else {
                                    t
                                };
                                n.workers = n.busy.len() as u32 + 1;
                                ready
                            } else {
                                add!(n.workers, 1);
                                t
                            };
                            let generation = n.generation;
                            r.leases[r.held] = (key, generation);
                            add!(r.held, 1);
                            n.rss = n
                                .rss
                                .checked_add(e.ram_alloc_bytes)
                                .ok_or("service memory overflow")?;
                            m.anon_pages_bytes = m
                                .anon_pages_bytes
                                .checked_add(e.ram_alloc_bytes)
                                .ok_or("host memory overflow")?;
                            let leak = effect(&active, t, Fault::Leak, key).unwrap_or(0);
                            n.leak = n.leak.checked_add(leak).ok_or("leak overflow")?;
                            m.leaked_bytes = m
                                .leaked_bytes
                                .checked_add(leak)
                                .ok_or("host leak overflow")?;
                            let throttle = effect(&active, t, Fault::CpuThrottle, key).unwrap_or(0);
                            let cost = fraction(
                                scaled(
                                    n,
                                    n.workers as u64,
                                    if let Some(model) = &spec.engine.spec {
                                        let mut cost = e.cpu_cost_us + model.base_latency_us;
                                        if model.category == "frontend" {
                                            cost = if spec.engine.ssr {
                                                cost * 2
                                            } else {
                                                model.base_latency_us
                                            };
                                            if !chance(&mut rng, spec.engine.cdn_cache_hit) {
                                                cost += spec.engine.bundle_kb as u64 * 8
                                            }
                                            cost += spec.engine.api_calls_per_visit as u64 * 50
                                        }
                                        if ir.hosts[h].mesh != "none" {
                                            cost += 80
                                        }
                                        cost
                                    } else {
                                        e.cpu_cost_us
                                    },
                                ),
                                10000,
                                (10000 - throttle).max(1),
                            );
                            let cost = service_time(&mut rng, cost, e.service_sigma);
                            // All lanes free at the current event time are equivalent.
                            let lanes = if EXTENDED && spec.policy.hpa.is_some() {
                                &mut controllers[i].cpu
                            } else {
                                &mut cpu[h]
                            };
                            let idx =
                                lanes
                                    .iter()
                                    .position(|&until| until <= t)
                                    .unwrap_or_else(|| {
                                        lanes.iter().enumerate().min_by_key(|(_, v)| *v).unwrap().0
                                    });
                            let lane = &mut lanes[idx];
                            add!(bucket.host_cpu_us[h], cost);
                            let finish = if EXTENDED && spec.policy.cells.is_some() {
                                router
                                    .as_mut()
                                    .unwrap()
                                    .reserve(id, ready, cost, r.deadline)
                            } else {
                                (*lane).max(ready).saturating_add(cost)
                            };
                            if capped {
                                n.busy.push(Reverse(ready.max(finish.min(r.deadline))))
                            }
                            if !EXTENDED || spec.policy.cells.is_none() {
                                *lane = (*lane).max(finish.min(r.deadline));
                            }
                            delay = (finish - t).saturating_add(memory(ir, h, m, &mut nodes, t));
                            failed = nodes[i].generation != generation;
                        }
                    }
                    Redis {
                        maxmemory_bytes,
                        hit_rate_bps,
                        base_latency_us,
                        max_clients,
                        eviction_lru,
                        ..
                    } => {
                        if e.redis_ops > 0 {
                            if n.busy.len() >= max_clients as usize {
                                failed = true
                            } else {
                                delay = base_latency_us.saturating_mul(e.redis_ops as u64);
                                n.busy.push(Reverse(t.saturating_add(delay)));
                                let cap = maxmemory_bytes / e.payload_out_bytes.max(1);
                                let pressure = if eviction_lru {
                                    n.keys.min(cap.saturating_mul(2))
                                } else {
                                    n.keys
                                };
                                r.hit = chance(
                                    &mut rng,
                                    fraction(
                                        hit_rate_bps as u64,
                                        cap.min(pressure.max(1)),
                                        pressure.max(1),
                                    ) as u32,
                                );
                                if r.hit {
                                    if let Some(slot) = r.cache.iter_mut().find(|x| x.is_none()) {
                                        *slot = cache_caller
                                    }
                                    add!(out.hits, 1)
                                } else {
                                    add!(n.keys, 1);
                                    let bytes = n
                                        .keys
                                        .saturating_mul(e.payload_out_bytes.max(1))
                                        .min(maxmemory_bytes);
                                    size(n, &mut out.hosts[h], bytes);
                                    let gen = n.generation;
                                    delay = delay.saturating_add(memory(
                                        ir,
                                        h,
                                        &mut out.hosts[h],
                                        &mut nodes,
                                        t,
                                    ));
                                    if nodes[i].generation != gen {
                                        r.hit = false
                                    }
                                }
                            }
                        }
                    }
                    PostgresCluster {
                        pool_max,
                        pool_acquire_timeout_us,
                        pool_reconnect_us,
                        primary_count,
                        replica_count,
                        max_iops,
                        wal_bytes_per_sec,
                        lock_contention_bps,
                        read_from_replicas,
                        ..
                    } => {
                        let reads = if r.hit { 0 } else { e.db_reads as u64 };
                        let profile = if EXTENDED {
                            spec.policy.writes.iter().find(|p| p.endpoint == r.ep)
                        } else {
                            None
                        };
                        let ratio = profile.and_then(|p| p.ratio);
                        let writes = ratio.map_or(e.db_writes as u64, |bps| {
                            u64::from(
                                scale::mix(seed ^ r.start ^ (id as u64).rotate_left(31)) % 10000
                                    < bps as u64,
                            )
                        });
                        let reads = if ratio.is_some() && writes > 0 {
                            0
                        } else {
                            reads
                        };
                        if EXTENDED
                            && dbs[i].blackout_until > t
                            && (writes > 0 || !read_from_replicas)
                        {
                            failed = true
                        } else if reads + writes > 0 {
                            if n.workers >= pool_max || (action != WAKE && !n.waiters.is_empty()) {
                                let exp = if pool_acquire_timeout_us > 0 {
                                    t.saturating_add(pool_acquire_timeout_us).min(r.deadline)
                                } else {
                                    r.deadline
                                };
                                if exp <= t || n.waiters.len() >= limit {
                                    add!(out.pool_timeouts, 1);
                                    failed = true
                                } else {
                                    emit!(r, id, t, key, "enqueue", None);
                                    r.wait_deadline = exp;
                                    n.waiters.push_back(id);
                                    add!(out.pool_waits, 1);
                                    if exp != u64::MAX {
                                        schedule!(exp, id, EXPIRE)
                                    }
                                    r.waiting = Some(seq);
                                    continue;
                                }
                            } else {
                                add!(n.workers, 1);
                                r.db_acquired_at = t;
                                r.db = Some((i, n.generation));
                                let bytes = n
                                    .rss
                                    .checked_add(CONNECTION)
                                    .ok_or("postgres memory overflow")?;
                                size(n, &mut out.hosts[h], bytes);
                                bucket.db_pool_pct = bucket.db_pool_pct.max(fraction(
                                    n.workers as u64,
                                    100,
                                    pool_max as u64,
                                ));
                                add!(out.db_reads, reads);
                                add!(out.db_writes, writes);
                                let active =
                                    live(&active, t, key, primary_count + replica_count) as usize;
                                let primary = active.min(primary_count as usize);
                                let replica = read_from_replicas && active > primary;
                                // Reuse healthy connections first. A replacement occupies a pool slot
                                // but no SQL lane until the connection is ready.
                                let ready = if n.workers > pool_max - n.discarded {
                                    n.discarded -= 1;
                                    emit!(r, id, t, key, "reconnect", None);
                                    t.saturating_add(pool_reconnect_us)
                                } else {
                                    t
                                };
                                let mut ready = ready;
                                if EXTENDED {
                                    let db = &mut dbs[i];
                                    let reconnect = db.fresh > 0;
                                    if reconnect {
                                        db.fresh -= 1;
                                        metrics.reconnect_handshakes += 1;
                                        ready = ready.saturating_add(
                                            spec.policy.durability.as_ref().unwrap().handshake_us
                                                as u64,
                                        )
                                    }
                                    pending.insert(id, (writes, db.epoch, reconnect));
                                    if let Some(li) = step.link {
                                        traffic[li as usize] += profile.map_or(0, |w| w.wal_bytes)
                                            as u128
                                            * writes as u128
                                            * replica_count as u128;
                                    }
                                }
                                let mut end = ready;
                                for (range, ops) in [
                                    (0..primary, writes + if replica { 0 } else { reads }),
                                    (primary..active, if replica { reads } else { 0 }),
                                ] {
                                    if ops == 0 {
                                        continue;
                                    }
                                    let work =
                                        scaled(n, n.workers as u64, transfer(ops, max_iops as u64))
                                            .saturating_mul(
                                                1 + chance(&mut rng, lock_contention_bps) as u64,
                                            );
                                    if execution == DbExecution::ArchivedSerial || pool_max == 1 {
                                        let lane = range
                                            .min_by_key(|&j| n.lanes[j])
                                            .ok_or("no live lane")?;
                                        let finish = n.lanes[lane].max(ready).saturating_add(work);
                                        n.lanes[lane] = n.lanes[lane].max(finish.min(r.deadline));
                                        end = end.max(finish);
                                    } else {
                                        if range.is_empty() {
                                            return Err("no live lane".into());
                                        }
                                        // n.workers limits occupied connections to pool_max. Work on
                                        // one connection runs sequentially, even on a mixed read/write.
                                        let slots = &mut sql[h];
                                        while slots.peek().is_some_and(|v| v.0 <= t) {
                                            slots.pop();
                                        }
                                        let cores = ir.hosts[h].cpu_cores as usize;
                                        let free = if slots.len() >= cores {
                                            slots.peek().ok_or("no DB cores")?.0
                                        } else {
                                            t
                                        };
                                        let start = end.max(free);
                                        end = start.saturating_add(work);
                                        // An already-doomed reservation consumes connection time,
                                        // but cannot push the SQL scheduler past its deadline.
                                        if start < r.deadline {
                                            if slots.len() >= cores {
                                                slots.pop();
                                            }
                                            slots.push(Reverse(end.min(r.deadline)));
                                        }
                                    }
                                }
                                if writes > 0 && replica_count > 0 && end <= r.deadline {
                                    if let Some(d) = spec.policy.durability.as_ref() {
                                        if d.sync {
                                            let ack = dbs[i].apply(end, writes, d);
                                            metrics.wal_lag_us = metrics.wal_lag_us.max(ack - end);
                                            out.max_repl_lag_us =
                                                out.max_repl_lag_us.max(ack - end);
                                            bucket.repl_lag_us = bucket.repl_lag_us.max(ack - end);
                                            end = ack;
                                        }
                                    } else {
                                        n.wal = n
                                            .wal
                                            .max(end)
                                            .checked_add(transfer(
                                                writes
                                                    .checked_mul(e.payload_in_bytes.max(1))
                                                    .ok_or("WAL payload overflow")?,
                                                wal_bytes_per_sec,
                                            ))
                                            .ok_or("WAL time overflow")?;
                                        n.lag = n.lag.max(n.wal - end);
                                        bucket.repl_lag_us = bucket.repl_lag_us.max(n.wal - end);
                                        out.max_repl_lag_us = out.max_repl_lag_us.max(n.lag)
                                    }
                                }
                                let gen = n.generation;
                                delay = (end - t).saturating_add(memory(
                                    ir,
                                    h,
                                    &mut out.hosts[h],
                                    &mut nodes,
                                    t,
                                ));
                                emit!(r, id, t, key, "acquire", Some(delay));
                                failed = nodes[i].generation != gen;
                                if failed {
                                    r.db = None;
                                    if !nodes[i].waiters.is_empty() {
                                        schedule!(t, key, WAKE)
                                    }
                                }
                            }
                        }
                    }
                    Queue {
                        max_depth,
                        ack_latency_us,
                        ..
                    } => {
                        if n.busy.len() >= max_depth as usize {
                            failed = true
                        } else {
                            let lane = n.lanes.iter_mut().min().unwrap();
                            *lane = (*lane).max(t).saturating_add(ack_latency_us);
                            delay = *lane - t;
                            n.busy.push(Reverse(*lane))
                        }
                    }
                }
            }
            bucket.host_swap_bytes[h] = bucket.host_swap_bytes[h].max(out.hosts[h].swap_used_bytes);
            let stats = &nodes[i];
            if let Some(engine) = &spec.engine.spec {
                let model = &spec.engine;
                if matches!(spec.kind, Queue { .. }) {
                    bucket.consumer_lag[i] = bucket.consumer_lag[i].max(stats.busy.len() as u64)
                }
                if matches!(spec.kind, PostgresCluster { .. }) {
                    let factor = match model.consistency.as_str() {
                        "eventual" => 1,
                        "quorum" => 2,
                        _ => 3,
                    };
                    delay = delay.saturating_add(
                        (model.scan_cost_us + engine.base_latency_us) * factor
                            / model.shards.max(1) as u64,
                    )
                }
                if matches!(spec.kind, Gateway { .. }) {
                    delay += engine.base_latency_us
                }
                if model.ttft_ms > 0 {
                    let tokens = e.payload_out_bytes.div_ceil(4);
                    usage[i].0 = usage[i].0.saturating_add(tokens);
                    delay = delay.saturating_add(
                        model.ttft_ms as u64 * 1000
                            + tokens.saturating_mul(SEC) / model.tokens_per_sec.max(1) as u64,
                    )
                }
                if chance(&mut rng, 150) {
                    delay = (delay as f64 * engine.tail_multiplier) as u64
                }
            }
            if !ir.hosts[h].mesh.is_empty() && ir.hosts[h].mesh != "none" {
                delay = delay.saturating_add(
                    syssim_catalog::get(&ir.hosts[h].mesh).map_or(0, |x| x.base_latency_us),
                )
            }

            let load = match spec.kind {
                Cdn { .. } => 0,
                ObjectStore { max_rps, .. }
                | ExternalApi {
                    rate_limit_rps: max_rps,
                    ..
                }
                | Gateway { max_rps, .. } => fraction(stats.count, 100, max_rps.max(1) as u64),
                Service {
                    workers_per_replica,
                    ..
                } => fraction(
                    stats.workers as u64,
                    100,
                    (stats.replicas * workers_per_replica).max(1) as u64,
                ),
                PostgresCluster { pool_max, .. } => {
                    fraction(stats.workers as u64, 100, pool_max as u64)
                }
                Redis { max_clients, .. } => {
                    fraction(stats.busy.len() as u64, 100, max_clients as u64)
                }
                Queue { max_depth, .. } => fraction(stats.busy.len() as u64, 100, max_depth as u64),
            };
            bucket.node_load_pct[i] = bucket.node_load_pct[i].max(load.min(100));
            bucket.host_ram_bytes[h] = bucket.host_ram_bytes[h].max(resident(&out.hosts[h]));
            if action == WAKE && !failed && !nodes[i].waiters.is_empty() {
                schedule!(t, key, WAKE)
            }
            nodes[i].cost = nodes[i].cost.saturating_add(delay as u128);
            if !failed {
                if action == FAIL || delay > r.deadline - t {
                    schedule!(r.deadline, id, FAIL)
                } else {
                    schedule!(t + delay, id, SEND)
                }
                continue;
            }
        }
        if action == WAKE && failed {
            let key = e.steps[r.pos].node;
            if !nodes[key as usize].waiters.is_empty() {
                schedule!(t, key, WAKE)
            }
        }
        if policies {
            if let Some(held) = admissions.remove(&id) {
                for (i, generation) in held {
                    let c = &mut circuits[i];
                    c.active -= 1;
                    if let Some(b) = &ir.nodes[i].policy.breaker {
                        c.finish(b, generation, t, failed)
                    }
                }
            }
        }
        if let Some(g) = r.gateway {
            let n = &mut nodes[g];
            if let Gateway {
                circuit_breaker: true,
                cb_err_threshold_bps,
                cb_open_duration_us,
                ..
            } = ir.nodes[g].kind
            {
                if n.epoch == r.epoch {
                    n.history = n.history << 1 | failed as u64;
                    n.samples = (n.samples + 1).min(64);
                    if n.probe
                        || n.samples >= 16
                            && n.history.count_ones() * 10000 > cb_err_threshold_bps * n.samples
                    {
                        n.open_until = if n.probe && !failed {
                            0
                        } else {
                            t.saturating_add(cb_open_duration_us)
                        };
                        n.probe = false;
                        n.samples = 0;
                        n.history = 0;
                        add!(n.epoch, 1)
                    }
                }
            }
        }
        let service = r.leases[..r.held].last().map(|x| x.0 as usize);
        release(ir, r, &mut nodes, &mut out, failed, t);
        if has_gw && failed {
            gateways.cancel(id)
        }
        if let Some(a) = workflow {
            if let Some(stage) = tasks.entry(id).or_default().advance(
                a,
                ir,
                r,
                t,
                &mut failed,
                &mut rng,
                &mut ledger,
            )? {
                if failed {
                    out.retries += 1
                }
                r.deadline = stage.deadline;
                r.pos = stage.pos;
                r.waiting = None;
                r.wait_deadline = 0;
                r.gateway = None;
                let mut at = t + stage.delay;
                let mut next = if r.pos == 0 { SEND } else { VISIT };
                if let Some(k) = e.steps[r.pos].link {
                    let l = &ir.links[k as usize];
                    let bytes = e.payload_in_bytes.saturating_add(response);
                    traffic[k as usize] += bytes as u128;
                    at = at
                        .saturating_add(l.base_latency_us)
                        .saturating_add(transfer(bytes, l.bandwidth_bytes_per_sec));
                    if effect(&active, t, Fault::Partition, k).is_some()
                        || chance(&mut rng, l.loss_bps)
                    {
                        next = FAIL
                    }
                }
                if at >= r.deadline {
                    at = r.deadline;
                    next = FAIL
                }
                schedule!(at, id, next);
                continue;
            }
            tasks.remove(&id);
        } else if failed && !shed && !killed {
            if let Some(i) = service {
                if let Service {
                    max_retries,
                    retry_budget_bps,
                    exponential_backoff,
                    ..
                } = ir.nodes[i].kind
                {
                    if r.retries < max_retries && !nodes[i].budget.retry(t, retry_budget_bps) {
                        add!(out.retries_suppressed_by_budget, 1);
                    } else if r.retries < max_retries {
                        let wait = if exponential_backoff {
                            1000 << r.retries.min(16)
                        } else {
                            1000
                        };
                        add!(r.retries, 1);
                        add!(out.retries, 1);
                        schedule!(t.saturating_add(wait), id, RETRY);
                        continue;
                    }
                }
            }
        }
        if r.mirror {
            free.push(id);
            continue;
        }
        if !failed {
            let h = ir.nodes[e.steps[0].node as usize].host_id as usize;
            if !EXTENDED || !explicit {
                add!(egress[h], response)
            }
        }
        emit!(
            r,
            id,
            t,
            e.steps[r.pos.min(e.steps.len() - 1)].node,
            if failed && t == r.deadline {
                "deadline"
            } else if failed {
                "other_error"
            } else {
                "success"
            },
            None
        );
        if let Some(c) = router.as_mut() {
            c.record(id, t - r.start, failed)
        }
        add!(out.errors, failed as u64);
        add!(errors, failed as u64);
        interval.record(t - r.start).map_err(|e| e.to_string())?;
        hist.record(t - r.start).map_err(|e| e.to_string())?;
        free.push(id);
    }
    if s.duration_us / SEC > 10_000_000 {
        return Err("telemetry budget exceeded".into());
    }
    while bucket.sec < s.duration_us.div_ceil(SEC) || !interval.is_empty() {
        finish_bucket(
            &mut out,
            &mut interval,
            &mut bucket,
            &mut errors,
            ir,
            &nodes,
        )
    }
    out.victims = nodes.iter().map(|n| n.oom).collect();
    debug_assert!(nodes.iter().all(|n| n.in_flight == 0));
    if out.db_busy_us > 0 {
        out.db_zombie_pct = 100. * out.db_zombie_slot_us as f64 / out.db_busy_us as f64;
    }
    out.error_rate_bps = fraction(out.errors, 10000, out.requests.max(1));
    [out.p50_us, out.p95_us, out.p99_us, out.p999_us] =
        [0.5, 0.95, 0.99, 0.999].map(|q| hist.value_at_quantile(q));
    out.oom_kills = out
        .hosts
        .iter()
        .map(|m| m.oom_kill_count)
        .fold(0, u64::saturating_add);
    if let Some((i, _)) = nodes.iter().enumerate().max_by_key(|(_, n)| n.cost) {
        out.bottleneck = ir.nodes[i].name.clone()
    }
    let mut averages = vec![None; ir.nodes.len()];
    for (j, _) in autos {
        if ir.nodes[j].policy.hpa.is_some() {
            averages[j] = Some(controllers[j].average(s.duration_us, nodes[j].replicas));
            continue;
        }
        let integral: u128 = out
            .timeseries
            .iter()
            .map(|b| {
                b.active_replicas[j] as u128
                    * s.duration_us.saturating_sub(b.sec * SEC).min(SEC) as u128
            })
            .sum();
        averages[j] = Some(integral as f64 / s.duration_us.max(1) as f64);
    }
    out.cost = syssim_cost::estimate_dynamic(
        ir,
        s.duration_us,
        out.requests.saturating_sub(out.errors),
        &egress,
        &averages,
    );
    syssim_cost::usage(&mut out.cost, ir, s.duration_us, &usage);
    if out.requests > out.errors && usage.iter().any(|x| x.0 > 0) {
        out.cost.usd_per_million_success = Some(
            out.cost.monthly_usd * s.duration_us as f64
                / (730. * 3600. * (out.requests - out.errors) as f64),
        );
    } // Bill provisioned replicas, but expose available capacity at each second.
    let mut outages = std::collections::BTreeMap::<u32, Vec<&ChaosEventIr>>::new();
    for c in s.chaos_events.iter().filter(|c| c.fault == Fault::Kill) {
        outages.entry(c.target).or_default().push(c);
    }
    for (key, mut windows) in outages {
        windows.sort_by_key(|c| c.at);
        let mut windows = windows.into_iter().peekable();
        let mut unavailable = BinaryHeap::new();
        for b in &mut out.timeseries {
            let t = b.sec * SEC;
            while let Some(c) = windows.next_if(|c| c.at <= t) {
                unavailable.push((c.count.unwrap_or(u32::MAX), c.end));
            }
            while unavailable.peek().is_some_and(|&(_, end)| end <= t) {
                unavailable.pop();
            }
            if let Some(&(k, _)) = unavailable.peek() {
                let count = &mut b.active_replicas[key as usize];
                *count = count.saturating_sub(k);
            }
        }
    }
    if EXTENDED {
        syssim_cost::itemize(
            &mut out.cost,
            ir,
            &traffic,
            s.duration_us,
            out.requests - out.errors,
        );
        if ir.nodes.iter().any(|n| n.policy.agent.is_some()) {
            let a = ledger.finish(s.duration_us);
            out.cost.monthly_usd += a.agent_monthly_usd;
            if let Some(b) = &mut out.cost.breakdown {
                b.agent_monthly_usd = a.agent_monthly_usd
            }
            if out.requests > out.errors {
                out.cost.usd_per_million_success = Some(
                    out.cost.monthly_usd * s.duration_us as f64
                        / 2592e6
                        / (out.requests - out.errors) as f64
                        * 1000.,
                )
            }
            out.agent = Some(a);
        }
        if has_spot {
            out.spot = Some(pools.finish(ir, &mut out.cost))
        }
        if has_gw {
            let m = gateways.finish(s.duration_us);
            out.cost.monthly_usd += m.gateway_monthly_usd;
            if let Some(b) = &mut out.cost.breakdown {
                b.gateway_monthly_usd = m.gateway_monthly_usd
            }
            out.gateway = Some(m)
        }
        if (has_spot || has_gw) && out.requests > out.errors {
            out.cost.usd_per_million_success = Some(
                out.cost.monthly_usd * s.duration_us as f64
                    / (2592e3 * (out.requests - out.errors) as f64),
            )
        }
        token_stats.finish(&mut metrics, s.duration_us, out.cost.monthly_usd);
        if !metrics.scale_timeline.is_empty() {
            metrics.overload_window_ms = overload(ir, s, &metrics);
        }
        if let Some(c) = router {
            let price = out.cost.nodes[c.node as usize];
            c.finish(s, &mut metrics, price)
        }
        out.scale = Some(metrics);
    }
    for a in &s.assertions {
        let x = match a.metric {
            Metric::MaxLag(n) => out
                .timeseries
                .iter()
                .map(|b| b.consumer_lag[n as usize])
                .max()
                .unwrap_or(0),
            Metric::MaxReplicas(n) => out
                .timeseries
                .iter()
                .map(|b| b.active_replicas[n as usize] as u64)
                .max()
                .unwrap_or(0),
            Metric::QueueDepth => out.max_queue_depth,
            Metric::ConsumerLag => out.max_consumer_lag_us,
            Metric::DlqCount => out.dlq_count,
            Metric::PoolTimeouts => out.pool_timeouts,
            Metric::SpofCount => ir
                .nodes
                .iter()
                .filter(|n| match n.kind {
                    Service { replicas, .. } => replicas < 2,
                    PostgresCluster {
                        primary_count,
                        replica_count,
                        ..
                    } => primary_count + replica_count < 2,
                    _ => false,
                })
                .count() as u64,
            Metric::MonthlyCost => (out.cost.monthly_usd * 100.).round() as u64,
            Metric::P50 => out.p50_us,
            Metric::P95 => out.p95_us,
            Metric::Ttft => out.scale.as_ref().map_or(0, |m| m.ttft_p99_us),
            Metric::Rpo => out.scale.as_ref().map_or(0, |m| m.rpo_lost_writes),
            Metric::Blackout => out.scale.as_ref().map_or(0, |m| m.failover_blackout_ms),
            Metric::WalLag => out.max_repl_lag_us,
            Metric::Tpot => out.scale.as_ref().map_or(0, |m| m.tpot_p99_us),
            Metric::P99 => out.p99_us,
            Metric::ErrorRate => out.error_rate_bps,
            Metric::MaxRam(i) => out.hosts[i as usize].peak_ram_bytes,
            Metric::Oom(i) => out.hosts[i as usize].oom_kill_count,
            Metric::Lag(i) => nodes[i as usize].lag,
        };
        let y = a.value;
        let pass = (!matches!(a.metric, Metric::Ttft | Metric::Tpot) || x > 0)
            && match a.op {
                Op::Lt => x < y,
                Op::Le => x <= y,
                Op::Ne => x != y,
                Op::Eq => x == y,
                Op::Ge => x >= y,
                Op::Gt => x > y,
            };
        out.assertions
            .push((format!("{:?} {:?} {}", a.metric, a.op, y), x, pass))
    }
    out.pass = out.assertions.iter().all(|x| x.2);
    Ok(out)
}

/// Use the same integer arrival clock for live and simulated deterministic workloads.
pub fn schedule_times(w: &WorkloadIr, duration: u64) -> Result<Vec<u64>, String> {
    let end = if w.end_us == 0 {
        duration
    } else {
        w.end_us.min(duration)
    };
    if w.start_us >= end || w.hold_us > end - w.start_us || w.pattern == Pattern::Poisson {
        return Err("invalid live time window".into());
    }
    let mut times = vec![];
    let mut t = w.start_us;
    let mut carry = 0;
    let mut rng = Pcg64::seed_from_u64(0);
    while t < end {
        if times.len() >= 60000 {
            return Err("request limit exceeded".into());
        }
        times.push(t);
        t = next(w, t, end, &mut carry, &mut rng)
    }
    Ok(times)
}

#[cfg(test)]
mod tail_tests {
    use super::*;
    #[test]
    fn lognormal_quantiles_and_neutral_rng() {
        let mut a = Pcg64::seed_from_u64(77);
        let mut b = a.clone();
        assert_eq!(service_time(&mut a, 1000, 0.), 1000);
        assert_eq!(a.next_u64(), b.next_u64());
        let mut v: Vec<_> = (0..100000)
            .map(|_| service_time(&mut a, 1000, 0.5))
            .collect();
        assert!(v.iter().all(|x| *x == service_time(&mut b, 1000, 0.5)));
        v.sort_unstable();
        assert!((980..1020).contains(&v[50000]));
        assert!((2200..2350).contains(&v[95000]));
        assert!((3050..3350).contains(&v[99000]));
    }
}

#[test]
fn mixed_calendar_matches_heap() {
    let mut queue = Calendar::new(32);
    let mut reference = BinaryHeap::new();
    let mut rng = Pcg64::seed_from_u64(1515);
    for seq in 1..5000 {
        let event = Event {
            seq,
            at: rng.next_u64() % 32,
            id: seq as u32,
            action: (rng.next_u32() % 10) as u8,
        };
        reference.push(Reverse(event));
        queue.push(event);
        if seq % 3 != 0 {
            assert_eq!(queue.pop(), reference.pop().map(|e| e.0));
        }
    }
    while let Some(Reverse(e)) = reference.pop() {
        assert_eq!(queue.pop(), Some(e))
    }
    assert_eq!(queue.pop(), None);
}

#[test]
fn breaker_window_and_probe_epochs() {
    let b = BreakerIr {
        failure_threshold: 5000,
        min_requests: 2,
        window: 10,
        open_duration: 100,
        half_open_probes: 2,
    };
    let mut c = Circuit::default();
    c.finish(&b, 0, 0, true);
    c.finish(&b, 0, 10, false);
    assert!(c.admit(11, &b));
    c.finish(&b, 0, 11, true);
    assert!(!c.admit(110, &b));
    assert!(c.admit(111, &b) && c.admit(112, &b) && !c.admit(113, &b));
    c.finish(&b, 1, 114, true);
    c.finish(&b, 1, 115, false);
    assert!(!c.admit(213, &b));
    assert!(c.admit(214, &b) && c.admit(214, &b));
    c.finish(&b, 2, 215, false);
    assert!(!c.admit(215, &b));
    c.finish(&b, 2, 216, false);
    assert!(c.retry_at.is_none() && c.admit(216, &b));
}
