//! Dual buckets per gateway and provider. Retry events use the simulation clock.
use super::*;
use std::collections::BTreeMap;
#[derive(Debug, Default, Serialize)]
pub struct Usage {
    pub requests: u64,
    pub tokens: u64,
    pub usd: f64,
    pub attempts: u64,
    pub throttles: u64,
    pub overloads: u64,
}
#[derive(Debug, Default, Serialize)]
pub struct GatewayMetrics {
    pub gateway_requests_total: u64,
    pub gateway_semantic_cache_hits: u64,
    pub gateway_429_throttles: u64,
    pub gateway_529_overloads: u64,
    pub gateway_fallback_routed: u64,
    pub gateway_breaker_skips: u64,
    pub gateway_retries: u64,
    pub gateway_deadline_aborts: u64,
    pub gateway_interactive_p99_ms: f64,
    pub gateway_batch_p99_ms: f64,
    pub gateway_provider_breakdown: BTreeMap<String, Usage>,
    pub gateway_monthly_usd: f64,
    pub gateway_fallback_cost_surge_pct: f64,
}
struct Backend {
    last: u64,
    rpm: f64,
    tpm: f64,
    failures: u32,
    open_until: u64,
}
impl Backend {
    fn new(p: &Provider) -> Self {
        Self {
            last: 0,
            rpm: p.rpm_limit as f64,
            tpm: p.tpm_limit as f64,
            failures: 0,
            open_until: 0,
        }
    }
    fn reserve(&mut self, p: &Provider, t: u64, tokens: u64, reserve: f64) -> u64 {
        let elapsed = (t - self.last) as f64 / 60e6;
        self.last = t;
        let mut wait = 0.;
        for (budget, limit, charge) in [
            (&mut self.rpm, p.rpm_limit, 1),
            (&mut self.tpm, p.tpm_limit, tokens),
        ] {
            if limit == 0 {
                continue;
            }
            let capacity = limit as f64;
            *budget = (*budget + capacity * elapsed).min(capacity);
            let required = charge as f64 + capacity * reserve;
            if required > capacity {
                return u64::MAX;
            }
            wait = f64::max(wait, ((required - *budget) * 60e6 / capacity).ceil());
        }
        if wait > 0. {
            return wait as u64;
        }
        if p.rpm_limit > 0 {
            self.rpm -= 1.
        }
        if p.tpm_limit > 0 {
            self.tpm -= tokens as f64
        }
        0
    }
}
#[derive(Default)]
pub(super) struct Gateways {
    providers: BTreeMap<(u32, usize), Backend>,
    pending: BTreeMap<u32, (u64, u64, u32)>,
    m: GatewayMetrics,
    latency: [Option<Histogram<u64>>; 2],
    primary: f64,
    spent: f64,
}
pub(super) enum Decision {
    Retry(u64),
    Done(u64, bool),
}
impl Gateways {
    pub fn cancel(&mut self, id: u32) {
        self.pending.remove(&id);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn route(
        &mut self,
        config: &LlmGateway,
        key: u32,
        id: u32,
        e: &EndpointIr,
        r: &Request,
        t: u64,
        arrival: Option<&Arrival>,
        rng: &mut Pcg64,
    ) -> Decision {
        let call = config.calls.iter().find(|c| c.endpoint == e.id);
        let batch = call.map_or_else(|| e.path.contains("batch"), |c| c.batch);
        let input = arrival
            .and_then(|a| a.prompt_tokens)
            .unwrap_or_else(|| call.map_or(512, |c| c.prompt)) as u64;
        let output = arrival
            .and_then(|a| a.output_tokens)
            .unwrap_or_else(|| call.map_or(128, |c| c.output)) as u64;
        let (start, until, retries) = self.pending.remove(&id).unwrap_or_else(|| {
            self.m.gateway_requests_total += 1;
            let deadline = if config.deadline_ms == 0 {
                60000
            } else {
                config.deadline_ms
            };
            (
                t,
                r.deadline.min(r.start.saturating_add(deadline * 1000)),
                0,
            )
        });
        let mut at = t;
        let mut success = false;
        if retries == 0
            && chance(
                rng,
                (config.semantic_cache_hit_rate * 10000.).round() as u32,
            )
        {
            self.m.gateway_semantic_cache_hits += 1;
            at += config.cache_hit_ms * 1000;
            success = true
        } else if t < until {
            let mut wait = u64::MAX;
            for (j, p) in config.providers.iter().enumerate() {
                let b = self
                    .providers
                    .entry((key, j))
                    .or_insert_with(|| Backend::new(p));
                let usage = self
                    .m
                    .gateway_provider_breakdown
                    .entry(p.name.clone())
                    .or_default();
                if t < b.open_until {
                    self.m.gateway_breaker_skips += 1;
                    wait = wait.min(b.open_until - t);
                    continue;
                }
                usage.attempts += 1;
                let quota = b.reserve(
                    p,
                    t,
                    input + output,
                    if batch {
                        config.interactive_reserve_pct / 100.
                    } else {
                        0.
                    },
                );
                if quota != 0 {
                    self.m.gateway_429_throttles += 1;
                    usage.throttles += 1;
                    wait = wait.min(if config.honor_retry_after {
                        quota
                    } else {
                        10000
                    });
                    continue;
                }
                if chance(rng, (p.overload_529_prob * 10000.).round() as u32) {
                    self.m.gateway_529_overloads += 1;
                    usage.overloads += 1;
                    b.failures += 1;
                    if b.failures >= 3 {
                        b.open_until = t + SEC;
                        b.failures = 0
                    }
                    wait = wait.min(50000);
                    continue;
                }
                b.failures = 0;
                let usd = syssim_cost::provider_fee(p, input, output);
                usage.requests += 1;
                usage.tokens += input + output;
                usage.usd += usd;
                self.spent += usd;
                self.primary += syssim_cost::provider_fee(&config.providers[0], input, output);
                if j > 0 {
                    self.m.gateway_fallback_routed += 1
                }
                at = t + (p.ttft_ms + p.tpot_ms * (output - 1)) * 1000;
                success = true;
                break;
            }
            if !success && retries < config.max_retries {
                let jitter = if config.full_jitter {
                    rng.next_u64() % (10000 << retries.min(8))
                } else {
                    0
                };
                let next = t.saturating_add(wait).saturating_add(jitter);
                if next < until {
                    self.pending.insert(id, (start, until, retries + 1));
                    self.m.gateway_retries += 1;
                    return Decision::Retry(next);
                }
                at = until;
            }
        }
        if at >= until {
            self.m.gateway_deadline_aborts += 1;
            success = false;
            at = until.max(t)
        }
        let h = self.latency[batch as usize].get_or_insert_with(|| Histogram::new(3).unwrap());
        let _ = h.record(at - start);
        Decision::Done(at, success)
    }
    pub fn finish(mut self, duration: u64) -> GatewayMetrics {
        let p99 = |idx: usize| {
            self.latency[idx]
                .as_ref()
                .map_or(0., |h| h.value_at_quantile(0.99) as f64 / 1000.)
        };
        self.m.gateway_interactive_p99_ms = p99(0);
        self.m.gateway_batch_p99_ms = p99(1);
        self.m.gateway_monthly_usd = self.spent * 2592e9 / duration.max(1) as f64;
        if self.primary > 0. {
            self.m.gateway_fallback_cost_surge_pct =
                100. * (self.spent - self.primary) / self.primary
        }
        self.m
    }
}
