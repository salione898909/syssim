use super::*;
use serde::Serialize;
use serde_yaml::Value;
use std::{path::PathBuf, process::Command, time::Instant};
const BASE: &str = include_str!("../../../benchmarks/blind_test_stack/stack.infra");
const PROF: &str = include_str!("../../../benchmarks/blind_test_stack/stack.prof");
const OP: &str = "scenario outage {
 seed: 577
 duration: 6s
 workload /api/order constant 450rps
 chaos at 1s kill hot for 3s
 assert error_rate <= 1%
 assert p99 <= 50ms
}
";
fn env(v: &Value, k: &str) -> Option<String> {
    let e = &v["environment"];
    e[k].as_str()
        .map(String::from)
        .or_else(|| e[k].as_u64().map(|n| n.to_string()))
        .or_else(|| {
            e.as_sequence()?
                .iter()
                .find_map(|s| s.as_str()?.strip_prefix(&format!("{k}=")).map(String::from))
        })
}
fn time(v: String) -> Option<String> {
    let n = v.trim_end_matches(['m', 's', 'u']);
    if !matches!(&v[n.len()..], "" | "ms" | "us" | "s") || n.parse::<u32>().ok()? == 0 {
        return None;
    }
    Some(if n == v { format!("{v}ms") } else { v })
}
pub fn init(dir: PathBuf, preset: &str, compose: Option<PathBuf>) -> ResultOf<()> {
    let (discipline, mut pool, mut acq, mut redis) = match preset {
        "go-redis-pg" => ("random", 2, "25ms".to_owned(), "10ms".to_owned()),
        "node-pg-redis" => ("fifo", 10, "30ms".into(), "12ms".into()),
        "py-sqlalchemy-redis" => ("fifo", 5, "25ms".into(), "15ms".into()),
        "java-hikari-redis" => ("fifo", 10, "250ms".into(), "20ms".into()),
        _ => ("fifo", 1, "35ms".into(), "1ms".into()),
    };
    let mut notes=format!("# {preset} illustrative inputs. [TODO: verify] CPU, memory, workers, SQL throughput, network, hit rate, retries, timeouts and traffic.\n");
    if let Some(path) = compose {
        let doc: Value = serde_yaml::from_str(&fs::read_to_string(path)?)?;
        let mut app = false;
        for (name, v) in doc["services"].as_mapping().ok_or("missing services")? {
            let name = name.as_str().ok_or("invalid service")?;
            let image = v["image"].as_str().unwrap_or(name).to_lowercase();
            let role = if ["redis", "valkey", "memcached"]
                .iter()
                .any(|s| image.contains(s))
            {
                "cache"
            } else if ["postgres", "mysql", "mariadb"]
                .iter()
                .any(|s| image.contains(s))
            {
                "database"
            } else {
                "app"
            };
            let ports = serde_json::to_string(&v["ports"])?;
            notes += &format!("# {role} {} ports {ports}\n", serde_json::to_string(name)?);
            if role == "app"
                && (!app || env(v, "POOL_MAX").is_some() || env(v, "DB_MAX_OPEN").is_some())
            {
                app = true;
                if let Some(n) = env(v, "POOL_MAX")
                    .or_else(|| env(v, "DB_MAX_OPEN"))
                    .or_else(|| env(v, "DB_POOL_MAX"))
                    .and_then(|s| s.parse::<u32>().ok())
                    .filter(|n| *n > 0)
                {
                    pool = n;
                    notes += "# pool_max from environment\n"
                }
                if let Some(t) = env(v, "REDIS_TIMEOUT")
                    .or_else(|| env(v, "REDIS_CLIENT_TIMEOUT_MS"))
                    .and_then(time)
                {
                    redis = t;
                    notes+="# offline_latency from Redis timeout [TODO: verify] with stopped-cache probe\n"
                }
                if let Some(t) = env(v, "DB_POOL_ACQUIRE_TIMEOUT_MS").and_then(time) {
                    acq = t;
                    notes += "# acquire timeout from environment\n"
                }
            }
        }
        notes+="# [TODO: verify] Service mapping, missing defaults and units. Cache and SQL use Redis and Postgres approximations.\n";
    }
    let request = if preset == "java-hikari-redis" {
        "500ms"
    } else {
        "50ms"
    };
    let text = notes
        + &BASE
            .replace(
                "pool_max: 1 pool_acquire_timeout: 35ms",
                &format!(
                    "pool_max: {pool} pool_acquire_timeout: {acq} pool_discipline: {discipline}"
                ),
            )
            .replace("hit_rate:", &format!("offline_latency: {redis} hit_rate:"))
            .replace(
                "timeout: 50ms",
                &format!("timeout: {request} max_retries: 0 retry_budget: 10%"),
            )
            .replace("timeout: 60ms", "timeout: 600ms");
    let candidate = text
        .replace(
            &format!("pool_max: {pool} "),
            &format!("pool_max: {} ", pool.saturating_mul(2)),
        )
        .replace("max_iops: 300", "max_iops: 600");
    let prof = PROF.replace("cpu_cost:", "db_reads: 1 redis_ops: 1 cpu_cost:");
    for s in [&text, &candidate] {
        syssim_lang::compile(("stack", s), Some(("traffic", &prof)), Some(("outage", OP)))?;
    }
    let readme="# Cache outage exercise\n\nRun inside this directory. The candidate doubles pool size and SQL throughput. Replace estimates with healthy measurements.\n\n```sh\nsyssim doctor .\nsyssim diff stack.infra candidate.infra --prof traffic.prof --op outage.op --html report.html\nsyssim check candidate.infra --prof traffic.prof --op outage.op --max-error-bps 100 --require-recovery\nsyssim tui\n```\n";
    fs::create_dir_all(&dir)?;
    let files = [
        ("stack.infra", text.as_str()),
        ("candidate.infra", &candidate),
        ("traffic.prof", &prof),
        ("outage.op", OP),
        ("README.md", readme),
    ];
    if files
        .iter()
        .any(|(f, _)| dir.join(f).symlink_metadata().is_ok())
    {
        return Err("Starter already exists, choose another directory".into());
    }
    for (f, s) in files {
        use std::io::Write;
        fs::File::create_new(dir.join(f))?.write_all(s.as_bytes())?
    }
    println!("Created {}. See README.md for commands.", dir.display());
    Ok(())
}
pub fn doctor(mut path: PathBuf) -> ResultOf<bool> {
    println!("SysSim {}", env!("CARGO_PKG_VERSION"));
    let i = syssim_lang::compile(
        ("stack", BASE),
        Some(("traffic", PROF)),
        Some(("outage", OP)),
    )?;
    let t = Instant::now();
    let run = || syssim_core::run(&i, &i.scenarios[0], 577);
    let x = run()?;
    let y = run()?;
    let elapsed = t.elapsed();
    if x.requests == 0 || serde_json::to_vec(&x)? != serde_json::to_vec(&y)? {
        return Err("kernel self-test failed".into());
    }
    println!(
        "Kernel deterministic {:.3} ms",
        elapsed.as_secs_f64() * 1000.
    );
    let ascii = syssim_tui::AppState::new(syssim_tui::preset(0), "doctor".into())
        .snapshot(100, 30)?
        .bytes()
        .all(|b| b == 10 || (32..127).contains(&b));
    println!("TUI printable ASCII {ascii}");
    for args in [vec!["--version"], vec!["compose", "version"]] {
        println!(
            "Docker {} (optional) {}",
            args.join(" "),
            Command::new("docker")
                .args(args.clone())
                .output()
                .is_ok_and(|r| r.status.success())
        )
    }
    if path.join("syssim/stack.infra").is_file() {
        path = path.join("syssim")
    }
    let dir = if path.is_file() {
        path.parent().unwrap()
    } else {
        path.as_path()
    };
    let mut files = fs::read_dir(if dir.as_os_str().is_empty() {
        std::path::Path::new(".")
    } else {
        dir
    })?
    .map(|e| e.map(|v| v.path()))
    .collect::<Result<Vec<_>, _>>()?;
    files.sort();
    let ext = |s: &str| {
        files
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == s))
            .cloned()
            .collect::<Vec<_>>()
    };
    let pair = |e: &str, name: &str| -> ResultOf<Option<String>> {
        let list = ext(e);
        let p = dir.join(name);
        if list.len() > 1 && !p.exists() {
            return Err(format!("Ambiguous .{e} files").into());
        }
        Ok(if p.exists() {
            Some(p.display().to_string())
        } else {
            list.first().map(|p| p.display().to_string())
        })
    };
    let models = if path.is_file() {
        vec![path.clone()]
    } else {
        ext("infra")
    };
    if models.is_empty() && (!ext("prof").is_empty() || !ext("op").is_empty()) {
        return Err("Missing .infra".into());
    }
    for p in models {
        let src = fs::read_to_string(&p)?;
        let ir = load(
            p.display().to_string(),
            pair("prof", "traffic.prof")?,
            pair("op", "outage.op")?,
        )?;
        println!("Validated {}", p.display());
        let timeout = ir
            .nodes
            .iter()
            .filter_map(|n| match n.kind {
                NodeKindIr::Service { timeout_us, .. } => Some(timeout_us),
                _ => None,
            })
            .min()
            .unwrap_or(u64::MAX);
        for n in ir.nodes {
            let body = src
                .split("node ")
                .find(|s| s.split_whitespace().next() == Some(&n.name))
                .unwrap_or("")
                .split('}')
                .next()
                .unwrap_or("");
            match n.kind {
                NodeKindIr::PostgresCluster {
                    pool_max,
                    pool_acquire_timeout_us,
                    ..
                } => {
                    if pool_max <= 10 && !body.contains("pool_discipline") {
                        println!(
                            "WARN {} small pool: choose FIFO vs Random/LIFO explicitly",
                            n.name
                        )
                    }
                    if pool_acquire_timeout_us >= timeout || pool_acquire_timeout_us == 0 {
                        println!(
                            "WARN {} acquire timeout pins request deadline, risking doomed work",
                            n.name
                        )
                    }
                }
                NodeKindIr::Service {
                    max_retries,
                    retry_budget_bps,
                    ..
                } if max_retries > 0
                    && (!body.contains("retry_budget") || retry_budget_bps >= 10000) =>
                {
                    println!(
                        "WARN {} missing effective retry_budget, metastability risk",
                        n.name
                    )
                }
                _ => {}
            }
        }
    }
    Ok(ascii && elapsed.as_millis() < 50)
}
#[derive(clap::Args)]
pub struct Gates {
    #[arg(long)]
    max_error_bps: Option<u32>,
    #[arg(long)]
    max_ok_p99_ms: Option<f64>,
    #[arg(long)]
    max_doomed_db_pct: Option<f64>,
    #[arg(long)]
    require_recovery: bool,
    #[arg(long, conflicts_with = "github_comment")]
    json: bool,
    #[arg(long)]
    github_comment: bool,
}
#[derive(Serialize)]
struct Stats {
    error_bps: f64,
    p99_us: u64,
    ok_p99_us: Option<u64>,
    doomed_db_pct: f64,
    recovery: &'static str,
    #[serde(skip)]
    buckets: Vec<syssim_core::Bucket>,
}
fn stats(i: &SysSimIr, s: &ScenarioIr) -> ResultOf<Stats> {
    let mut ok = Vec::new();
    let r = syssim_core::run_observed(i, s, s.seed, syssim_core::DEFAULT_MAX_INFLIGHT, |e| {
        if e.event == "success" {
            ok.push(e.at_us - e.start_us)
        }
    })?;
    if r.requests == 0 {
        return Err("Empty scenario".into());
    }
    let idx = (ok.len() * 99).div_ceil(100);
    let tail = if idx == 0 {
        None
    } else {
        Some(*ok.select_nth_unstable(idx - 1).1)
    };
    let end = s.chaos_events.iter().map(|e| e.end).max().unwrap_or(0);
    let mut window = r
        .timeseries
        .iter()
        .filter(|b| b.rps > 0 && b.sec * 1000000 >= end && (b.sec + 1) * 1000000 <= s.duration_us)
        .rev()
        .take(2);
    let recovery = if window.clone().count() < 2 {
        "INSUFFICIENT_WINDOW"
    } else if window.all(|b| b.error_rate_bps <= 100 && b.p99_us <= 50000) {
        "RECOVERED"
    } else {
        "METASTABLE_COLLAPSE"
    };
    Ok(Stats {
        error_bps: 10000. * r.errors as f64 / r.requests as f64,
        p99_us: r.p99_us,
        ok_p99_us: tail,
        doomed_db_pct: r.db_zombie_pct,
        recovery,
        buckets: r.timeseries,
    })
}
impl Gates {
    pub fn active(&self) -> bool {
        self.max_error_bps.is_some()
            || self.max_ok_p99_ms.is_some()
            || self.max_doomed_db_pct.is_some()
            || self.require_recovery
            || self.json
            || self.github_comment
    }
    pub fn check(&self, i: &SysSimIr) -> ResultOf<bool> {
        if i.scenarios.is_empty()
            || self.max_error_bps.is_some_and(|v| v > 10000)
            || self.max_ok_p99_ms.is_some_and(|v| !v.is_finite() || v < 0.)
            || self
                .max_doomed_db_pct
                .is_some_and(|v| !(0.0..=100.).contains(&v))
        {
            return Err("Provide a scenario and finite thresholds in range".into());
        }
        let mut results = vec![];
        let mut all = true;
        if self.github_comment {
            println!("### SysSim outage check\n\nScenario | Verdict | Error bps | OK p99 us | Doomed DB % | Recovery\n---|---|---:|---:|---:|---")
        }
        for s in &i.scenarios {
            let a = stats(i, s)?;
            let pass = self.max_error_bps.is_none_or(|x| a.error_bps <= x as f64)
                && self
                    .max_ok_p99_ms
                    .is_none_or(|x| a.ok_p99_us.is_some_and(|v| v as f64 <= x * 1000.))
                && self.max_doomed_db_pct.is_none_or(|x| a.doomed_db_pct <= x)
                && (!self.require_recovery || a.recovery == "RECOVERED");
            all &= pass;
            if !self.json {
                println!(
                    "{} | {} | {:.2} | {} | {:.2} | {}",
                    s.name,
                    if pass { "PASS" } else { "FAIL" },
                    a.error_bps,
                    tail(&a),
                    a.doomed_db_pct,
                    a.recovery
                )
            }
            results.push(serde_json::json!({"scenario":s.name,"pass":pass,"metrics":a}));
        }
        if self.json {
            println!("{}", serde_json::json!({"pass":all,"results":results}))
        }
        Ok(all)
    }
}
fn tail(a: &Stats) -> String {
    a.ok_p99_us.map_or("n/a".into(), |n| n.to_string())
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn card(a: &Stats, title: &str) -> String {
    let mut html = format!(
        "<article><small>{title}</small><h2>{:.2}% errors</h2><b>{}</b>",
        a.error_bps / 100.,
        a.recovery
    );
    for (label, unit) in [
        ("Latency p99", "us"),
        ("Errors", "bps"),
        ("DB occupancy", "%"),
    ] {
        let vals = a
            .buckets
            .iter()
            .filter(|b| b.rps > 0)
            .map(|b| match unit {
                "us" => b.p99_us,
                "bps" => b.error_rate_bps,
                _ => b.db_pool_pct,
            })
            .collect::<Vec<_>>();
        let max = vals.iter().max().copied().unwrap_or(1).max(1);
        html += &format!("<p>{label} / peak {max} {unit}</p><svg viewBox='0 0 400 90'>");
        let w = 400. / vals.len().max(1) as f64;
        for (k, v) in vals.iter().enumerate() {
            let h = *v as f64 * 88. / max as f64;
            html+=&format!("<rect x='{}' y='{}' width='{}' height='{h}'><title>Bucket {} / {v} {unit}</title></rect>",k as f64*w,90.-h,w*0.92,k+1)
        }
        html += "</svg>";
    }
    html + "</article>"
}
pub fn diff(
    a: &SysSimIr,
    b: &SysSimIr,
    left: &str,
    right: &str,
    html: Option<String>,
) -> ResultOf<bool> {
    if a.scenarios.len() != 1 || b.scenarios.len() != 1 {
        return Err("Select one scenario for interactive diff".into());
    }
    let measure = |i: &SysSimIr| -> ResultOf<_> {
        let s = &i.scenarios[0];
        let m = stats(i, s)?;
        let limit = s
            .workloads
            .first()
            .ok_or("missing workload")?
            .rps
            .saturating_mul(4)
            .clamp(10, 1000000);
        let cap = if s.assertions.is_empty() {
            "n/a (no SLA)".into()
        } else {
            let v = syssim_hunt::capacity::run(i, 1, limit, 5)?
                .max_sustainable_rps
                .unwrap_or(0);
            format!("{}{v}", if v == limit { ">=" } else { "" })
        };
        Ok((m, cap))
    };
    let (x, c) = measure(a)?;
    let (y, d) = measure(b)?;
    let table=format!("Metric                   Before -> After\nError rate               {:.2}% -> {:.2}% ({:+.2} pp)\np99 us                   {} -> {}\nok_p99 us                {} -> {}\nDoomed DB work           {:.2}% -> {:.2}%\nMax sustainable RPS      {c} -> {d}\nRecovery                 {} -> {}\n\nThe candidate {} errors by {:.2} pp and changed wasted DB time by {:+.2} pp.",x.error_bps/100.,y.error_bps/100.,(y.error_bps-x.error_bps)/100.,x.p99_us,y.p99_us,tail(&x),tail(&y),x.doomed_db_pct,y.doomed_db_pct,x.recovery,y.recovery,if y.error_bps<=x.error_bps{"reduced"}else{"increased"},(y.error_bps-x.error_bps).abs()/100.,y.doomed_db_pct-x.doomed_db_pct);
    println!("{table}");
    if let Some(p) = html {
        let l = fs::read_to_string(left)?;
        let r = fs::read_to_string(right)?;
        let mut patch = String::new();
        for (prefix, old, new) in [("-", &l, &r), ("+", &r, &l)] {
            for (k, line) in old.lines().enumerate() {
                if new.lines().nth(k) != Some(line) {
                    patch += &format!("{prefix} {} {line}\n", k + 1)
                }
            }
        }
        let cmd = std::env::args()
            .skip(1)
            .map(|s| format!("'{}'", s.replace('\'', "'\"'\"'")))
            .collect::<Vec<_>>()
            .join(" ");
        let doc=include_str!("report.html").replace("<!--cards-->",&(card(&x,"BEFORE")+&card(&y,"AFTER"))).replace("<!--summary-->",&table).replace("<!--inputs-->",&format!("<pre id=patch>{}</pre><h3>Reproduce in the original directory</h3><pre>syssim {}</pre>",esc(&patch),esc(&cmd)));
        fs::write(p, doc)?;
    }
    Ok(true)
}
