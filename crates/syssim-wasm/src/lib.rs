use serde_json::json;
use syssim_ir::SysSimIr;
use wasm_bindgen::prelude::*;
fn js(x: impl serde::Serialize) -> JsValue {
    serde_json::to_string(&x)
        .map_err(|_| JsValue::NULL)
        .and_then(|s| js_sys::JSON::parse(&s))
        .unwrap_or(JsValue::NULL)
}
fn diagnostic(e: String) -> JsValue {
    let mut parts = e.lines().next().unwrap_or_default().splitn(3, ' ');
    let mut loc = parts.next().unwrap_or_default().split(':');
    let file = loc.next().unwrap_or_default();
    let line = loc.next().and_then(|s| s.parse::<usize>().ok());
    let col = loc.next().and_then(|s| s.parse::<usize>().ok());
    if line.is_none() {
        return js(json!({"file":"op","line":1,"col":1,"code":"RUN","msg":e}));
    }
    js(json!({"file":file,"line":line,"col":col,"code":parts.next(),"msg":parts.next(),"detail":e}))
}
fn parse(i: &str, p: &str, o: &str) -> Result<SysSimIr, JsValue> {
    syssim_lang::compile(
        ("infra", i),
        (!p.trim().is_empty()).then_some(("prof", p)),
        (!o.trim().is_empty()).then_some(("op", o)),
    )
    .map_err(diagnostic)
}
#[wasm_bindgen]
pub fn compile_and_check(infra: &str, prof: &str, op: &str) -> JsValue {
    match parse(infra, prof, op) {
        Ok(ir) => js(ir),
        Err(e) => e,
    }
}
#[wasm_bindgen]
pub fn simulate(
    infra: &str,
    prof: &str,
    op: &str,
    seed: Option<f64>,
    max_inflight: Option<u32>,
) -> Result<JsValue, JsValue> {
    let i = parse(infra, prof, op)?;
    let s = i
        .scenarios
        .first()
        .ok_or_else(|| diagnostic("scenario required".into()))?;
    syssim_core::run_with_limit(
        &i,
        s,
        seed.map_or(s.seed, |n| n as u64),
        max_inflight.map_or(syssim_core::DEFAULT_MAX_INFLIGHT, |n| n as usize),
    )
    .map(js)
    .map_err(diagnostic)
}
#[wasm_bindgen]
pub fn emit_manifest(infra: &str, target: &str) -> Result<String, JsValue> {
    let i = parse(infra, "", "")?;
    if target == "terraform" {
        return Ok(syssim_emit::terraform::render(&i)
            .map_err(diagnostic)?
            .into_iter()
            .map(|(k, v)| format!("# {k}\n{v}\n"))
            .collect());
    }
    if target == "envoy" {
        return syssim_emit::configs(&i)
            .map_err(diagnostic)?
            .into_iter()
            .next()
            .map(|p| p.1)
            .ok_or_else(|| diagnostic("No gateway in this topology".into()));
    }
    syssim_emit::render(&i, target)
        .map(|(_, s)| s)
        .map_err(diagnostic)
}
#[wasm_bindgen]
pub fn optimize_infra(
    infra: &str,
    prof: &str,
    op: &str,
    budget_trials: u32,
) -> Result<JsValue, JsValue> {
    let i = parse(infra, prof, op)?;
    syssim_hunt::optimize(&i, infra, budget_trials.min(32) as usize)
        .map(js)
        .map_err(diagnostic)
}
#[wasm_bindgen]
pub fn hunt(infra: &str, prof: &str, op: &str, budget: u32) -> Result<JsValue, JsValue> {
    let i = parse(infra, prof, op)?;
    syssim_hunt::hunt(&i, budget.min(64) as usize)
        .map(js)
        .map_err(diagnostic)
}
#[wasm_bindgen]
pub fn import_manifest(data: &str, k8s: bool) -> Result<String, JsValue> {
    syssim_import::convert(data, k8s).map_err(diagnostic)
}
#[wasm_bindgen]
pub fn compare_infra(base: &str, candidate: &str, prof: &str, op: &str) -> Result<String, JsValue> {
    let a = parse(base, prof, op)?;
    let b = parse(candidate, prof, op)?;
    if a.scenarios.is_empty() {
        return Err(diagnostic("scenario required".into()));
    }
    let mut out = format!(
        "**Model confidence** [{}] — {}\n\n",
        b.badge(),
        b.confidence()
    );
    let mut pass = true;
    for (sa, sb) in a.scenarios.iter().zip(&b.scenarios) {
        let x = syssim_core::run(&a, sa, sa.seed).map_err(diagnostic)?;
        let y = syssim_core::run(&b, sb, sa.seed).map_err(diagnostic)?;
        let (ok, md, _) = syssim_hunt::comparison::compare(&sa.name, &x, &y);
        pass &= ok;
        out += &md;
    }
    out += if pass {
        "\n**Policy PASS**\n"
    } else {
        "\n**Policy FAIL**\n"
    };
    Ok(out)
}

#[wasm_bindgen]
pub fn simulate_json(infra: &str, prof: &str, op: &str) -> Result<String, JsValue> {
    let i = parse(infra, prof, op)?;
    let reports = i
        .scenarios
        .iter()
        .map(|s| syssim_core::run(&i, s, s.seed))
        .collect::<Result<Vec<_>, _>>()
        .map_err(diagnostic)?;
    if reports.len() == 1 {
        pretty(&reports[0])
    } else {
        pretty(&reports)
    }
}
fn pretty(v: &impl serde::Serialize) -> Result<String, JsValue> {
    serde_json::to_string_pretty(v).map_err(|e| diagnostic(e.to_string()))
}
#[wasm_bindgen]
pub fn blast_radius(infra: &str, prof: &str, op: &str, budget: u32) -> Result<JsValue, JsValue> {
    syssim_hunt::matrix::matrix(&parse(infra, prof, op)?, budget as usize)
        .map(js)
        .map_err(diagnostic)
}
#[wasm_bindgen]
pub fn ingest_telemetry(infra: &str, otel: &str, prom: &str) -> Result<JsValue, JsValue> {
    syssim_ingest::ingest(infra, otel, prom)
        .map(js)
        .map_err(diagnostic)
}
#[wasm_bindgen]
pub fn optimize_ha(infra: &str, prof: &str, op: &str, budget: u32) -> Result<JsValue, JsValue> {
    syssim_hunt::optimize_safe(
        &parse(infra, prof, op)?,
        infra,
        budget.min(32) as usize,
        2,
        true,
    )
    .map(js)
    .map_err(diagnostic)
}
#[wasm_bindgen]
pub fn terraform_files(infra: &str) -> Result<JsValue, JsValue> {
    syssim_emit::terraform::render(&parse(infra, "", "")?)
        .map(js)
        .map_err(diagnostic)
}

#[wasm_bindgen]
pub fn playground(src: &str) -> Result<JsValue, JsValue> {
    let i = syssim_lang::blueprint(src).map_err(diagnostic)?;
    let s = i
        .scenarios
        .first()
        .ok_or_else(|| diagnostic("missing workload".into()))?;
    let (r, f) = syssim_core::forecast(&i, s, 0.999, 250., 30).map_err(diagnostic)?;
    Ok(js(
        json!({"p99":r.p99_us,"errors":r.errors,"requests":r.requests,"cost":r.cost.monthly_usd,"burn":f.burn_rate,"metrics":r.scale,"agent":r.agent,"gateway":r.gateway,"spot":r.spot,"waits":r.pool_waits}),
    ))
}
