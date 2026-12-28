//! Project a Terraform show document onto a single request path.
//! Provider values are never copied into diagnostics or emitted as DSL.
use serde_json::Value;
use std::collections::BTreeMap;
use syssim_ir::{NodeKindIr, SysSimIr};
type State = BTreeMap<String, (String, Value)>;
pub struct Plan {
    pub base_ir: SysSimIr,
    pub candidate_ir: SysSimIr,
    pub changed: Vec<String>,
    pub ignored: Vec<String>,
}
fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v[key]
        .as_str()
        .filter(|s| !s.is_empty() && s.len() < 2048 && !s.chars().any(char::is_control))
        .ok_or_else(|| format!("invalid Terraform {key}"))
}
fn collect(v: &Value, s: &mut State) -> Result<(), String> {
    for r in v["resources"].as_array().into_iter().flatten() {
        if r["mode"] != "data" {
            s.insert(
                field(r, "address")?.into(),
                (field(r, "type")?.into(), r["values"].clone()),
            );
        }
    }
    for c in v["child_modules"].as_array().into_iter().flatten() {
        collect(c, s)?
    }
    Ok(())
}
fn number(v: &Value, keys: &[&str]) -> Option<u64> {
    keys.iter().find_map(|k| {
        let n = v.pointer(k)?;
        n.as_u64().or_else(|| n.as_str()?.parse().ok())
    })
}
fn project(s: &State, src: Option<&str>, ignored: &mut Vec<String>) -> Result<SysSimIr, String> {
    let (mut replicas, mut pool, mut cache, mut queue, mut nat, mut cdn, mut lb, mut db) =
        (0u64, None, false, false, false, false, false, false);
    let mut gpu = vec![];
    for (addr, (ty, v)) in s {
        let size = number(
            v,
            &[
                "/desired_capacity",
                "/desired_count",
                "/scaling_config/0/desired_size",
                "/spec/0/replicas",
                "/spec/replicas",
                "/target_size",
                "/instances",
                "/min_size",
            ],
        )
        .unwrap_or(1)
        .clamp(1, 10000);
        match ty.as_str() {
            "aws_autoscaling_group"
            | "aws_ecs_service"
            | "aws_eks_node_group"
            | "kubernetes_deployment"
            | "kubernetes_deployment_v1"
            | "google_compute_instance_group_manager"
            | "azurerm_linux_virtual_machine_scale_set"
            | "aws_instance" => {
                replicas += size;
                let instance = v["instance_type"]
                    .as_str()
                    .or_else(|| v["instance_types"][0].as_str())
                    .unwrap_or("")
                    .to_lowercase();
                let model = if instance.contains("p5") || instance.contains("h100") {
                    "nvidia_h100_sxm"
                } else if instance.contains("p4") || instance.contains("a100") {
                    "nvidia_a100_80gb"
                } else if instance.contains("g5") || instance.contains("g6") {
                    "nvidia_l40s"
                } else {
                    continue;
                };
                gpu.push((
                    model,
                    (size
                        * number(v, &["/gpu_count"])
                            .unwrap_or(
                                if instance.contains("48xlarge") || instance.contains("p4d.24") {
                                    8
                                } else {
                                    1
                                },
                            )
                            .clamp(1, 512))
                    .min(512),
                ));
            }
            "aws_db_instance"
            | "aws_rds_cluster"
            | "google_sql_database_instance"
            | "pgbouncer"
            | "pgbouncer_pool"
            | "postgresql_pool" => {
                db = true;
                let n = number(
                    v,
                    &[
                        "/pool_max",
                        "/default_pool_size",
                        "/pool_size",
                        "/max_connections",
                        "/tags/pool_max",
                        "/tags/PoolMax",
                        "/settings/0/database_flags/0/value",
                    ],
                )
                .unwrap_or(16)
                .clamp(1, 65536);
                pool = Some(n.min(pool.unwrap_or(n)))
            }
            "aws_elasticache_cluster" => cache = true,
            "aws_sqs_queue" | "aws_msk_cluster" => queue = true,
            "aws_nat_gateway" => nat = true,
            "aws_lb" => lb = true,
            "aws_cloudfront_distribution" => cdn = true,
            _ => ignored.push(addr.clone()),
        }
    }
    let tier = if nat {
        "nat_gateway"
    } else if cdn {
        "cdn_egress"
    } else {
        "same_az"
    };
    if let Some(text) = src.filter(|t| t.trim_start().starts_with("cluster")) {
        let i = syssim_lang::blueprint(text)?;
        let mut model = text.to_string();
        let mut patch = |n: &str, k: &str, v: &str| -> Result<(), String> {
            model =
                syssim_lang::patch_node(&model, n, k, v).ok_or("cannot map plan to workload")?;
            Ok(())
        };
        if let Some(n) = i
            .nodes
            .iter()
            .find(|n| {
                matches!(n.kind, NodeKindIr::Service { .. })
                    && n.policy.gpu.is_none()
                    && n.policy.agent.is_none()
                    && n.policy.hpa.is_none()
            })
            .filter(|_| replicas > 0)
        {
            patch(&n.name, "replicas", &replicas.to_string())?
        }
        if let (Some(n), Some(count)) = (
            i.nodes
                .iter()
                .find(|n| matches!(n.kind, NodeKindIr::PostgresCluster { .. })),
            pool,
        ) {
            patch(&n.name, "pool_max", &count.to_string())?
        }
        if let Some(l) = i.links.first().filter(|_| nat || cdn) {
            patch(&l.name, "link_billing", tier)?
        }
        return syssim_lang::blueprint(&model);
    }
    let mut model=format!("cluster plan {{ host h {{ cpu_cores: 16 ram: 128GB }} node edge gateway on h {{ circuit_breaker: true max_requests: {} timeout: 250ms }} node api service on h {{ replicas: {} workers_per_replica: 128 timeout: 100ms }} link ingress edge -> api {{ link_billing: {tier} }} ",if lb{8192}else{1024},replicas.max(1));
    let mut route = String::from("edge -> api ");
    if cache {
        model.push_str("node cache redis on h { hit_rate: 65% } link rc api -> cache {} ");
        route.push_str("api -> cache ")
    }
    if queue {
        model.push_str(
            "node jobs queue on h { partitions: 4 max_depth: 1024 } link publish api -> jobs {} ",
        );
        route.push_str("async api -> jobs ")
    }
    if db {
        model.push_str(&format!("node db postgres on h {{ pool_max: {} max_iops: 100 }} link data api -> db {{ latency: 100us }} ",pool.unwrap()));
        if cache {
            route.push_str("on_miss ")
        }
        route.push_str("api -> db ")
    }
    for (j, (g, k)) in gpu.iter().enumerate() {
        model.push_str(&format!("node gpu{j} : GpuInferenceCluster {{ gpu: {g} gpu_count: {k} model_weights: 16GB }} link infer{j} api -> gpu{j} {{}} "));
        route.push_str(&format!("api -> gpu{j} "))
    }
    model.push_str(&format!("route /request {{ {route} }} }}\n"));
    if !src.is_some_and(|t| t.trim_start().starts_with("profile")) {
        model.push_str("profile default { endpoint /request { cpu_cost: 300us db_reads: 1 redis_ops: 1 payload_out: 32KB } }\n")
    }
    model.push_str(
        src.unwrap_or(
            "scenario default { seed: 42 duration: 4s workload /request constant 400rps }",
        ),
    );
    syssim_lang::blueprint(&model)
}
pub fn parse(text: &str, src: Option<&str>) -> Result<Plan, String> {
    let doc: Value = serde_json::from_str(text).map_err(|_| "invalid Terraform JSON")?;
    if !field(&doc, "format_version")?.starts_with("1.") {
        return Err("expected Terraform format_version 1.x".into());
    }
    let (mut a, mut b) = (State::new(), State::new());
    collect(&doc["prior_state"]["values"]["root_module"], &mut a)?;
    if doc["planned_values"].is_null() {
        b = a.clone()
    } else {
        collect(&doc["planned_values"]["root_module"], &mut b)?
    }
    if !doc["resource_changes"].is_null() && !doc["resource_changes"].is_array() {
        return Err("expected resource_changes array".into());
    }
    for r in doc["resource_changes"].as_array().into_iter().flatten() {
        if r["mode"] == "data" {
            continue;
        }
        let addr = field(r, "address")?;
        let ty = field(r, "type")?;
        for (key, state) in [("before", &mut a), ("after", &mut b)] {
            let value = r["change"].get(key).ok_or("missing change state")?;
            if value.is_null() {
                state.remove(addr);
            } else if value.is_object() {
                state.insert(addr.into(), (ty.into(), value.clone()));
            } else {
                return Err("expected object or null".into());
            }
        }
    }
    if a.len() + b.len() == 0 || a.len() + b.len() > 4096 {
        return Err("empty or oversized Terraform plan".into());
    }
    let mut changed = a
        .keys()
        .chain(b.keys())
        .filter(|k| a.get(*k) != b.get(*k))
        .cloned()
        .collect::<Vec<_>>();
    changed.sort();
    changed.dedup();
    let mut ignored = vec![];
    let base_ir = project(&a, src, &mut ignored)?;
    let candidate_ir = project(&b, src, &mut ignored)?;
    ignored.sort();
    ignored.dedup();
    if a.keys().chain(b.keys()).all(|k| ignored.contains(k)) {
        return Err("no supported resources".into());
    }
    Ok(Plan {
        base_ir,
        candidate_ir,
        changed,
        ignored,
    })
}
