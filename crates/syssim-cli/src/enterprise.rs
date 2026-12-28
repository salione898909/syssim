use super::*;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::PathBuf};
use syssim_core::{run_observed, Report, DEFAULT_MAX_INFLIGHT};
fn digest(src: &str) -> String {
    syssim_live::blind::hash(src.as_bytes())
}
#[derive(clap::Args)]
pub struct Dora {
    #[arg(long)]
    baseline: String,
    #[arg(long)]
    remediated: String,
    #[arg(long)]
    out_dir: PathBuf,
    #[arg(long, default_value_t = 5000)]
    rto_target_ms: u64,
    #[arg(long, default_value_t = 0)]
    rpo_target_writes: u64,
    #[arg(long, default_value_t = 10)]
    max_error_bps: u64,
}
impl Dora {
    pub fn execute(self) -> ResultOf<bool> {
        let a = read_text(self.baseline)?;
        let b = read_text(self.remediated)?;
        let record = dora(
            &a,
            &b,
            [
                self.rto_target_ms,
                self.rpo_target_writes,
                self.max_error_bps,
            ],
            false,
        )?;
        let (md, html) = syssim_emit::evidence::render(&record);
        let files = [
            ("baseline.syssim", a),
            ("remediated.syssim", b),
            ("DORA_EVIDENCE_REPORT.md", md),
            ("DORA_EVIDENCE_REPORT.html", html),
            ("dora-evidence.json", serde_json::to_string_pretty(&record)?),
        ];
        fs::create_dir_all(&self.out_dir)?;
        if fs::read_dir(&self.out_dir)?.next().is_some() {
            return Err("use a new or empty evidence directory".into());
        }
        let mut manifest = String::new();
        for (name, text) in files {
            manifest += &format!("{}  {name}\n", digest(&text));
            fs::write(self.out_dir.join(name), text)?
        }
        fs::write(self.out_dir.join("EVIDENCE_SHA256SUMS.txt"), manifest)?;
        println!("CLOSED_LOOP_VERIFIED {}", record["CLOSED_LOOP_VERIFIED"]);
        Ok(record["CLOSED_LOOP_VERIFIED"] == true)
    }
}
fn battery(ir: &SysSimIr) -> ResultOf<Vec<(String, ScenarioIr)>> {
    let mut tests = vec![];
    for scenario in &ir.scenarios {
        let mut clean = scenario.clone();
        clean.chaos_events.clear();
        let mut surge = clean.clone();
        for w in &mut surge.workloads {
            w.rps = w.rps.saturating_mul(3);
            w.peak = w.peak.saturating_mul(3)
        }
        tests.push((format!("{} / control", scenario.name), clean.clone()));
        tests.push((format!("{} / 3x surge", scenario.name), surge));
        if !scenario.chaos_events.is_empty() {
            tests.push((
                format!("{} / declared fault", scenario.name),
                scenario.clone(),
            ))
        }
        for node in &ir.nodes {
            let at = clean.duration_us / 4;
            let (kind, fault, end) = match &node.kind {
                NodeKindIr::PostgresCluster {
                    replica_count: 1.., ..
                } if node.policy.durability.is_some() => (
                    "primary loss",
                    Fault::Primary,
                    at + node.policy.durability.as_ref().unwrap().election_ms as u64 * 1000,
                ),
                NodeKindIr::Redis { .. } => {
                    ("cache outage", Fault::Kill, at + clean.duration_us / 4)
                }
                _ if node.policy.spot_pool.is_some()
                    && !scenario
                        .chaos_events
                        .iter()
                        .any(|c| c.target == node.id && c.fault == Fault::SpotReclaim) =>
                {
                    ("Spot wave", Fault::SpotReclaim, 0)
                }
                _ => continue,
            };
            let mut q = clean.clone();
            q.chaos_events.push(ChaosEventIr {
                target: node.id,
                fault,
                at,
                end,
                value: 1000000,
                ..Default::default()
            });
            tests.push((format!("{} / {kind} / {}", scenario.name, node.name), q));
            if tests.len() > 128 {
                return Err("evidence case budget exceeded".into());
            }
        }
    }
    if tests.is_empty() || tests.len() > 128 {
        return Err("expected 1..128 evidence cases".into());
    }
    Ok(tests)
}
fn trial(ir: &SysSimIr, q: &ScenarioIr, limits: [u64; 3]) -> ResultOf<(Report, Value)> {
    let (mut failure, mut longest) = (None, 0);
    let r = run_observed(ir, q, q.seed, DEFAULT_MAX_INFLIGHT, |e| match e.event {
        "success" => {
            if let Some(start) = failure.take() {
                longest = longest.max(e.at_us - start)
            }
        }
        "deadline" | "other_error" => {
            failure.get_or_insert(e.at_us);
        }
        _ => {}
    })?;
    if r.requests == 0 {
        return Err("empty trial".into());
    }
    let spot = r.spot.as_ref().map_or(0, |m| m.spot_blackout_ms);
    let (db, lost) = r
        .scale
        .as_ref()
        .map_or((0, 0), |m| (m.failover_blackout_ms, m.rpo_lost_writes));
    let rto = longest.div_ceil(1000).max(spot).max(db);
    let bps = r.errors as f64 * 10000. / r.requests as f64;
    let recovered = failure.is_none();
    let pass = recovered && rto <= limits[0] && lost <= limits[1] && bps <= limits[2] as f64;
    let row = json!({"pass":pass,"recovered":recovered,"rto_ms":rto,"rpo_writes":lost,"requests":r.requests,"errors":r.errors,"error_bps":bps,"p99_us":r.p99_us,"monthly_usd":r.cost.monthly_usd,"spot":r.spot,"gateway":r.gateway});
    Ok((r, row))
}
pub fn dora(before: &str, after: &str, limits: [u64; 3], server: bool) -> ResultOf<Value> {
    if limits[2] > 10000 {
        return Err("invalid basis point ceiling".into());
    }
    let a = syssim_lang::blueprint(before)?;
    let b = syssim_lang::blueprint(after)?;
    if server {
        mcp::guard(&a, 1)?;
        mcp::guard(&b, 1)?
    }
    let left = battery(&a)?;
    let right = battery(&b)?;
    if left.len() != right.len() {
        return Err("different hypothesis sets".into());
    }
    if server {
        for (i, cases) in [(&a, &left), (&b, &right)] {
            let mut check = i.clone();
            check.scenarios = cases.iter().map(|(_, s)| s.clone()).collect();
            mcp::guard(&check, 4)?
        }
    }
    let pol = policy::Policy {
        max_monthly_cost_usd: Some(1000000.),
        min_service_replicas: Some(2),
        require_gateway_circuit_breaker: true,
        max_service_retries: Some(3),
        require_exponential_backoff_on_retry: true,
        forbid_oom: true,
        max_p99_regression_pct: Some(15.),
        max_cost_regression_pct: Some(25.),
    };
    let (mut old, mut new) = (pol.nodes(&a), pol.nodes(&b));
    let mut tests = vec![];
    let mut finding = false;
    let mut clean = true;
    for ((label, x), (other, y)) in left.iter().zip(&right) {
        if label != other
            || x.seed != y.seed
            || x.duration_us != y.duration_us
            || x.workloads != y.workloads
            || x.chaos_events != y.chaos_events
            || x.workloads
                .iter()
                .any(|w| a.endpoints[w.target as usize].path != b.endpoints[w.target as usize].path)
        {
            return Err("retest requires identical hypotheses, seed, workload and faults".into());
        }
        let (r, u) = trial(&a, x, limits)?;
        let (s, v) = trial(&b, y, limits)?;
        old.extend(pol.check(label, r.cost.monthly_usd, Some(&r), None));
        new.extend(pol.check(label, s.cost.monthly_usd, Some(&s), Some(&r)));
        finding |= u["pass"] == false;
        clean &= v["pass"] == true;
        tests.push(json!({"hypothesis":label,"seed":x.seed,"duration_us":x.duration_us,"faults":x.chaos_events,"baseline":u,"remediated":v}));
    }
    let resolved = old.iter().filter(|p| !new.contains(p)).collect::<Vec<_>>();
    let introduced = new.iter().filter(|p| !old.contains(p)).collect::<Vec<_>>();
    let verified = (finding || !old.is_empty()) && clean && new.is_empty() && before != after;
    Ok(
        json!({"CLOSED_LOOP_VERIFIED":verified,"created_utc":syssim_live::blind::utc()?,"kind":"simulation","version":env!("CARGO_PKG_VERSION"),"models":{"baseline":digest(before),"remediated":digest(after)},"targets":{"rto_target_ms":limits[0],"rpo_target_writes":limits[1],"max_error_bps":limits[2]},"tests":tests,"policy":{"baseline":old,"remediated":new,"resolved":resolved,"introduced":introduced,"rules":(1..=13).map(|n|format!("P{n:03}")).collect::<Vec<_>>()}}),
    )
}
#[derive(clap::Args)]
pub struct Counterfactual {
    #[arg(long)]
    trace: String,
    #[arg(long)]
    base: String,
    #[arg(long = "candidate", required = true)]
    candidates: Vec<String>,
    #[arg(long)]
    markdown_out: Option<String>,
    #[arg(long)]
    json_out: Option<String>,
}
impl Counterfactual {
    pub fn execute(self) -> ResultOf<bool> {
        let mut candidates = BTreeMap::new();
        for value in self.candidates {
            let (name, path) = value.split_once('=').ok_or("expected name=path")?;
            if candidates
                .insert(name.to_string(), read_text(path)?)
                .is_some()
            {
                return Err("duplicate candidate".into());
            }
        }
        let v = counter(
            &read_text(self.trace)?,
            &read_text(self.base)?,
            candidates,
            false,
        )?;
        adoption::write(self.markdown_out, v["markdown"].as_str().unwrap())?;
        adoption::output(self.json_out, &v)?;
        Ok(true)
    }
}
fn model(text: &str) -> ResultOf<SysSimIr> {
    if text.contains("scenario ") {
        Ok(syssim_lang::blueprint(text)?)
    } else {
        let (i, p) = text.split_once("profile ").map_or((text, None), |(i, _)| {
            (i, Some(("profile", &text[i.len()..])))
        });
        Ok(syssim_lang::compile(("model", i), p, None)?)
    }
}
pub fn counter(
    trace: &str,
    base: &str,
    candidates: BTreeMap<String, String>,
    server: bool,
) -> ResultOf<Value> {
    if candidates.is_empty() || candidates.len() > 32 {
        return Err("provide 1..32 candidates".into());
    }
    let arrivals = platform::arrivals(trace)?;
    let ir = model(base)?;
    let seed = ir.scenarios.first().map_or(42, |s| s.seed);
    let run = |i: &SysSimIr| -> ResultOf<(Report, f64)> {
        if server {
            mcp::trace_guard(i, &arrivals, candidates.len() + 1)?
        }
        let mut late = 0u64;
        let r = syssim_core::replay_observed(i, &arrivals, seed, |e| {
            if e.event == "success" && e.at_us - e.start_us > 250000 {
                late += 1
            }
        })?;
        let burn = (r.errors + late) as f64 * 1000. / r.requests as f64;
        Ok((r, burn))
    };
    let (a, before) = run(&ir)?;
    let mut rows = vec![];
    for (name, src) in &candidates {
        if name.is_empty()
            || name.len() > 80
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-.".contains(&c))
        {
            return Err("invalid fix name".into());
        }
        let (b, after) = run(&model(src)?)?;
        let prevented = a.errors as i64 - b.errors as i64;
        let reduction = (a.p99_us as f64 - b.p99_us as f64) / 1000.;
        let delta = b.cost.monthly_usd - a.cost.monthly_usd;
        let unit = (prevented > 0).then(|| 1000. * delta / prevented as f64);
        rows.push(json!({"name":name,"model_sha256":digest(src),"errors":b.errors,"errors_prevented":prevented,"errors_prevented_pct":(a.errors>0).then(||prevented as f64*100./a.errors as f64),"p99_ms":b.p99_us as f64/1000.,"p99_reduction_ms":reduction,"p99_reduction_pct":(a.p99_us>0).then(||100000.*reduction/a.p99_us as f64),"burn_rate_before":before,"burn_rate_after":after,"monthly_cost_delta_usd":delta,"monthly_usd":b.cost.monthly_usd,"cost_per_1k_errors_prevented_usd":unit}))
    }
    rows.sort_by(|x, y| {
        x["errors"]
            .as_u64()
            .cmp(&y["errors"].as_u64())
            .then_with(|| {
                x["monthly_usd"]
                    .as_f64()
                    .unwrap()
                    .total_cmp(&y["monthly_usd"].as_f64().unwrap())
            })
            .then_with(|| x["name"].as_str().cmp(&y["name"].as_str()))
    });
    let best = rows
        .first()
        .filter(|r| r["errors_prevented"].as_i64().unwrap() > 0)
        .and_then(|r| r["name"].as_str());
    let mut md=format!("## Post-Mortem Counterfactual Section\n\nReplayed {} arrivals, seed {seed}. Baseline had {} errors at {:.3} ms p99. Recommended fix **{}**. Rank by fewest errors, then lowest monthly cost, then name. Burn uses 99.9% availability and a 250 ms latency threshold.\n\nFix | Errors prevented | Prevented % | p99 saved ms | p99 saved % | Burn before → after | Monthly USD change | USD / 1k prevented\n---|---:|---:|---:|---:|---:|---:|---:\n",a.requests,a.errors,a.p99_us as f64/1000.,best.unwrap_or("none"));
    for r in &rows {
        let fmt = |k: &str| r[k].as_f64().map_or("n/a".into(), |v| format!("{v:.3}"));
        md += &format!(
            "{} | {} | {} | {} | {} | {} → {} | {} | {}\n",
            r["name"].as_str().unwrap(),
            r["errors_prevented"],
            fmt("errors_prevented_pct"),
            fmt("p99_reduction_ms"),
            fmt("p99_reduction_pct"),
            fmt("burn_rate_before"),
            fmt("burn_rate_after"),
            fmt("monthly_cost_delta_usd"),
            fmt("cost_per_1k_errors_prevented_usd")
        )
    }
    Ok(
        json!({"trace_sha256":digest(trace),"seed":seed,"requests":a.requests,"base":{"model_sha256":digest(base),"errors":a.errors,"p99_ms":a.p99_us as f64/1000.,"monthly_usd":a.cost.monthly_usd,"burn_rate":before},"candidates":rows,"recommended_fix":best,"markdown":md}),
    )
}
