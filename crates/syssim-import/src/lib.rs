pub mod envoy;
pub mod plan;
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Default, Debug)]
struct Unit {
    cpu: u32,
    name: String,
    image: String,
    replicas: u64,
    mem: u64,
    cmd: String,
    refs: String,
    role: String,
}
fn val(x: &Value) -> String {
    x.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| x.to_string())
}
fn flat(x: &Value) -> String {
    match x {
        Value::Array(a) => a.iter().map(flat).collect::<Vec<_>>().join(" "),
        Value::Object(m) => m
            .iter()
            .map(|(k, v)| format!("{k}={}", flat(v)))
            .collect::<Vec<_>>()
            .join(" "),
        _ => val(x),
    }
}
fn arg<'a>(cmd: &'a str, key: &str) -> Option<&'a str> {
    cmd.split_once(key)?
        .1
        .trim_start_matches([' ', '=', '\'', '"'])
        .split([' ', '\n', '\'', '"'])
        .next()
}
fn size(raw: &str, default: u64) -> u64 {
    let s = raw.to_ascii_lowercase();
    let idx = s
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(s.len());
    let scale = match s[idx..].trim_end_matches('b').trim_end_matches('i') {
        "k" => 1024,
        "m" => 1 << 20,
        "g" => 1 << 30,
        "t" => 1u64 << 40,
        "" => 1,
        _ => return default,
    };
    s[..idx]
        .parse::<f64>()
        .map_or(default, |x| (x * scale as f64) as u64)
}
fn cores(v: &Value) -> u32 {
    let s = val(v);
    let x = if let Some(m) = s.strip_suffix('m') {
        m.parse::<f64>().unwrap_or_default() / 1000.
    } else {
        s.parse().unwrap_or_default()
    };
    x.ceil().clamp(0., 65535.) as u32
}
fn role(image: &str, ports: &Value) -> String {
    let i = image
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    for (k, kind) in [
        ("envoy", "gateway"),
        ("nginx", "gateway"),
        ("traefik", "gateway"),
        ("valkey", "redis"),
        ("mysql", "postgres"),
        ("redis", "redis"),
        ("postgres", "postgres"),
        ("rabbitmq", "queue"),
        ("kafka", "queue"),
    ] {
        if i.contains(k) {
            return kind.into();
        }
    }
    for x in ports.as_array().into_iter().flatten() {
        let s = val(x
            .get("target")
            .or_else(|| x.get("containerPort"))
            .unwrap_or(x));
        match s
            .split('/')
            .next()
            .unwrap_or_default()
            .rsplit(':')
            .next()
            .unwrap_or_default()
        {
            "6379" => return "redis".into(),
            "5432" | "3306" => return "postgres".into(),
            "5672" | "9092" => return "queue".into(),
            _ => (),
        }
    }
    "service".into()
}
fn limits(count: &Value, mem: &Value) -> Result<(), String> {
    if !count.is_null() && !count.as_u64().is_some_and(|v| (1..=65535).contains(&v)) {
        return Err("invalid replica count".into());
    }
    if !mem.is_null() && !(1..=1 << 50).contains(&size(&val(mem), 0)) {
        return Err("invalid memory limit".into());
    }
    Ok(())
}
fn dependencies(services: &serde_json::Map<String, Value>) -> Result<(), String> {
    if services.len() > 1024 {
        return Err("too many services".into());
    }
    let mut pending = BTreeMap::new();
    let mut edges = 0;
    for (name, v) in services {
        if !v.is_object()
            || name.len() > 256
            || (!v["image"].is_null() && !v["image"].is_string())
            || (!v["deploy"].is_null() && !v["deploy"].is_object())
        {
            return Err("invalid service".into());
        }
        let deps: Vec<&str> = match &v["depends_on"] {
            Value::Null => vec![],
            Value::Object(m) => m.keys().map(String::as_str).collect(),
            Value::Array(a) => a
                .iter()
                .map(|d| d.as_str().ok_or("invalid dependency"))
                .collect::<Result<_, _>>()?,
            _ => return Err("invalid depends_on".into()),
        };
        edges += deps.len();
        if edges > 4096 {
            return Err("too many links".into());
        }
        pending.insert(name.as_str(), deps);
    }
    while !pending.is_empty() {
        let before = pending.len();
        let ready: BTreeSet<_> = pending
            .iter()
            .filter(|(_, d)| d.is_empty())
            .map(|(n, _)| *n)
            .collect();
        pending.retain(|n, deps| {
            deps.retain(|x| !ready.contains(x));
            !ready.contains(n)
        });
        if pending.len() == before {
            return Err("cyclic or unknown dependency".into());
        }
    }
    Ok(())
}
pub fn convert(data: &str, k8s: bool) -> Result<String, String> {
    convert_with_envoy(data, k8s, None)
}
pub fn convert_with_envoy(
    data: &str,
    k8s: bool,
    envoy_source: Option<&str>,
) -> Result<String, String> {
    syssim_ir::check_input(data, true)?;
    if let Some(e) = envoy_source {
        envoy::gateway(e)?;
    }
    let mut bootstrap = envoy_source.map(str::to_string);
    let mut units = BTreeMap::new();
    let mut configs = BTreeMap::new();
    let mut docs = vec![];
    for d in serde_yaml::Deserializer::from_str(data) {
        let v = Value::deserialize(d).map_err(|e| e.to_string())?;
        if v["kind"] == "ConfigMap" {
            if bootstrap.is_none() {
                bootstrap = v["data"]["envoy.yaml"]
                    .as_str()
                    .or(v["data"]["envoy.yml"].as_str())
                    .map(str::to_owned)
            }
            configs.insert(val(&v["metadata"]["name"]), flat(&v["data"]));
        }
        if docs.len() >= 8192 || !v.is_object() {
            return Err("invalid YAML document or document limit".into());
        }
        docs.push(v)
    }
    if k8s {
        let mut cpu = BTreeSet::new();
        let mut auto = BTreeSet::new();
        for doc in &docs {
            let s = &doc["spec"];
            let Some(name) = s["scaleTargetRef"]["name"]
                .as_str()
                .or_else(|| s["targetRef"]["name"].as_str())
            else {
                continue;
            };
            let key = (
                doc["metadata"]["namespace"].as_str().unwrap_or("default"),
                name,
            );
            if doc["kind"] == "HorizontalPodAutoscaler"
                && (s["metrics"].as_array().is_none_or(|m| {
                    m.iter().any(|x| {
                        x["resource"]["name"] == "cpu" || x["containerResource"]["name"] == "cpu"
                    })
                }) || s["targetCPUUtilizationPercentage"].is_number())
            {
                cpu.insert(key);
            }
            if doc["kind"] == "VerticalPodAutoscaler"
                && matches!(
                    s["updatePolicy"]["updateMode"].as_str(),
                    None | Some("Auto" | "Recreate" | "InPlaceOrRecreate" | "InPlace")
                )
                && s["resourcePolicy"]["containerPolicies"]
                    .as_array()
                    .is_none_or(|m| {
                        m.is_empty()
                            || m.iter().any(|c| {
                                c["mode"] != "Off"
                                    && c["controlledResources"]
                                        .as_array()
                                        .is_none_or(|r| r.iter().any(|x| x == "cpu"))
                            })
                    })
            {
                auto.insert(key);
            }
        }
        if let Some((_, name)) = cpu.intersection(&auto).next() {
            return Err(format!("P009 {name}: CPU HPA and automatic CPU VPA form a feedback loop. Use VPA Off or an external HPA metric."));
        }
    }
    for d in docs {
        if k8s {
            if !matches!(
                d["kind"].as_str(),
                Some("Deployment" | "StatefulSet" | "DaemonSet" | "Pod")
            ) {
                continue;
            }
            let name = val(&d["metadata"]["name"]);
            let spec = &d["spec"];
            let pod = if d["kind"] == "Pod" {
                spec
            } else {
                &spec["template"]["spec"]
            };
            let c = &pod["containers"][0];
            if !c["image"].is_string() || name.is_empty() || name.len() > 256 || units.len() >= 1024
            {
                return Err("invalid workload or workload limit".into());
            }
            limits(&spec["replicas"], &c["resources"]["limits"]["memory"])?;
            let image = val(&c["image"]);
            let mut cmd = format!(
                "{} {} {}",
                flat(&c["command"]),
                flat(&c["args"]),
                flat(&c["env"])
            );
            for e in c["env"].as_array().into_iter().flatten() {
                cmd += &format!(" {}={}", val(&e["name"]), val(&e["value"]));
            }
            for from in c["envFrom"].as_array().into_iter().flatten() {
                if let Some(conf) = configs.get(&val(&from["configMapRef"]["name"])) {
                    cmd.push(' ');
                    cmd += conf
                }
            }
            units.insert(
                name.clone(),
                Unit {
                    name,
                    cpu: cores(&c["resources"]["limits"]["cpu"]),
                    role: role(&image, &c["ports"]),
                    image,
                    replicas: spec["replicas"].as_u64().unwrap_or(1),
                    mem: size(&val(&c["resources"]["limits"]["memory"]), 256 << 20),
                    refs: cmd.clone(),
                    cmd,
                },
            );
        } else {
            dependencies(
                d["services"]
                    .as_object()
                    .ok_or("missing Compose services")?,
            )?;
            for (name, v) in d["services"]
                .as_object()
                .ok_or("missing Compose services")?
            {
                if units.len() >= 1024 {
                    return Err("too many services".into());
                }
                limits(&v["scale"], &v["mem_limit"])?;
                limits(
                    &v["deploy"]["replicas"],
                    &v["deploy"]["resources"]["limits"]["memory"],
                )?;
                let image = v["image"]
                    .as_str()
                    .map_or_else(|| format!("local/{name}:latest"), str::to_owned);
                let cmd = format!(
                    "{} {} {}",
                    flat(&v["command"]),
                    flat(&v["entrypoint"]),
                    flat(&v["environment"])
                );
                units.insert(
                    name.clone(),
                    Unit {
                        name: name.clone(),
                        cpu: cores(&v["deploy"]["resources"]["limits"]["cpus"]),
                        role: role(&image, &v["ports"]),
                        image,
                        replicas: v["deploy"]["replicas"]
                            .as_u64()
                            .or(v["scale"].as_u64())
                            .unwrap_or(1),
                        mem: size(
                            &val(&v["deploy"]["resources"]["limits"]["memory"]),
                            size(&val(&v["mem_limit"]), 256 << 20),
                        ),
                        refs: format!("{} {cmd}", flat(&v["depends_on"])),
                        cmd,
                    },
                );
            }
        }
    }
    if units.is_empty() {
        return Err("no workloads found".into());
    }
    let mut aliases = BTreeMap::new();
    let mut counts = BTreeMap::<String, u64>::new();
    for (name, u) in &units {
        if u.role != "postgres"
            || !(name.contains("replica")
                || name.contains("standby")
                || u.cmd.contains("PRIMARY_HOST="))
        {
            continue;
        }
        let root = arg(&u.cmd, "PRIMARY_HOST=").unwrap_or("");
        let paired = name
            .replace("replica", "primary")
            .replace("standby", "primary");
        if let Some((p, _)) = units
            .iter()
            .filter(|(x, v)| {
                *x != name
                    && v.role == "postgres"
                    && !x.contains("replica")
                    && !x.contains("standby")
            })
            .max_by_key(|(x, _)| {
                if x.as_str() == root {
                    2
                } else if **x == paired {
                    1
                } else {
                    0
                }
            })
        {
            *counts.entry(p.clone()).or_default() += u.replicas;
            aliases.insert(name.clone(), p.clone());
        }
    }
    units.retain(|k, _| !aliases.contains_key(k));
    let mut text = String::new();

    let env = |key: &str| {
        units
            .values()
            .filter(|v| v.role == "service")
            .find_map(|u| arg(&u.cmd, key))
    };
    let mut ram = 8u64 << 30;
    let mut links = BTreeSet::new();
    for (name, u) in &units {
        if !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
            || u.image.contains(['"', '\n'])
        {
            return Err("unsupported service name or image".into());
        }
        let replicas = u.replicas.max(1);
        let mut properties = match u.role.as_str() {
            "gateway" if bootstrap.is_some() => {
                envoy::gateway(bootstrap.as_deref().unwrap_or_default())?
            }
            "service" => {
                ram = ram.saturating_add(u.mem.saturating_mul(replicas));
                format!(
                    "image: \"{}\" replicas: {replicas} base_mem: {}B",
                    u.image, u.mem
                )
            }
            "redis" => {
                let bytes = arg(&u.cmd, "--maxmemory ")
                    .or_else(|| arg(&u.cmd, "--maxmemory="))
                    .map_or(u.mem, |n| size(n, u.mem));
                ram = ram.saturating_add(bytes);
                format!(
                    "maxmemory: {bytes}B eviction_lru: {}",
                    arg(&u.cmd, "--maxmemory-policy").is_some_and(|p| p.contains("lru"))
                )
            }
            "postgres" => {
                let pool = [
                    "DB_MAX_OPEN_CONNS=",
                    "PGPOOL_MAX=",
                    "POOL_MAX=",
                    "max_connections",
                    "POSTGRES_MAX_CONNECTIONS=",
                ]
                .iter()
                .find_map(|k| arg(&u.cmd, k).or_else(|| env(k))?.parse::<u32>().ok())
                .unwrap_or(100);
                format!(
                    "primary_count: {replicas} replica_count: {} pool_max: {pool}",
                    counts.get(name).copied().unwrap_or(0)
                )
            }
            _ => String::new(),
        };
        if u.role == "redis" {
            if let Some(mode) =
                arg(&u.cmd, "REDIS_OUTAGE_MODE=").or_else(|| env("REDIS_OUTAGE_MODE="))
            {
                if !matches!(mode, "fail_open" | "fail_closed") {
                    return Err("invalid Redis outage mode".into());
                }
                properties += &format!(" outage_mode: {mode}");
            }
            if let Some(raw) = arg(&u.cmd, "REDIS_CLIENT_TIMEOUT_MS=")
                .or_else(|| env("REDIS_TIMEOUT="))
                .or_else(|| arg(&u.cmd, "REDIS_TIMEOUT="))
            {
                let raw = raw.strip_suffix("ms").unwrap_or(raw);
                let ms = raw.parse::<u64>().map_err(|_| "invalid Redis timeout")?;
                if ms > 0 {
                    properties += &format!(" offline_latency: {ms}ms");
                }
            }
        }
        if u.role == "postgres" {
            if let Some(raw) = arg(&u.cmd, "POOL_ACQUIRE_TIMEOUT_MS=") {
                let value = raw.parse::<u64>().map_err(|_| "invalid pool acquisition")?;
                if value > 0 {
                    properties += &format!(" pool_acquire_timeout: {value}ms")
                }
            }
        }
        if u.role == "service" {
            for (key, field, unit) in [
                ("SYSSIM_MIN_REPLICAS=", "min_replicas", ""),
                ("MAX_RETRIES=", "max_retries", ""),
                ("UPSTREAM_TIMEOUT_MS=", "timeout", "ms"),
            ] {
                if let Some(x) = arg(&u.cmd, key).and_then(|s| s.parse::<u64>().ok()) {
                    properties += &format!(" {field}: {x}{unit}")
                }
            }
        }
        let host = if u.cpu > 0 {
            let h = format!("limits_{name}");
            text += &format!(
                "  host {h} {{ cpu_cores: {} ram: {}B }}\n",
                u.cpu,
                u.mem.saturating_mul(replicas.max(1)).max(1)
            );
            h
        } else {
            "imported_host".into()
        };
        text += &format!("  node {name} {} on {host} {{ {properties} }}\n", u.role);
        for t in u
            .refs
            .split(|c: char| !c.is_alphanumeric() && !"_-".contains(c))
        {
            let dest = aliases.get(t).map_or(t, String::as_str);
            if name != dest && units.contains_key(dest) {
                if links.len() >= 4096 {
                    return Err("too many links".into());
                }
                links.insert((name.clone(), dest.to_owned()));
            }
        }
    }
    let services = units
        .values()
        .filter(|u| u.role == "service")
        .collect::<Vec<_>>();
    for u in units.values() {
        if !links.iter().any(|(f, _)| f == &u.name) {
            if u.role == "gateway" {
                for s in &services {
                    if links.len() >= 4096 {
                        return Err("too many links".into());
                    }
                    links.insert((u.name.clone(), s.name.clone()));
                }
            }
            if u.role == "service" {
                for dep in units
                    .values()
                    .filter(|x| matches!(x.role.as_str(), "redis" | "queue" | "postgres"))
                {
                    if links.len() >= 4096 {
                        return Err("too many links".into());
                    }
                    links.insert((u.name.clone(), dep.name.clone()));
                }
            }
        }
    }
    let mut adjacent = BTreeMap::<String, Vec<String>>::new();
    let mut valid = Vec::new();
    for (a, b) in links {
        let mut q = vec![b.clone()];
        let mut seen = BTreeSet::new();
        while let Some(n) = q.pop() {
            if seen.insert(n.clone()) {
                if let Some(next) = adjacent.get(&n) {
                    q.extend(next.iter().cloned())
                }
            }
        }
        if seen.contains(&a) {
            continue;
        }
        text += &format!("  link imported_link_{} {a} -> {b} {{}}\n", valid.len());
        adjacent.entry(a.clone()).or_default().push(b.clone());
        valid.push((a, b))
    }
    let root = units
        .values()
        .find(|u| u.role == "gateway")
        .or_else(|| services.first().copied())
        .unwrap_or_else(|| units.values().next().unwrap());
    let mut q = vec![root.name.clone()];
    let mut seen = BTreeSet::new();
    let mut plan = String::new();
    while let Some(n) = q.pop() {
        if !seen.insert(n.clone()) {
            continue;
        }
        let mut deps = valid.iter().filter(|(a, _)| a == &n).collect::<Vec<_>>();
        deps.sort_by_key(|(_, b)| units[b].role != "redis");
        let mut cache = false;
        for (_, b) in deps {
            if units[b].role == "redis"
                && arg(&units[&n].cmd, "REDIS_ENABLED=").is_some_and(|v| matches!(v, "false" | "0"))
            {
                continue;
            }
            let kind = &units[b].role;
            let prefix = match kind.as_str() {
                "queue" => "async ",
                "postgres" if cache => "on_miss ",
                _ => "",
            };
            plan += &format!("    {prefix}{n} -> {b}\n");
            if kind == "redis" {
                cache = true
            }
            if kind != "queue" {
                q.push(b.clone())
            }
        }
    }
    if plan.is_empty() {
        text += &format!("  route /: {}\n", root.name)
    } else {
        text += &format!("  route / {{\n{plan}  }}\n")
    }
    let src = format!("cluster imported {{\n  host imported_host {{ ram: {ram}B }}\n{text}}}\n");
    syssim_lang::compile(("generated.infra", &src), None, None)?;
    Ok(src)
}
#[test]
fn round_trip() {
    for (src, k) in [
        (
            include_str!("../../../verification/docker-compose.yml"),
            false,
        ),
        (include_str!("../../../verification/kubernetes.yaml"), true),
    ] {
        let x = convert(src, k).unwrap();
        for key in [
            "gateway",
            "replicas: 4",
            "replica_count: 2",
            "pool_max: 80",
            "eviction_lru: true",
            "on_miss orders -> postgres-primary",
        ] {
            assert!(x.contains(key), "{x}")
        }
    }
}
#[test]
fn compose_dependencies() {
    let s = convert(
        r#"services:
  proxy:
    image: traefik:v3
    depends_on: [api]
  api:
    image: acme/orders:1
    mem_limit: 128m
    environment: {REDIS_URL: 'redis://cache:6379/0'}
  cache:
    image: redis:7
    command: redis-server --maxmemory 32mb --maxmemory-policy allkeys-lru
"#,
        false,
    )
    .unwrap();
    for value in [
        "gateway",
        "proxy -> api",
        "api -> cache",
        "base_mem: 134217728B",
        "maxmemory: 33554432B",
        "eviction_lru: true",
    ] {
        assert!(s.contains(value), "{s}")
    }
}
