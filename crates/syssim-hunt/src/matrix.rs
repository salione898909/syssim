use super::*;
use std::cmp::Reverse;
#[derive(Serialize, Debug)]
pub struct Matrix {
    pub nodes: Vec<String>,
    pub faults: Vec<String>,
    pub cells: Vec<Cell>,
    pub pairs_tested: usize,
    pub synergy: Option<Cell>,
}
#[derive(Serialize, Debug)]
pub struct Cell {
    pub node: String,
    pub fault: String,
    pub severity: String,
    pub p99_us: u64,
    pub error_rate_bps: u64,
    pub oom_hosts: Vec<String>,
    pub sla_pass: bool,
    pub risk_level: String,
    pub replay_op: String,
}
#[derive(Clone)]
struct Case {
    node: String,
    kind: String,
    severity: String,
    line: String,
    event: ChaosEventIr,
}
fn cases(i: &SysSimIr, s: &ScenarioIr) -> Vec<Case> {
    let mut tests = vec![];
    for n in &i.nodes {
        let mut push = |fault, target, value, count, kind: &str, severity: &str, line: String| {
            tests.push(Case {
                node: n.name.clone(),
                kind: kind.into(),
                severity: severity.into(),
                line,
                event: ChaosEventIr {
                    fault,
                    target,
                    value,
                    count,
                    at: s.duration_us / 5,
                    end: ((s.duration_us as u128 * 3 / 5) as u64).max(1),
                },
            })
        };
        let multiple = matches!(n.kind, Service { .. } | PostgresCluster { .. });
        push(
            Fault::Kill,
            n.id,
            0,
            multiple.then_some(1),
            "Kill",
            "1 instance",
            format!("kill {}{}", n.name, if multiple { " count 1" } else { "" }),
        );
        if let Some(l) = i.links.iter().find(|l| l.to == n.id) {
            push(
                Fault::Delay,
                l.id,
                50000,
                None,
                "Delay",
                "50 ms",
                format!("delay {} 50ms", l.name),
            );
            push(
                Fault::Loss,
                l.id,
                500,
                None,
                "Loss",
                "5%",
                format!("loss {} 5%", l.name),
            );
        }
        if matches!(n.kind, Service { .. }) {
            push(
                Fault::CpuThrottle,
                n.id,
                5000,
                None,
                "CPU throttle",
                "50%",
                format!("cpu_throttle {} 50%", n.name),
            );
            push(
                Fault::Leak,
                n.id,
                1048576,
                None,
                "Leak",
                "1 MiB/request",
                format!("leak {} 1MB", n.name),
            );
        }
    }
    tests
}
fn test(i: &SysSimIr, base: &ScenarioIr, events: &[&Case]) -> Result<Cell, String> {
    let mut s = base.clone();
    let mut extra = String::new();
    for c in events {
        let e = &c.event;
        s.chaos_events.push(e.clone());
        extra += &format!("  chaos at {}us {} for {}us\n", e.at, c.line, e.end - e.at)
    }
    let r = run(i, &s, s.seed)?;
    let prefix = counterexample(i, base, "");
    let offset = prefix.find("  assert ").unwrap_or(prefix.len() - 2);
    let replay_op = format!("{}{}{}", &prefix[..offset], extra, &prefix[offset..]);
    let risk = if !r.pass || r.oom_kills > 0 {
        "red"
    } else if r.error_rate_bps > 0 || r.p99_us >= 50000 || r.retries > 0 {
        "amber"
    } else {
        "green"
    };
    Ok(Cell {
        node: events
            .iter()
            .map(|x| x.node.as_str())
            .collect::<Vec<_>>()
            .join(" + "),
        fault: events
            .iter()
            .map(|x| x.kind.as_str())
            .collect::<Vec<_>>()
            .join(" + "),
        severity: events
            .iter()
            .map(|x| x.severity.as_str())
            .collect::<Vec<_>>()
            .join(" + "),
        p99_us: r.p99_us,
        error_rate_bps: r.error_rate_bps,
        oom_hosts: r
            .hosts
            .iter()
            .zip(&i.hosts)
            .filter(|(m, _)| m.oom_kill_count > 0)
            .map(|(_, h)| h.name.clone())
            .collect(),
        sla_pass: r.pass,
        risk_level: risk.into(),
        replay_op,
    })
}
pub fn matrix(i: &SysSimIr, budget: usize) -> Result<Matrix, String> {
    let mut base = i.scenarios.first().ok_or("scenario required")?.clone();
    base.chaos_events.clear();
    let tests = cases(i, &base);
    let cells = parallel(&tests, |c| test(i, &base, &[c]))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Matrix {
        nodes: i.nodes.iter().map(|n| n.name.clone()).collect(),
        faults: ["Kill", "Delay", "Loss", "CPU throttle", "Leak"]
            .map(String::from)
            .to_vec(),
        cells,
        pairs_tested: 0,
        synergy: None,
    };
    if budget == 0 {
        return Ok(out);
    }
    if !run(i, &base, base.seed)?.pass {
        return Err("compound search needs a passing clean baseline".into());
    }
    let mut top: Vec<_> = (0..tests.len())
        .filter(|&x| out.cells[x].sla_pass)
        .collect();
    top.sort_by_key(|&j| {
        let c = &out.cells[j];
        Reverse((c.oom_hosts.len(), c.error_rate_bps, c.p99_us))
    });
    top.truncate(16);
    let mut pairs = vec![];
    for (k, &a) in top.iter().enumerate() {
        for &b in &top[k + 1..] {
            if tests[a].node != tests[b].node {
                pairs.push((a, b))
            }
        }
    }
    pairs.truncate(budget);
    for chunk in pairs.chunks(4) {
        let results = parallel(chunk, |&(a, b)| test(i, &base, &[&tests[a], &tests[b]]));
        out.pairs_tested += results.len();
        for r in results {
            let c = r?;
            if !c.sla_pass {
                out.synergy = Some(c);
                return Ok(out);
            }
        }
    }
    Ok(out)
}
