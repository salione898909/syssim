use super::*;
use serde_json::{json, Value};
use syssim_core::Arrival;

#[derive(clap::Args)]
pub struct Replay {
    #[arg(long)]
    trace: String,
    #[arg(long)]
    base: String,
    #[arg(long)]
    candidate: Option<String>,
    #[arg(long)]
    profile: Option<String>,
    #[arg(long)]
    json: Option<String>,
    #[arg(long)]
    md: Option<String>,
    #[arg(long)]
    html: Option<String>,
}
#[derive(clap::Args)]
pub struct Review {
    infra: String,
    #[arg(long)]
    profile: Option<String>,
    op: String,
    #[arg(long)]
    policy: Option<String>,
    #[arg(long, default_value_t = 40)]
    budget: usize,
    #[arg(long, default_value = "readiness.html")]
    html: String,
    #[arg(long, default_value = "readiness.json")]
    json: String,
}
pub(super) fn arrivals(src: &str) -> ResultOf<Vec<Arrival>> {
    let src = src.trim_start_matches('\u{feff}').trim();
    let mut list = vec![];
    if src.starts_with("timestamp_ms,endpoint") {
        for line in src.lines().skip(1).filter(|s| !s.trim().is_empty()) {
            let (ms, path) = line
                .split_once(',')
                .ok_or("expected timestamp_ms,endpoint")?;
            list.push((
                ms.trim()
                    .parse::<u64>()?
                    .checked_mul(1000)
                    .ok_or("timestamp overflow")?,
                path.trim().trim_matches('"').to_string(),
            ))
        }
    } else if src.contains("\"resourceSpans\"") {
        list = syssim_ingest::arrivals(&serde_json::from_str(src)?)?;
    } else {
        return Ok(src
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(serde_json::from_str)
            .collect::<Result<_, _>>()?);
    }
    Ok(list
        .into_iter()
        .map(|(timestamp_us, endpoint)| Arrival {
            timestamp_us,
            endpoint,
            tenant_id: None,
            output_tokens: None,
            prompt_tokens: None,
            response_bytes: None,
        })
        .collect())
}

pub(super) fn replay(
    src: &str,
    base: &str,
    candidate: Option<&str>,
    profile: Option<&str>,
    server: bool,
) -> ResultOf<Value> {
    let data = arrivals(src)?;
    let first = data.first().ok_or("empty trace")?;
    let last = data.last().unwrap();
    let run = |text: &str| -> ResultOf<syssim_core::Report> {
        let ir = syssim_lang::compile(("infra", text), profile.map(|s| ("profile", s)), None)?;
        if server {
            mcp::trace_guard(&ir, &data, 1)?;
        }
        Ok(syssim_core::replay(&ir, &data)?)
    };
    let row = |r: &syssim_core::Report| json!({"requests":r.requests,"failed_requests":r.errors,"error_bps":r.error_rate_bps,"p50_us":r.p50_us,"p95_us":r.p95_us,"p99_us":r.p99_us,"monthly_usd":r.cost.monthly_usd,"cost":r.cost,"metrics":r.scale});
    let a = run(base)?;
    let mut result = json!({"confidence":"TRACE_REPLAY_ESTIMATE","first_us":first.timestamp_us,"last_us":last.timestamp_us,"base":row(&a)});
    if let Some(text) = candidate {
        let b = run(text)?;
        result["candidate"] = row(&b);
        result["avoided_errors"] = json!(a.errors as i64 - b.errors as i64);
        result["saved_p99_ms"] = json!((a.p99_us as f64 - b.p99_us as f64) / 1000.);
        result["monthly_usd_delta"] =
            json!(((b.cost.monthly_usd - a.cost.monthly_usd) * 100.).round() / 100.);
    }
    Ok(result)
}
fn esc(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn page(title: &str, confidence: &str, body: &str) -> String {
    format!(
        r#"<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>SysSim | {title}</title><style>
body{{font:16px/1.55 system-ui;background:#eef3f7;color:#132e47;margin:auto;max-width:1100px;padding:4vw}}header,section{{padding:24px;border-radius:14px;margin:18px 0;background:white;overflow:auto}}header{{background:#10293d;color:white;border-top:6px solid #19b7a0}}h1,h2{{line-height:1.2;margin:.45em 0}}small{{letter-spacing:2px}}table{{width:100%;border-collapse:collapse;font-variant-numeric:tabular-nums}}td,th{{padding:9px;border-bottom:1px solid #d7e2eb;text-align:left}}th{{color:#456179}}svg{{width:100%;max-height:360px}}li{{margin:8px 0}}.bad{{color:#b34224}}.ok{{color:#007463}}@media print{{body{{padding:0}}section{{break-inside:avoid}}}}
</style><header><small>SYSSIM / 2.0 &nbsp; {confidence}</small><h1>{title}</h1></header>{body}<footer>Local simulation estimates. Validate with measured traffic before deployment.</footer></html>"#
    )
}
impl Replay {
    pub fn execute(self) -> ResultOf<bool> {
        let src = fs::read_to_string(self.trace)?;
        let result = replay(
            &src,
            &read_text(self.base)?,
            self.candidate.map(read_text).transpose()?.as_deref(),
            self.profile.map(read_text).transpose()?.as_deref(),
            false,
        )?;
        let mut md=String::from("# Incident replay\n\nConfidence: TRACE_REPLAY_ESTIMATE\n\n|Metric|Base|Candidate|\n|---|---:|---:|\n");
        let mut html=String::from("<section><h2>Same arrivals, two designs</h2><table><tr><th>Metric<th>Base<th>Candidate</tr>");
        for k in [
            "requests",
            "failed_requests",
            "error_bps",
            "p50_us",
            "p95_us",
            "p99_us",
            "monthly_usd",
        ] {
            let x = &result["base"][k];
            let y = &result["candidate"][k];
            md += &format!("|{k}|{x}|{y}|\n");
            html += &format!("<tr><td>{k}<td>{x}<td>{y}</tr>")
        }
        html += "</table></section>";
        if !result["candidate"].is_null() {
            for k in ["avoided_errors", "saved_p99_ms", "monthly_usd_delta"] {
                let v = &result[k];
                md += &format!("\n{k} = {v}\n");
                html += &format!("<p><b>{k}</b> &nbsp; {v}</p>")
            }
        }
        if let Some(p) = self.html {
            fs::write(p, page("Incident replay", "TRACE_REPLAY_ESTIMATE", &html))?
        }
        if let Some(p) = self.md {
            fs::write(p, &md)?
        }
        if let Some(p) = self.json {
            fs::write(p, serde_json::to_vec_pretty(&result)?)?
        }
        print!("{md}");
        Ok(true)
    }
}
impl Review {
    pub fn execute(self) -> ResultOf<bool> {
        if !(2..=512).contains(&self.budget) {
            return Err("report budget must be 2..512".into());
        }
        let src = read_text(self.infra)?;
        let prof = self.profile.map(read_text).transpose()?;
        let op = read_text(self.op)?;
        let ir = syssim_lang::compile(
            ("infra", &src),
            prof.as_deref().map(|p| ("profile", p)),
            Some(("op", &op)),
        )?;
        let policy = policy::Policy::read(self.policy)?;
        let mut problems = policy.nodes(&ir);
        let mut simulations = vec![];
        let mut go = true;
        let mut rows = String::new();
        let mut costs = String::new();
        for s in &ir.scenarios {
            let mut healthy = s.clone();
            healthy.chaos_events.clear();
            let a = syssim_core::run(&ir, &healthy, s.seed)?;
            let b = syssim_core::run(&ir, s, s.seed)?;
            go &= a.pass && b.pass;
            problems.extend(policy.check(&s.name, b.cost.monthly_usd, Some(&b), Some(&a)));
            let mut cost = serde_json::to_value(&b.cost)?;
            if b.cost.breakdown.is_none() {
                cost["compute_monthly_usd"] =
                    json!(((b.cost.monthly_usd - b.cost.egress_usd) * 100.).round() / 100.);
                cost["network_egress_usd"] = json!(b.cost.egress_usd);
                for k in [
                    "gpu_monthly_usd",
                    "network_nat_usd",
                    "network_cross_az_usd",
                    "network_cross_region_usd",
                    "network_cdn_usd",
                ] {
                    cost[k] = json!(0.)
                }
            }
            rows += &format!(
                "<tr><td>{}<td>{}<td>{}<td>{}<td>{}<td>{}</tr>",
                esc(&s.name),
                a.p99_us,
                b.p99_us,
                b.errors,
                b.requests,
                if b.pass { "PASS" } else { "FAIL" }
            );
            costs += &format!("<h3>{}</h3><table>", esc(&s.name));
            for k in [
                "compute_monthly_usd",
                "gpu_monthly_usd",
                "network_cross_az_usd",
                "network_cross_region_usd",
                "network_nat_usd",
                "network_egress_usd",
                "network_cdn_usd",
                "monthly_usd",
            ] {
                costs += &format!(
                    "<tr><td>{}<td>${:.2}</tr>",
                    k.replace('_', " "),
                    cost[k].as_f64().unwrap_or_default()
                )
            }
            costs += "</table>";
            simulations.push(json!({"scenario":s.name,"baseline":a,"fault":b,"cost":cost}))
        }
        let (findings, hunt_error) = match syssim_hunt::hunt(&ir, self.budget) {
            Ok(v) => (v, None),
            Err(e) => (vec![], Some(e)),
        };
        let search = syssim_hunt::pareto::search(&ir, &src, self.budget, [None; 3])?;
        go &= problems.is_empty() && hunt_error.is_none();
        let verdict = if go { "Go" } else { "No-Go" };
        let enabled = [
            policy.max_monthly_cost_usd.is_some(),
            policy.min_service_replicas.is_some(),
            policy.require_gateway_circuit_breaker,
            policy.max_service_retries.is_some(),
            policy.require_exponential_backoff_on_retry,
            policy.forbid_oom,
            policy.max_p99_regression_pct.is_some(),
            policy.max_cost_regression_pct.is_some(),
            true,
            true,
            true,
            true,
            true,
        ];
        let mut cards = vec![];
        let mut compliance = String::new();
        for (j, active) in enabled.iter().enumerate() {
            let code = format!("P{:03}", j + 1);
            let state = if problems.iter().any(|p| p.starts_with(&code)) {
                "FAIL"
            } else if *active {
                "PASS"
            } else {
                "Inactive"
            };
            compliance += &format!("<tr><td>{code}<td>{state}</tr>");
            cards.push(json!({"rule":code,"status":state}))
        }
        let mut rec = problems.clone();
        if let Some(e) = &hunt_error {
            rec.push(format!("Resolve blocked hunt — {e}"))
        }
        if !go {
            rec.push("Clear failed assertions and policy violations before rollout.".into())
        }
        for f in findings.iter().take(3) {
            rec.push(format!(
                "Test mitigation for {} at threshold {}",
                f.fault, f.threshold
            ))
        }
        if let Some(p) = &search.cheapest_passing {
            rec.push(format!("Validate the least-cost passing sample at ${:.2}/month with {} replicas and pool {}. Recheck policies.",p.monthly_usd,p.replicas,p.pool_max))
        }
        let mut chart=String::from("<svg viewBox='0 0 840 280' role='img' aria-label='Cost versus latency'><path d='M80 15V238H816' fill='none' stroke='#94aabb'/>");
        let max = search
            .candidates
            .iter()
            .map(|p| p.monthly_usd)
            .fold(1., f64::max);
        let high = search
            .candidates
            .iter()
            .map(|p| p.latency_us)
            .max()
            .unwrap_or(1)
            .max(1);
        chart+=&format!("<text x='5' y='25'>{high}</text><text x='5' y='237'>0</text><text x='80' y='265'>Monthly USD</text><text x='730' y='265'>{max:.2}</text>");
        for p in &search.candidates {
            let front = search.frontier.iter().any(|x| {
                (x.monthly_usd, x.latency_us, x.error_bps)
                    == (p.monthly_usd, p.latency_us, p.error_bps)
            });
            chart+=&format!("<circle cx='{}' cy='{}' r='{}' fill='{}'><title>${:.2} / {} us / {} bps / {}</title></circle>",80.+725.*p.monthly_usd/max,238.-216.*p.latency_us as f64/high as f64,if front{7}else{3},if p.pass{"#008a76"}else{"#d66535"},p.monthly_usd,p.latency_us,p.error_bps,p.verdict);
        }
        chart += "</svg>";
        let mut blast = String::new();
        for h in &findings {
            blast += &format!(
                "<tr><td>{}<td>{}<td>{}</tr>",
                esc(&h.scenario),
                esc(&h.fault),
                h.threshold
            )
        }
        if blast.is_empty() {
            blast = if let Some(e) = &hunt_error {
                esc(e)
            } else {
                "No counterexample in budget".to_owned()
            }
        }
        let list = rec
            .iter()
            .map(|t| format!("<li>{}</li>", esc(t)))
            .collect::<String>();
        let topology = ir.nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>();
        let body=format!("<section><h2>{}</h2>{}<p>Verdict covers baseline and specified faults plus active policies. Hunt findings are advisory.</p><ol>{list}</ol></section><section><h2>Scenario impact</h2><table><tr><th>Scenario<th>Healthy p99 µs<th>Fault p99 µs<th>Failed<th>Requests<th>SLO</tr>{rows}</table><h2>Blast radius · first scenario</h2><table><tr><th>Scenario<th>Failure<th>Threshold</tr>{blast}</table></section><section><h2>Monthly cost</h2>{costs}</section><section><h2>Pareto frontier · {}</h2>{chart}<p>Large points are non-dominated among samples. Green passes SLOs. Orange fails.</p></section><section><h2>Policy compliance</h2><table>{compliance}</table></section>",esc(&ir.cluster_name),esc(&topology.join(" · ")),search.objective);
        fs::write(
            self.html,
            page(
                &format!("{verdict} / Architecture readiness"),
                ir.badge(),
                &body,
            ),
        )?;
        let data = json!({"verdict":verdict,"confidence":ir.badge(),"topology":topology,"links":ir.links,"simulations":simulations,"policy":cards,"violations":problems,"hunt":findings,"hunt_error":hunt_error,"pareto":search,"recommendations":rec});
        fs::write(self.json, serde_json::to_vec_pretty(&data)?)?;
        println!("{verdict} · Confidence: {}", ir.confidence());
        Ok(go)
    }
}
