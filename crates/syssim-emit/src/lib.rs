pub mod evidence;
pub mod slo;
pub mod terraform;
use serde_json::{json, Value};
use syssim_ir::{NodeKindIr::*, *};
fn dns(s: &str) -> String {
    s.to_ascii_lowercase().replace('_', "-")
}
fn yaml(v: &Value) -> Result<String, String> {
    serde_yaml::to_string(v).map_err(|e| e.to_string())
}
fn duration(us: u64) -> String {
    format!("{}.{:06}s", us / 1000000, us % 1000000)
}
fn envoy(ir: &SysSimIr, n: &NodeIr) -> Result<String, String> {
    let Gateway {
        max_rps,
        timeout_us,
        circuit_breaker,
        cb_err_threshold_bps,
        cb_open_duration_us,
    } = n.kind
    else {
        return Err("expected gateway".into());
    };
    let mut clusters = vec![];
    let mut routes = vec![];
    for l in ir.links.iter().filter(|l| l.from == n.id) {
        let dest = &ir.nodes[l.to as usize];
        let upstream = dns(&dest.name);
        let port = match dest.kind {
            Service { .. } => 80,
            Gateway { .. } => 8080,
            _ => return Err("Envoy needs HTTP upstreams".into()),
        };
        let port = dest.engine.spec.as_ref().map_or(port, |e| e.default_port);
        let mut cluster = json!({
        "name":upstream,"type":"STRICT_DNS","connect_timeout":"1s","lb_policy":"ROUND_ROBIN",
        "load_assignment":{"cluster_name":upstream,"endpoints":[{"lb_endpoints":[{"endpoint":{"address":{"socket_address":{"address":upstream,"port_value":port}}}}]}]},
        "circuit_breakers":{"thresholds":[{"priority":"DEFAULT","max_requests":n.max_requests.unwrap_or(max_rps)}]}
        });
        if circuit_breaker {
            if cb_err_threshold_bps % 100 != 0 {
                return Err("Envoy failure_percentage_threshold requires whole percent".into());
            }
            cluster["outlier_detection"] = json!({"failure_percentage_threshold":cb_err_threshold_bps/100,"failure_percentage_minimum_hosts":1,"failure_percentage_request_volume":16,"enforcing_failure_percentage":100,"enforcing_consecutive_5xx":0,"enforcing_success_rate":0,"base_ejection_time":duration(cb_open_duration_us),"max_ejection_time":duration(cb_open_duration_us),"interval":"1s","max_ejection_percent":100});
        }
        for e in &ir.endpoints {
            if e.steps.iter().any(|x| x.link == Some(l.id)) {
                routes.push(json!({"match":{"path":e.path},"route":{"cluster":upstream,"timeout":duration(timeout_us)}}))
            }
        }
        clusters.push(cluster)
    }
    if clusters.is_empty() {
        return Err("gateway requires an HTTP upstream".into());
    }
    if routes.is_empty() {
        routes.push(json!({"match":{"prefix":"/"},"route":{"cluster":clusters[0]["name"],"timeout":duration(timeout_us)}}))
    }
    let manager = json!({
    "@type":"type.googleapis.com/envoy.extensions.filters.network.http_connection_manager.v3.HttpConnectionManager","stat_prefix":"ingress","internal_address_config":{},
    "route_config":{"name":"routes","virtual_hosts":[{"name":"app","domains":["*"],"routes":routes}]},
    "http_filters":[{"name":"envoy.filters.http.router","typed_config":{"@type":"type.googleapis.com/envoy.extensions.filters.http.router.v3.Router"}}]
    });
    yaml(
        &json!({"static_resources":{"listeners":[{"name":"ingress","address":{"socket_address":{"address":"0.0.0.0","port_value":8080}},"filter_chains":[{"filters":[{"name":"envoy.filters.network.http_connection_manager","typed_config":manager}]}]}],"clusters":clusters}}),
    )
}
pub fn configs(ir: &SysSimIr) -> Result<Vec<(String, String)>, String> {
    ir.nodes
        .iter()
        .filter(|n| matches!(n.kind, Gateway { .. }))
        .enumerate()
        .map(|(i, n)| {
            Ok((
                if i == 0 {
                    "envoy.yaml".into()
                } else {
                    format!("envoy-{}.yaml", dns(&n.name))
                },
                envoy(ir, n)?,
            ))
        })
        .collect()
}
pub fn render(ir: &SysSimIr, target: &str) -> Result<(&'static str, String), String> {
    if !matches!(target, "docker" | "k8s") {
        return Err("target must be docker or k8s".into());
    }
    let mut services = json!({});
    let mut docs = vec![];
    let mut gateways = configs(ir)?.into_iter();
    let multi = ir
        .nodes
        .iter()
        .filter(|n| matches!(n.kind, PostgresCluster { .. }))
        .count()
        > 1;
    for n in &ir.nodes {
        let base = dns(&n.name);
        if base.is_empty()
            || base.len() > 43
            || !base.as_bytes()[0].is_ascii_alphabetic()
            || base.ends_with('-')
            || !base
                .bytes()
                .all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || x == b'-')
        {
            return Err(format!("invalid deployment name {base}"));
        }
        let db = if multi {
            format!("{base}-postgres")
        } else {
            "postgres".into()
        };
        let roles = if matches!(
            n.kind,
            PostgresCluster {
                replica_count: 1..,
                ..
            }
        ) {
            2
        } else {
            1
        };
        for role in 0..roles {
            let mut name = base.clone();
            let mut env = json!({});
            let mut args = Vec::<String>::new();
            let mut config = None;
            let mut script = None;
            let state = matches!(n.kind, Redis { .. } | Queue { .. } | PostgresCluster { .. });
            let (image, port, count, mem): (String, u16, u32, u64) = match n.kind {
                Gateway { .. } => {
                    config = gateways.next();
                    ("envoyproxy/envoy:v1.31-latest".into(), 8080, 1, 134217728)
                }
                Service {
                    max_in_flight,
                    min_replicas,
                    replicas,
                    base_mem_bytes,
                    timeout_us,
                    max_retries,
                    ..
                } => {
                    env = json!({"UPSTREAM_TIMEOUT_MS":timeout_us.div_ceil(1000).to_string(),"MAX_RETRIES":max_retries.to_string()});
                    if max_in_flight > 0 {
                        env["MAX_IN_FLIGHT"] = json!(max_in_flight.to_string());
                    }
                    if let Some(x) = min_replicas {
                        env["SYSSIM_MIN_REPLICAS"] = json!(x.to_string())
                    }
                    (
                        n.image
                            .clone()
                            .unwrap_or_else(|| format!("ghcr.io/syssim-app/{name}:latest")),
                        80,
                        replicas,
                        base_mem_bytes,
                    )
                }
                Redis {
                    maxmemory_bytes,
                    eviction_lru,
                    offline_latency_us,
                    ..
                } => {
                    if offline_latency_us > 0 {
                        env = json!({"REDIS_CLIENT_TIMEOUT_MS":offline_latency_us.div_ceil(1000).to_string()});
                    }
                    if n.policy.outage_mode == syssim_ir::OutageMode::FailClosed {
                        env["REDIS_OUTAGE_MODE"] = json!("fail_closed");
                    }
                    args = vec![
                        "redis-server".into(),
                        "--maxmemory".into(),
                        maxmemory_bytes.to_string(),
                        "--maxmemory-policy".into(),
                        if eviction_lru {
                            "allkeys-lru"
                        } else {
                            "noeviction"
                        }
                        .into(),
                    ];
                    ("redis:7-alpine".into(), 6379, 1, maxmemory_bytes)
                }
                PostgresCluster {
                    pool_max,
                    pool_discipline,
                    pool_acquire_timeout_us,
                    primary_count,
                    replica_count,
                    ..
                } => {
                    name = format!("{db}-{}", if role == 0 { "primary" } else { "replica" });
                    env = json!({"POOL_MAX":pool_max.to_string(),"WAL_SENDERS":(replica_count*2+2).max(10).to_string()});
                    env["POOL_DISCIPLINE"] = json!(pool_discipline);
                    if pool_acquire_timeout_us > 0 {
                        env["POOL_ACQUIRE_TIMEOUT_MS"] =
                            json!(pool_acquire_timeout_us.div_ceil(1000).to_string())
                    }
                    if role == 1 {
                        env["PRIMARY_HOST"] = json!(format!("{db}-primary"))
                    }
                    script = Some(if role == 0 {
                        include_str!("primary.sh")
                    } else {
                        include_str!("replica.sh")
                    });
                    (
                        "postgres:16-bookworm".into(),
                        5432,
                        if role == 0 {
                            primary_count
                        } else {
                            replica_count
                        },
                        536870912,
                    )
                }
                Cdn { .. } | ExternalApi { .. } => ("nginx:alpine".into(), 80, 1, 134217728),
                ObjectStore { .. } => ("minio/minio".into(), 9000, 1, 536870912),
                Queue { .. } => ("rabbitmq:4-alpine".into(), 5672, 1, 536870912),
            };
            let (image, port) = if let Some(engine) = &n.engine.spec {
                if engine.id != "envoy" {
                    config = None
                }
                if !matches!(engine.id.as_str(), "redis" | "custom_redis" | "postgres") {
                    script = None;
                    args.clear();
                }
                (
                    n.image
                        .clone()
                        .unwrap_or_else(|| engine.default_image.clone()),
                    engine.default_port,
                )
            } else {
                (image, port)
            };
            if services.get(&name).is_some() {
                return Err(format!("duplicate deployment name {name}"));
            }
            let mut svc = json!({"image":image,"environment":env,"deploy":{"replicas":count,"resources":{"limits":{"memory":format!("{mem}B")}}}});
            let labels = json!({"app":name});
            let mut service = json!({"apiVersion":"v1","kind":"Service","metadata":{"name":name},"spec":{"selector":labels,"ports":[{"port":port,"targetPort":port}]}});
            if state {
                service["spec"]["clusterIP"] = json!("None")
            }
            let mut container = json!({"name":name,"image":image,"ports":[{"containerPort":port}],"resources":{"limits":{"memory":mem.to_string()}}});
            if !args.is_empty() {
                svc["command"] = json!(args);
                container["args"] = json!(args)
            }
            if let Some(sh) = script {
                svc["environment"]["POSTGRES_PASSWORD"] =
                    json!("${POSTGRES_PASSWORD:-local-test-only}");
                svc["entrypoint"] = json!(["/bin/sh", "-ec", sh.replace('$', "$$")]);
                container["command"] = json!(["/bin/sh", "-ec", sh]);
                container["env"] = json!([{"name":"POSTGRES_PASSWORD","valueFrom":{"secretKeyRef":{"name":db,"key":"password"}}}]);
                if role == 1 {
                    svc["depends_on"] = json!([format!("{db}-primary")])
                }
            }
            let mut pod = json!({});
            if let Some((file, text)) = config {
                env = json!({"envoy.yaml":text});
                svc["volumes"] = json!([format!("./{file}:/etc/envoy/envoy.yaml:ro")]);
                svc["ports"] = json!(["127.0.0.1::8080"]);
                container["volumeMounts"] =
                    json!([{"name":"config","mountPath":"/etc/envoy","readOnly":true}]);
                pod["volumes"] = json!([{"name":"config","configMap":{"name":name}}])
            } else {
                container["envFrom"] = json!([{"configMapRef":{"name":name}}])
            }
            if let Service {
                autoscale: Some(_), ..
            } = n.kind
            {
                container["resources"]["requests"] = json!({"cpu":"250m"});
            }
            pod["containers"] = json!([container]);
            services[&name] = svc;
            docs.push(
                json!({"apiVersion":"v1","kind":"ConfigMap","metadata":{"name":name},"data":env}),
            );
            docs.push(service);
            let mut obj = json!({"apiVersion":"apps/v1","kind":if state{"StatefulSet"}else{"Deployment"},"metadata":{"name":name},"spec":{"replicas":count,"selector":{"matchLabels":labels},"template":{"metadata":{"labels":labels},"spec":pod}}});
            if state {
                obj["spec"]["serviceName"] = json!(name)
            }
            docs.push(obj);
            if let Service {
                autoscale: Some(ref a),
                ..
            } = n.kind
            {
                docs.push(json!({"apiVersion":"autoscaling/v2","kind":"HorizontalPodAutoscaler","metadata":{"name":name},"spec":{"scaleTargetRef":{"apiVersion":"apps/v1","kind":"Deployment","name":name},"minReplicas":a.min,"maxReplicas":a.max,"metrics":[{"type":"Resource","resource":{"name":"cpu","target":{"type":"Utilization","averageUtilization":(a.target_load_bps+50)/100}}}]}}));
            }
        }
    }
    for e in &ir.endpoints {
        for (idx, st) in e.steps.iter().enumerate() {
            if let syssim_ir::Call::Canary(bps) = st.call {
                let name = dns(&ir.nodes[st.node as usize].name);
                docs.push(json!({"apiVersion":"networking.k8s.io/v1","kind":"Ingress","metadata":{"name":format!("{name}-{}-{idx}",e.id),"annotations":{"nginx.ingress.kubernetes.io/canary":"true","nginx.ingress.kubernetes.io/canary-weight":(bps/100).to_string()}},"spec":{"rules":[{"http":{"paths":[{"path":e.path,"pathType":"Prefix","backend":{"service":{"name":name,"port":{"number":80}}}}]}}]}}));
            }
        }
    }
    if target == "docker" {
        Ok(("docker-compose.yml", yaml(&json!({"services":services}))?))
    } else {
        Ok((
            "kubernetes.yaml",
            docs.iter()
                .map(yaml)
                .collect::<Result<Vec<_>, _>>()?
                .join("---\n"),
        ))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifests() {
        let i = syssim_lang::compile(
            (
                "example",
                include_str!("../../../examples/flash_sale/flash_sale.infra"),
            ),
            None,
            None,
        )
        .unwrap();
        let d: Value = serde_yaml::from_str(&render(&i, "docker").unwrap().1).unwrap();
        let s = &d["services"];
        assert_eq!(s["orders"]["deploy"]["replicas"], 4);
        assert_eq!(s["orders"]["environment"]["UPSTREAM_TIMEOUT_MS"], "40");
        assert_eq!(s["edge"]["image"], "envoyproxy/envoy:v1.31-latest");
        assert_eq!(s["postgres-primary"]["environment"]["POOL_MAX"], "80");
        assert_eq!(
            s["postgres-replica"]["environment"]["PRIMARY_HOST"],
            "postgres-primary"
        );
        let k = render(&i, "k8s").unwrap().1;
        let docs: Vec<Value> = k
            .split("---\n")
            .map(|s| serde_yaml::from_str(s).unwrap())
            .collect();
        let get = |kind: &str, name: &str| {
            docs.iter()
                .find(|v| v["kind"] == kind && v["metadata"]["name"] == name)
                .unwrap()
        };
        assert_eq!(
            get("StatefulSet", "postgres-primary")["spec"]["replicas"],
            1
        );
        assert_eq!(
            get("StatefulSet", "postgres-replica")["spec"]["replicas"],
            2
        );
        let cfg: Value = serde_yaml::from_str(
            get("ConfigMap", "edge")["data"]["envoy.yaml"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
        let c = &cfg["static_resources"]["clusters"][0];
        assert_eq!(c["outlier_detection"]["failure_percentage_threshold"], 40);
        assert_eq!(c["circuit_breakers"]["thresholds"][0]["max_requests"], 2048);
        assert_eq!(
            cfg["static_resources"]["listeners"][0]["filter_chains"][0]["filters"][0]
                ["typed_config"]["route_config"]["virtual_hosts"][0]["routes"][0]["route"]
                ["timeout"],
            "0.250000s"
        );
    }
}
