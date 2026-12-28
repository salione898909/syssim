use super::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
pub fn import(src: &str) -> ResultOf<String> {
    let v: Value = serde_json::from_str(src)?;
    if v["version"] != 4 {
        return Err("expected Terraform state v4".into());
    }
    let mut nodes = vec![];
    for r in v["resources"].as_array().ok_or("missing resources")? {
        let kind = match r["type"].as_str().unwrap_or_default() {
            "aws_lb" | "google_compute_forwarding_rule" | "google_compute_backend_service" => {
                "gateway"
            }
            "aws_ecs_service"
            | "aws_ecs_task_definition"
            | "google_cloud_run_service"
            | "google_cloud_run_v2_service" => "service",
            "aws_elasticache_replication_group" | "google_redis_instance" => "redis",
            "aws_rds_cluster" | "google_sql_database_instance" => "postgres",
            "aws_sqs_queue" | "google_pubsub_topic" => "queue",
            "aws_s3_bucket" | "google_storage_bucket" => "object_store",
            "aws_cloudfront_distribution" | "google_compute_backend_bucket" => "cdn",
            _ => continue,
        };
        for inst in r["instances"].as_array().ok_or("missing instances")? {
            let attrs = &inst["attributes"];
            let name: String = r["name"]
                .as_str()
                .unwrap_or("resource")
                .chars()
                .filter(|x| x.is_ascii_alphanumeric() || *x == '_')
                .take(24)
                .collect();
            let settings = if kind == "redis"
                && ["labels", "tags"]
                    .iter()
                    .any(|k| attrs[*k]["syssim_outage_mode"] == "fail_closed")
            {
                "outage_mode: fail_closed".into()
            } else if kind == "service" {
                format!(
                    "replicas: {}",
                    attrs["desired_count"].as_u64().unwrap_or(1).clamp(1, 128)
                )
            } else {
                String::new()
            };
            nodes.push((format!("tf{}_{name}", nodes.len()), kind, settings));
        }
    }
    if nodes.is_empty() {
        return Err("no supported resources".into());
    }
    nodes.sort_by_key(|x| {
        [
            "cdn",
            "gateway",
            "service",
            "redis",
            "postgres",
            "object_store",
            "queue",
        ]
        .iter()
        .position(|k| *k == x.1)
    });
    let mut src = String::from("cluster imported {\n host cloud { ram: 256GB cpu_cores: 32 }\n");
    for (name, k, s) in &nodes {
        src += &format!(" node {name} {k} on cloud {{ {s} }}\n")
    }
    for (j, w) in nodes.windows(2).enumerate() {
        src += &format!(" link l{j} {} -> {} {{ latency: 1ms }}\n", w[0].0, w[1].0)
    }
    src += &format!(
        " route /api: {}\n}}\n",
        nodes
            .iter()
            .map(|x| x.0.clone())
            .collect::<Vec<_>>()
            .join(" -> ")
    );
    syssim_lang::compile(("import", &src), None, None)?;
    Ok(src)
}
fn discover(p: &Path, v: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for item in fs::read_dir(p)? {
        let x = item?;
        let t = x.file_type()?;
        if t.is_dir() {
            discover(&x.path(), v)?
        } else if t.is_file() && x.path().extension().is_some_and(|e| e == "op") {
            v.push(x.path())
        }
    }
    Ok(())
}
pub fn test(dir: PathBuf, policy: Option<String>, json: Option<String>) -> ResultOf<bool> {
    let mut paths = vec![];
    discover(&dir, &mut paths)?;
    paths.sort();
    if paths.is_empty() {
        return Err("no .op scenarios".into());
    }
    let policy = policy.map(|x| policy::Policy::read(Some(x))).transpose()?;
    let mut projects = vec![];
    for op in paths {
        let dir = op.parent().unwrap();
        let find = |name: &str, ext: &str| -> Option<String> {
            let mut files = fs::read_dir(dir)
                .ok()?
                .flatten()
                .map(|x| x.path())
                .filter(|x| x.extension().is_some_and(|k| k == ext))
                .collect::<Vec<_>>();
            files.sort();
            [op.with_extension(ext), dir.join(name)]
                .into_iter()
                .chain(files)
                .find(|x| x.is_file())
                .map(|x| x.display().to_string())
        };
        projects.push(load(
            find("cluster.infra", "infra").ok_or("missing infrastructure")?,
            find("api.prof", "prof"),
            Some(op.display().to_string()),
        )?)
    }
    let cases = projects
        .iter()
        .flat_map(|i| i.scenarios.iter().map(move |s| (i, s)))
        .collect::<Vec<_>>();
    let rows=cases.par_iter().map(|&(i,s)|{
let r=syssim_core::run(i,s,s.seed)?;
let ok=policy.as_ref().is_none_or(|p|p.nodes(i).is_empty()&&p.check(&s.name,r.cost.monthly_usd,Some(&r),None).is_empty());
Ok(json!({"scenario":s.name,"p99_us":r.p99_us,"error_bps":r.error_rate_bps,"monthly_usd":r.cost.monthly_usd,"policy":ok,"pass":r.pass&&ok}))
}).collect::<Result<Vec<_>,String>>()?;
    println!("scenario | p99 us | err bps | cost USD | policy | status");
    for r in &rows {
        println!(
            "{} | {} | {} | {} | {} | {}",
            r["scenario"],
            r["p99_us"],
            r["error_bps"],
            r["monthly_usd"],
            r["policy"],
            if r["pass"] == true { "PASS" } else { "FAIL" }
        )
    }
    if let Some(p) = json {
        fs::write(p, serde_json::to_vec_pretty(&rows)?)?
    }
    Ok(rows.iter().all(|r| r["pass"] == true))
}
