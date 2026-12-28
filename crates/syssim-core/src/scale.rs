//! Opt-in event handlers. The ordinary request stream has no token or tenant allocations.
use super::*;
use std::collections::BTreeMap;

pub(super) const GPU: u8 = 11;
pub(super) const TIMEOUT: u8 = 12;
pub(super) const SAMPLE: u8 = 13;
pub(super) const RECONCILE: u8 = 14;
pub(super) const READY: u8 = 15;
pub(super) const NOISE: u8 = 16;

#[derive(Debug, Serialize, Default, Clone)]
pub struct Metrics {
    pub ttft_p50_us: u64,
    pub kv_transfer_p99_us: u64,
    pub prefix_cache_saved_tokens: u64,
    pub prefill_gpu_util_pct: f64,
    pub decode_gpu_util_pct: f64,
    pub wal_lag_us: u64,
    pub rpo_lost_writes: u64,
    pub failover_blackout_ms: u64,
    pub reconnect_storm_errors: u64,
    pub reconnect_handshakes: u64,

    pub ttft_p95_us: u64,
    pub ttft_p99_us: u64,
    pub tpot_p50_us: u64,
    pub tpot_p95_us: u64,
    pub tpot_p99_us: u64,
    pub output_tokens_per_sec: f64,
    pub kv_cache_peak_pct: f64,
    pub kv_cache_oom_rejects: u64,
    pub usd_per_1m_output_tokens: Option<f64>,
    pub autoscale_scale_events: u64,
    pub peak_replicas: u32,
    pub warming_replicas_peak: u32,
    pub overload_window_ms: u64,
    pub scale_timeline: Vec<(u64, u32, u32, u32)>,
    pub impacted_tenant_pct: f64,
    pub unaffected_tenant_p99_us: u64,
    pub impacted_tenant_p99_us: u64,
    pub isolation_cost_overhead_usd: f64,
}
pub(super) fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
    x ^ (x >> 31)
}
#[derive(Default)]
pub(super) struct TokensStats {
    transfer: Vec<u64>,
    prefill: u64,
    decode: u64,
    saved: u64,
    first: Option<Histogram<u64>>,
    step: Option<Histogram<u64>>,
    count: u64,
    last: u64,
    iterations: u64,
}
impl TokensStats {
    pub fn finish(self, m: &mut Metrics, duration: u64, monthly: f64) {
        let elapsed = duration.max(self.last).max(1) as f64;
        m.prefill_gpu_util_pct = (100. * self.prefill as f64 / elapsed).min(100.);
        m.decode_gpu_util_pct = (100. * self.decode as f64 / elapsed).min(100.);
        m.kv_transfer_p99_us = percentile(self.transfer);
        m.prefix_cache_saved_tokens = self.saved;
        let q = |hist: Option<Histogram<u64>>| {
            [0.5, 0.95, 0.99].map(|p| hist.as_ref().map_or(0, |h| h.value_at_quantile(p)))
        };
        [m.ttft_p50_us, m.ttft_p95_us, m.ttft_p99_us] = q(self.first);
        [m.tpot_p50_us, m.tpot_p95_us, m.tpot_p99_us] = q(self.step);
        m.output_tokens_per_sec = self.count as f64 * 1e6 / duration.max(self.last).max(1) as f64;
        if self.count > 0 {
            m.usd_per_1m_output_tokens =
                Some(monthly * 1e6 / (730. * 3600. * m.output_tokens_per_sec))
        }
    }
}
struct Job {
    ready: u64,
    id: u32,
    origin: u64,
    prompt: u64,
    remaining: u64,
    reserve: u64,
    generated: u64,
    last: u64,
}
#[derive(Default)]
pub(super) struct Batch {
    queue: VecDeque<Job>,
    running: Vec<Job>,
    reserved: u64,
    pub scheduled: bool,
    prefill_free: u64,
    wire_free: u64,
}
impl Batch {
    fn capacity(g: &GpuInferenceCluster) -> u64 {
        ((syssim_catalog::gpu(&g.gpu).unwrap().memory_gb * (g.gpu_count as u64)) << 30)
            - g.model_weights
    }
    pub fn enqueue(
        &mut self,
        g: &GpuInferenceCluster,
        r: &Request,
        id: u32,
        (seed, t): (u64, u64),
        stats: &mut TokensStats,
        trace: Option<&Arrival>,
    ) -> bool {
        let call = g.calls.iter().find(|x| x.endpoint == r.ep);
        let h = mix(seed ^ r.start ^ r.ep as u64);
        let draw = |v: u32, max: u32, x: u64| v as u64 + x % (max - v + 1) as u64;
        let prompt = call.map_or(512, |c| draw(c.prompt, c.prompt_max, h));
        let remaining = call.map_or(128, |c| draw(c.output, c.output_max, mix(h)));
        let prompt = trace
            .and_then(|a| a.prompt_tokens)
            .map_or(prompt, u64::from);
        let remaining = trace
            .and_then(|a| a.output_tokens)
            .map_or(remaining, u64::from);
        // Reserve whole 16-token pages to prevent deadlock during decode.
        let reserve = (prompt + remaining)
            .div_ceil(16)
            .saturating_mul(16)
            .saturating_mul(g.kv_bytes_per_token);
        if reserve > Self::capacity(g) || prompt > g.max_batch_tokens as u64 {
            return false;
        }
        let uncached = prompt * (10000 - g.prefix_bps);
        let mut ready = t;
        if g.prefill_gpus > 0 {
            let cap = ((syssim_catalog::gpu(&g.gpu).unwrap().memory_gb * g.prefill_gpus as u64)
                << 30)
                - g.model_weights;
            if prompt.saturating_mul(g.kv_bytes_per_token) > cap {
                return false;
            }
            let compute =
                (uncached * 100).div_ceil(g.prefill_tok_per_sec as u64 * g.prefill_gpus as u64);
            self.prefill_free = t.max(self.prefill_free).saturating_add(compute);
            stats.prefill += compute;
            let (rate, base) = match g.interconnect.as_str() {
                "nvlink" => (900000, 5),
                "tcp_25g" => (3125, 250),
                _ => (50000, 15),
            };
            let wire =
                (uncached as u128 * g.kv_bytes_per_token as u128).div_ceil(10000 * rate) as u64;
            self.wire_free = self.prefill_free.max(self.wire_free).saturating_add(wire);
            ready = self.wire_free.saturating_add(base);
            stats.transfer.push(ready - self.prefill_free);
        }
        stats.saved += prompt * g.prefix_bps / 10000;
        self.queue.push_back(Job {
            ready,
            id,
            origin: r.start,
            prompt,
            remaining,
            reserve,
            generated: 0,
            last: 0,
        });
        true
    }
    pub fn expire(&mut self, id: u32) -> bool {
        if let Some(i) = self.queue.iter().position(|x| x.id == id) {
            self.queue.remove(i);
            return true;
        }
        if let Some(i) = self.running.iter().position(|x| x.id == id) {
            self.reserved -= self.running.remove(i).reserve;
        }
        false
    }
    pub fn tick(
        &mut self,
        g: &GpuInferenceCluster,
        t: u64,
        m: &mut Metrics,
        stats: &mut TokensStats,
        done: &mut Vec<u32>,
    ) -> Result<Option<u64>, String> {
        // Finish the previous iteration before admitting a new prefill.
        stats.iterations += self.running.len() as u64;
        if stats.iterations > 100_000_000 {
            return Err("GPU work budget exceeded".into());
        }
        self.running.retain_mut(|j| {
            if j.generated == 0 {
                let _ = stats
                    .first
                    .get_or_insert_with(|| Histogram::new(3).unwrap())
                    .record(t - j.origin);
            } else {
                let _ = stats
                    .step
                    .get_or_insert_with(|| Histogram::new(3).unwrap())
                    .record(t - j.last);
            }
            j.last = t;
            j.generated += 1;
            j.remaining -= 1;
            stats.count += 1;
            stats.last = t;
            if j.remaining == 0 {
                done.push(j.id);
                if g.continuous {
                    self.reserved -= j.reserve
                }
                false
            } else {
                true
            }
        });
        if self.running.is_empty() {
            self.reserved = 0;
        }
        let capacity = Self::capacity(g);
        let mut prefill = 0;
        if self.running.is_empty() || g.continuous {
            while let Some(j) = self.queue.front() {
                if j.ready > t
                    || self.running.len() >= g.max_batch_seqs as usize
                    || self.reserved + j.reserve > capacity
                    || (g.prefill_gpus == 0
                        && prefill + j.prompt + self.running.len() as u64
                            > g.max_batch_tokens as u64)
                {
                    break;
                }
                self.reserved += j.reserve;
                prefill += j.prompt;
                self.running.push(self.queue.pop_front().unwrap());
            }
        }
        m.kv_cache_peak_pct = m
            .kv_cache_peak_pct
            .max(100. * self.reserved as f64 / capacity as f64);
        if self.running.is_empty() {
            if let Some(next) = self.queue.front() {
                self.scheduled = true;
                return Ok(Some(next.ready));
            }
        }
        self.scheduled = !self.running.is_empty();
        if !self.scheduled {
            return Ok(None);
        }
        let bytes = g.model_weights
            + self
                .running
                .iter()
                .map(|j| (j.prompt + j.generated) * g.kv_bytes_per_token)
                .sum::<u64>();
        let bandwidth = syssim_catalog::gpu(&g.gpu).unwrap().bandwidth_gbs as f64
            * 1000.
            * g.gpu_count as f64
            * g.decode_hbm_efficiency;
        let decode = (bytes as f64 / bandwidth).ceil() as u64;
        let compute = if g.prefill_gpus > 0 {
            0
        } else {
            (prefill * (10000 - g.prefix_bps) * 100).div_ceil(g.prefill_tok_per_sec as u64)
        };
        stats.prefill += compute;
        stats.decode += decode;
        Ok(Some(
            t.saturating_add(compute).saturating_add(decode.max(1)),
        ))
    }
}

#[derive(Default)]
pub(super) struct Controller {
    pub demand: u64,
    samples: VecDeque<u64>,
    pending: VecDeque<(u64, u32)>,
    recommendations: VecDeque<(u64, u32)>,
    billed: u128,
    previous: u64,
    pub warming: u32,
    pub cpu: Vec<u64>,
}
impl Controller {
    fn charge(&mut self, t: u64, ready: u32) {
        self.billed += (t - self.previous) as u128 * (ready + self.warming) as u128;
        self.previous = t
    }
    pub fn average(&mut self, t: u64, ready: u32) -> f64 {
        self.charge(t, ready);
        self.billed as f64 / t.max(1) as f64
    }
    pub fn sample(&mut self) {
        self.samples.push_back(std::mem::take(&mut self.demand))
    }
    pub fn update(
        &mut self,
        t: u64,
        spec: &NodeIr,
        ready: &mut u32,
        m: &mut Metrics,
        reconcile: bool,
    ) -> Option<u64> {
        let cfg = spec.policy.hpa.as_ref().unwrap();
        let Service {
            autoscale: Some(ref a),
            ..
        } = spec.kind
        else {
            return None;
        };
        self.charge(t, *ready);
        let mut start = None;
        if reconcile {
            let load = self.samples.pop_front()?;
            let desired = (load as u128 * 10000)
                .div_ceil(cfg.sync_period as u128 * a.target_load_bps as u128)
                .clamp(a.min as u128, a.max as u128) as u32;
            while self
                .recommendations
                .front()
                .is_some_and(|x| t - x.0 >= cfg.scale_down_stabilization)
            {
                self.recommendations.pop_front();
            }
            while self.recommendations.back().is_some_and(|x| x.1 <= desired) {
                self.recommendations.pop_back();
            }
            self.recommendations.push_back((t, desired));
            let current = *ready + self.warming;
            if desired > current {
                let add = (desired - current).min(cfg.max_scale_up_step);
                self.warming += add;
                let at = t.saturating_add(cfg.startup_time);
                self.pending.push_back((at, add));
                start = Some(at);
                m.autoscale_scale_events += 1;
                m.warming_replicas_peak = m.warming_replicas_peak.max(self.warming);
            } else if self.warming == 0 && self.recommendations[0].1 < *ready {
                *ready = self.recommendations[0].1;
                m.autoscale_scale_events += 1;
            } else {
                return None;
            }
        } else {
            let (_, n) = self.pending.pop_front()?;
            self.warming -= n;
            *ready += n;
        }
        self.cpu.resize(*ready as usize, 0);
        m.peak_replicas = m.peak_replicas.max(*ready);
        m.scale_timeline.push((t, spec.id, *ready, self.warming));
        start
    }
}
// Integrate overloaded intervals over the offered workload, independent of admissions.
pub(super) fn overload(ir: &SysSimIr, s: &ScenarioIr, m: &Metrics) -> u64 {
    let mut periods = Vec::new();
    for node in ir.nodes.iter().filter(|n| n.policy.hpa.is_some()) {
        let mut cuts = vec![0, s.duration_us];
        for w in &s.workloads {
            cuts.extend([w.start_us, w.end_us]);
            if w.hold_us > 0 {
                let a = w.start_us + (w.end_us - w.start_us - w.hold_us) / 2;
                cuts.extend([a, a + w.hold_us])
            }
        }
        let mut timeline = m
            .scale_timeline
            .iter()
            .filter(|x| x.1 == node.id)
            .peekable();
        cuts.extend(timeline.clone().map(|x| x.0));
        cuts.sort_unstable();
        cuts.dedup();
        let mut ready = 0;
        for w in cuts.windows(2) {
            let t = w[0];
            while let Some(r) = timeline.next_if(|r| r.0 <= t) {
                ready = r.2
            }
            let demand = s
                .workloads
                .iter()
                .filter(|x| x.start_us <= t && t < x.end_us)
                .map(|x| {
                    let ep = &ir.endpoints[x.target as usize];
                    if !ep.steps.iter().any(|st| st.node == node.id) {
                        return 0;
                    }
                    let d = x.end_us - x.start_us;
                    let elapsed = t - x.start_us;
                    let rate = match x.pattern {
                        Pattern::Spike
                            if elapsed >= (d - x.hold_us) / 2
                                && elapsed < (d - x.hold_us) / 2 + x.hold_us =>
                        {
                            x.peak as u64
                        }
                        Pattern::Ramp => ((d - elapsed) as u128 * x.rps as u128
                            + elapsed as u128 * x.peak as u128)
                            .div_ceil(d.max(1) as u128)
                            as u64,
                        _ => x.rps as u64,
                    };
                    rate.saturating_mul(ep.cpu_cost_us)
                })
                .fold(0, u64::saturating_add);
            if demand > ready as u64 * SEC {
                periods.push((t, w[1]))
            }
        }
    }
    periods.sort_unstable();
    let mut last = 0;
    let mut total = 0;
    for (a, b) in periods {
        total += b.saturating_sub(last.max(a));
        last = last.max(b)
    }
    total / 1000
}

#[derive(Default)]
struct Cohort {
    latencies: Vec<u64>,
    bad: u64,
}
pub(super) struct Router {
    pub cfg: Cells,
    pub seed: u64,
    primary: Vec<usize>,
    pub next: u32,
    pub owners: BTreeMap<u32, u32>,
    cohorts: Vec<Cohort>,
    lanes: Vec<u64>,
    pub node: u32,
}
fn percentile(mut vals: Vec<u64>) -> u64 {
    if vals.is_empty() {
        return 0;
    }
    let rank = (vals.len() * 99).div_ceil(100) - 1;
    *vals.select_nth_unstable(rank).1
}
impl Router {
    pub fn new(node: u32, c: &Cells, seed: u64) -> Self {
        // Seeded permutation balances primary assignments to within one tenant.
        let mut primary: Vec<_> = (0..c.tenants as usize)
            .map(|x| x % c.cells as usize)
            .collect();
        for i in (1..primary.len()).rev() {
            let j = (mix(seed ^ i as u64) % (i + 1) as u64) as usize;
            primary.swap(i, j)
        }
        Self {
            primary,
            cfg: c.clone(),
            seed,
            next: 0,
            owners: BTreeMap::new(),
            cohorts: (0..c.tenants).map(|_| Cohort::default()).collect(),
            lanes: vec![0; c.cells as usize],
            node,
        }
    }
    pub fn reserve(&mut self, id: u32, t: u64, cost: u64, deadline: u64) -> u64 {
        let tenant = self.owners.get(&id).copied().unwrap_or(0);
        let mut hash = mix(self.seed ^ tenant as u64);
        let mut shard = [usize::MAX; 64];
        for k in 0..self.cfg.shuffle_shard as usize {
            let mut j = if k == 0 {
                self.primary[tenant as usize]
            } else {
                (hash % self.lanes.len() as u64) as usize
            };
            while shard[..k].contains(&j) {
                j = (j + 1) % self.lanes.len()
            }
            shard[k] = j;
            hash = mix(hash);
        }
        let lane = shard[..self.cfg.shuffle_shard as usize]
            .iter()
            .copied()
            .min_by_key(|&j| self.lanes[j])
            .unwrap();
        let end = self.lanes[lane].max(t).saturating_add(cost);
        self.lanes[lane] = end.min(deadline);
        end
    }
    pub fn record(&mut self, id: u32, latency: u64, failed: bool) {
        if let Some(k) = self.owners.remove(&id) {
            let c = &mut self.cohorts[k as usize];
            c.latencies.push(latency);
            c.bad += failed as u64;
        }
    }
    pub fn finish(self, s: &ScenarioIr, m: &mut Metrics, price: f64) {
        let mut hit = vec![];
        let mut ok = vec![];
        let mut n = 0;
        let mut seen = 0;
        for c in self.cohorts {
            if c.latencies.is_empty() {
                continue;
            }
            seen += 1;
            let p = percentile(c.latencies.clone());
            let bad = s.assertions.iter().any(|a| {
                a.metric == Metric::P99
                    && match a.op {
                        Op::Lt => p >= a.value,
                        Op::Le => p > a.value,
                        _ => false,
                    }
            }) || 100 * c.bad > c.latencies.len() as u64;
            if bad {
                n += 1;
                hit.extend(c.latencies)
            } else {
                ok.extend(c.latencies)
            }
        }
        m.impacted_tenant_pct = 100. * n as f64 / seen.max(1) as f64;
        m.impacted_tenant_p99_us = percentile(hit);
        m.unaffected_tenant_p99_us = percentile(ok);
        m.isolation_cost_overhead_usd = price * (1. - 1. / self.cfg.cells as f64);
    }
}
