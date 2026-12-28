use super::*;
use serde_json::{json, Value};
use std::path::Path;
use syssim_core::{forecast, Report};
pub(super) fn write(path: Option<String>, text: &str) -> ResultOf<()> {
    if let Some(p) = path {
        if let Some(d) = Path::new(&p).parent() {
            fs::create_dir_all(d)?
        }
        fs::write(p, text)?
    }
    Ok(())
}
pub(super) fn output(path: Option<String>, v: &Value) -> ResultOf<()> {
    let text = serde_json::to_string_pretty(v)?;
    if path.is_none() {
        println!("{text}")
    }
    write(path, &text)
}
#[derive(clap::Args)]
pub struct Slo {
    model: String,
    #[arg(long, default_value_t = 0.999)]
    target_availability: f64,
    #[arg(long, default_value_t = 250.)]
    target_p99_ms: f64,
    #[arg(long, default_value_t = 30)]
    window_days: u32,
    #[arg(long)]
    prometheus_out: Option<String>,
    #[arg(long)]
    grafana_out: Option<String>,
    #[arg(long)]
    json: Option<String>,
}
impl Slo {
    pub fn execute(self) -> ResultOf<bool> {
        let v = slo(
            &read_text(self.model)?,
            self.target_availability,
            self.target_p99_ms,
            self.window_days,
            false,
        )?;
        write(self.prometheus_out, v["prometheus_yaml"].as_str().unwrap())?;
        write(
            self.grafana_out,
            &serde_json::to_string_pretty(&v["grafana"])?,
        )?;
        output(self.json, &v)?;
        Ok(true)
    }
}
pub fn slo(src: &str, target: f64, ms: f64, days: u32, guard: bool) -> ResultOf<Value> {
    let ir = syssim_lang::blueprint(src)?;
    if guard {
        mcp::guard(&ir, 3)?
    }
    let mut cases = vec![];
    let mut peak = 0.;
    let mut baseline = 0_f64;
    let mut p99 = 0_f64;
    let mut worst = Value::Null;
    for s in &ir.scenarios {
        for clean in [true, false] {
            if !clean && s.chaos_events.is_empty() {
                continue;
            }
            let mut q = s.clone();
            if clean {
                q.chaos_events.clear()
            }
            let (r, f) = forecast(&ir, &q, target, ms, days)?;
            let mut v = serde_json::to_value(&f)?;
            v["scenario"] = json!(s.name);
            v["phase"] = json!(if clean { "baseline" } else { "fault" });
            v["requests"] = json!(r.requests);
            v["errors"] = json!(r.errors);
            v["p99_ms"] = json!(r.p99_us as f64 / 1000.);
            if clean {
                baseline = baseline.max(f.burn_rate)
            }
            if f.burn_rate >= peak {
                peak = f.burn_rate;
                worst = v.clone()
            }
            p99 = p99.max(r.p99_us as f64 / 1000.);
            cases.push(v)
        }
    }
    if cases.is_empty() {
        return Err("missing SLO scenario".into());
    }
    let (yaml, dash) = syssim_emit::slo::alerts(
        &ir.cluster_name,
        target,
        ms,
        days,
        baseline,
        p99,
        peak * (1. - target),
    )?;
    worst["scenarios"] = json!(cases);
    worst["prometheus_yaml"] = json!(yaml);
    worst["grafana"] = dash;
    worst["target_availability"] = json!(target);
    worst["target_p99_ms"] = json!(ms);
    worst["window_days"] = json!(days);
    Ok(worst)
}
#[derive(clap::Args)]
pub struct Bench {
    #[arg(long)]
    json: Option<String>,
    #[arg(long, alias = "markdown")]
    md: Option<String>,
}
macro_rules! pack{($($n:literal),*)=>{[$(($n,include_str!(concat!("../../../examples/blueprints/",$n,".syssim")))),*]}}
fn score(i: &SysSimIr) -> ResultOf<(Report, Value)> {
    let (r, b) = forecast(i, &i.scenarios[0], 0.999, 250., 30)?;
    let issues = policy::Policy::default().nodes(i);
    let row = json!({"p99_us":r.p99_us,"errors":r.errors,"requests":r.requests,"error_rate":r.errors as f64/r.requests as f64,"monthly_usd":r.cost.monthly_usd,"burn_rate":b.burn_rate,"policy":issues,"agent":r.agent,"metrics":r.scale,"pool_waits":r.pool_waits,"breaker_rejects":r.circuit_open_rejects});
    Ok((r, row))
}
impl Bench {
    pub fn execute(self) -> ResultOf<bool> {
        let mut rows = vec![];
        let mut ok = true;
        let mut md=String::from("# SysSim benchmark pack\n\nSynthetic scenarios · 99.9% availability · 250 ms threshold\n\nBlueprint | p99 ms | Errors % | Monthly USD | Burn | Policy | Invariants\n---|---:|---:|---:|---:|---|---\n");
        for (j, (name, text)) in pack!(
            "01_ecommerce_flash_sale",
            "02_multitenant_saas_cells",
            "03_enterprise_rag_pd_disagg",
            "04_autonomous_agent_workflow",
            "05_global_fintech_zero_rpo"
        )
        .into_iter()
        .enumerate()
        {
            let ir = syssim_lang::blueprint(text)?;
            let (r, mut row) = score(&ir)?;
            let m = r.scale.as_ref().ok_or("missing metrics")?;
            let mut compare = |k: &str, model: SysSimIr| -> ResultOf<Report> {
                let (other, v) = score(&model)?;
                row["comparisons"][k] = v;
                Ok(other)
            };
            let pass = match j {
                0 => {
                    let mut before = ir.clone();
                    before.nodes[0].policy.breaker = None;
                    let x = compare("without_breaker", before)?;
                    r.circuit_open_rejects > 0
                        && r.pool_waits > 0
                        && m.overload_window_ms > 0
                        && x.circuit_open_rejects == 0
                }
                1 => {
                    let strict = text.replace("shuffle_shard: 2", "shuffle_shard: 1");
                    let x = compare(
                        "monolith",
                        syssim_lang::blueprint(&strict.replace("cells: 25", "cells: 1"))?,
                    )?;
                    let y = compare("strict", syssim_lang::blueprint(&strict)?)?;
                    x.scale.unwrap().impacted_tenant_pct > m.impacted_tenant_pct
                        && y.scale.unwrap().impacted_tenant_pct > 0.
                }
                2 => {
                    let x=compare("colocated",syssim_lang::blueprint(&text.replace("disaggregated prefill_gpus: 2 decode_gpus: 4 kv_interconnect: rdma_400g","aggregated gpu_count: 6"))?)?;
                    m.kv_transfer_p99_us > 0
                        && m.prefix_cache_saved_tokens > 0
                        && x.scale.unwrap().kv_transfer_p99_us == 0
                }
                3 => {
                    let mut clean = ir.clone();
                    clean.scenarios[0].chaos_events.clear();
                    let x = compare("healthy", clean)?;
                    x.errors == 0
                        && r.agent.as_ref().is_some_and(|a| {
                            a.kill_switch_trips == r.requests
                                && a.runaway_cost_multiplier.unwrap_or_default() > 2.5
                        })
                }
                _ => {
                    let x = compare(
                        "async",
                        syssim_lang::blueprint(&text.replace("sync_quorum", "async"))?,
                    )?;
                    m.rpo_lost_writes == 0
                        && m.reconnect_handshakes > 0
                        && x.scale.unwrap().rpo_lost_writes > 0
                }
            } && row["policy"] == json!([]);
            ok &= pass;
            row["name"] = json!(name);
            row["pass"] = json!(pass);
            md += &format!(
                "{name} | {:.3} | {:.3} | {:.2} | {:.2}x | {} | {}\n",
                r.p99_us as f64 / 1000.,
                100. * r.errors as f64 / r.requests as f64,
                r.cost.monthly_usd,
                row["burn_rate"].as_f64().unwrap(),
                if row["policy"] == json!([]) {
                    "PASS"
                } else {
                    "FAIL"
                },
                if pass { "PASS" } else { "FAIL" }
            );
            rows.push(row)
        }
        write(self.md, &md)?;
        output(self.json, &json!({"pass":ok,"blueprints":rows}))?;
        Ok(ok)
    }
}
#[derive(clap::Args)]
pub struct PlanGate {
    #[arg(long)]
    plan: String,
    #[arg(long)]
    scenario: Option<String>,
    #[arg(long)]
    sarif: Option<String>,
    #[arg(long)]
    junit: Option<String>,
    #[arg(long)]
    pr_comment: Option<String>,
    #[arg(long)]
    json: Option<String>,
    #[arg(long, default_value_t = 15.)]
    fail_on_p99_regression_pct: f64,
    #[arg(long, default_value_t = 500.)]
    fail_on_monthly_cost_delta_usd: f64,
    #[arg(long, default_value = "error")]
    fail_on_policy_severity: String,
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('`', "&#96;")
}
impl PlanGate {
    pub fn execute(self) -> ResultOf<bool> {
        let r = plan(
            &read_text(self.plan)?,
            self.scenario.map(read_text).transpose()?.as_deref(),
            self.fail_on_p99_regression_pct,
            self.fail_on_monthly_cost_delta_usd,
            &self.fail_on_policy_severity,
            false,
        )?;
        write(self.sarif, &serde_json::to_string_pretty(&r["sarif"])?)?;
        write(self.junit, r["junit"].as_str().unwrap())?;
        write(self.pr_comment, r["pr_comment"].as_str().unwrap())?;
        output(self.json, &r)?;
        Ok(r["pass"] == true)
    }
}
pub fn plan(
    text: &str,
    src: Option<&str>,
    pct: f64,
    usd: f64,
    severity: &str,
    guard: bool,
) -> ResultOf<Value> {
    if !pct.is_finite()
        || pct < 0.
        || !usd.is_finite()
        || usd < 0.
        || !matches!(severity, "error" | "warning" | "none")
    {
        return Err("invalid thresholds".into());
    }
    let p = syssim_import::plan::parse(text, src)?;
    let (a, b) = (&p.base_ir, &p.candidate_ir);
    if guard {
        mcp::guard(a, 2)?;
        mcp::guard(b, 2)?
    }
    let run = |i: &SysSimIr| -> ResultOf<Report> {
        if i.scenarios.len() != 1 {
            return Err("supply one workload scenario".into());
        }
        let s = &i.scenarios[0];
        Ok(syssim_core::run(i, s, s.seed)?)
    };
    let (x, y) = (run(a)?, run(b)?);
    let cost = y.cost.monthly_usd - x.cost.monthly_usd;
    let pol = policy::Policy {
        max_monthly_cost_usd: Some(x.cost.monthly_usd + usd),
        min_service_replicas: Some(2),
        require_gateway_circuit_breaker: true,
        max_service_retries: Some(3),
        require_exponential_backoff_on_retry: true,
        forbid_oom: true,
        max_p99_regression_pct: Some(pct),
        max_cost_regression_pct: Some(25.),
    };
    let inspect = |i, r: &Report, base| {
        let mut v = pol.nodes(i);
        v.extend(pol.check("plan", r.cost.monthly_usd, Some(r), base));
        v
    };
    let (old, new) = (inspect(a, &x, None), inspect(b, &y, Some(&x)));
    let added = new.iter().filter(|s| !old.contains(s)).collect::<Vec<_>>();
    let resolved = old.iter().filter(|s| !new.contains(s)).collect::<Vec<_>>();
    let regression = [
        "R001_LATENCY_REGRESSION",
        "R002_COST_SPIKE",
        "R003_SLO_BREACH",
    ];
    let rules = (1..=13)
        .map(|k| format!("P{k:03}"))
        .chain(regression.map(String::from))
        .map(|id| json!({"id":id}))
        .collect::<Vec<_>>();
    let mut issues: Vec<(&str, &str)> = added.iter().map(|s| (&s[..4], s.as_str())).collect();
    if y.p99_us as f64 > x.p99_us as f64 * (1. + pct / 100.) {
        issues.push((
            regression[0],
            "Restore DB pool capacity or scale the service and rerun.",
        ))
    }
    if cost > usd {
        issues.push((
            regression[1],
            "Review NAT routing and use private endpoints where appropriate.",
        ))
    }
    let err = |r: &Report| r.errors as f64 / r.requests.max(1) as f64;
    if err(&y) > 0.001 && err(&y) > err(&x) {
        issues.push((
            regression[2],
            "Availability fell below 99.9%. Check queue waits and deadlines.",
        ))
    }
    let pass = issues
        .iter()
        .all(|(id, _)| id.starts_with('P') && severity == "none");
    let verdict = if pass { "PASS" } else { "GATE_FAILED" };
    let mut md=format!("<!-- syssim-plan-gate -->\n## SysSim · {verdict}\n\nMetric | Before | After | Delta\n---|---:|---:|---:\n");
    let mut delta = json!({});
    for (k, u, v) in [
        ("p50_ms", x.p50_us, y.p50_us),
        ("p95_ms", x.p95_us, y.p95_us),
        ("p99_ms", x.p99_us, y.p99_us),
    ] {
        let d = (v as f64 - u as f64) / 1000.;
        let change = (u != 0).then(|| 100000. * d / u as f64);
        delta[k] = json!(d);
        delta[k.replace("_ms", "_pct")] = json!(change);
        md += &format!(
            "{k} | {:.3} | {:.3} | {d:+.3} ({})\n",
            u as f64 / 1000.,
            v as f64 / 1000.,
            change.map_or("n/a".into(), |n| format!("{n:+.2}%"))
        )
    }
    for (k, u, v) in [
        ("error_rate", err(&x), err(&y)),
        ("availability", 1. - err(&x), 1. - err(&y)),
        ("monthly_usd", x.cost.monthly_usd, y.cost.monthly_usd),
    ] {
        delta[k] = json!(v - u);
        md += &format!("{k} | {u:.5} | {v:.5} | {:+.5}\n", v - u)
    }
    md += "\nChanged resources\n\n";
    for addr in p.changed.iter().take(20) {
        md += &format!("- <code>{}</code>\n", escape(addr))
    }
    let mut results = vec![];
    let mut failures = String::new();
    for (id, msg) in &issues {
        let addr = p
            .changed
            .iter()
            .find(|k| {
                if *id == regression[1] || *id == "P008" || *id == "P001" {
                    k.contains("nat_gateway")
                } else {
                    k.contains("db_instance") || k.contains("pool")
                }
            })
            .or(p.changed.first())
            .map_or("plan", String::as_str);
        let blocking = !id.starts_with('P') || severity != "none";
        results.push(json!({"ruleId":id,"level":if blocking{"error"}else{"warning"},"message":{"text":format!("{addr} — {msg}")},"locations":[{"physicalLocation":{"artifactLocation":{"uri":"plan.json"},"region":{"startLine":text.lines().position(|l|l.contains(&json!(addr).to_string())).unwrap_or(0)+1}},"logicalLocations":[{"fullyQualifiedName":addr}]}]}));
        md += &format!("\n- **{id}** {}\n", escape(msg));
        if blocking {
            failures += &format!("{id} {}\n", escape(msg))
        }
    }
    let sarif = json!({"$schema":"https://json.schemastore.org/sarif-2.1.0.json","version":"2.1.0","runs":[{"tool":{"driver":{"name":"SysSim","version":env!("CARGO_PKG_VERSION"),"rules":rules}},"results":results}]});
    let n = usize::from(!pass);
    let failure = if pass {
        String::new()
    } else {
        format!("<failure message=\"Regression\">{failures}</failure>")
    };
    let junit=format!("<testsuites tests=\"1\" failures=\"{n}\"><testsuite name=\"SysSim\" tests=\"1\" failures=\"{n}\"><testcase name=\"plan-gate\" classname=\"terraform\">{failure}</testcase></testsuite></testsuites>");
    let row = |r: &Report| json!({"p50_ms":r.p50_us as f64/1000.,"p95_ms":r.p95_us as f64/1000.,"p99_ms":r.p99_us as f64/1000.,"error_rate":err(r),"availability":1.-err(r),"monthly_usd":r.cost.monthly_usd,"cost":r.cost,"pool_waits":r.pool_waits});
    Ok(
        json!({"pass":pass,"verdict":verdict,"before":row(&x),"after":row(&y),"delta":delta,"new":added,"resolved":resolved,"changed":p.changed,"ignored":p.ignored,"sarif":sarif,"junit":junit,"pr_comment":md}),
    )
}
