use super::*;
use keys::knobs;
use ratatui::{
    buffer::Buffer,
    style::{Color, Modifier, Style},
    Frame,
};
const ACC: Color = Color::LightCyan;
const GOOD: Color = Color::LightGreen;
const BAD: Color = Color::LightRed;
const WARN: Color = Color::LightYellow;
const TEXT: Color = Color::Reset;
const DIM: Color = Color::Gray;
fn verdict(ok: bool) -> Color {
    if ok {
        GOOD
    } else {
        BAD
    }
}
fn mark(ok: bool) -> &'static str {
    if ok {
        "PASS"
    } else {
        "FAIL"
    }
}
struct Canvas<'a> {
    b: &'a mut Buffer,
    cursor: usize,
    hits: std::cell::RefMut<'a, LayoutHitMap>,
    w: usize,
    h: usize,
    theme: usize,
    mono: bool,
    ascii: bool,
}
impl Canvas<'_> {
    fn put(
        &mut self,
        x: usize,
        y: usize,
        len: usize,
        c: Color,
        t: impl AsRef<str>,
        selected: bool,
    ) {
        if x >= self.w || y >= self.h {
            return;
        }
        let text: String = t
            .as_ref()
            .chars()
            .map(|ch| {
                if ch.is_control() {
                    ' '
                } else if self.ascii && !ch.is_ascii() {
                    '?'
                } else {
                    ch
                }
            })
            .collect();
        let mut style = Style::default();
        if !self.mono {
            style = style.fg(match (self.theme, c) {
                (_, BAD) => BAD,
                (1, ACC) => Color::LightGreen,
                (1, _) => Color::Green,
                (2, ACC) => WARN,
                (2, _) => Color::Yellow,
                (3, ACC) => Color::LightBlue,
                (3, GOOD) => Color::Cyan,
                (3, _) => Color::White,
                _ => c,
            })
        }
        if c == ACC || c == BAD {
            style = style.add_modifier(Modifier::BOLD)
        }
        if selected {
            style = style.add_modifier(Modifier::REVERSED)
        }
        self.b
            .set_stringn(x as u16, y as u16, text, len.min(self.w - x), style);
    }
    fn line(&mut self, y: usize, c: Color, t: impl AsRef<str>) {
        if y < self.h - 2 {
            self.put(1, y, self.w - 2, c, t, false)
        }
    }
    fn rule(&mut self, y: usize, label: &str) {
        let ch = "-";
        self.line(y, ACC, format!("{label}  {}", ch.repeat(self.w)))
    }
    fn button(&mut self, x: usize, y: usize, label: &str, key: K) -> usize {
        let t = format!("[ {label} ]");
        let w = t.len();
        if x + w < self.w {
            self.put(x, y, w, ACC, t, true);
            self.hits.add(x, y, w, 1, Action::Key(key))
        }
        x + w + 1
    }
    fn card(&mut self, x: usize, y: usize, w: usize, h: usize, title: &str) {
        for row in [y, y + h - 1] {
            self.put(x, row, w, DIM, format!("+{}+", "-".repeat(w - 2)), false)
        }
        for row in y + 1..y + h - 1 {
            for col in [x, x + w - 1] {
                self.put(col, row, 1, DIM, "|", false)
            }
        }
        self.put(x + 1, y, w - 2, ACC, format!(" {title} "), false)
    }
    fn series(&mut self, x: usize, y: usize, values: &[u64], c: Color) {
        let width = self.w - x - 3;
        let palette = "..--==##";
        let max = values.iter().max().copied().unwrap_or(0).max(1);
        let mut plot = String::new();
        for k in 0..width {
            let start = k * values.len() / width;
            let stop = ((k + 1) * values.len()).div_ceil(width);
            let val = *values[start..stop].iter().max().unwrap_or(&0);
            plot.push(
                palette
                    .chars()
                    .nth((val.saturating_mul(7) / max) as usize)
                    .unwrap_or('.'),
            )
        }

        let marker = self.cursor * width / values.len().max(1);
        let point = plot.chars().nth(marker).unwrap_or('.');
        self.put(x, y, width, c, plot, false);
        self.put(x + marker, y, 1, c, point.to_string(), true);
    }
}
fn replicas(n: &NodeIr) -> u32 {
    match n.kind {
        Service { replicas, .. } => replicas,
        PostgresCluster {
            primary_count,
            replica_count,
            ..
        } => primary_count + replica_count,
        _ => 1,
    }
}
fn spof(i: &SysSimIr) -> usize {
    i.nodes
        .iter()
        .filter(|n| matches!(n.kind, Service { .. } | PostgresCluster { .. }) && replicas(n) < 2)
        .count()
}
pub(super) fn violations(s: &AppState, a: &Simulation) -> Vec<String> {
    let mut errors = s.policy.nodes(&a.ir);
    let r = &a.report;
    errors.extend(s.policy.check(
        &a.ir.scenarios[0].name,
        r.cost.monthly_usd,
        Some(r),
        Some(a.baseline().1),
    ));
    errors
}
pub(super) fn active(c: &ChaosEventIr, t: u64) -> bool {
    c.at < (t + 1) * 1_000_000 && c.end > t * 1_000_000
}
fn ram(b: &syssim_core::Bucket) -> u64 {
    b.host_ram_bytes
        .iter()
        .copied()
        .fold(0, u64::saturating_add)
}
fn swap(b: &syssim_core::Bucket) -> u64 {
    b.host_swap_bytes
        .iter()
        .copied()
        .fold(0, u64::saturating_add)
}
fn grouped(value: u64) -> String {
    let raw = value.to_string();
    let mut out = String::new();
    for (j, c) in raw.chars().enumerate() {
        if j > 0 && (raw.len() - j) % 3 == 0 {
            out.push(',')
        }
        out.push(c)
    }
    out
}
fn money(cents: u64) -> String {
    format!("$ {}.{:02}", grouped(cents / 100), cents % 100).replace("$ ", "$")
}
fn assertion(ir: &SysSimIr, a: &AssertionIr, actual: u64) -> String {
    use Metric::*;
    let name = match a.metric {
        P50 => "p50 Latency".into(),
        P95 => "p95 Latency".into(),
        P99 => "p99 Latency".into(),
        ErrorRate => "Error Rate".into(),
        MonthlyCost => "Monthly Cost".into(),
        MaxLag(j) => format!("Peak lag {}", ir.nodes[j as usize].name),
        MaxReplicas(j) => format!("Peak replicas {}", ir.nodes[j as usize].name),
        QueueDepth => "max_queue_depth".into(),
        ConsumerLag => "max_consumer_lag_us".into(),
        DlqCount => "dlq_count".into(),
        Ttft => "ttft_p99".into(),
        Tpot => "tpot_p99".into(),
        WalLag => "max_replication_lag".into(),
        Blackout => "failover_blackout_ms".into(),
        Rpo => "rpo_lost_writes".into(),
        PoolTimeouts => "Pool timeouts".into(),
        SpofCount => "SPOF Count".into(),
        Oom(h) => format!("Host {} OOM Kills", ir.hosts[h as usize].name),
        MaxRam(h) => format!("Host {} RAM", ir.hosts[h as usize].name),
        Lag(_) => "DB Replication Lag".into(),
    };
    let show = |n: u64| match a.metric {
        ErrorRate => format!("{:.2}%", n as f64 / 100.),
        MonthlyCost => money(n),
        MaxRam(_) => format!("{:.1} GiB", n as f64 / 1073741824.),
        Oom(_) | PoolTimeouts | SpofCount | MaxLag(_) | MaxReplicas(_) => grouped(n),
        _ => format!("{:.2} ms", n as f64 / 1000.),
    };
    let op = match a.op {
        Op::Lt => "<",
        Op::Gt => ">",
        Op::Le => "<=",
        Op::Ge => ">=",
        Op::Eq => "==",
        Op::Ne => "!=",
    };
    format!("{name} {op} {} (actual {})", show(a.value), show(actual))
}
fn overview(v: &mut Canvas, s: &AppState, a: &Simulation) {
    let i = &a.ir;
    let r = &a.report;
    let ts = &r.timeseries;
    let sc = &i.scenarios[0];
    let Some(b) = ts.get(s.time) else { return };
    let fault = sc.chaos_events.iter().any(|c| active(c, b.sec));
    let phase = s.frame_tick % 3;
    if s.playing || fault {
        v.put(
            v.w - 11,
            0,
            10,
            if fault { BAD } else { GOOD },
            if fault {
                "[CHAOS !]"
            } else if phase == 1 {
                "[LIVE o]"
            } else {
                "[LIVE *]"
            },
            true,
        )
    }
    let errors = violations(s, a);
    let failure = errors.first();
    let w = v.w - 2;
    let left = (w - 1) / 2;
    let right = 2 + left;
    let rw = w - left - 1;
    let top = if v.h >= 22 { 5 } else { 3 };
    let end = v.h - 6;
    let split = 2 + top;
    let space = end - split - 1;
    let upper = (space * 4 / 9).max(3);
    let policy = if let Some(e) = failure {
        format!("FAIL {}", e.split_whitespace().next().unwrap_or(""))
    } else {
        "PASS".to_string()
    };
    let price = money((r.cost.monthly_usd * 100.).round() as u64);
    let unit = r.cost.usd_per_million_success.map_or("n/a".into(), |x| {
        format!("$ {x:.4} / 1M req").replace("$ ", "$")
    });
    let summary = [
        (
            "VERDICT & POLICY",
            format!("SLA: {}", mark(r.pass)),
            format!("Policy: {policy}"),
            failure.map_or("All checks passed".into(), |e| {
                format!("{}  [4]", e.get(5..).unwrap_or(e))
            }),
        ),
        (
            "LATENCY & ERRORS",
            if r.circuit_open_rejects > 0 {
                format!("Circuit rejects: {}", r.circuit_open_rejects)
            } else {
                format!("p99: {:.2} ms", r.p99_us as f64 / 1000.)
            },
            format!("p50: {:.2} ms", r.p50_us as f64 / 1000.),
            format!("Err {} / {} bps", grouped(r.errors), r.error_rate_bps),
        ),
        (
            "THROUGHPUT & HEALTH",
            format!("{} RPS", grouped(b.rps)),
            format!("OOM {}  SPOF {}", r.oom_kills, spof(i)),
            format!("Limit: {}", r.bottleneck),
        ),
        (
            "MONTHLY COST",
            price.clone(),
            unit,
            format!("Seed {}", r.seed),
        ),
    ];
    for (j, (label, one, two, three)) in summary.iter().enumerate() {
        let x = 1 + w * j / 4;
        let size = 1 + w * (j + 1) / 4 - x - usize::from(j < 3);
        let label = if v.w < 90 {
            ["Verdict", "Latency", "Traffic", "Cost"][j]
        } else {
            label
        };
        v.card(x, 2, size, top, label);
        let color = if j == 0 {
            verdict(errors.is_empty() && r.pass)
        } else {
            TEXT
        };
        let compact = match j {
            0 => policy.clone(),
            1 => format!("{:.2} ms", r.p99_us as f64 / 1000.),
            2 => format!("{} RPS", b.rps),
            _ => price.clone(),
        };
        let first = if v.w < 80 || (top == 3 && j == 0) {
            &compact
        } else {
            one
        };
        v.put(x + 2, 3, size - 4, color, first, false);
        if j == 0 {
            let badge = format!("[{}]", i.badge());
            let wide = size >= first.len() + badge.len() + 5;
            v.put(
                if wide {
                    x + size - badge.len() - 2
                } else {
                    v.w - badge.len() - 2
                },
                if wide { 3 } else { 0 },
                badge.len(),
                match i.badge() {
                    "CALIBRATED" => GOOD,
                    "TELEMETRY" => ACC,
                    _ => WARN,
                },
                badge,
                false,
            )
        }
        if top == 5 {
            let second = if j == 0 && two.len() > size - 4 {
                &policy
            } else {
                two
            };
            v.put(x + 2, 4, size - 4, color, second, false);
            v.put(
                x + 2,
                5,
                size - 4,
                if j == 0 { color } else { DIM },
                three,
                false,
            )
        }
    }
    v.card(
        1,
        split,
        left,
        upper,
        &format!("CLUSTER TOPOLOGY   doomed_db_pct={:.2}", r.db_zombie_pct),
    );
    let mut rows = vec![];
    let regional = i.hosts.iter().any(|h| h.region != i.hosts[0].region);
    let mut ordered: Vec<_> = i.nodes.iter().enumerate().collect();
    if regional {
        ordered.sort_by_key(|(_, n)| (&i.hosts[n.host_id as usize].region, n.host_id));
    }
    for (j, n) in ordered {
        let mut state = "OK";
        let mut count = if matches!(n.kind, Service { .. }) {
            b.active_replicas[j]
        } else {
            replicas(n)
        };
        let usage = b.node_load_pct[j];
        if usage >= 90 {
            state = "DEGRADED"
        }
        for f in sc.chaos_events.iter().filter(|f| active(f, b.sec)) {
            let node = match f.fault {
                Fault::KillHost | Fault::KillRegion => {
                    if n.host_id == f.target
                        || (f.fault == Fault::KillRegion
                            && i.hosts[n.host_id as usize].region
                                == i.hosts[f.target as usize].region)
                    {
                        count = 0;
                        n.id
                    } else {
                        continue;
                    }
                }
                Fault::Delay | Fault::Loss | Fault::Partition => i.links[f.target as usize].to,
                _ => f.target,
            };
            if node == n.id {
                state = "CHAOS";
                if f.fault == Fault::Kill {
                    count = count.min(replicas(n).saturating_sub(f.count.unwrap_or(u32::MAX)))
                }
            }
        }
        if b.cumulative_oom[j] > s.time.checked_sub(1).map_or(0, |t| ts[t].cumulative_oom[j]) {
            state = "OOM"
        }
        let color = match state {
            "OK" => GOOD,
            "DEGRADED" => WARN,
            _ => BAD,
        };
        let mut route = n.name.clone();
        if let Some(l) = i.links.iter().find(|l| l.to == n.id) {
            let mode = i
                .endpoints
                .iter()
                .flat_map(|e| &e.steps)
                .find(|st| st.link == Some(l.id))
                .map(|st| st.call);
            let arrow = if b.failover_requests > 0 && mode == Some(Call::Failover) {
                "==[FAILOVER]==>".into()
            } else if fault || state == "DOWN" {
                "!--[XXX]--!".into()
            } else if let Some(Call::Canary(w)) = mode {
                format!("--[{}% >]-->", w / 100)
            } else if usage > 60 {
                ["--[>>>]-->", "--[>> ]-->", "--[ >>]-->"][phase].into()
            } else {
                ["--[ > ]-->", "--[  >]-->", "--[>  ]-->"][phase].into()
            };
            route = if left >= 50 {
                format!("{} {arrow} {}", i.nodes[l.from as usize].name, n.name)
            } else {
                format!("> {}", n.name)
            };
        }
        if regional {
            let h = &i.hosts[n.host_id as usize];
            route = format!("{} / {} / {}", h.region, h.name, n.name)
        }
        match n.kind {
            Service {
                max_in_flight: cap @ 1..,
                ..
            } => route = format!("{} max_in_flight={cap}", n.name),
            PostgresCluster {
                pool_discipline, ..
            } => {
                route = format!(
                    "{} pool_discipline={}",
                    n.name,
                    format!("{pool_discipline:?}").to_ascii_lowercase()
                )
            }
            _ => {}
        }
        let detail = format!("x{count} {usage:>3}% {state}");
        let len = (left - 6).saturating_sub(detail.len());
        rows.push((
            if fault && phase != 1 { BAD } else { color },
            format!("{route:<len$.len$} {detail}"),
        ))
    }
    v.hits.add(
        1,
        split,
        left,
        upper,
        Action::Pane(0, rows.len().saturating_sub(upper - 2)),
    );
    let offset = (s.offset + s.project.panels[0]).min(rows.len().saturating_sub(upper - 2));
    for (k, (c, t)) in rows.iter().skip(offset).take(upper - 2).enumerate() {
        v.put(3, split + 1 + k, left - 4, *c, t, false)
    }
    let start = split + upper;
    let room = end - start - 3;
    v.card(1, start, left, end - start - 1, "SLA ASSERTIONS & POLICY");
    let mut checks: Vec<_> = errors.iter().map(|e| (BAD, format!("{e} [4]"))).collect();
    for (rule, (_, val, pass)) in sc.assertions.iter().zip(&r.assertions) {
        checks.push((
            verdict(*pass),
            format!("[{}] {}", mark(*pass), assertion(i, rule, *val)),
        ))
    }
    v.hits.add(
        1,
        start,
        left,
        end - start - 1,
        Action::Pane(1, checks.len().saturating_sub(room)),
    );
    let offset = (s.offset + s.project.panels[1]).min(checks.len().saturating_sub(room));
    for (j, (c, t)) in checks.iter().skip(offset).take(room).enumerate() {
        v.put(3, start + 1 + j, left - 4, *c, t, false)
    }
    v.card(
        right,
        split,
        rw,
        space,
        if v.w < 80 {
            "LIVE TELEMETRY"
        } else {
            "LIVE TELEMETRY  /  now & peak"
        },
    );
    type Series = (
        &'static str,
        fn(&syssim_core::Bucket) -> u64,
        f64,
        &'static str,
        Color,
    );
    let series: [Series; 7] = [
        ("Latency p99", |b| b.p99_us, 1000., "ms", ACC),
        ("Error Rate", |b| b.error_rate_bps, 100., "%", WARN),
        ("Host RAM", ram, 1073741824., "GiB", GOOD),
        ("Swap", swap, 1048576., "MiB", WARN),
        ("DB Pool", |b| b.db_pool_pct, 1., "%", ACC),
        ("Replica Lag", |b| b.repl_lag_us, 1000., "ms", GOOD),
        (
            "Active Replicas",
            |b| b.active_replicas.iter().map(|&x| x as u64).sum(),
            1.,
            "",
            ACC,
        ),
    ];
    let slots = (space - 2).min(series.len());
    v.hits.add(
        right,
        split,
        rw,
        space,
        Action::Pane(2, series.len() - slots),
    );
    let shift = (s.offset + s.project.panels[2]).min(series.len() - slots);
    for (j, (label, f, scale, unit, c)) in series.iter().skip(shift).take(slots).enumerate() {
        let y = split + 1 + j * (space - 2) / slots;
        let height = (j + 1) * (space - 2) / slots - j * (space - 2) / slots;
        let values = ts.iter().map(f).collect::<Vec<_>>();
        let peak = values.iter().max().copied().unwrap_or(0);
        let text = if rw > 43 {
            format!(
                "{label:<13} {:>7.2} {unit:<3}    peak {:>7.2} {unit}",
                f(b) as f64 / scale,
                peak as f64 / scale
            )
        } else {
            format!(
                "{label} {:.1}/{:.1}{unit}",
                f(b) as f64 / scale,
                peak as f64 / scale
            )
        };
        v.put(right + 2, y, rw - 4, *c, text, false);
        if height >= 2 {
            v.series(right + 2, y + 1, &values, *c)
        }
        if height >= 3 {
            let width = rw - 4;
            let max = match *label {
                "Host RAM" => i
                    .hosts
                    .iter()
                    .map(|h| h.ram_bytes)
                    .fold(0, u64::saturating_add),
                "Swap" => i
                    .hosts
                    .iter()
                    .map(|h| h.swap_bytes)
                    .fold(0, u64::saturating_add),
                "Error Rate" => 10000,
                "DB Pool" => 100,
                _ => peak,
            };
            let used =
                ((f(b) as u128 * width as u128) / max.max(1) as u128).min(width as u128) as usize;
            v.put(
                right + 2,
                y + 2,
                width,
                *c,
                format!("{}{}", "=".repeat(used), ".".repeat(width - used)),
                false,
            )
        }
    }
    let regions = i
        .hosts
        .iter()
        .map(|h| &h.region)
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    let verdict = if !r.pass {
        "SLA FAIL"
    } else if !errors.is_empty() {
        "POLICY FAIL"
    } else {
        "PASS"
    };
    let summary = if v.w >= 100 {
        format!("Summary: {verdict} - {} RPS across {regions} region{} (p99 {:.2} ms, {price}/mo). Ctrl+P for actions.",grouped(b.rps),if regions==1{""}else{"s"},r.p99_us as f64/1000.)
    } else {
        format!(
            "Summary: {verdict} - {} RPS, p99 {:.2} ms",
            grouped(b.rps),
            r.p99_us as f64 / 1000.
        )
    };
    v.line(
        end - 1,
        if verdict == "PASS" { GOOD } else { WARN },
        summary,
    );
    if let Some(m) = &r.scale {
        for y in end.saturating_sub(5)..end {
            v.line(y, ACC, " ".repeat(w));
        }
        v.line(
            end.saturating_sub(5),
            ACC,
            format!(
                "KV transfer p99 {} us | prefix saved {} tokens | prefill {:.2}% | decode {:.2}%",
                m.kv_transfer_p99_us,
                m.prefix_cache_saved_tokens,
                m.prefill_gpu_util_pct,
                m.decode_gpu_util_pct
            ),
        );
        v.line(end.saturating_sub(4),ACC,format!("WAL lag {} us | RPO lost {} | blackout {} ms | reconnect errors {} / {} handshakes",m.wal_lag_us,m.rpo_lost_writes,m.failover_blackout_ms,m.reconnect_storm_errors,m.reconnect_handshakes));
        v.line(
            end - 3,
            ACC,
            format!(
                "TTFT p50/95/99 {} / {} / {} us | TPOT p50/95/99 {} / {} / {} us",
                m.ttft_p50_us,
                m.ttft_p95_us,
                m.ttft_p99_us,
                m.tpot_p50_us,
                m.tpot_p95_us,
                m.tpot_p99_us
            ),
        );
        v.line(end-2,ACC,format!("KV peak {:.2}% | rejects {} | {:.2} tok/s | USD/1M {} | HPA events {} | ready {} | warming {}",m.kv_cache_peak_pct,m.kv_cache_oom_rejects,m.output_tokens_per_sec,m.usd_per_1m_output_tokens.map_or("n/a".into(),|x|format!("{x:.2}")),m.autoscale_scale_events,m.peak_replicas,m.warming_replicas_peak));
        v.line(end-1,ACC,format!("Overload {} ms | impacted tenants {:.2}% | p99 hit/other {} / {} us | isolation +USD {:.2}",m.overload_window_ms,m.impacted_tenant_pct,m.impacted_tenant_p99_us,m.unaffected_tenant_p99_us,m.isolation_cost_overhead_usd));
    }
    v.card(1, end, w, 4, "REPLAY");
    if w >= 95 {
        for j in 0..=s.time.min(1) {
            let tick = &ts[s.time - j];
            let event = if sc.chaos_events.iter().any(|c| active(c, tick.sec)) {
                "CHAOS"
            } else if s.time > j && tick.active_replicas != ts[s.time - j - 1].active_replicas {
                "HPA"
            } else {
                "STEADY"
            };
            v.put(
                w - 56,
                end + j * 3,
                55,
                ACC,
                format!(
                    " [t={:02}s] {event} {} rps | p99 {:.2}ms | {} bps ",
                    tick.sec,
                    tick.rps,
                    tick.p99_us as f64 / 1000.,
                    tick.error_rate_bps
                ),
                false,
            )
        }
    }

    let playing = if s.playing { "Pause" } else { "Play" };
    v.button(3, end + 1, playing, K::Char(' '));
    let mut status = format!("{} / {}s", b.sec, sc.duration_us.div_ceil(1000000));
    if i.endpoints
        .iter()
        .any(|e| e.steps.iter().any(|x| x.call == Call::Failover))
    {
        status += if b.failover_requests > 0 {
            "   [Failover ACTIVE]"
        } else {
            "   [Failover standby]"
        };
    }
    if let Some(f) = sc.chaos_events.iter().find(|f| active(f, b.sec)) {
        let target = match f.fault {
            Fault::KillHost => &i.hosts[f.target as usize].name,
            Fault::KillRegion => &i.hosts[f.target as usize].region,
            Fault::Delay | Fault::Loss | Fault::Partition => &i.links[f.target as usize].name,
            _ => &i.nodes[f.target as usize].name,
        };
        status += &format!(
            "   Active fault: {} {target} ({}s..{}s)",
            format!("{:?}", f.fault).to_lowercase(),
            f.at / 1000000,
            f.end / 1000000
        )
    } else {
        status += "   No active fault"
    }
    v.put(14, end + 1, w - 15, TEXT, status, false);
    let width = w - 4;
    v.hits.add(2, end + 2, width + 2, 1, Action::Scrub);
    for j in 0..width {
        let start = j * ts.len() / width;
        let stop = ((j + 1) * ts.len()).div_ceil(width);
        let fault = sc
            .chaos_events
            .iter()
            .any(|c| c.at < stop as u64 * 1000000 && c.end > start as u64 * 1000000);
        let here = j == s.time * (width - 1) / s.last().max(1);
        v.put(
            3 + j,
            end + 2,
            1,
            if fault { BAD } else { ACC },
            if here {
                "|"
            } else if fault {
                "#"
            } else {
                "-"
            },
            here,
        )
    }
}
fn blast(v: &mut Canvas, s: &AppState) {
    if let Some(c) = &s.curve {
        v.rule(3, "CAPACITY CURVE   /   b returns to Blast Radius");
        v.line(
            4,
            ACC,
            format!(
                "Max sustainable RPS {}   Bottleneck {}   {}",
                c.max_sustainable_rps
                    .map_or("none".into(), |x| x.to_string()),
                c.bottleneck.as_deref().unwrap_or("-"),
                c.first_failing_metric.as_deref().unwrap_or("-")
            ),
        );
        v.line(
            6,
            DIM,
            "     RPS    p50 us    p99 us   Err bps   Replicas   Monthly USD   Status",
        );
        for (j, p) in c
            .rows
            .iter()
            .skip(s.offset)
            .take(v.h.saturating_sub(10))
            .enumerate()
        {
            v.line(
                7 + j,
                verdict(p.pass),
                format!(
                    "{:8} {:9} {:9} {:9} {:10} {:13.2}   {}",
                    p.rps,
                    p.p50_us,
                    p.p99_us,
                    p.error_bps,
                    p.peak_replicas,
                    p.monthly_usd,
                    mark(p.pass)
                ),
            );
        }
        return;
    }
    v.rule(3, "BLAST RADIUS   /   p99 ms  +  error %");
    v.line(4,TEXT,"Arrows or hjkl move    Enter replay    c compound search    s select pair    r scan singles");
    let Some(m) = &s.matrix else { return };
    let step = if v.h >= 38 {
        3
    } else if v.h >= 23 {
        2
    } else {
        1
    };
    let cols = 5.min((v.w - 15) / 13);
    let width = (v.w - 15) / cols;
    let first = (s.x + 1).saturating_sub(cols);
    let rows = ((v.h - 13) / step).max(1);
    let top = (s.y + 1).saturating_sub(rows);
    for (col, f) in m.faults.iter().skip(first).take(cols).enumerate() {
        let x = 14 + col * width;
        v.put(x, 6, width, ACC, f, false);
        for (j, n) in m.nodes.iter().skip(top).take(rows).enumerate() {
            let y = 7 + j * step;
            v.hits
                .add(x, y, width, step, Action::Cell(col + first, j + top));
            v.put(1, y, 13, TEXT, n, false);
            if let Some(c) = m.cells.iter().find(|c| c.node == *n && c.fault == *f) {
                let (label, color) = match c.risk_level.as_str() {
                    "green" => ("LOW", GOOD),
                    "amber" => ("WARN", WARN),
                    _ => ("FAIL", BAD),
                };
                let sel = !s.pair && s.y == j + top && s.x == col + first;
                v.put(
                    x,
                    y,
                    width - 1,
                    color,
                    format!(
                        "{} {label} {:>5.2}",
                        if sel { ">" } else { " " },
                        c.p99_us as f64 / 1000.
                    ),
                    sel,
                );
                if step >= 2 {
                    v.put(
                        x,
                        y + 1,
                        width - 1,
                        color,
                        format!("  {:>5.2}% err", c.error_rate_bps as f64 / 100.),
                        sel,
                    )
                }
            } else {
                v.put(
                    x,
                    y,
                    width - 1,
                    DIM,
                    "    --",
                    s.y == j + top && s.x == col + first,
                )
            }
        }
    }
    let y = 7 + step * rows.min(m.nodes.len());
    if let Some(c) = &m.synergy {
        v.hits.add(1, y, v.w - 2, 1, Action::Key(K::Char('s')));
        v.line(
            y,
            BAD,
            format!(
                "{} Synergy   {}  /  {}   | singles pass, pair fails",
                if s.pair { ">" } else { " " },
                c.node,
                c.fault
            ),
        )
    } else if m.pairs_tested > 0 {
        v.line(y, WARN, format!("No synergy in {} pairs", m.pairs_tested))
    }
    if let Some(c) = s.cell() {
        v.line(
            y + 1,
            ACC,
            format!(
                "{} / {}   {}    {:.2} ms   {:.2}% errors   OOM hosts {:?}   Window 20-60%",
                c.node,
                c.fault,
                c.severity,
                c.p99_us as f64 / 1000.,
                c.error_rate_bps as f64 / 100.,
                c.oom_hosts
            ),
        );
        let limit = c.replay_op.lines().count().saturating_sub(1);
        v.hits.add(
            1,
            y + 1,
            v.w - 2,
            v.h.saturating_sub(y + 3),
            Action::Pane(3, limit),
        );
        for (k, l) in c
            .replay_op
            .lines()
            .skip(s.project.panels[3].min(limit))
            .take(v.h.saturating_sub(y + 4))
            .enumerate()
        {
            v.line(y + 2 + k, if l.contains("chaos") { WARN } else { TEXT }, l)
        }
    } else {
        v.line(y + 1, DIM, "Unavailable for this node")
    }
}
fn optimize(v: &mut Canvas, s: &AppState) {
    v.rule(3, "COST OPTIMIZER");
    v.line(4,ACC,format!("HA Safe Mode: {}    m floor {} (effective {})    r run    j/k pick    a apply    w write",if s.ha{"ON"}else{"OFF"},s.floor,s.floor.max(if s.ha{2}else{1})));
    let Some(f) = &s.frontier else {
        v.line(
            6,
            TEXT,
            "Press r to evaluate candidates. HA checks survival after losing one service replica.",
        );
        return;
    };
    v.line(
        6,
        if f.ha_n_minus_1_verified { GOOD } else { WARN },
        format!(
            "{} trials   {} Pareto points   N-1 verified: {}",
            f.evaluated,
            f.frontier.len(),
            f.ha_n_minus_1_verified
        ),
    );
    if f.recommendations.is_empty() {
        v.line(8, BAD, "No passing candidate");
        return;
    }
    let base = s.sim.as_ref().map_or(0., |a| a.report.cost.monthly_usd);
    v.line(
        8,
        DIM,
        "    Recommendation          USD / month       Savings       p99 us     Error bps",
    );
    for (j, p) in f.recommendations.iter().enumerate() {
        v.hits.add(1, 9 + j, v.w - 2, 1, Action::Pick(j));
        v.put(
            1,
            9 + j,
            v.w - 2,
            TEXT,
            format!(
                " {}  {:<22}  {:>10.2}   {:>+12.2}   {:>10}   {:>10}",
                if j == s.pick { ">" } else { " " },
                p.label,
                p.monthly_usd,
                base - p.monthly_usd,
                p.p99_us,
                p.error_rate_bps
            ),
            j == s.pick,
        )
    }
    v.hits.add(
        1,
        13,
        v.w - 2,
        v.h.saturating_sub(15),
        Action::Pane(
            4,
            f.recommendations[s.pick]
                .diff
                .lines()
                .count()
                .saturating_sub(1),
        ),
    );
    v.rule(13, "UNIFIED DIFF");
    for (j, l) in f.recommendations[s.pick]
        .diff
        .lines()
        .skip(s.offset)
        .enumerate()
    {
        v.line(
            14 + j,
            match l.chars().next() {
                Some('+') => GOOD,
                Some('-') => BAD,
                _ => DIM,
            },
            l,
        )
    }
}
fn policy(v: &mut Canvas, s: &AppState, a: &Simulation) {
    let p = &s.policy;
    let r = &a.report;
    let (bi, b) = a.baseline();
    let errors = violations(s, a);
    let mut services = vec![];
    let mut breakers = vec![];
    let mut retries = vec![];
    let mut backoff = vec![];
    for n in &a.ir.nodes {
        let name = &n.name;
        match n.kind {
            Service {
                replicas,
                max_retries,
                exponential_backoff,
                ..
            } => {
                services.push(format!("{name} {replicas}"));
                retries.push(format!("{name} {max_retries}"));
                if max_retries > 0 {
                    backoff.push(format!("{name} {exponential_backoff}"))
                }
            }
            Gateway {
                circuit_breaker, ..
            } => breakers.push(format!("{name} {circuit_breaker}")),
            _ => (),
        }
    }
    let limit = |m: Option<f64>| m.map_or("off".to_string(), |n| n.to_string());
    let pct = |x: f64, y: f64| {
        if x == 0. && y > 0. {
            "new".into()
        } else {
            format!("{:+.2}%", (y - x) * 100. / if x == 0. { 1. } else { x })
        }
    };
    let rules = [
        format!(
            "Monthly USD {:.2} <= {}",
            r.cost.monthly_usd,
            limit(p.max_monthly_cost_usd)
        ),
        format!(
            "Replica floor {}  | {}",
            limit(p.min_service_replicas.map(f64::from)),
            services.join(", ")
        ),
        format!(
            "Breaker required {}  | {}",
            p.require_gateway_circuit_breaker,
            breakers.join(", ")
        ),
        format!(
            "Max retries {}  | {}",
            limit(p.max_service_retries.map(f64::from)),
            retries.join(", ")
        ),
        format!(
            "Backoff required {}  | {}",
            p.require_exponential_backoff_on_retry,
            backoff.join(", ")
        ),
        format!("Forbid OOM {}  | {} kills", p.forbid_oom, r.oom_kills),
        format!(
            "p99 regression {}  | limit {}%",
            pct(b.p99_us as f64, r.p99_us as f64),
            limit(p.max_p99_regression_pct)
        ),
        format!(
            "Cost regression {}  | limit {}%",
            pct(b.cost.monthly_usd, r.cost.monthly_usd),
            limit(p.max_cost_regression_pct)
        ),
    ];
    v.rule(
        3,
        if errors.is_empty() {
            "PRODUCTION POLICY   PASS"
        } else {
            "POLICY FAIL  /  see failed rules"
        },
    );
    let mut lines = vec![];
    for (j, t) in rules.into_iter().enumerate() {
        let id = format!("P00{}", j + 1);
        let fail = errors
            .iter()
            .filter(|e| e.starts_with(&id))
            .map(|e| &e[5..])
            .collect::<Vec<_>>();
        let ok = fail.is_empty();
        lines.push((
            verdict(ok),
            format!(
                "{id}   {}    {}",
                mark(ok),
                if ok { t } else { fail.join(" / ") }
            ),
        ))
    }
    lines.push((
        ACC,
        format!(
            "{:<18}{:>13}{:>13}{:>13}",
            "ARCHITECTURE", "Base", "Working", "Delta"
        ),
    ));
    let peak =
        |r: &Report| r.hosts.iter().map(|h| h.peak_ram_bytes).max().unwrap_or(0) as f64 / 1048576.;
    for (key, x, y) in [
        ("p50 us", b.p50_us as f64, r.p50_us as f64),
        ("p95 us", b.p95_us as f64, r.p95_us as f64),
        ("p99 us", b.p99_us as f64, r.p99_us as f64),
        ("p99.9 us", b.p999_us as f64, r.p999_us as f64),
        (
            "Error rate bps",
            b.error_rate_bps as f64,
            r.error_rate_bps as f64,
        ),
        ("Peak host RAM MiB", peak(b), peak(r)),
        ("OOM kills", b.oom_kills as f64, r.oom_kills as f64),
        ("SPOF count", spof(bi) as f64, spof(&a.ir) as f64),
        ("Monthly cost USD", b.cost.monthly_usd, r.cost.monthly_usd),
    ] {
        lines.push((
            if x == y { TEXT } else { verdict(y < x) },
            format!("{key:<18}{x:>13.2}{y:>13.2}{:>+13.2}", y - x),
        ))
    }
    v.hits.add(
        1,
        4,
        v.w - 2,
        v.h - 6,
        Action::Pane(7, lines.len().saturating_sub(1)),
    );
    for (j, (c, t)) in lines.into_iter().skip(s.offset.min(17)).enumerate() {
        v.line(4 + j, c, t)
    }
}
fn source(v: &mut Canvas, s: &AppState) {
    let split = if v.w < 90 { v.w / 2 } else { v.w * 3 / 5 };
    let mut x = 1;
    for (j, label) in [".infra", ".prof", ".op"].iter().enumerate() {
        let t = format!(
            "[{label}{}]",
            if s.src[j] != s.original[j] { "*" } else { "" }
        );
        v.put(x, 3, t.len(), ACC, &t, j == s.buffer);
        v.hits.add(x, 3, t.len(), 1, Action::Buffer(j));
        x += t.len() + 1
    }
    v.put(
        x,
        3,
        split.saturating_sub(x),
        WARN,
        if s.editor.insert {
            "INSERT  Esc exit"
        } else {
            "i Edit"
        },
        false,
    );
    v.put(split, 3, v.w - split, ACC, "QUICK-TUNE   h/l node", false);
    let mut x = split;
    for (label, k) in [
        ("[Format]", 'f'),
        ("[Save & Run]", 's'),
        ("[Snippets]", ' '),
    ] {
        v.put(x, 4, label.len(), GOOD, label, false);
        v.hits.add(x, 4, label.len(), 1, Action::Ctrl(k));
        x += label.len() + 1
    }
    let mut y = 4;
    let mut pos = 0;
    let cursor = s.editor.pos[s.buffer];
    let w = split - 7;
    for (j, t) in s.src[s.buffer].split('\n').enumerate() {
        let p = pos;
        pos += t.len() + 1;
        if j < s.scroll {
            continue;
        }
        if y >= v.h - 4 {
            break;
        }
        let bad =
            j + 1 == s.error_line() && s.diagnostic.starts_with(["infra", "prof", "op"][s.buffer]);
        let col = if s.editor.insert && (p..pos).contains(&cursor) {
            Some(t.get(..cursor - p).unwrap_or("").chars().count())
        } else {
            None
        };
        let shift = col.unwrap_or(0).saturating_sub(w - 1);
        v.hits.add(1, y, split - 2, 1, Action::Edit(j, shift));
        v.put(
            1,
            y,
            4,
            if bad { BAD } else { DIM },
            format!("{:>3}", j + 1),
            bad,
        );
        let mut quoted = false;
        let mut comment = false;
        let mut color = TEXT;
        for (k, (idx, c)) in t.char_indices().enumerate() {
            if c == '"' {
                quoted = !quoted
            }
            if !quoted && (c == '#' || t[idx..].starts_with("//")) {
                comment = true
            }
            if comment {
                color = DIM
            } else if quoted || c == '"' {
                color = GOOD
            } else if !c.is_ascii_alphanumeric() && c != '_' && c != '%' {
                color = TEXT
            } else if color == TEXT {
                let word = t[idx..]
                    .split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                    .next()
                    .unwrap_or("");
                color = if c.is_ascii_digit() {
                    WARN
                } else if matches!(
                    word,
                    "cluster"
                        | "host"
                        | "node"
                        | "link"
                        | "route"
                        | "profile"
                        | "scenario"
                        | "workload"
                        | "chaos"
                        | "assert"
                        | "import"
                        | "autoscale"
                        | "canary"
                        | "shadow"
                ) {
                    ACC
                } else {
                    Color::White
                }
            }
            if k >= shift && k - shift < w {
                v.put(6 + k - shift, y, 1, color, c.to_string(), col == Some(k))
            }
        }
        if col == Some(t.chars().count()) {
            v.put(6 + col.unwrap() - shift, y, 1, ACC, " ", true)
        }
        y += 1;
        if bad {
            v.put(
                6,
                y,
                w,
                BAD,
                format!("^^^ {}", s.diagnostic.lines().next().unwrap_or("")),
                false,
            );
            y += 1
        }
    }
    v.put(
        split,
        15,
        v.w - split,
        if s.diagnostic.is_empty() { GOOD } else { BAD },
        format!(
            "Compile: {}",
            if !s.diagnostic.is_empty() {
                s.diagnostic.lines().next().unwrap_or("")
            } else if s.sim.is_some() {
                "OK"
            } else {
                "pending"
            }
        ),
        false,
    );
    if let Some(j) = s.editor.menu {
        let items = ide::snippets(s);
        let first = j.saturating_sub(6);
        for (k, item) in items.iter().enumerate().skip(first).take(9) {
            v.put(
                3,
                5 + k - first,
                split - 5,
                ACC,
                format!("{item:<70}"),
                k == j,
            )
        }
    }
    if let Some(a) = &s.sim {
        let r = &a.report;
        for (j, t) in [
            format!("SLA: {}", mark(r.pass)),
            format!("p99: {:.2} ms", r.p99_us as f64 / 1000.),
            format!("Error rate: {:.2}%", r.error_rate_bps as f64 / 100.),
            format!("Monthly cost: USD {:.2}", r.cost.monthly_usd),
        ]
        .iter()
        .enumerate()
        {
            v.put(split, 16 + j, v.w - split, verdict(r.pass), t, false)
        }
    }
    if let Some(a) = &s.sim {
        if let Some(n) = a.ir.nodes.get(s.node) {
            v.put(
                split,
                5,
                v.w - split,
                ACC,
                format!("< {} >  {}/{}", n.name, s.node + 1, a.ir.nodes.len()),
                false,
            );
            let controls = knobs(n);
            if controls.is_empty() {
                v.put(split, 7, v.w - split, DIM, "No adjustable values", false)
            }
            for (j, k) in controls.iter().enumerate() {
                v.hits.add(split, 7 + j, v.w - split, 1, Action::Knob(j));
                v.put(
                    split,
                    7 + j,
                    v.w - split,
                    TEXT,
                    format!(
                        "{} {}  {}",
                        if j == s.knob { ">" } else { " " },
                        k.0,
                        k.value(0)
                    ),
                    j == s.knob,
                )
            }
            v.put(split, 13, v.w - split, DIM, "Tab knob   +/- edit", false);
            v.put(split, 14, v.w - split, DIM, "u undo     R reset", false);
        }
    }
    if !s.diagnostic.is_empty() {
        v.line(
            v.h - 3,
            BAD,
            s.diagnostic.lines().next().unwrap_or_default(),
        )
    }
}
fn export(v: &mut Canvas, s: &AppState) {
    v.rule(
        3,
        &format!(
            "EXPORT   [ ] {}    e write    i ingest    j/k scroll",
            [
                "Docker Compose",
                "Kubernetes",
                "Envoy",
                "Terraform (AWS/GCP)"
            ][s.target]
        ),
    );
    v.hits.add(
        1,
        5,
        v.w - 2,
        v.h - 7,
        Action::Pane(
            6,
            s.preview
                .values()
                .map(|s| s.lines().count() + 1)
                .sum::<usize>()
                .saturating_sub(1),
        ),
    );
    for (j, l) in s
        .preview
        .iter()
        .flat_map(|(k, t)| std::iter::once(format!("--- {k}")).chain(t.lines().map(str::to_owned)))
        .skip(s.offset)
        .take(v.h - 7)
        .enumerate()
    {
        v.line(5 + j, if l.starts_with("---") { ACC } else { TEXT }, l)
    }
}
fn overlay(v: &mut Canvas, m: &Modal, s: &AppState) {
    let mut lines = vec![];
    let mut skip = 0;
    let title = match m {
        Modal::Tool(t) => {
            let (title, rows, offset) = t.rows(s, v.h.saturating_sub(8).min(11));
            lines = rows;
            skip = offset;
            title
        }
        Modal::Help => {
            for (a, b) in [
                ("Ctrl+P or :  Palette", "x  Quick chaos   W  Watch"),
                ("o  Open file", "S  Save report"),
                ("1-7  Change view", "p  Load preset"),
                ("Space  Play / pause", "0  Reset replay"),
                ("h/l  Step   Shift+<- ->  5s", "j/k  Scroll / select"),
                ("Blast   c  Search pairs", "s  Singles / pair"),
                ("Enter  Replay selection", "r  Run current task"),
                ("Optimize   h  N-1", "m  Replica floor"),
                ("a  Apply candidate", "w  Save candidate"),
                ("Source   [ ]  Buffer", "h/l  Select node"),
                ("Tab  Next knob   +/-  Tune", "u  Undo   R  Reset"),
                ("Export   [ ]  Target", "e  Save   i  Ingest"),
                ("Esc  Close", "q  Quit"),
            ] {
                lines.push(format!("{a:<28}{b}"))
            }
            "KEYBOARD GUIDE"
        }
        Modal::Presets(n) => {
            lines.push("j/k select    Enter load    Esc close".into());
            for (j, p) in PRESETS.iter().enumerate() {
                lines.push(format!(
                    "{}  {}  {p}",
                    if j == *n { ">" } else { " " },
                    j + 1
                ))
            }
            "OPEN PRESET"
        }
        Modal::Confirm(paths) => {
            lines.push("Replace existing files?  y save / n cancel".into());
            lines.extend(paths.iter().map(|(p, _)| p.display().to_string()));
            "CONFIRM WRITE"
        }
        Modal::Input(input) => {
            lines.push("Enter loads bundled telemetry from an empty field.".into());
            lines.push("Or type one JSON path or traces.json|metrics.json".into());
            lines.push(format!("> {input}_"));
            "OFFLINE TELEMETRY"
        }
        Modal::Review => {
            if let Some(out) = &s.ingest {
                lines.push(format!("{} spans  |  {} workload", out.spans, out.shape));
                lines.extend(
                    out.profile
                        .lines()
                        .filter(|l| l.contains("usl "))
                        .map(str::to_owned),
                );
                lines.push("Enter apply .prof + .op    Esc cancel".into())
            }
            "REVIEW TELEMETRY"
        }
    };
    let desired = match m {
        Modal::Tool(Tool::Palette(..) | Tool::Chaos { .. }) | Modal::Presets(_) => 62,
        _ => 94,
    };
    let w = (v.w - 4).min(desired);
    let h = (lines.len() + 5).min(v.h - 2);
    let x = (v.w - w) / 2;
    let y = (v.h - h) / 2;
    for row in y - 1..=y + h {
        v.put(x - 1, row, w + 2, DIM, " ".repeat(w + 2), false)
    }
    for j in 0..h {
        v.put(
            x,
            y + j,
            w,
            ACC,
            if j == 0 || j == h - 1 {
                format!("+{}+", "-".repeat(w - 2))
            } else {
                format!("|{}|", " ".repeat(w - 2))
            },
            false,
        )
    }
    v.put(x + 2, y, w - 4, ACC, format!(" {title} "), true);
    if let Modal::Presets(_) = m {
        for j in 0..PRESETS.len() {
            v.hits.add(
                x + 1,
                y + 3 + j,
                w - 2,
                1,
                if j < 9 {
                    Action::Key(K::Char((b'1' + j as u8) as char))
                } else {
                    Action::Preset(j)
                },
            )
        }
    }
    if let Modal::Tool(t) = m {
        for j in 0..lines.len().saturating_sub(1) {
            if matches!(t, Tool::Chaos { .. }) && j < 4 {
                v.hits.add(x + 1, y + 3 + j, 18, 1, Action::Choice(j + 10));
            }
            let inset = if matches!(t, Tool::Chaos { .. }) && j < 4 {
                19
            } else {
                1
            };
            v.hits.add(
                x + inset,
                y + 3 + j,
                w - inset - 1,
                1,
                Action::Choice(skip + j),
            );
        }
    }
    let mut bx = x + 2;
    match m {
        Modal::Input(_) | Modal::Review => bx = v.button(bx, y + h - 2, "Continue", K::Enter),
        Modal::Confirm(_) => bx = v.button(bx, y + h - 2, "Yes, save", K::Char('y')),
        _ => (),
    }
    v.button(bx, y + h - 2, "Close", K::Esc);
    for (j, t) in lines.iter().take(h - 4).enumerate() {
        v.put(x + 2, y + 2 + j, w - 4, TEXT, t, t.starts_with('>'))
    }
}
pub fn render(frame: &mut Frame, s: &AppState) {
    let area = frame.area();
    let (w, h) = (area.width as usize, area.height as usize);
    let mut v = Canvas {
        b: frame.buffer_mut(),
        cursor: s.time,
        hits: s.hits.borrow_mut(),
        w,
        h,
        theme: s.theme,
        mono: s.mono || s.theme == 4,
        ascii: true,
    };
    v.hits.0.clear();
    if w < 60 || h < 18 {
        let msg = format!("Terminal too small (min 60x18, current {w}x{h})");
        if w >= 20 && w < msg.len() {
            let parts = [
                "Terminal too small",
                "(min 60x18,",
                &format!("current {w}x{h})"),
            ];
            for (j, line) in parts.iter().enumerate() {
                v.put(
                    w.saturating_sub(line.len()) / 2,
                    h.saturating_sub(3) / 2 + j,
                    w,
                    WARN,
                    line,
                    false,
                )
            }
            return;
        }
        let rows = msg.as_bytes().chunks(w.max(1));
        let y = h.saturating_sub(rows.len()) / 2;
        for (j, l) in rows.enumerate() {
            v.put(
                w.saturating_sub(l.len()) / 2,
                y + j,
                w,
                WARN,
                String::from_utf8_lossy(l),
                false,
            )
        }
        return;
    }
    let cluster = s
        .sim
        .as_ref()
        .map_or("workspace", |a| a.ir.cluster_name.as_str());
    v.line(
        0,
        ACC,
        format!(
            "{}    /    {cluster}    /    {}",
            concat!("SYSSIM v", env!("CARGO_PKG_VERSION")),
            s.name
        ),
    );
    let labels = if w >= 120 {
        [
            "Overview",
            "Blast Radius",
            "HA Optimizer",
            "Policy & Diff",
            "Editor",
            "Export IaC",
            "Arch Map",
        ]
    } else if w >= 90 {
        [
            "Overview", "Blast", "Optimize", "Policy", "IDE", "Export", "Map",
        ]
    } else {
        ["Run", "Blast", "HA", "Policy", "IDE", "IaC", "Map"]
    };
    let mut x = 1;
    for (j, name) in labels.iter().enumerate() {
        let t = format!("[{}] {name}", j + 1);
        v.put(x, 1, t.len(), ACC, &t, s.tab == TABS[j]);
        v.hits.add(
            x,
            1,
            t.len(),
            1,
            Action::Key(K::Char((b'1' + j as u8) as char)),
        );
        x += t.len() + if w >= 115 { 3 } else { 1 };
    }
    let mut x = 1;
    let buttons: &[(&str, char)] = match s.tab {
        Tab::Map | Tab::Overview => &[],
        Tab::Blast => &[
            ("Metastable", 'm'),
            ("Capacity Curve", 'b'),
            ("Scan Blast", 'r'),
            ("Compound Search", 'c'),
            ("Replay Fault", '\n'),
        ],
        Tab::Optimize => &[
            (if s.ha { "HA: ON" } else { "HA: OFF" }, 'h'),
            ("Floor", 'm'),
            ("Run", 'r'),
            ("Apply", 'a'),
            ("Save", 'w'),
        ],
        Tab::Policy => &[("Re-run", 'r')],
        Tab::Source => &[
            ("[", '['),
            ("]", ']'),
            ("Prev", 'h'),
            ("Next", 'l'),
            ("-", '-'),
            ("+", '+'),
            ("Undo", 'u'),
            ("Reset", 'R'),
        ],
        Tab::Export => &[
            ("Prev", '['),
            ("Next", ']'),
            ("Export", 'e'),
            ("Ingest", 'i'),
        ],
    };
    for &(label, k) in buttons {
        x = v.button(x, 2, label, if k == '\n' { K::Enter } else { K::Char(k) })
    }
    match s.tab {
        Tab::Overview | Tab::Policy => {
            if let Some(a) = &s.sim {
                if s.tab == Tab::Overview {
                    overview(&mut v, s, a)
                } else {
                    policy(&mut v, s, a)
                }
            } else {
                v.line(4, BAD, s.diagnostic.lines().next().unwrap_or_default())
            }
        }
        Tab::Map => arch(&mut v, s),
        Tab::Blast => blast(&mut v, s),
        Tab::Optimize => optimize(&mut v, s),
        Tab::Source => source(&mut v, s),
        Tab::Export => export(&mut v, s),
    }
    let status = if let Some(job) = s.running.iter().rev().flatten().next() {
        format!("{}  {job}", ["|", "/", "-", "\\"][s.phase % 4])
    } else if !s.message.is_empty() {
        s.message.clone()
    } else {
        if s.project.watch {
            "Watching files"
        } else {
            "Ready"
        }
        .into()
    };
    let mut bx = 1;
    for (label, k) in [
        ("Help", '?'),
        ("Preset", 'p'),
        ("Re-run", 'r'),
        ("Quit", 'q'),
        ("Open", 'o'),
        ("Save Report", 'S'),
        ("Actions", ':'),
    ] {
        if bx + label.len() + 5 + status.len().min(w / 2) < w {
            bx = v.button(bx, h - 2, label, K::Char(k))
        }
    }
    v.put(
        bx,
        h - 2,
        w.saturating_sub(bx + 1),
        if s.diagnostic.is_empty() { DIM } else { BAD },
        &status,
        false,
    );
    let hints = [
        "Space play | Arrows scrub",
        "Double click to replay",
        "h HA | r run | a apply",
        "Scroll to see deltas",
        "Tab knob | +/- tune | u undo",
        "[ ] target | e save | i ingest",
        "v view | arrows select | [ ] replay",
    ];
    let hint = if w >= 90 {
        format!(
            "Ctrl+P actions | 1-7 tabs | {} | ? Help | q Quit",
            hints[s.tab as usize]
        )
    } else {
        format!("1-7 | {} | ? Help | q Quit", hints[s.tab as usize])
    };
    v.put(1, h - 1, w - 2, ACC, hint, false);
    if s.project.watch && !s.diagnostic.is_empty() {
        v.put(
            1,
            h - 2,
            w - 2,
            BAD,
            s.diagnostic.lines().next().unwrap_or("Reload failed"),
            false,
        )
    }
    if let Some(m) = &s.modal {
        v.hits.0.clear();
        overlay(&mut v, m, s)
    }
}

fn layer(n: &NodeIr) -> usize {
    match n.kind {
        Cdn { .. } => 0,
        Gateway { .. } => 1,
        Service { .. } => match n.engine.spec.as_ref().map(|e| e.category.as_str()) {
            Some("frontend") => 0,
            Some("realtime") => 1,
            _ => 2,
        },
        Queue { .. } => 3,
        _ => 4,
    }
}
fn engine_name(n: &NodeIr) -> &str {
    n.engine.spec.as_ref().map_or(
        match n.kind {
            Cdn { .. } => "cdn",
            Gateway { .. } => "gateway",
            Service { .. } => "service",
            Queue { .. } => "queue",
            Redis { .. } => "redis",
            PostgresCluster { .. } => "postgres",
            ObjectStore { .. } => "object_store",
            ExternalApi { .. } => "external_api",
        },
        |e| e.id.as_str(),
    )
}
fn arch(v: &mut Canvas, s: &AppState) {
    let Some(a) = &s.sim else {
        v.line(4, BAD, &s.diagnostic);
        return;
    };
    let ir = &a.ir;
    let r = &a.report;
    let Some(b) = r.timeseries.get(s.time) else {
        return;
    };
    let mut x = 1;
    for (j, k) in ["[ Logical Flow ]", "[ Physical Machines ]", "[ Protocols ]"]
        .iter()
        .enumerate()
    {
        v.put(x, 3, k.len(), ACC, k, s.map_view == j);
        v.hits.add(x, 3, k.len(), 1, Action::Map(j));
        x += k.len() + 2
    }
    let w = v.w * 2 / 3;
    let mut y = 5;
    let chip = |v: &mut Canvas, x: usize, y: usize, n: &NodeIr| {
        let label = format!("[{}]", n.name);
        let width = label.len().min(w.saturating_sub(x));
        v.put(x, y, width, GOOD, label, n.id as usize == s.node);
        v.hits.add(x, y, width, 1, Action::Node(n.id as usize));
        width + 1
    };
    if s.map_view == 0 {
        for (j, k) in [
            "L0 EDGE / CLIENT",
            "L1 INGRESS / MESH",
            "L2 SERVICES / AI",
            "L3 STREAMING",
            "L4 DATA / CACHE",
        ]
        .iter()
        .enumerate()
        {
            v.put(1, y, 18, ACC, k, false);
            let mut x = 19;
            for n in ir.nodes.iter().filter(|n| layer(n) == j) {
                if x + n.name.len() + 2 > w {
                    x = 19;
                    y += 1
                }
                x += chip(v, x, y, n)
            }
            y += 1;
        }
    } else if s.map_view == 1 {
        for h in &ir.hosts {
            let nodes = ir
                .nodes
                .iter()
                .filter(|n| n.host_id == h.id)
                .collect::<Vec<_>>();
            let load = (b.host_cpu_us[h.id as usize].saturating_mul(100)
                / (1_000_000 * h.cpu_cores.max(1) as u64))
                .min(100);
            let ram = b.host_ram_bytes[h.id as usize].saturating_mul(100) / h.ram_bytes.max(1);
            v.put(
                1,
                y,
                w - 1,
                ACC,
                format!(
                    "+ HOST {} ({} | {}c/{}GB | CPU {}% | RAM {}%) +",
                    h.name,
                    h.region,
                    h.cpu_cores,
                    h.ram_bytes >> 30,
                    load,
                    ram
                ),
                false,
            );
            y += 1;
            let mut x = 3;
            for n in nodes {
                if x + n.name.len() + 2 > w {
                    x = 3;
                    y += 1
                }
                x += chip(v, x, y, n)
            }
            y += 1;
            v.put(1, y, w - 1, DIM, format!("+{}+", "-".repeat(w - 4)), false);
            y += 1
        }
    }
    let fault = ir.scenarios[0]
        .chaos_events
        .iter()
        .any(|c| active(c, b.sec));
    y += 1;
    v.put(
        1,
        y,
        w - 1,
        ACC,
        format!(
            "WIRED HOPS   t={}s   [ ] replay   v view   arrows inspect",
            b.sec
        ),
        false,
    );
    y += 1;
    let steps = ir
        .endpoints
        .iter()
        .flat_map(|e| &e.steps)
        .filter_map(|st| st.link.map(|l| (&ir.links[l as usize], st.call)))
        .collect::<Vec<_>>();
    for (l, call) in &steps {
        if y >= v.h - 3 {
            break;
        }
        let from = &ir.nodes[l.from as usize];
        let to = &ir.nodes[l.to as usize];
        let (left, right) = if s.map_view == 1 {
            (
                &ir.hosts[from.host_id as usize].name,
                &ir.hosts[to.host_id as usize].name,
            )
        } else {
            (&from.name, &to.name)
        };
        let arrow = if fault {
            "!--[XXX]--!"
        } else {
            ["--[>>>]-->", "--[>> ]-->", "--[ >>]-->"][s.frame_tick % 3]
        };
        let wan = if ir.hosts[from.host_id as usize].region != ir.hosts[to.host_id as usize].region
        {
            "WAN"
        } else {
            ""
        };
        v.put(
            1,
            y,
            w - 2,
            if fault { BAD } else { TEXT },
            format!(
                "{left:>13.13} {arrow} {right:<14.14} {:<13} {:<8} +{:.2}ms {wan}",
                l.protocol,
                format!("{call:?}").to_lowercase(),
                l.base_latency_us as f64 / 1000.
            ),
            l.to as usize == s.node,
        );
        v.hits.add(1, y, w - 2, 1, Action::Node(l.to as usize));
        y += 1
    }
    let Some(n) = ir.nodes.get(s.node) else {
        return;
    };
    let h = &ir.hosts[n.host_id as usize];
    let x = w + 1;
    let width = v.w - x - 1;
    v.card(x, 5, width, v.h - 8, "HOP INSPECTOR");
    let mut lines = vec![
        format!("L{}  {}", layer(n), n.name),
        format!("Engine  {}", engine_name(n)),
        format!("{} / {}", h.name, h.region),
        format!("Mesh  {}", h.mesh),
        format!(
            "Load {}%   Replicas {}",
            b.node_load_pct[s.node],
            if matches!(n.kind, Service { .. }) {
                b.active_replicas[s.node]
            } else {
                replicas(n)
            }
        ),
        format!(
            "Pool {}%  Lag {}  VRAM {}GB",
            b.db_pool_pct, b.consumer_lag[s.node], n.engine.vram_gb
        ),
        format!("Monthly USD {:.2}", r.cost.nodes[s.node]),
    ];
    for incoming in [true, false] {
        let names = ir
            .links
            .iter()
            .filter_map(|l| {
                if incoming && l.to == n.id {
                    Some(&ir.nodes[l.from as usize].name)
                } else if !incoming && l.from == n.id {
                    Some(&ir.nodes[l.to as usize].name)
                } else {
                    None
                }
            })
            .cloned()
            .collect::<Vec<_>>();
        lines.push(format!(
            "{} {}",
            if incoming { "In " } else { "Out" },
            names.join(", ")
        ))
    }
    lines.push("SYNC WATERFALL / model ms".into());
    let mut total = 0.;
    let route = ir
        .endpoints
        .iter()
        .find(|e| e.steps.iter().any(|x| x.node == n.id));
    for (l, call) in steps
        .into_iter()
        .filter(|(l, _)| route.is_some_and(|e| e.steps.iter().any(|x| x.link == Some(l.id))))
    {
        if matches!(call, Call::Sync | Call::OnMiss) {
            let dest = &ir.nodes[l.to as usize];
            let ms = (l.base_latency_us
                + dest.engine.spec.as_ref().map_or(0, |m| m.base_latency_us))
                as f64
                / 1000.;
            total += ms;
            lines.push(format!("{:<14.14} +{ms:.2}  {total:.2}", dest.name))
        }
    }
    for (j, t) in lines.iter().take(v.h - 10).enumerate() {
        v.put(
            x + 2,
            6 + j,
            width - 4,
            if j == 0 || j == 9 { ACC } else { TEXT },
            t,
            false,
        )
    }
}
