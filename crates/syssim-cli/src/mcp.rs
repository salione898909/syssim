//! File inputs only. Never call the CLI, a shell, an installer or a live runner.
use super::*;
use serde_json::{json, Value};
use std::{
    io::{self, BufRead, Read, Write},
    path::Path,
};
const LIMIT: u64 = 1 << 20;
const TOOLS: [(&str, &str); 11] = [
    (
        "syssim_dora_pack",
        "Compare resilience controls in memory and return the retest record.",
    ),
    (
        "syssim_counterfactual",
        "Rank candidate fixes against the same arrival trace.",
    ),
    (
        "syssim_plan_gate",
        "Compare Terraform changes and return a regression verdict.",
    ),
    (
        "syssim_slo",
        "Forecast SLO burn for a blueprint path or inline model.",
    ),
    (
        "syssim_replay",
        "Replay timestamped requests on base and optional candidate.",
    ),
    (
        "syssim_run",
        "Run every local scenario and return SLO results and costs.",
    ),
    (
        "syssim_diff",
        "Compare base and candidate at the same seed, including policy violations.",
    ),
    (
        "syssim_check",
        "Check node, SLA and cost policies. Supply base for regression policies.",
    ),
    (
        "syssim_hunt",
        "Search for a minimal single fault or a compound counterexample.",
    ),
    (
        "syssim_optimize",
        "Sample a bounded cost, latency and error frontier.",
    ),
    (
        "syssim_import",
        "Read a Compose or Kubernetes manifest and return starter file contents.",
    ),
];
fn schema(name: &str, description: &str) -> Value {
    let required = match name {
        "syssim_dora_pack" => vec!["baseline", "remediated"],
        "syssim_counterfactual" => vec!["trace", "base", "candidates"],
        "syssim_plan_gate" => vec!["plan_path"],
        "syssim_slo" => vec![],
        "syssim_replay" => vec!["trace", "base"],
        "syssim_import" => vec!["path", "format"],
        "syssim_diff" => vec!["base", "candidate", "op"],
        "syssim_check" => vec!["infra"],
        _ => vec!["infra", "op"],
    };
    let mut fields = json!({});
    if name == "syssim_dora_pack" {
        for k in ["baseline", "remediated"] {
            fields[k] = json!({"type":"string"})
        }
        for k in ["rto_target_ms", "rpo_target_writes", "max_error_bps"] {
            fields[k] = json!({"type":"integer","minimum":0})
        }
    }
    if name == "syssim_counterfactual" {
        fields["candidates"] = json!({"type":"object","minProperties":1,"maxProperties":32,"additionalProperties":{"type":"string"}})
    }
    for k in [
        "plan_path",
        "scenario_path",
        "fail_on_policy_severity",
        "trace",
        "path",
        "base",
        "candidate",
        "infra",
        "profile",
        "op",
        "policy",
        "search_replicas",
        "search_pool_max",
        "search_max_inflight",
    ] {
        fields[k] = json!({"type":"string"});
    }
    for k in [
        "target_availability",
        "target_p99_ms",
        "fail_on_p99_regression_pct",
        "fail_on_monthly_cost_delta_usd",
    ] {
        fields[k] = json!({"type":"number"})
    }
    fields["format"] = json!({"type":"string","enum":["compose","k8s"]});
    fields["budget"] = json!({"type":"integer","minimum":1,"maximum":100});
    fields["compound"] = json!({"type":"boolean"});
    json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":fields,"required":required,"additionalProperties":false},"annotations":{"readOnlyHint":true}})
}
fn read(root: &Path, name: &str) -> ResultOf<String> {
    if Path::new(name)
        .components()
        .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("expected path inside workspace".into());
    }
    let path = root.join(name).canonicalize()?;
    if !path.starts_with(root) || !path.is_file() {
        return Err("expected a regular file inside workspace".into());
    }
    let mut s = String::new();
    fs::File::open(&path)?
        .take(LIMIT + 1)
        .read_to_string(&mut s)?;
    if s.len() as u64 > LIMIT {
        return Err("file exceeds 1 MiB".into());
    }
    Ok(s)
}
pub(super) fn guard(ir: &SysSimIr, trials: usize) -> ResultOf<()> {
    let mut units = 0u128;
    if ir.nodes.len() > 128
        || ir.endpoints.len() > 128
        || ir.scenarios.len() > 16
        || ir.links.len() > 512
    {
        return Err("model exceeds MCP limits".into());
    }
    for s in &ir.scenarios {
        if s.duration_us > 3_600_000_000 || s.chaos_events.len() > 512 || s.workloads.len() > 128 {
            return Err("scenario exceeds MCP limits".into());
        }
        for node in &ir.nodes {
            if let Some(hpa) = &node.policy.hpa {
                units += 2 * s.duration_us.div_ceil(hpa.sync_period) as u128;
            }
        }
        let noise = s
            .chaos_events
            .iter()
            .filter(|c| c.fault == Fault::Noisy)
            .map(|c| c.value)
            .sum::<u64>()
            .max(1);
        for w in &s.workloads {
            let ep = &ir.endpoints[w.target as usize];
            let mut work = ep.steps.len() as u128;
            for step in &ep.steps {
                let n = &ir.nodes[step.node as usize];
                if let Some(g) = &n.policy.llm_gateway {
                    work += (1 + g.max_retries as u128) * g.providers.len() as u128
                }
                if let Some(g) = &n.policy.gpu {
                    work += g
                        .calls
                        .iter()
                        .find(|c| c.endpoint == ep.id)
                        .map_or(128, |c| c.output_max as u128)
                }
                if let NodeKindIr::Service { max_retries, .. } = n.kind {
                    work += max_retries as u128
                }
            }
            if let Some(a) = &ir.nodes[ep.steps[0].node as usize].policy.agent {
                if a.max_steps == 0 || a.max_wall_ms > 120000 {
                    return Err("agent exceeds MCP simulation budget".into());
                }
                work = (work + a.tokens as u128) * a.max_steps as u128;
            }
            units += (w.rps.max(w.peak) as u128 * (w.end_us - w.start_us) as u128)
                .div_ceil(1000000)
                * work
                * noise as u128;
        }
    }
    if units * trials as u128 > 40_000_000 {
        return Err("MCP simulation work limit exceeded".into());
    }
    Ok(())
}
fn call(root: &Path, name: &str, a: &Value, cap: usize) -> ResultOf<Value> {
    let get = |k: &str| a[k].as_str().ok_or("missing string argument");
    let opt = |k: &str| a[k].as_str().map(|s| read(root, s)).transpose();
    let budget = match a.get("budget") {
        None => cap,
        Some(v) => v
            .as_u64()
            .filter(|x| *x > 0 && *x <= cap as u64)
            .ok_or("budget exceeds server limit")? as usize,
    };
    let num = |k: &str, d: f64| {
        a.get(k)
            .map_or(Ok(d), |x| x.as_f64().ok_or("expected numeric threshold"))
    };
    if name == "syssim_dora_pack" {
        let limit = |k: &str, d: u64| {
            a.get(k)
                .map_or(Ok(d), |v| v.as_u64().ok_or("expected nonnegative integer"))
        };
        return enterprise::dora(
            &read(root, get("baseline")?)?,
            &read(root, get("remediated")?)?,
            [
                limit("rto_target_ms", 5000)?,
                limit("rpo_target_writes", 0)?,
                limit("max_error_bps", 10)?,
            ],
            true,
        );
    }
    if name == "syssim_counterfactual" {
        let files = a["candidates"]
            .as_object()
            .ok_or("expected map of fix names to paths")?;
        if files.len() > budget.min(32) {
            return Err("candidate budget exceeded".into());
        }
        let mut fixes = std::collections::BTreeMap::new();
        for (k, v) in files {
            fixes.insert(k.clone(), read(root, v.as_str().ok_or("expected path")?)?);
        }
        return enterprise::counter(
            &read(root, get("trace")?)?,
            &read(root, get("base")?)?,
            fixes,
            true,
        );
    }
    if name == "syssim_plan_gate" {
        return adoption::plan(
            &read(root, get("plan_path")?)?,
            opt("scenario_path")?.as_deref(),
            num("fail_on_p99_regression_pct", 15.)?,
            num("fail_on_monthly_cost_delta_usd", 500.)?,
            a["fail_on_policy_severity"].as_str().unwrap_or("error"),
            true,
        );
    }
    if name == "syssim_slo" {
        let src = match a["infra"].as_str() {
            Some(v) if v.trim_start().starts_with("cluster ") => v.to_string(),
            Some(v) => read(root, v)?,
            None => read(root, get("path")?)?,
        };
        return adoption::slo(
            &src,
            num("target_availability", 0.999)?,
            num("target_p99_ms", 250.)?,
            30,
            true,
        );
    }
    if name == "syssim_replay" {
        return platform::replay(
            &read(root, get("trace")?)?,
            &read(root, get("base")?)?,
            opt("candidate")?.as_deref(),
            opt("profile")?.as_deref(),
            true,
        );
    }
    if name == "syssim_import" {
        let k = match get("format")? {
            "compose" => false,
            "k8s" => true,
            _ => return Err("expected compose or k8s".into()),
        };
        let src = syssim_import::convert(&read(root, get("path")?)?, k)?;
        let ir = syssim_lang::compile(("infra", &src), None, None)?;
        let path = &ir.endpoints.first().ok_or("no route")?.path;
        let kill = ir
            .nodes
            .iter()
            .find(|n| matches!(n.kind, NodeKindIr::Redis { .. }))
            .map_or(String::new(), |n| {
                format!("chaos at 3s kill {} for 4s", n.name)
            });
        let prof = format!("profile app {{ endpoint {path} {{ cpu_cost: 1ms }} }}");
        let op =
            format!("scenario outage {{ duration: 10s workload {path} constant 100rps {kill} }}");
        syssim_lang::compile(("infra", &src), Some(("profile", &prof)), Some(("op", &op)))?;
        return Ok(
            json!({"cluster.infra":src,"app.prof":prof,"outage.op":op,"confidence":"ESTIMATE"}),
        );
    }
    let prof = opt("profile")?;
    let op = opt("op")?;
    let compile = |src: &str| {
        syssim_lang::compile(
            ("infra", src),
            prof.as_deref().map(|s| ("profile", s)),
            op.as_deref().map(|s| ("op", s)),
        )
    };
    let src = read(
        root,
        get(if name == "syssim_diff" {
            "candidate"
        } else {
            "infra"
        })?,
    )?;
    let ir = compile(&src)?;
    if name != "syssim_check" && ir.scenarios.is_empty() {
        return Err("scenario required".into());
    }
    let compound = a["compound"] == true;
    let trials = match name {
        "syssim_optimize" => budget,
        "syssim_hunt" if compound => budget + ir.nodes.len() * 5 + ir.links.len() * 2 + 1,
        "syssim_hunt" => budget + 1,
        _ => 1,
    };
    guard(&ir, trials)?;
    if name == "syssim_optimize" {
        return Ok(serde_json::to_value(syssim_hunt::pareto::search(
            &ir,
            &src,
            budget,
            ["search_replicas", "search_pool_max", "search_max_inflight"].map(|k| a[k].as_str()),
        )?)?);
    }
    if name == "syssim_hunt" {
        return if compound {
            Ok(json!({"matrix":syssim_hunt::matrix::matrix(&ir,budget)?}))
        } else {
            Ok(json!({"findings":syssim_hunt::hunt(&ir,budget)?}))
        };
    }
    let policy = match opt("policy")? {
        Some(s) => policy::Policy::parse(&s)?,
        None => policy::Policy::default(),
    };
    let base = opt("base")?.as_deref().map(compile).transpose()?;
    if let Some(b) = &base {
        guard(b, 1)?
    }
    let mut violations = policy.nodes(&ir);
    let mut before = base.as_ref().map_or_else(Vec::new, |b| policy.nodes(b));
    let mut rows = vec![];
    let mut pass = true;
    if ir.scenarios.is_empty() {
        violations.extend(policy.check(
            "cluster",
            syssim_cost::estimate(&ir, 1, 0, &[]).monthly_usd,
            None,
            None,
        ));
    }
    for (j, s) in ir.scenarios.iter().enumerate() {
        let y = syssim_core::run(&ir, s, s.seed)?;
        pass &= y.pass;
        let x = base
            .as_ref()
            .map(|b| syssim_core::run(b, &b.scenarios[j], s.seed))
            .transpose()?;
        violations.extend(policy.check(&s.name, y.cost.monthly_usd, Some(&y), x.as_ref()));
        if let Some(x) = x {
            before.extend(policy.check(&s.name, x.cost.monthly_usd, Some(&x), None));
            let (ok, _, row) = comparison::compare_with_limits(&s.name, &x, &y, policy.limits());
            if name == "syssim_diff" {
                pass &= ok;
                rows.push(row);
                continue;
            }
        }
        let mut v = serde_json::to_value(y)?;
        v.as_object_mut().unwrap().remove("timeseries");
        rows.push(v)
    }
    Ok(
        json!({"confidence":ir.confidence(),"pass":pass&&violations.is_empty(),"scenarios":rows,"violations":violations,"base_violations":before}),
    )
}
pub fn serve(root: &Path, cap: usize) -> ResultOf<bool> {
    if !(1..=100).contains(&cap) {
        return Err("MCP budget must be in 1..100".into());
    }
    let root = root.canonicalize()?;
    if !root.is_dir() {
        return Err("expected workspace directory".into());
    }
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let mut initialized = false;
    loop {
        let mut buf = Vec::new();
        if stdin.by_ref().take(LIMIT + 1).read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        if buf.len() as u64 > LIMIT {
            return Err("request exceeds 1 MiB".into());
        }
        let parsed = serde_json::from_slice::<Value>(&buf);
        let invalid = parsed.is_err();
        let q = parsed.unwrap_or(Value::Null);
        let id = &q["id"];
        let method = q["method"].as_str();
        let error = |code: i32, msg: &str| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":msg}});
        let result = |v: Value| json!({"jsonrpc":"2.0","id":id,"result":v});
        let response = if invalid {
            error(-32700, "Parse error")
        } else if q["jsonrpc"] != "2.0" || method.is_none() {
            error(-32600, "Invalid Request")
        } else if q.get("id").is_none() {
            continue;
        } else {
            match method.unwrap_or_default() {
                "initialize" => {
                    initialized = true;
                    let version = q["params"]["protocolVersion"]
                        .as_str()
                        .filter(|v| matches!(*v, "2024-11-05" | "2025-03-26" | "2025-11-25"))
                        .unwrap_or("2025-06-18");
                    result(
                        json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"syssim","version":env!("CARGO_PKG_VERSION")}}),
                    )
                }
                "ping" => result(json!({})),
                _ if !initialized => error(-32002, "Initialize first"),
                "tools/list" => result(json!({"tools":TOOLS.map(|(n,d)|schema(n,d))})),
                "tools/call" => {
                    let args = &q["params"]["arguments"];
                    let name = q["params"]["name"].as_str().unwrap_or_default();
                    if !TOOLS.iter().any(|t| t.0 == name) || !args.is_object() {
                        error(-32602, "Unknown tool or invalid arguments")
                    } else {
                        match call(&root, name, args, cap) {
                            Ok(v) => result(
                                json!({"content":[{"type":"text","text":v.to_string()}],"structuredContent":v,"isError":false}),
                            ),
                            Err(e) => result(
                                json!({"content":[{"type":"text","text":e.to_string()}],"isError":true}),
                            ),
                        }
                    }
                }
                _ => error(-32601, "Method not found"),
            }
        };
        serde_json::to_writer(&mut stdout, &response)?;
        writeln!(stdout)?;
        stdout.flush()?;
    }
    Ok(true)
}
pub(super) fn trace_guard(
    ir: &SysSimIr,
    data: &[syssim_core::Arrival],
    trials: usize,
) -> ResultOf<()> {
    guard(ir, trials)?;
    let first = data.first().ok_or("empty trace")?;
    let last = data.last().unwrap();
    let mut work = 0u64;
    for a in data {
        let ep = ir
            .endpoints
            .iter()
            .find(|e| e.path == a.endpoint)
            .ok_or("unknown endpoint")?;
        for step in &ep.steps {
            let node = &ir.nodes[step.node as usize];
            work += 1;
            if let Some(g) = &node.policy.llm_gateway {
                work += (1 + g.max_retries as u64) * g.providers.len() as u64
            }
            if let Some(agent) = &node.policy.agent {
                if agent.max_steps == 0 || agent.max_wall_ms > 120000 {
                    return Err("agent exceeds replay budget".into());
                }
                work = work.saturating_add(
                    (agent.tokens + ep.steps.len() as u64) * agent.max_steps as u64,
                );
                if work > 2000000 {
                    return Err("MCP replay work limit exceeded".into());
                }
            }
            if let Some(g) = &node.policy.gpu {
                work += a.output_tokens.unwrap_or_else(|| {
                    g.calls
                        .iter()
                        .find(|c| c.endpoint == ep.id)
                        .map_or(128, |c| c.output_max)
                }) as u64;
            }
            if let NodeKindIr::Service { max_retries, .. } = node.kind {
                work += max_retries as u64
            }
        }
    }
    if work.saturating_mul(trials as u64) > 2_000_000
        || last.timestamp_us.saturating_sub(first.timestamp_us) > 3_600_000_000
    {
        return Err("MCP replay work limit exceeded".into());
    }
    Ok(())
}
