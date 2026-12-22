pub mod pricing;
use serde::Serialize;
use syssim_ir::{NodeKindIr::*, *};
#[derive(Default, Debug, Serialize)]
pub struct Cost {
    pub hosts: Vec<f64>,
    pub nodes: Vec<f64>,
    pub egress_usd: f64,
    pub monthly_usd: f64,
    pub usd_per_million_success: Option<f64>,
}
const MONTH: f64 = 730.0;
const GIB: f64 = 1073741824.0;
fn cents(x: f64) -> f64 {
    (x * 100.).round() / 100.
}
pub fn estimate(ir: &SysSimIr, duration_us: u64, success: u64, egress: &[u64]) -> Cost {
    estimate_dynamic(ir, duration_us, success, egress, &[])
}
pub fn estimate_dynamic(
    ir: &SysSimIr,
    duration_us: u64,
    success: u64,
    egress: &[u64],
    average: &[Option<f64>],
) -> Cost {
    let mut c = Cost::default();
    let months = MONTH * 3600e6 / duration_us.max(1) as f64;
    for h in &ir.hosts {
        let r = pricing::catalog(&h.cloud);
        let k = pricing::factor(&h.region);
        let network = cents(
            egress.get(h.id as usize).copied().unwrap_or_default() as f64 / GIB * months * r.6 * k,
        );
        c.egress_usd += network;
        c.hosts.push(
            cents((h.cpu_cores as f64 * r.0 + h.ram_bytes as f64 / GIB * r.1) * MONTH * k)
                + network,
        )
    }
    for n in &ir.nodes {
        let h = &ir.hosts[n.host_id as usize];
        let r = pricing::catalog(&h.cloud);
        let hourly = match n.kind {
            Service {
                base_mem_bytes,
                replicas,
                ..
            } => {
                average
                    .get(n.id as usize)
                    .copied()
                    .flatten()
                    .unwrap_or(replicas as f64)
                    * (r.0 + base_mem_bytes as f64 / GIB * r.1)
            }
            Redis {
                maxmemory_bytes, ..
            } => maxmemory_bytes as f64 / GIB * r.2,
            PostgresCluster {
                primary_count,
                replica_count,
                max_iops,
                ..
            } => {
                primary_count as f64 * r.3
                    + replica_count as f64 * r.4
                    + max_iops as f64 * (primary_count + replica_count) as f64 * r.5 / MONTH
            }
            Cdn { .. } | ExternalApi { .. } => 0.,
            ObjectStore { storage_gb, .. } => storage_gb as f64 * 0.023 / MONTH,
            Gateway { .. } | Queue { .. } => r.0,
        };
        let hourly =
            hourly + n.engine.retention_gb as f64 * 0.023 / MONTH + n.engine.vram_gb as f64 * 0.05;
        let fee = cents(hourly * MONTH * pricing::factor(&h.region));
        c.nodes.push(fee);
        c.hosts[n.host_id as usize] += fee
    }
    c.hosts.iter_mut().for_each(|x| *x = cents(*x));
    c.egress_usd = cents(c.egress_usd);
    c.monthly_usd = cents(c.hosts.iter().sum());
    if success > 0 {
        c.usd_per_million_success = Some(c.monthly_usd * 1e6 / (months * success as f64))
    }
    c
}
#[test]
fn monthly() {
    let mut i = SysSimIr::default();
    i.hosts.push(HostIr {
        cpu_cores: 1,
        ram_bytes: 1 << 30,
        ..Default::default()
    });
    let cost = |i: &SysSimIr| estimate(i, 1_000_000, 1, &[]).monthly_usd;
    assert_eq!(cost(&i), 28.11);
    i.hosts[0].ram_bytes *= 2;
    assert!(cost(&i) > 28.11);
    i.nodes.push(NodeIr::default());
    let a = cost(&i);
    if let Service { replicas, .. } = &mut i.nodes[0].kind {
        *replicas += 1
    }
    assert!(cost(&i) > a);
    assert!(estimate(&i, 10, 0, &[]).usd_per_million_success.is_none())
}

pub fn usage(c: &mut Cost, ir: &SysSimIr, duration: u64, calls: &[(u64, u64)]) {
    for (i, &(requests, bytes)) in calls.iter().enumerate() {
        let rate = match ir.nodes[i].kind {
            Service { .. } if ir.nodes[i].engine.ttft_ms > 0 => {
                requests as f64 * ir.nodes[i].engine.cost_per_1m_tokens / 1e6
            }
            Cdn { .. } => bytes as f64 / GIB * 0.085 + requests as f64 * 0.000001,
            ObjectStore {
                egress_per_gb_cents,
                ..
            } => bytes as f64 / GIB * egress_per_gb_cents as f64 / 100.,
            ExternalApi {
                cost_per_1k_calls_cents,
                ..
            } => requests as f64 * cost_per_1k_calls_cents as f64 / 100000.,
            _ => continue,
        };
        let fee = cents(rate * MONTH * 3600e6 / duration.max(1) as f64);
        c.nodes[i] += fee;
        c.hosts[ir.nodes[i].host_id as usize] += fee;
        c.monthly_usd = cents(c.monthly_usd + fee);
    }
}
