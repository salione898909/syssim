//! Bounded deterministic sample without replacement. No holdouts or remote calls.
use serde::Serialize;
use syssim_ir::{NodeKindIr::*, SysSimIr};
#[derive(Clone, Debug, Serialize)]
pub struct Point {
    pub link_billing: Vec<String>,
    pub network_usd: f64,
    pub replicas: u32,
    pub pool_max: u32,
    pub max_inflight: u32,
    pub monthly_usd: f64,
    pub p99_us: u64,
    pub ttft_p99_us: u64,
    pub latency_us: u64,
    pub error_bps: u64,
    pub pass: bool,
    pub verdict: &'static str,
}
#[derive(Serialize)]
pub struct Search {
    pub confidence: String,
    pub objective: &'static str,
    pub evaluated: usize,
    pub budget: usize,
    pub search_space: usize,
    pub frontier: Vec<Point>,
    pub candidates: Vec<Point>,
    pub cheapest_passing: Option<Point>,
    pub lowest_latency: Point,
    #[serde(skip)]
    pub best: Option<String>,
}
fn axis(value: Option<&str>, default: Vec<u32>) -> Result<Vec<u32>, String> {
    let Some(s) = value else { return Ok(default) };
    let num = |t: &str| {
        t.parse::<u32>()
            .ok()
            .filter(|x| (1..=65535).contains(x))
            .ok_or("expected 1..65535")
    };
    let mut vals = Vec::new();
    for token in s.split(',') {
        if let Some((lo, hi)) = token.split_once("..") {
            let (lo, hi) = (num(lo)?, num(hi)?);
            if hi < lo || hi - lo >= 4096 {
                return Err("invalid search range".into());
            }
            vals.extend(lo..=hi)
        } else {
            vals.push(num(token)?);
        }
        if vals.len() > 4096 {
            return Err("search dimension too large".into());
        }
    }
    vals.sort_unstable();
    vals.dedup();
    Ok(vals)
}
fn dominates(a: &Point, b: &Point) -> bool {
    a.monthly_usd <= b.monthly_usd
        && a.latency_us <= b.latency_us
        && a.error_bps <= b.error_bps
        && (a.monthly_usd < b.monthly_usd
            || a.latency_us < b.latency_us
            || a.error_bps < b.error_bps)
}
pub fn search(
    ir: &SysSimIr,
    src: &str,
    budget: usize,
    axes: [Option<&str>; 3],
) -> Result<Search, String> {
    if !(1..=512).contains(&budget) || ir.scenarios.is_empty() {
        return Err("expected a scenario and budget 1..512".into());
    }
    let svc = ir
        .nodes
        .iter()
        .find(|n| matches!(n.kind, Service { .. }) && n.policy.gpu.is_none());
    let db = ir
        .nodes
        .iter()
        .find(|n| matches!(n.kind, PostgresCluster { .. }));
    let gpu = ir.nodes.iter().any(|n| n.policy.gpu.is_some());
    if (svc.is_none() && (axes[0].is_some() || axes[2].is_some()))
        || (db.is_none() && axes[1].is_some())
    {
        return Err("requested axis missing from topology".into());
    }
    let defaults = svc.map_or(vec![0], |n| {
        if let Service { replicas, .. } = n.kind {
            (1..=replicas.clamp(4, 32)).collect()
        } else {
            vec![]
        }
    });
    let rs = axis(axes[0], defaults)?;
    let ps = axis(
        axes[1],
        if db.is_some() {
            vec![1, 2, 4, 8, 16, 32]
        } else {
            vec![0]
        },
    )?;
    let caps = axis(axes[2], vec![svc.map_or(0, |n| n.policy.max_inflight)])?;
    let options: Vec<_> = ir
        .nodes
        .iter()
        .flat_map(|n| &n.policy.billing)
        .filter(|b| b.alternative.is_some())
        .collect();
    if options.len() > 16 {
        return Err("at most 16 billing alternatives".into());
    }
    let variants = 1usize << options.len();
    let size = rs
        .len()
        .checked_mul(ps.len())
        .and_then(|v| v.checked_mul(caps.len()))
        .and_then(|v| v.checked_mul(variants))
        .ok_or("grid overflow")?;
    let mut points = vec![];
    let mut best = None;
    let mut cheapest: Option<Point> = None;
    // Coprime stride visits each grid coordinate once, starting at the smallest footprint.
    let mut stride = (((ir.scenarios[0].seed ^ 0x9e3779b9) as usize) % size).max(1);
    loop {
        let (mut a, mut b) = (size, stride);
        while b > 0 {
            (a, b) = (b, a % b)
        }
        if a == 1 {
            break;
        }
        stride += 1
    }
    for index in 0..size.min(budget) {
        let j = (index as u64 * stride as u64 % size as u64) as usize;
        let mask = j % variants;
        let j = j / variants;
        let replicas = rs[j % rs.len()];
        let pool_max = ps[j / rs.len() % ps.len()];
        let max_inflight = caps[j / rs.len() / ps.len()];
        let mut text = src.to_owned();
        let mut link_billing = vec![];
        for (idx, bill) in options.iter().enumerate() {
            let link = &ir.links[bill.link as usize].name;
            let tier = if mask & (1 << idx) == 0 {
                &bill.tier
            } else {
                let alt = bill.alternative.as_ref().unwrap();
                text = syssim_lang::patch_node(&text, link, "link_billing", alt)
                    .ok_or("billing patch failed")?;
                alt
            };
            link_billing.push(format!("{link}={tier}"));
        }
        for (node, key, x) in [
            (svc, "replicas", replicas),
            (db, "pool_max", pool_max),
            (svc, "max_inflight", max_inflight),
        ] {
            if let Some(n) = node.filter(|_| x > 0) {
                text = syssim_lang::patch_node(&text, &n.name, key, &x.to_string())
                    .ok_or("unpatchable field")?;
            }
        }
        let Ok(mut candidate) = syssim_lang::compile(("candidate", &text), None, None) else {
            continue;
        };
        // Preserve profile-derived distributions, USL and endpoint costs.
        for (n, old) in candidate.nodes.iter_mut().zip(&ir.nodes) {
            n.usl_alpha = old.usl_alpha;
            n.usl_beta = old.usl_beta;
            n.policy.writes.clone_from(&old.policy.writes);
            n.policy.gpu.clone_from(&old.policy.gpu);
        }
        candidate.endpoints.clone_from(&ir.endpoints);
        let mut p = Point {
            link_billing,
            network_usd: 0.,
            replicas,
            pool_max,
            max_inflight,
            monthly_usd: 0.,
            p99_us: 0,
            ttft_p99_us: 0,
            latency_us: 0,
            error_bps: 0,
            pass: true,
            verdict: "PASS",
        };
        for s in &ir.scenarios {
            let report = syssim_core::run(&candidate, s, s.seed)?;
            p.pass &= report.pass;
            if report.cost.monthly_usd >= p.monthly_usd {
                p.network_usd = report.cost.egress_usd;
                p.monthly_usd = report.cost.monthly_usd;
            }
            p.p99_us = p.p99_us.max(report.p99_us);
            p.error_bps = p.error_bps.max(report.error_rate_bps);
            if let Some(m) = report.scale {
                p.ttft_p99_us = p.ttft_p99_us.max(m.ttft_p99_us)
            }
        }
        p.latency_us = if gpu { p.ttft_p99_us } else { p.p99_us };
        if !p.pass {
            p.verdict = "FAIL"
        }
        if p.pass
            && cheapest.as_ref().is_none_or(|b| {
                (p.monthly_usd, p.latency_us, p.error_bps)
                    < (b.monthly_usd, b.latency_us, b.error_bps)
            })
        {
            cheapest = Some(p.clone());
            best = Some(text)
        }
        points.push(p);
    }
    let lowest = points
        .iter()
        .min_by(|a, b| {
            a.latency_us
                .cmp(&b.latency_us)
                .then(a.monthly_usd.total_cmp(&b.monthly_usd))
        })
        .ok_or("no valid configurations in sample")?
        .clone();
    let mut frontier: Vec<_> = points
        .iter()
        .filter(|b| !points.iter().any(|a| dominates(a, b)))
        .cloned()
        .collect();
    frontier.sort_by(|a, b| {
        a.monthly_usd
            .total_cmp(&b.monthly_usd)
            .then(a.latency_us.cmp(&b.latency_us))
    });
    Ok(Search {
        confidence: ir.confidence().into(),
        objective: if gpu { "ttft_p99_us" } else { "p99_us" },
        budget,
        search_space: size,
        evaluated: points.len(),
        frontier,
        candidates: points,
        cheapest_passing: cheapest,
        lowest_latency: lowest,
        best,
    })
}
impl Search {
    pub fn markdown(&self) -> String {
        let describe = |p: &Point| {
            format!(
                "{} replicas, pool {}, cap {}, USD {:.2}, {} us ({})",
                p.replicas, p.pool_max, p.max_inflight, p.monthly_usd, p.latency_us, p.verdict
            )
        };
        let mut s=format!("# Cost and SLO frontier\n\nConfidence: {}. Evaluated {} of {} combinations.\n\nCheapest passing — {}\n\nLowest latency — {}\n\nReplicas | Pool | Cap | Monthly USD | {} | Error bps | Verdict\n---:|---:|---:|---:|---:|---:|---\n",self.confidence,self.evaluated,self.search_space,self.cheapest_passing.as_ref().map_or("none".into(),describe),describe(&self.lowest_latency),self.objective);
        for p in &self.frontier {
            s += &format!(
                "{} | {} | {} | {:.2} | {} | {} | {}\n",
                p.replicas,
                p.pool_max,
                p.max_inflight,
                p.monthly_usd,
                p.latency_us,
                p.error_bps,
                p.verdict
            )
        }
        s
    }
    pub fn html(&self) -> String {
        let data = serde_json::to_string(self).unwrap().replace('<', "\\u003c");
        include_str!("pareto.html").replace("DATA_HERE", &data)
    }
}
