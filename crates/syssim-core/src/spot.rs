//! Translate reclaim notices to the existing replica outage clock.
use super::*;
#[derive(Debug, Default, Serialize)]
pub struct SpotMetrics {
    pub spot_reclaims_total: u64,
    pub spot_evictions_simultaneous: u64,
    pub spot_blackout_ms: u64,
    pub spot_fallback_activations: u64,
    pub spot_monthly_savings_usd: f64,
    pub spot_effective_monthly_usd: f64,
}
#[derive(Default)]
pub(super) struct Plan {
    m: SpotMetrics,
    discounts: Vec<(usize, f64)>,
}
fn covered(mut intervals: Vec<(u64, u64)>) -> u64 {
    intervals.sort_unstable();
    let mut end = 0;
    let mut sum = 0;
    for (a, b) in intervals {
        sum += b.saturating_sub(a.max(end));
        end = end.max(b)
    }
    sum
}
impl Plan {
    pub fn prepare(&mut self, ir: &SysSimIr, s: &ScenarioIr) -> ScenarioIr {
        let mut scenario = s.clone();
        let mut blackouts = vec![];
        for (i, n) in ir.nodes.iter().enumerate() {
            let (Service { replicas, .. }, Some(pool)) = (&n.kind, &n.policy.spot_pool) else {
                continue;
            };
            let total = *replicas as u64;
            let spots = (total as f64 * pool.spot_ratio).round() as u64;
            let mut premium = 0u128;
            let mut waves = s
                .chaos_events
                .iter()
                .filter(|c| c.fault == Fault::SpotReclaim && c.target == n.id)
                .collect::<Vec<_>>();
            waves.sort_by_key(|w| w.at);
            let mut ready = 0;
            for w in waves {
                let evict = w.at + pool.reclaim_notice_ms * 1000;
                if evict >= s.duration_us || spots == 0 || evict < ready {
                    continue;
                }
                let affected = (spots * w.value)
                    .div_ceil(1000000 * pool.instance_diversity as u64)
                    .min(spots);
                if affected == 0 {
                    continue;
                }
                self.m.spot_reclaims_total += affected;
                let duration = pool.node_provision_ms * 1000;
                let guarded = pool.on_demand_fallback && pool.pdb_min_available > 0;
                let minimum = if pool.pdb_percent {
                    (total * pool.pdb_min_available as u64).div_ceil(10000)
                } else {
                    pool.pdb_min_available as u64
                };
                let completion = if guarded && minimum <= total {
                    self.m.spot_fallback_activations += 1;
                    let online = w.at + duration;
                    let complete = online + pool.pod_drain_ms * 1000;
                    premium += affected as u128
                        * ((evict + duration).min(s.duration_us).saturating_sub(online)) as u128;
                    complete
                } else {
                    evict + duration
                };
                ready = evict + duration;
                if completion <= evict {
                    continue;
                }
                let end = completion.min(ready);
                self.m.spot_evictions_simultaneous =
                    self.m.spot_evictions_simultaneous.max(affected);
                if affected == total {
                    blackouts.push((evict, end.min(s.duration_us)))
                }
                scenario.chaos_events.push(ChaosEventIr {
                    at: evict,
                    end,
                    target: n.id,
                    count: Some(affected as u32),
                    fault: Fault::Kill,
                    value: 0,
                });
            }
            let discounted = (spots as f64 - premium as f64 / s.duration_us.max(1) as f64).max(0.);
            self.discounts.push((
                i,
                discounted / total.max(1) as f64 * pool.spot_discount_pct / 100.,
            ))
        }
        self.m.spot_blackout_ms = covered(blackouts) / 1000;
        scenario
    }
    pub fn finish(mut self, ir: &SysSimIr, c: &mut syssim_cost::Cost) -> SpotMetrics {
        for (i, f) in self.discounts {
            self.m.spot_monthly_savings_usd += syssim_cost::discount(c, &ir.nodes[i], f);
            self.m.spot_effective_monthly_usd += c.nodes[i]
        }
        self.m
    }
}
