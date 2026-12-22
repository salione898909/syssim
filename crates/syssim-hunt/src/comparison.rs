use serde_json::{json, Value};
use syssim_core::Report;
pub fn compare(name: &str, a: &Report, b: &Report) -> (bool, String, Value) {
    compare_with_limits(name, a, b, (0., 0.))
}
pub fn compare_with_limits(
    name: &str,
    a: &Report,
    b: &Report,
    limits: (f64, f64),
) -> (bool, String, Value) {
    let peak = |r: &Report| r.hosts.iter().map(|h| h.peak_ram_bytes).max().unwrap_or(0);
    let regression = b.p99_us as f64 > a.p99_us as f64 * (1. + limits.0 / 100.)
        || b.error_rate_bps > a.error_rate_bps
        || b.oom_kills > a.oom_kills
        || b.cost.monthly_usd > a.cost.monthly_usd * (1. + limits.1 / 100.);
    let verdict = if !b.pass {
        "FAIL"
    } else if regression {
        "REGRESSION"
    } else {
        "PASS"
    };
    let mut md=format!("## SysSim · {name} · {verdict}\n\nSeed {} · {} candidate requests\n\n| Metric | Base | Candidate | Change |\n|---|---:|---:|---:|\n",a.seed,b.requests);
    let mut rows = vec![];
    for (key, x, y, unit) in [
        ("p50", a.p50_us, b.p50_us, "µs"),
        ("p95", a.p95_us, b.p95_us, "µs"),
        ("p99", a.p99_us, b.p99_us, "µs"),
        ("p99.9", a.p999_us, b.p999_us, "µs"),
        ("Error rate", a.error_rate_bps, b.error_rate_bps, "bps"),
        ("Peak host RAM", peak(a), peak(b), "B"),
        ("OOM kills", a.oom_kills, b.oom_kills, ""),
    ] {
        let delta = y as i128 - x as i128;
        let pct = (x > 0).then(|| delta as f64 * 100. / x as f64);
        let pct_label = if unit == "µs" {
            pct.map_or(" (n/a)".into(), |p| format!(" ({p:+.2}%)"))
        } else {
            String::new()
        };
        md += &format!("| {key} | {x} {unit} | {y} {unit} | {delta:+} {unit}{pct_label} |\n");
        rows.push(
            json!({"metric":key,"unit":unit,"base":x,"candidate":y,"delta":delta,"percent":pct}),
        );
    }
    let (x, y) = (a.cost.monthly_usd, b.cost.monthly_usd);
    let delta = ((y - x) * 100.).round() / 100.;
    md += &format!(
        "| Monthly cost | ${x:.2} | ${y:.2} | {}${:.2}/mo |\n\n",
        if delta < 0. { "-" } else { "+" },
        delta.abs()
    );
    for (label, actual, _) in b.assertions.iter().filter(|v| !v.2) {
        md += &format!("- Failed `{label}` with {actual}\n")
    }
    (
        verdict == "PASS",
        md,
        json!({"scenario":name,"verdict":verdict,"seed":a.seed,"metrics":rows,"monthly_usd":{"base":x,"candidate":y,"delta":delta},"assertions":b.assertions}),
    )
}
