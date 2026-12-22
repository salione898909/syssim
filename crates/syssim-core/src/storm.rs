//! Isolated FIFO overload experiment. Work already admitted survives client deadlines.
use super::*;
#[derive(Default)]
pub struct Budget {
    primary: VecDeque<u64>,
    retries: VecDeque<u64>,
}
impl Budget {
    fn expire(&mut self, t: u64) {
        for q in [&mut self.primary, &mut self.retries] {
            while q.front().is_some_and(|x| t.saturating_sub(*x) >= SEC) {
                q.pop_front();
            }
        }
    }
    pub fn primary(&mut self, t: u64) {
        self.expire(t);
        self.primary.push_back(t)
    }
    pub fn retry(&mut self, t: u64, bps: u32) -> bool {
        if bps >= 10000 {
            return true;
        }
        self.expire(t);
        if (self.retries.len() as u64 + 1) * 10000 > self.primary.len() as u64 * bps as u64 {
            return false;
        }
        self.retries.push_back(t);
        true
    }
}
#[derive(Serialize)]
pub struct Plan {
    pub base: u32,
    pub peak: u32,
    pub trigger: u64,
    pub window: u64,
    pub timeout: u64,
    pub tries: u32,
    pub budget: u32,
    pub work: u64,
    pub slots: usize,
    pub bound: usize,
    pub backoff: bool,
    pub p99_limit: u64,
    pub error_limit: u64,
}
#[derive(Default, Clone, Copy)]
pub struct Sample {
    pub us: u64,
    pub failed: bool,
    pub retries: u32,
    pub suppressed: bool,
}
#[derive(Serialize)]
pub struct Stats {
    pub requests: usize,
    pub p99_us: u64,
    pub error_bps: u64,
    pub retries: u64,
    pub retries_suppressed_by_budget: usize,
}
#[derive(Serialize)]
pub struct ResultSet {
    pub baseline: Stats,
    pub spike: Stats,
    pub recovery: Stats,
    pub timeline: Vec<Stats>,
    pub pass: bool,
    pub baseline_ok: bool,
}
fn stats(samples: &[Sample]) -> Stats {
    let mut times: Vec<_> = samples.iter().map(|x| x.us).collect();
    times.sort_unstable();
    Stats {
        requests: times.len(),
        p99_us: times[(times.len() * 99).div_ceil(100) - 1],
        error_bps: samples.iter().filter(|x| x.failed).count() as u64 * 10000 / times.len() as u64,
        retries: samples.iter().map(|x| u64::from(x.retries)).sum(),
        retries_suppressed_by_budget: samples.iter().filter(|x| x.suppressed).count(),
    }
}
impl Plan {
    pub fn new(ir: &SysSimIr, m: f64, trigger: u64, window: u64) -> Result<Self, String> {
        let s = ir.scenarios.first().ok_or("missing scenario")?;
        let w = s.workloads.first().ok_or("missing workload")?;
        let e = &ir.endpoints[w.target as usize];
        let n = e
            .steps
            .iter()
            .map(|x| &ir.nodes[x.node as usize])
            .find(|n| matches!(n.kind, Service { .. }))
            .ok_or("no service on route")?;
        let Service {
            replicas,
            workers_per_replica,
            timeout_us,
            max_retries,
            retry_budget_bps,
            exponential_backoff,
            ..
        } = n.kind
        else {
            unreachable!()
        };
        let slots = ir.hosts[n.host_id as usize]
            .cpu_cores
            .min(replicas.saturating_mul(workers_per_replica)) as usize;
        let bound = replicas.saturating_mul(workers_per_replica) as usize;
        let peak = (m * w.rps as f64).round() as u32;
        if !(1..=60).contains(&trigger)
            || !(10..=120).contains(&window)
            || w.rps == 0
            || peak <= w.rps
            || peak > 2000
            || slots == 0
            || slots > 4096
            || bound > 100000
            || max_retries > 10
            || timeout_us == 0
            || timeout_us > 1_000_000
            || e.cpu_cost_us == 0
        {
            return Err("Use a constant load, peak <=2000 RPS, 1-60s spike, 10-120s recovery, <=10 retries and 1us-1s timeout".into());
        }
        let mut plan = Self {
            base: w.rps,
            peak,
            trigger,
            window,
            timeout: timeout_us,
            tries: max_retries,
            budget: retry_budget_bps,
            work: e.cpu_cost_us,
            slots,
            bound,
            backoff: exponential_backoff,
            p99_limit: 50000,
            error_limit: 100,
        };
        for a in &s.assertions {
            let limit = a.value.saturating_sub(u64::from(a.op == Op::Lt));
            match a.metric {
                Metric::P99 => plan.p99_limit = limit,
                Metric::ErrorRate => plan.error_limit = limit,
                _ => (),
            }
        }
        Ok(plan)
    }
    pub fn schedule(&self) -> Vec<u64> {
        (0..5 + self.trigger + self.window)
            .flat_map(|t| {
                let r = if (5..5 + self.trigger).contains(&t) {
                    self.peak
                } else {
                    self.base
                } as u64;
                (0..r).map(move |i| t * SEC + i * SEC / r)
            })
            .collect()
    }
    pub fn delay(&self, k: u32) -> u64 {
        if self.backoff {
            1000 << k
        } else {
            1000
        }
    }
    pub fn simulate(&self) -> ResultSet {
        let times = self.schedule();
        let mut samples = vec![Sample::default(); times.len()];
        let mut events: BinaryHeap<_> = times
            .iter()
            .enumerate()
            .map(|(i, &t)| Reverse((t, i, false)))
            .collect();
        let mut lanes = BinaryHeap::from(vec![Reverse(0u64); self.slots]);
        let mut done = VecDeque::new();
        let mut budget = Budget::default();
        while let Some(Reverse((t, i, retry))) = events.pop() {
            let x = &mut samples[i];
            if retry {
                if !budget.retry(t, self.budget) {
                    x.suppressed = true;
                    continue;
                }
                x.retries += 1;
            } else if self.budget < 10000 {
                budget.primary(t)
            }
            while done.front().is_some_and(|&v| v <= t) {
                done.pop_front();
            }
            let duration = if done.len() >= self.bound {
                None
            } else {
                let finish = lanes.pop().unwrap().0.max(t).saturating_add(self.work);
                lanes.push(Reverse(finish));
                done.push_back(finish);
                Some(finish - t)
            };
            x.failed = duration.is_none_or(|d| d > self.timeout);
            x.us = t - times[i] + duration.unwrap_or(self.timeout);
            if x.failed && x.retries < self.tries {
                events.push(Reverse((times[i] + x.us + self.delay(x.retries), i, true)))
            }
        }
        self.score(&samples)
    }
    pub fn score(&self, x: &[Sample]) -> ResultSet {
        let a = 5 * self.base as usize;
        let b = a + self.trigger as usize * self.peak as usize;
        let baseline = stats(&x[..a]);
        let spike = stats(&x[a..b]);
        let recovery = stats(&x[x.len() - 10 * self.base as usize..]);
        let baseline_ok =
            baseline.error_bps <= self.error_limit && baseline.p99_us <= self.p99_limit;
        let pass = baseline_ok
            && recovery.error_bps <= self.error_limit
            && recovery.p99_us <= self.p99_limit.min(3 * baseline.p99_us)
            && recovery.retries < recovery.requests as u64;
        let timeline = x[..a]
            .chunks(self.base as usize)
            .chain(x[a..b].chunks(self.peak as usize))
            .chain(x[b..].chunks(self.base as usize))
            .map(stats)
            .collect();
        ResultSet {
            baseline,
            spike,
            recovery,
            pass,
            baseline_ok,
            timeline,
        }
    }
}
#[test]
fn sliding_budget() {
    let mut b = Budget::default();
    for i in 0..10 {
        b.primary(i)
    }
    assert!(b.retry(10, 1000));
    assert!(!b.retry(11, 1000));
    assert!(!b.retry(SEC + 11, 1000));
    assert!(b.retry(SEC + 11, 10000));
}
