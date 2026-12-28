use serde_json::{json, Value};
pub fn alerts(
    service: &str,
    target: f64,
    ms: f64,
    days: u32,
    baseline: f64,
    p99: f64,
    fault: f64,
) -> Result<(String, Value), String> {
    let service_id = json!(service);
    let allowed = 1. - target;
    let burn = |w: &str| {
        format!("((1 - sum(rate(http_request_duration_seconds_bucket{{service={service_id},le=\"{}\",status!~\"5..\"}}[{w}])) / sum(rate(http_request_duration_seconds_count{{service={service_id}}}[{w}]))) / {allowed})",ms/1000.)
    };
    let mut rules = vec![];
    let mut series = vec![];
    for (id, long, short, mult, severity) in [
        ("Critical", "1h", "5m", 14.4, "page"),
        ("High", "6h", "30m", 6., "page"),
        ("Warning", "1d", "2h", 3., "ticket"),
        ("Slow", "3d", "6h", 1., "ticket"),
    ] {
        let expr = format!("({} > {mult}) and ({} > {mult})", burn(long), burn(short));
        rules.push(json!({"alert":format!("SysSimBudget{id}"),"expr":expr,"labels":{"service":service,"severity":severity},"annotations":{"summary":format!("{service} exceeds {mult}x burn over {long} and {short}"),"runbook":"Check saturation, downstream failures and recent changes. Roll back if correlated.","simulation":format!("Healthy {baseline:.4}x, target {target}, latency {ms} ms")}}));
        for w in [long, short] {
            series.push(json!({"expr":burn(w),"legendFormat":format!("{id} {w}")}))
        }
    }
    let yaml =
        serde_yaml::to_string(&json!({"groups":[{"name":format!("{service}-slo"),"rules":rules}]}))
            .map_err(|e| e.to_string())?;
    let panels=[("Error Budget Remaining %",vec![json!({"expr":format!("100 * (1 - {})",burn(&format!("{days}d")))})]),("Multi-Window Burn Rate",series),("Simulated vs Target p99 (ms)",vec![json!({"expr":format!("vector({p99})"),"legendFormat":"Simulation"}),json!({"expr":format!("vector({ms})"),"legendFormat":"Target"})]),("Fault Blast Radius (%)",vec![json!({"expr":format!("vector({})",fault*100.),"legendFormat":"Worst simulated bad requests"})])].into_iter().enumerate().map(|(i,(title,mut targets))|{
 for(j,q)in targets.iter_mut().enumerate(){q["refId"]=json!(((65+j as u8)as char).to_string())}
 json!({"id":i+1,"type":"timeseries","title":title,"targets":targets,"gridPos":{"x":12*(i%2),"y":8*(i/2),"w":12,"h":8}})
 }).collect::<Vec<_>>();
    Ok((
        yaml,
        json!({"title":format!("{service} reliability"),"schemaVersion":39,"panels":panels,"time":{"from":"now-6h","to":"now"}}),
    ))
}
