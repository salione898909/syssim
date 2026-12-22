use super::*;
fn nested<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => m
            .get(key)
            .or_else(|| m.values().find_map(|x| nested(x, key))),
        Value::Array(a) => a.iter().find_map(|x| nested(x, key)),
        _ => None,
    }
}
fn us(v: &Value) -> Option<u64> {
    if let Some(d) = v.as_str() {
        for (unit, scale) in [("us", 1.), ("ms", 1e3), ("s", 1e6)] {
            if let Some(n) = d.strip_suffix(unit) {
                let t = n.parse::<f64>().ok()? * scale;
                return (0.0..=4503599627370496.)
                    .contains(&t)
                    .then_some(t.round() as u64);
            }
        }
    }
    if v.is_object() {
        return v["seconds"]
            .as_u64()
            .or_else(|| v["seconds"].as_str()?.parse().ok())
            .unwrap_or(0)
            .checked_mul(1000000)?
            .checked_add(v["nanos"].as_u64().unwrap_or(0) / 1000);
    }
    None
}
pub fn gateway(data: &str) -> Result<String, String> {
    syssim_ir::check_input(data, true)?;
    let config = serde_yaml::from_str::<Value>(data).map_err(|e| e.to_string())?;
    let clusters = nested(&config, "clusters")
        .and_then(Value::as_array)
        .ok_or("Envoy clusters missing")?;
    let route = nested(&config, "route").unwrap_or(&Value::Null);
    let c = clusters
        .iter()
        .find(|c| c["name"] == route["cluster"])
        .or_else(|| clusters.first())
        .ok_or("no upstream")?;
    if !c["name"].is_string() {
        return Err("invalid Envoy cluster".into());
    }
    let o = &c["outlier_detection"];
    let enabled = o.is_object()
        && [
            "consecutive_5xx",
            "enforcing_consecutive_5xx",
            "enforcing_failure_percentage",
            "failure_percentage_threshold",
        ]
        .iter()
        .any(|k| o[k].as_u64().unwrap_or(0) > 0);
    let percent = o["failure_percentage_threshold"]
        .as_u64()
        .or(o["max_ejection_percent"].as_u64())
        .unwrap_or(50);
    let limit = nested(&c["circuit_breakers"], "max_requests")
        .and_then(Value::as_u64)
        .unwrap_or(1000000);
    for time in [&o["base_ejection_time"], &route["timeout"]] {
        if !time.is_null() && us(time).is_none() {
            return Err("invalid Envoy time".into());
        }
    }
    if percent > 100 || !(1..=1000000).contains(&limit) {
        return Err("invalid Envoy bound".into());
    }
    let duration = us(&o["base_ejection_time"]).unwrap_or(1000000);
    let timeout = us(&route["timeout"]).unwrap_or(1000000);
    Ok(format!("timeout: {timeout}us max_rps: {limit}rps max_requests: {limit} circuit_breaker: {enabled} cb_err_threshold: {percent}% cb_open_duration: {duration}us"))
}
pub fn mounted(data: &str) -> Option<String> {
    syssim_ir::check_input(data, true).ok()?;
    let d = serde_yaml::from_str::<Value>(data).ok()?;
    for s in d["services"].as_object()?.values() {
        for v in s["volumes"].as_array().into_iter().flatten() {
            let (src, dst) = if let Some(raw) = v.as_str() {
                let mut parts = raw.split(':');
                (parts.next()?, parts.next().unwrap_or(""))
            } else {
                (
                    v["source"].as_str().unwrap_or(""),
                    v["target"].as_str().unwrap_or(""),
                )
            };
            if dst.ends_with("/envoy.yaml") || dst.ends_with("/envoy.yml") {
                return Some(src.to_string());
            }
        }
    }
    None
}

#[test]
fn route_selects_upstream_and_parses_ejection() {
    let yaml = r#"
route:
  cluster: selected
  timeout: 1.05s
clusters:
- name: ignored
- name: selected
  circuit_breakers:
    thresholds:
    - max_requests: 765
  outlier_detection:
    consecutive_5xx: 3
    base_ejection_time: { seconds: "2", nanos: 250000000 }
    max_ejection_percent: 35
"#;
    let config = gateway(yaml).unwrap();
    assert_eq!(config,"timeout: 1050000us max_rps: 765rps max_requests: 765 circuit_breaker: true cb_err_threshold: 35% cb_open_duration: 2250000us");
    assert!(gateway(&yaml.replace("5xx: 3", "5xx: 0"))
        .unwrap()
        .contains("circuit_breaker: false"))
}
