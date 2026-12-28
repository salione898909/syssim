use super::*;
#[derive(Default, Debug, Serialize)]
pub struct Trips {
    steps: u64,
    tokens: u64,
    usd: u64,
    wall_ms: u64,
}
#[derive(Default, Debug, Serialize)]
pub struct Economics {
    pub agent_tasks_completed: u64,
    pub agent_tasks_aborted_kill_switch: u64,
    pub agent_tasks_failed: u64,
    pub kill_switch_trips: u64,
    pub kill_switch_breakdown: Trips,
    pub agent_p50_steps: u64,
    pub agent_p99_steps: u64,
    pub agent_p99_task_ms: f64,
    pub agent_avg_tokens_per_task: f64,
    pub agent_p99_tokens_per_task: u64,
    pub agent_avg_usd_per_task: f64,
    pub agent_p99_usd_per_task: f64,
    pub agent_monthly_usd: f64,
    pub runaway_cost_multiplier: Option<f64>,
}
#[derive(Default)]
pub(super) struct Task {
    steps: u32,
    tokens: u64,
    usd: f64,
    next: usize,
    pub prompt: u32,
}
#[derive(Default)]
pub(super) struct Ledger {
    metrics: Economics,
    steps: Vec<u64>,
    tokens: Vec<u64>,
    usd: Vec<f64>,
    elapsed: Vec<u64>,
    turns: u64,
}
impl Ledger {
    pub fn finish(mut self, duration: u64) -> Economics {
        let m = &mut self.metrics;
        let n = self.steps.len();
        if n == 0 {
            return self.metrics;
        }
        let p = (99 * n).div_ceil(100) - 1;
        self.steps.sort_unstable();
        self.tokens.sort_unstable();
        self.usd.sort_by(f64::total_cmp);
        self.elapsed.sort_unstable();
        m.agent_p50_steps = self.steps[(n - 1) / 2];
        m.agent_p99_steps = self.steps[p];
        m.agent_p99_task_ms = self.elapsed[p] as f64 / 1000.;
        m.agent_avg_tokens_per_task = self.tokens.iter().sum::<u64>() as f64 / n as f64;
        m.agent_p99_tokens_per_task = self.tokens[p];
        let total = self.usd.iter().sum::<f64>();
        m.agent_avg_usd_per_task = total / n as f64;
        m.agent_p99_usd_per_task = self.usd[p];
        m.agent_monthly_usd = total * 2592e9 / duration.max(1) as f64;
        m.runaway_cost_multiplier = (total > 0.).then_some(1.);
        self.metrics
    }
}
// A completed stage has released all leases before advancing to the next call.
pub(super) struct Stage {
    pub pos: usize,
    pub delay: u64,
    pub deadline: u64,
}
impl Task {
    #[allow(clippy::too_many_arguments)]
    pub fn advance(
        &mut self,
        a: &AgentWorkflow,
        ir: &SysSimIr,
        r: &Request,
        t: u64,
        failed: &mut bool,
        rng: &mut Pcg64,
        l: &mut Ledger,
    ) -> Result<Option<Stage>, String> {
        let wall = r.start.saturating_add(1000 * a.max_wall_ms);
        let offset = 1 + usize::from(a.gpu.is_some());
        let trips = &mut l.metrics.kill_switch_breakdown;
        let mut killed = true;
        if t >= wall {
            trips.wall_ms += 1
        } else {
            let retry = *failed
                && r.pos >= offset
                && (chance(rng, a.tools[r.pos - offset].retry) || chance(rng, a.loop_bps));
            if !*failed && self.steps > 0 {
                while self.next < a.tools.len() {
                    let j = self.next;
                    self.next += 1;
                    let tool = &a.tools[j];
                    if chance(rng, tool.call) {
                        return Ok(Some(Stage {
                            pos: offset + j,
                            delay: 0,
                            deadline: wall.min(t + tool.timeout),
                        }));
                    }
                }
            }
            if (*failed && !retry) || (!*failed && self.steps >= a.avg && !chance(rng, a.loop_bps))
            {
                killed = false
            } else {
                let prompt = a.base + self.steps as u64 * a.growth;
                let tokens = self.tokens + prompt + a.tokens;
                let prefix = a
                    .gpu
                    .and_then(|i| ir.nodes[i as usize].policy.gpu.as_ref())
                    .map_or(0, |g| g.prefix_bps);
                let usd = self.usd + syssim_cost::turn(a, prompt, prefix);
                if a.max_steps > 0 && self.steps >= a.max_steps {
                    trips.steps += 1
                } else if a.max_tokens_per_task > 0 && tokens > a.max_tokens_per_task {
                    trips.tokens += 1
                } else if a.max_usd_per_task > 0. && usd > a.max_usd_per_task {
                    trips.usd += 1
                } else {
                    l.turns += 1;
                    if self.steps >= 10000 || l.turns > 5000000 {
                        return Err("agent execution safety budget exceeded".into());
                    }
                    self.prompt = prompt.try_into().map_err(|_| "context overflow")?;
                    self.steps += 1;
                    self.tokens = tokens;
                    self.usd = usd;
                    self.next = 0;
                    return Ok(Some(Stage {
                        pos: offset - 1,
                        delay: if a.gpu.is_some() { 0 } else { a.latency },
                        deadline: wall,
                    }));
                }
            }
        }
        if killed {
            *failed = true;
            l.metrics.kill_switch_trips += 1;
            l.metrics.agent_tasks_aborted_kill_switch += 1
        } else if *failed {
            l.metrics.agent_tasks_failed += 1
        } else {
            l.metrics.agent_tasks_completed += 1
        }
        l.steps.push(self.steps as u64);
        l.tokens.push(self.tokens);
        l.usd.push(self.usd);
        l.elapsed.push(t - r.start);
        Ok(None)
    }
}
