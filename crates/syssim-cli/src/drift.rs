//! Compare only fields represented by the supported export formats.
use super::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use NodeKindIr::*;
type Fields = BTreeMap<&'static str, Value>;
fn normalize(i: &SysSimIr) -> ResultOf<BTreeMap<String, Fields>> {
    let mut map = BTreeMap::new();
    for n in &i.nodes {
        let mut f = Fields::new();
        let key = n.name.to_lowercase().replace('_', "-");
        let kind = match n.kind {
            Service {
                replicas,
                base_mem_bytes,
                ..
            } => {
                f.insert("REPLICA_DRIFT", json!(replicas));
                f.insert("MEMORY_DRIFT", json!(base_mem_bytes));
                "service"
            }
            Gateway {
                max_rps,
                circuit_breaker,
                cb_err_threshold_bps,
                cb_open_duration_us,
                ..
            } => {
                f.insert("CIRCUIT_BREAKER_DRIFT",if circuit_breaker{json!({"enabled":true,"threshold_bps":cb_err_threshold_bps,"duration_us":cb_open_duration_us,"limit":n.max_requests.unwrap_or(max_rps)})}else{json!({"enabled":false})});
                "gateway"
            }
            Redis {
                maxmemory_bytes, ..
            } => {
                f.insert("MEMORY_DRIFT", json!(maxmemory_bytes));
                "redis"
            }
            PostgresCluster {
                primary_count,
                replica_count,
                pool_max,
                ..
            } => {
                f.insert("REPLICA_DRIFT", json!([primary_count, replica_count]));
                f.insert("DB_POOL_DRIFT", json!(pool_max));
                "postgres"
            }
            Queue { .. } => "queue",
            Cdn { .. } => "cdn",
            ExternalApi { .. } => "external_api",
            ObjectStore { .. } => "object_store",
        };
        f.insert("kind", json!(kind));
        if map.insert(key, f).is_some() {
            return Err("ambiguous normalized name".into());
        }
    }
    Ok(map)
}
pub fn compare(
    i: &SysSimIr,
    k: bool,
    path: String,
    envoy: Option<String>,
    out: &mut Vec<Value>,
) -> ResultOf<()> {
    let source = if k { "k8s" } else { "compose" };
    let src = manifest(path, k, envoy)?;
    let ir = syssim_lang::compile(("observed", &src), None, None)?;
    let expected = normalize(i)?;
    let mut seen = normalize(&ir)?;
    let databases = expected
        .values()
        .filter(|f| f["kind"] == "postgres")
        .count();
    for (name, want) in expected {
        let alias = if databases > 1 {
            format!("{name}-postgres-primary")
        } else {
            "postgres-primary".into()
        };
        let actual = seen.remove(&name).or_else(|| {
            if want["kind"] == "postgres"
                && seen.get(&alias).is_some_and(|x| x["kind"] == "postgres")
            {
                seen.remove(&alias)
            } else {
                None
            }
        });
        let mut record = |kind: &str, a: Value, b: Value| {
            out.push(json!({"source":source,"node":name,"kind":kind,"declared":a,"observed":b}))
        };
        match actual {
            None => record("REMOVED", json!(want), Value::Null),
            Some(got) if got["kind"] != want["kind"] => {
                record("REMOVED", json!(want), Value::Null);
                record("ADDED", Value::Null, json!(got));
            }
            Some(got) => {
                for (key, x) in want {
                    if got.get(key) != Some(&x) {
                        record(key, x, got.get(key).cloned().unwrap_or_default())
                    }
                }
            }
        }
    }
    for (name, f) in seen {
        out.push(json!({"source":source,"node":name,"kind":"ADDED","declared":null,"observed":f}))
    }
    Ok(())
}
pub fn markdown(rows: &[Value]) -> String {
    let mut md=format!("# Infrastructure drift\n\n{} differences\n\nSource | Node | Change | Declared | Observed\n---|---|---|---|---\n",rows.len());
    for row in rows {
        md += &format!(
            "{} | {} | {} | `{}` | `{}`\n",
            row["source"].as_str().unwrap_or_default(),
            row["node"].as_str().unwrap_or_default(),
            row["kind"].as_str().unwrap_or_default(),
            row["declared"],
            row["observed"]
        );
    }
    md
}
