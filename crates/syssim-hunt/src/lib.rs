pub mod comparison;
pub mod matrix;
pub mod pareto;
#[cfg(not(target_arch = "wasm32"))]
pub mod policy;
#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;
use serde::Serialize;
use syssim_core::run;
use syssim_ir::{NodeKindIr::*, *};
use syssim_lang::patch_node;
fn parallel<T: Send + Sync, U: Send, F: Fn(&T) -> U + Send + Sync>(items: &[T], f: F) -> Vec<U> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        items.par_iter().map(f).collect()
    }
    #[cfg(target_arch = "wasm32")]
    items.iter().map(f).collect()
}
#[derive(Clone, Serialize, Debug)]
pub struct Pick {
    pub label: String,
    pub infra: String,
    pub diff: String,
    pub monthly_usd: f64,
    pub p99_us: u64,
    pub error_rate_bps: u64,
}
#[derive(Serialize)]
pub struct Frontier {
    pub ha_n_minus_1_verified: bool,
    pub recommendations: Vec<Pick>,
    pub frontier: Vec<Pick>,
    pub evaluated: usize,
}
fn changes(ir: &SysSimIr, src: &str) -> Vec<String> {
    let mut result = vec![src.into()];
    for n in &ir.nodes {
        let mut set = |k: &str, x: String| {
            if let Some(v) = patch_node(src, &n.name, k, &x) {
                if !result.contains(&v) {
                    result.push(v)
                }
            }
        };
        match n.kind {
            Service { replicas, .. } => {
                for r in [
                    1,
                    (replicas / 2).max(1),
                    replicas.saturating_sub(1).max(1),
                    replicas + 1,
                ] {
                    if r != replicas {
                        set("replicas", r.to_string())
                    }
                }
            }
            PostgresCluster {
                replica_count,
                pool_max,
                ..
            } => {
                if replica_count > 0 {
                    set("replica_count", (replica_count - 1).to_string())
                }
                set("replica_count", (replica_count + 1).to_string());
                set("pool_max", (pool_max / 2).max(1).to_string());
                set("pool_max", (pool_max * 2).to_string())
            }
            Gateway {
                circuit_breaker,
                timeout_us,
                ..
            } => {
                set("circuit_breaker", (!circuit_breaker).to_string());
                set("timeout", format!("{}us", (timeout_us / 2).max(1)));
                set("timeout", format!("{}us", timeout_us * 2))
            }
            Redis {
                maxmemory_bytes, ..
            } => {
                set("maxmemory", format!("{}B", (maxmemory_bytes / 2).max(1)));
                set("maxmemory", format!("{}B", maxmemory_bytes * 2))
            }
            _ => (),
        }
    }
    result
}
fn diff(a: &str, b: &str) -> String {
    let mut d = "--- original.infra\n+++ optimized.infra\n".to_string();
    for (i, (x, y)) in a.lines().zip(b.lines()).enumerate() {
        if x != y {
            let j = i + 1;
            d += &format!("@@ -{j},1 +{j},1 @@\n-{x}\n+{y}\n")
        }
    }
    d
}
fn dominates(a: &Pick, b: &Pick) -> bool {
    a.monthly_usd <= b.monthly_usd
        && a.p99_us <= b.p99_us
        && a.error_rate_bps <= b.error_rate_bps
        && (a.monthly_usd < b.monthly_usd
            || a.p99_us < b.p99_us
            || a.error_rate_bps < b.error_rate_bps)
}
pub fn optimize(ir: &SysSimIr, src: &str, trials: usize) -> Result<Frontier, String> {
    optimize_safe(ir, src, trials, 1, false)
}
pub fn optimize_safe(
    ir: &SysSimIr,
    src: &str,
    trials: usize,
    floor: u32,
    n_minus_1: bool,
) -> Result<Frontier, String> {
    let floor = floor.max(if n_minus_1 { 2 } else { 1 });
    if floor > 65535 {
        return Err("min-replicas exceeds 65535".into());
    }
    if trials == 0 || ir.scenarios.is_empty() {
        return Err("positive trials and a scenario required".into());
    }
    let mut seed_src = src.to_owned();
    for n in &ir.nodes {
        if let Service { replicas, .. } = n.kind {
            if replicas < floor {
                seed_src = patch_node(&seed_src, &n.name, "replicas", &floor.to_string())
                    .ok_or("cannot enforce replica floor")?
            }
        }
    }
    let mut edits = vec![seed_src.clone()];
    for n in &ir.nodes {
        if let Service {
            replicas,
            min_replicas,
            ..
        } = n.kind
        {
            let target = floor.max(min_replicas.unwrap_or(1));
            if replicas > target {
                if let Some(p) = patch_node(&seed_src, &n.name, "replicas", &target.to_string()) {
                    if !edits.contains(&p) {
                        edits.push(p)
                    }
                }
            }
        }
    }
    for p in changes(ir, &seed_src) {
        if !edits.contains(&p) {
            edits.push(p)
        }
    }
    edits.truncate(trials.min(512));
    let singles = edits.clone();
    'outer: for x in singles.iter().skip(1) {
        if edits.len() >= trials.min(512) {
            break;
        }
        for c in changes(ir, x).into_iter().skip(1) {
            if !edits.contains(&c) {
                edits.push(c)
            }
            if edits.len() >= trials.min(512) {
                break 'outer;
            }
        }
    }
    let results = parallel(&edits, |src2| {
        let mut candidate = syssim_lang::compile(("infra", src2), None, None).ok()?;
        if candidate
            .nodes
            .iter()
            .any(|n| matches!(n.kind,Service{replicas,..} if replicas<floor))
        {
            return None;
        }
        candidate.endpoints.clone_from(&ir.endpoints);
        for (n, o) in candidate.nodes.iter_mut().zip(&ir.nodes) {
            n.usl_alpha = o.usl_alpha;
            n.usl_beta = o.usl_beta
        }
        let mut p = Pick {
            label: String::new(),
            infra: src2.clone(),
            diff: diff(src, src2),
            monthly_usd: 0.,
            p99_us: 0,
            error_rate_bps: 0,
        };
        for s in &ir.scenarios {
            let r = run(&candidate, s, s.seed).ok()?;
            if !r.pass {
                return None;
            }
            if n_minus_1 {
                for n in &candidate.nodes {
                    if let Service { replicas, .. } = n.kind {
                        let mut stressed = s.clone();
                        let mut points = vec![0, s.duration_us];
                        for c in &s.chaos_events {
                            if c.fault == Fault::Kill && c.target == n.id {
                                points.extend([c.at, c.end.min(s.duration_us)])
                            }
                        }
                        points.sort_unstable();
                        points.dedup();
                        for w in points.windows(2) {
                            let down = s
                                .chaos_events
                                .iter()
                                .filter(|c| {
                                    c.fault == Fault::Kill
                                        && c.target == n.id
                                        && c.at <= w[0]
                                        && w[0] < c.end
                                })
                                .map(|c| c.count.unwrap_or(replicas))
                                .max()
                                .unwrap_or(0);
                            stressed.chaos_events.push(ChaosEventIr {
                                at: w[0],
                                end: w[1],
                                target: n.id,
                                count: Some(down.saturating_add(1).min(replicas)),
                                ..Default::default()
                            });
                        }
                        if !run(&candidate, &stressed, s.seed).ok()?.pass {
                            return None;
                        }
                    }
                }
            }
            p.monthly_usd = p.monthly_usd.max(r.cost.monthly_usd);
            p.p99_us = p.p99_us.max(r.p99_us);
            p.error_rate_bps = p.error_rate_bps.max(r.error_rate_bps)
        }
        Some(p)
    });
    let mut all: Vec<_> = results.into_iter().flatten().collect();
    all.sort_by(|a, b| {
        a.monthly_usd
            .total_cmp(&b.monthly_usd)
            .then(a.p99_us.cmp(&b.p99_us))
            .then(a.error_rate_bps.cmp(&b.error_rate_bps))
    });
    all.dedup_by(|a, b| {
        a.monthly_usd == b.monthly_usd
            && a.p99_us == b.p99_us
            && a.error_rate_bps == b.error_rate_bps
    });
    let frontier: Vec<_> = all
        .iter()
        .filter(|b| !all.iter().any(|a| dominates(a, b)))
        .cloned()
        .collect();
    let mut recommendations = vec![];
    if !frontier.is_empty() {
        let norm = |v: f64, get: fn(&Pick) -> f64| {
            let min = frontier.iter().map(get).fold(f64::MAX, f64::min);
            let max = frontier.iter().map(get).fold(0., f64::max);
            (v - min) / (max - min).max(0.000001)
        };
        let score = |p: &Pick, weight: f64| {
            weight * norm(p.monthly_usd, |x| x.monthly_usd).powi(2)
                + norm(p.p99_us as f64, |x| x.p99_us as f64).powi(2)
                + norm(p.error_rate_bps as f64, |x| x.error_rate_bps as f64).powi(2)
        };
        for (label, w) in [
            ("Cheapest passing", -1.),
            ("Balanced", 1.),
            ("Highest safety", 0.),
        ] {
            let mut p = if w < 0. {
                frontier[0].clone()
            } else {
                frontier
                    .iter()
                    .min_by(|a, b| score(a, w).total_cmp(&score(b, w)))
                    .unwrap()
                    .clone()
            };
            p.label = label.into();
            recommendations.push(p)
        }
    }
    Ok(Frontier {
        ha_n_minus_1_verified: n_minus_1 && !frontier.is_empty(),
        frontier,
        recommendations,
        evaluated: edits.len(),
    })
}
#[derive(Clone, Copy)]
enum Axis {
    Kill(u32),
    Delay(u32),
    Load,
}
impl Axis {
    fn apply(self, s: &mut ScenarioIr, x: u32) {
        match self {
            Self::Load => {
                for w in &mut s.workloads {
                    w.rps = w.rps.saturating_mul(x).min(1000000);
                    w.peak = w.peak.saturating_mul(x).min(1000000)
                }
            }
            Self::Kill(target) => s.chaos_events.push(ChaosEventIr {
                target,
                end: s.duration_us,
                count: Some(x),
                ..Default::default()
            }),
            Self::Delay(target) => s.chaos_events.push(ChaosEventIr {
                target,
                end: s.duration_us,
                fault: Fault::Delay,
                value: x as u64 * 1000,
                ..Default::default()
            }),
        }
    }
}
#[derive(Serialize, Debug)]
pub struct Finding {
    pub fault: String,
    pub threshold: u32,
    pub seed: u64,
    pub scenario: String,
    pub adjacent_pass: bool,
}
fn counterexample(i: &SysSimIr, s: &ScenarioIr, fault: &str) -> String {
    let mut text = format!(
        "scenario counterexample {{\n  seed: {} duration: {}us\n",
        s.seed, s.duration_us
    );
    for w in &s.workloads {
        let extra = match w.pattern {
            Pattern::Spike => format!(" {}rps hold {}us", w.peak, w.hold_us),
            Pattern::Ramp => format!(" {}rps", w.peak),
            _ => String::new(),
        };
        text += &format!(
            "  workload {} window {}us..{}us {} {}rps{extra}\n",
            i.endpoints[w.target as usize].path,
            w.start_us,
            w.end_us,
            format!("{:?}", w.pattern).to_lowercase(),
            w.rps
        )
    }
    if !s.chaos_events.is_empty() {
        text += &format!("  chaos at 0us {fault}\n")
    }
    for a in &s.assertions {
        let (k, u) = match a.metric {
            Metric::P50 => ("p50".into(), "us"),
            Metric::P95 => ("p95".into(), "us"),
            Metric::P99 => ("p99".into(), "us"),
            Metric::ErrorRate => ("error_rate".into(), "%"),
            Metric::MaxLag(n) => (format!("{}.max_lag", i.nodes[n as usize].name), ""),
            Metric::MaxReplicas(n) => (format!("{}.max_replicas", i.nodes[n as usize].name), ""),
            Metric::QueueDepth => ("max_queue_depth".into(), ""),
            Metric::ConsumerLag => ("max_consumer_lag_us".into(), ""),
            Metric::DlqCount => ("dlq_count".into(), ""),
            Metric::Ttft => ("ttft_p99".into(), "us"),
            Metric::Tpot => ("tpot_p99".into(), "us"),
            Metric::WalLag => ("max_replication_lag".into(), "us"),
            Metric::Blackout => ("failover_blackout_ms".into(), "count"),
            Metric::Rpo => ("rpo_lost_writes".into(), "count"),
            Metric::PoolTimeouts => ("pool_timeouts".into(), ""),
            Metric::SpofCount => ("spof_count".into(), ""),
            Metric::MonthlyCost => ("monthly_cost".into(), "usd"),
            Metric::Oom(h) => (format!("{}.oom_kills", i.hosts[h as usize].name), ""),
            Metric::MaxRam(h) => (format!("{}.max_ram", i.hosts[h as usize].name), "B"),
            Metric::Lag(n) => (format!("{}.max_repl_lag", i.nodes[n as usize].name), "us"),
        };
        let op = match a.op {
            Op::Eq => "==",
            Op::Ne => "!=",
            Op::Lt => "<",
            Op::Le => "<=",
            Op::Gt => ">",
            Op::Ge => ">=",
        };
        let value = if matches!(u, "%" | "usd") {
            format!(
                "{}.{:02}{}",
                a.value / 100,
                a.value % 100,
                if u == "%" { "%" } else { "" }
            )
        } else {
            format!("{}{u}", a.value)
        };
        text += &format!("  assert {k} {op} {value}\n")
    }
    text + "}\n"
}
pub fn hunt(ir: &SysSimIr, budget: usize) -> Result<Vec<Finding>, String> {
    let mut base = ir.scenarios.first().ok_or("scenario required")?.clone();
    base.chaos_events.clear();
    if budget < 2 || base.assertions.is_empty() {
        return Err("hunt needs assertions and at least two trials".into());
    }
    if !run(ir, &base, base.seed)?.pass {
        return Err("baseline already fails without faults".into());
    }
    let mut axes = vec![];
    for n in &ir.nodes {
        if let Service { replicas, .. } = n.kind {
            axes.push((Axis::Kill(n.id), 0, replicas))
        }
    }
    for l in ir.links.iter().rev() {
        axes.push((Axis::Delay(l.id), 0, 500))
    }
    axes.push((Axis::Load, 1, 4));
    for n in &ir.nodes {
        if let PostgresCluster {
            primary_count,
            replica_count,
            ..
        } = n.kind
        {
            axes.push((Axis::Kill(n.id), 0, primary_count + replica_count))
        }
    }
    let mut jobs = vec![];
    let mut id = 1;
    for (a, lo, hi) in axes {
        if id >= budget {
            break;
        }
        let count = (hi - lo).ilog2() as usize + 3;
        let end = (id + count).min(budget);
        jobs.push((a, lo, hi, id, end));
        id = end
    }
    let results = parallel(
        &jobs,
        |&(axis, mut lo, mut hi, start, end)| -> Result<Option<Finding>, String> {
            let trial = |x, seed| {
                let mut s = base.clone();
                s.seed = seed;
                axis.apply(&mut s, x);
                s
            };
            let mut failing = None;
            let mut spent = 0;
            for j in start..end {
                let x = if j == start {
                    hi
                } else if hi - lo > 1 {
                    lo + (hi - lo) / 2
                } else {
                    break;
                };
                spent += 1;
                let s = trial(x, base.seed.wrapping_add(j as u64));
                if run(ir, &s, s.seed)?.pass {
                    if j == start {
                        return Ok(None);
                    }
                    lo = x
                } else {
                    hi = x;
                    failing = Some(s)
                }
            }
            let Some(s) = failing else { return Ok(None) };
            let adjacent_pass = if hi - lo == 1 && spent < end - start {
                let mut prev = base.clone();
                prev.seed = s.seed;
                if lo > 0 {
                    axis.apply(&mut prev, lo)
                }
                run(ir, &prev, s.seed)?.pass
            } else {
                false
            };
            let fault = match axis {
                Axis::Kill(n) => format!("kill {} count {hi}", ir.nodes[n as usize].name),
                Axis::Delay(l) => format!("delay {} {hi}ms", ir.links[l as usize].name),
                Axis::Load => format!("load {hi}x"),
            };
            Ok(Some(Finding {
                scenario: counterexample(ir, &s, &fault),
                fault,
                threshold: hi,
                seed: s.seed,
                adjacent_pass,
            }))
        },
    );
    let mut found = results
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect::<Vec<_>>();
    found.sort_by_key(|x| !x.adjacent_pass);
    Ok(found)
}
pub mod capacity;
