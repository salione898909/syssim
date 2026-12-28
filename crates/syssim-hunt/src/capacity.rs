//! Scale the first scenario's base traffic while keeping its relative mix and windows.
use serde::Serialize;
use syssim_ir::*;
#[derive(Serialize)]
pub struct Point {
    pub rps: u32,
    pub p50_us: u64,
    pub p99_us: u64,
    pub error_bps: u64,
    pub peak_replicas: u32,
    pub monthly_usd: f64,
    pub pass: bool,
    pub bottleneck: String,
    pub failure: Option<String>,
}
#[derive(Serialize)]
pub struct Curve {
    pub max_sustainable_rps: Option<u32>,
    pub first_failure_rps: Option<u32>,
    pub bottleneck: Option<String>,
    pub first_failing_metric: Option<String>,
    pub rows: Vec<Point>,
}
impl Curve {
    pub fn markdown(&self) -> String {
        let mut out=format!("# Capacity curve\n\nMaximum sustainable RPS within range **{}**. First bottleneck **{}**. First failing metric **{}**.\n\nRPS | p50 | p99 | Error bps | Peak Replicas | Monthly Cost | Status\n---:|---:|---:|---:|---:|---:|---\n",self.max_sustainable_rps.map_or("none".into(),|x|x.to_string()),self.bottleneck.as_deref().unwrap_or("none"),self.first_failing_metric.as_deref().unwrap_or("none"));
        for p in &self.rows {
            out += &format!(
                "{} | {} us | {} us | {} | {} | ${:.2} | {}\n",
                p.rps,
                p.p50_us,
                p.p99_us,
                p.error_bps,
                p.peak_replicas,
                p.monthly_usd,
                if p.pass { "PASS" } else { "FAIL" }
            )
        }
        out
    }
}
fn measure(i: &SysSimIr, base: &ScenarioIr, rps: u32) -> Result<Point, String> {
    let mut s = base.clone();
    let ref_rate = s.workloads.first().ok_or("missing workload")?.rps.max(1);
    for w in &mut s.workloads {
        for v in [&mut w.rps, &mut w.peak] {
            if *v != 0 {
                let x = (*v as u64 * rps as u64 + ref_rate as u64 / 2) / ref_rate as u64;
                if x > 10_000_000 {
                    return Err("scaled traffic exceeds limit".into());
                }
                *v = x.max(1) as u32;
            }
        }
    }
    s.workloads[0].rps = rps;
    let r = syssim_core::run(i, &s, s.seed)?;
    let failure = r.assertions.iter().position(|x| !x.2).map(|k| {
        match s.assertions[k].metric {
            Metric::ErrorRate => "error_rate",
            Metric::Oom(_) => "oom_kills",
            Metric::MonthlyCost => "monthly_cost",
            Metric::MaxRam(_) => "max_ram",
            Metric::MaxLag(_) => "max_lag",
            Metric::MaxReplicas(_) => "max_replicas",
            Metric::Lag(_) => "max_repl_lag",
            Metric::QueueDepth => "max_queue_depth",
            Metric::ConsumerLag => "max_consumer_lag_us",
            Metric::DlqCount => "dlq_count",
            Metric::Ttft => "ttft_p99",
            Metric::Tpot => "tpot_p99",
            Metric::WalLag => "max_replication_lag",
            Metric::Blackout => "failover_blackout_ms",
            Metric::Rpo => "rpo_lost_writes",
            Metric::PoolTimeouts => "pool_timeouts",
            Metric::SpofCount => "spof_count",
            Metric::P50 => "p50",
            Metric::P95 => "p95",
            Metric::P99 => "p99",
        }
        .to_string()
    });
    let mut bottleneck = r.bottleneck;
    if r.shed > 0 {
        if let Some(n) = i
            .nodes
            .iter()
            .find(|n| matches!(n.kind, NodeKindIr::Gateway { .. }))
        {
            bottleneck = n.name.clone()
        }
    }
    Ok(Point {
        rps,
        p50_us: r.p50_us,
        p99_us: r.p99_us,
        error_bps: r.error_rate_bps,
        peak_replicas: r
            .timeseries
            .iter()
            .flat_map(|b| b.active_replicas.iter())
            .copied()
            .max()
            .unwrap_or(0),
        monthly_usd: r.cost.monthly_usd,
        pass: r.pass,
        bottleneck,
        failure,
    })
}
pub fn run(i: &SysSimIr, min: u32, max: u32, steps: usize) -> Result<Curve, String> {
    if min == 0
        || max <= min
        || max > 1_000_000
        || !(2..=256).contains(&steps)
        || steps > 1 + (max - min) as usize
    {
        return Err("require 1 <= min < max <= 1000000 and 2..256 distinct levels".into());
    }
    let s = i.scenarios.first().ok_or("missing scenario")?;
    if s.assertions.is_empty() {
        return Err("capacity requires SLA assertions".into());
    }
    let mut rows = std::collections::BTreeMap::new();
    for k in 0..steps {
        let x = min + ((max - min) as u64 * k as u64 / (steps - 1) as u64) as u32;
        rows.insert(x, measure(i, s, x)?);
    }
    // The highest passing sample anchors the search, even for a minimum-load SLA.
    let mut lo = rows.values().rev().find(|p| p.pass).map(|p| p.rps);
    if let Some(mut l) = lo {
        let mut h = rows.values().find(|p| p.rps > l).map_or(l, |p| p.rps);
        while h - l > 1 {
            let mid = l + (h - l) / 2;
            let p = measure(i, s, mid)?;
            if p.pass {
                l = mid
            } else {
                h = mid
            }
            rows.insert(mid, p);
        }
        lo = Some(l);
    }
    let first = rows.values().find(|p| !p.pass && p.rps > lo.unwrap_or(0));
    Ok(Curve {
        max_sustainable_rps: lo,
        first_failure_rps: first.map(|p| p.rps),
        bottleneck: first.map(|p| p.bottleneck.clone()),
        first_failing_metric: first.and_then(|p| p.failure.clone()),
        rows: rows.into_values().collect(),
    })
}
