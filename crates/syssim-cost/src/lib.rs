pub mod pricing;
use serde::Serialize;
use syssim_ir::{NodeKindIr::*, *};
#[derive(Default, Debug, Serialize)]
pub struct Cost {
    #[serde(flatten)]
    pub breakdown: Option<Breakdown>,
    pub hosts: Vec<f64>,
    pub nodes: Vec<f64>,
    pub egress_usd: f64,
    pub monthly_usd: f64,
    pub usd_per_million_success: Option<f64>,
}
const MONTH: f64 = 730.0;
const GIB: f64 = 1073741824.0;
fn cents(x: f64) -> f64 {
    let v = (x * 100.).round() / 100.;
    if v == 0. {
        0.
    } else {
        v
    }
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
        let fee = if let Some(g) = &n.policy.gpu {
            cents(g.usd_hour * (g.gpu_count + g.prefill_gpus) as f64 * MONTH)
        } else {
            cents(
                hourly
                    * MONTH
                    * pricing::factor(&h.region)
                    * n.policy.cells.as_ref().map_or(1., |x| x.cells as f64),
            )
        };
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

#[derive(Debug, Default, Serialize)]
pub struct Breakdown {
    pub gateway_monthly_usd: f64,
    pub spot_monthly_savings_usd: f64,
    pub agent_monthly_usd: f64,
    pub compute_monthly_usd: f64,
    pub gpu_monthly_usd: f64,
    pub monthly_transfer_gb: f64,
    pub network_cross_az_usd: f64,
    pub network_cross_region_usd: f64,
    pub network_nat_usd: f64,
    pub network_egress_usd: f64,
    pub network_cdn_usd: f64,
}
pub fn itemize(c: &mut Cost, ir: &SysSimIr, bytes: &[u128], duration: u64, success: u64) {
    let gpu = cents(
        ir.nodes
            .iter()
            .filter(|n| n.policy.gpu.is_some())
            .map(|n| c.nodes[n.id as usize])
            .sum(),
    );
    let mut b = Breakdown {
        gpu_monthly_usd: gpu,
        compute_monthly_usd: cents(c.monthly_usd - gpu - c.egress_usd),
        network_egress_usd: c.egress_usd,
        ..Default::default()
    };
    for n in &ir.nodes {
        for bill in &n.policy.billing {
            let gb = bytes[bill.link as usize] as f64 * 2592. / duration.max(1) as f64;
            b.monthly_transfer_gb += gb;
            let (slot, rate) = match bill.tier.as_str() {
                "cross_az" => (&mut b.network_cross_az_usd, 0.01),
                "cross_region" => (&mut b.network_cross_region_usd, 0.02),
                "nat_gateway" => (&mut b.network_nat_usd, 0.045),
                "internet_egress" => (&mut b.network_egress_usd, 0.09),
                "cdn_egress" => (&mut b.network_cdn_usd, 0.008),
                _ => continue,
            };
            *slot += gb * rate;
            c.hosts[n.host_id as usize] += gb * rate;
        }
    }
    let mut network = 0.;
    for amount in [
        &mut b.network_cross_az_usd,
        &mut b.network_cross_region_usd,
        &mut b.network_nat_usd,
        &mut b.network_egress_usd,
        &mut b.network_cdn_usd,
    ] {
        *amount = cents(*amount);
        network += *amount;
    }
    c.egress_usd = cents(network);
    c.monthly_usd = cents(b.compute_monthly_usd + gpu + c.egress_usd);
    for v in &mut c.hosts {
        *v = cents(*v)
    }
    if success > 0 {
        c.usd_per_million_success =
            Some(c.monthly_usd * duration as f64 / (730. * 3600. * success as f64))
    }
    c.breakdown = Some(b)
}

pub fn turn(a: &AgentWorkflow, prompt: u64, prefix: u64) -> f64 {
    let reused = prompt as f64 * prefix as f64 / 10000.;
    ((prompt as f64 - reused) * a.input + reused * a.cached + a.tokens as f64 * a.output) / 1e6
}
pub fn provider_fee(p: &Provider, input: u64, output: u64) -> f64 {
    let fee = (input as f64 * p.input_usd_per_1m + output as f64 * p.output_usd_per_1m) / 1e6;
    if fee == 0. {
        0.
    } else {
        fee
    }
}
pub fn discount(c: &mut Cost, node: &NodeIr, fraction: f64) -> f64 {
    let rate = &mut c.nodes[node.id as usize];
    let saving = cents(*rate * fraction.clamp(0., 1.));
    *rate = cents(*rate - saving);
    let host = &mut c.hosts[node.host_id as usize];
    *host = cents(*host - saving);
    c.monthly_usd = cents(c.monthly_usd - saving);
    if let Some(b) = &mut c.breakdown {
        b.compute_monthly_usd = cents(b.compute_monthly_usd - saving);
        b.spot_monthly_savings_usd = cents(b.spot_monthly_savings_usd + saving)
    }
    saving
}
