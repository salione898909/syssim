//! Deterministic, credential-free Terraform root module.
use std::collections::BTreeMap;
use syssim_ir::{NodeKindIr::*, SysSimIr};
fn quote(v: &str) -> String {
    serde_json::to_string(v)
        .unwrap()
        .replace("${", "$${")
        .replace("%{", "%%{")
}
// Templates use one attribute per line. Align only adjacent assignments.
fn pretty(src: &str) -> String {
    let mut depth = 0usize;
    let mut lines = vec![];
    for line in src.trim().lines().map(str::trim) {
        if line.starts_with('}') {
            depth -= 1
        }
        lines.push((depth, line));
        if line.ends_with('{') {
            depth += 1
        }
    }
    let mut out = String::new();
    let mut j = 0;
    while j < lines.len() {
        let (d, line) = lines[j];
        let pad = "  ".repeat(d);
        if line.contains(" = ") && !line.ends_with('{') {
            let start = j;
            let mut width = 0;
            while j < lines.len() && lines[j].0 == d && !lines[j].1.ends_with('{') {
                let Some((k, _)) = lines[j].1.split_once(" = ") else {
                    break;
                };
                width = width.max(k.len());
                j += 1;
            }
            for (_, l) in &lines[start..j] {
                let (k, v) = l.split_once(" = ").unwrap();
                out += &format!("{pad}{k:width$} = {v}\n")
            }
        } else {
            if !line.is_empty() {
                out += &pad;
                out += line
            }
            out.push('\n');
            j += 1
        }
    }
    out
}
pub fn render(i: &SysSimIr) -> Result<BTreeMap<String, String>, String> {
    let host = i.hosts.first().ok_or("host required")?;
    let g = match host.cloud.as_str() {
        "aws" | "" => false,
        "gcp" => true,
        _ => return Err("Terraform supports AWS or GCP".into()),
    };
    if i.hosts.iter().any(|h| h.cloud != host.cloud) {
        return Err("split mixed providers into separate modules".into());
    }
    let (provider, version) = if g {
        ("google", "6.12.0")
    } else {
        ("aws", "5.82.2")
    };
    let cfg = if g {
        "project = var.project_id"
    } else {
        "default_tags {\ntags = { Environment = var.environment }\n}"
    };
    let mut providers = format!(
        r#"terraform {{
required_providers {{
{provider} = {{
source = "hashicorp/{provider}"
version = "= {version}"
}}
}}
}}

provider "{provider}" {{
region = var.region
{cfg}
}}"#
    );
    let region = if host.region.is_empty() {
        if g {
            "us-central1"
        } else {
            "us-east-1"
        }
    } else {
        &host.region
    };
    let mut vars = String::new();
    for (key, value) in [
        ("region", region),
        ("cluster_name", &i.cluster_name),
        ("environment", "production"),
    ] {
        vars += &format!(
            "variable \"{key}\" {{\ntype = string\ndefault = {}\n}}\n\n",
            quote(value)
        )
    }
    let mut main = String::new();
    let mut outputs = format!(
        "# SysSim static estimate USD {:.2}/month excluding traffic\n",
        syssim_cost::estimate(i, 1, 0, &[]).monthly_usd
    );
    if g {
        vars += "variable \"project_id\" {\ntype = string\n}\n\n"
    } else {
        vars+="variable \"subnet_ids\" {\ntype = list(string)\n}\n\nvariable \"security_group_ids\" {\ntype = list(string)\n}\n\n";
    }
    let mut regions = BTreeMap::new();
    for h in &i.hosts {
        if regions.contains_key(&h.region) {
            continue;
        }
        let suffix = if h.id == host.id {
            String::new()
        } else {
            format!("_r{}", h.id)
        };
        let mut attr = String::new();
        if !g {
            if !suffix.is_empty() {
                attr = format!("provider = aws.rep{}\n", h.id);
                providers += &format!(
                    "\nprovider \"aws\" {{\nalias = \"rep{}\"\nregion = {}\n{cfg}\n}}\n",
                    h.id,
                    quote(&h.region)
                );
                for k in ["subnet_ids", "security_group_ids"] {
                    vars += &format!("variable \"{k}{suffix}\" {{\ntype = list(string)\n}}\n\n")
                }
            }
            if i.nodes.iter().any(|n| {
                matches!(n.kind, Service { .. }) && i.hosts[n.host_id as usize].region == h.region
            }) {
                vars += &format!("variable \"vpc_id{suffix}\" {{\ntype = string\n}}\n\n");
                main += &format!(
                    r#"resource "aws_service_discovery_private_dns_namespace" "app{suffix}" {{
{attr}name = format("%s.internal", var.cluster_name)
vpc = var.vpc_id{suffix}
}}

resource "aws_ecs_cluster" "app{suffix}" {{
{attr}name = var.cluster_name
}}

"#
                );
            }
        }
        regions.insert(h.region.clone(), (suffix, attr));
    }
    if i.nodes
        .iter()
        .any(|n| matches!(n.kind, PostgresCluster { .. }))
    {
        vars += "variable \"db_password\" {\ntype = string\nsensitive = true\nnullable = false\n}\n"
    }
    let mut names = std::collections::BTreeSet::new();
    for n in &i.nodes {
        let id = format!("n{}", n.id);
        let key = n.name.replace('_', "-").to_ascii_lowercase();
        if !names.insert(key.clone()) {
            return Err(format!("duplicate normalized cloud name {key}"));
        }
        let name = format!("format(\"%s-{key}\", var.cluster_name)");
        let location = &i.hosts[n.host_id as usize].region;
        let (zone, attr) = &regions[location];
        let regional = |body: String| {
            if g {
                if zone.is_empty() {
                    body
                } else {
                    body.replace("= var.region", &format!("= {}", quote(location)))
                }
            } else {
                body.replace(
                    "aws_ecs_cluster.app.",
                    &format!("aws_ecs_cluster.app{zone}."),
                )
                .replace(
                    "aws_service_discovery_private_dns_namespace.app.",
                    &format!("aws_service_discovery_private_dns_namespace.app{zone}."),
                )
                .replace("= var.subnet_ids", &format!("= var.subnet_ids{zone}"))
                .replace(
                    "= var.security_group_ids",
                    &format!("= var.security_group_ids{zone}"),
                )
            }
        };
        let mut resource = |kind: &str, suffix: &str, body: String| {
            let body = regional(body);
            main += &format!("resource \"{kind}\" \"{id}{suffix}\" {{\n{attr}{body}\n}}\n\n")
        };
        let mut output = |suffix: &str, value: String| {
            let value = regional(value);
            outputs += &format!("\noutput \"{key}_{suffix}\" {{\nvalue = {value}\n}}\n")
        };
        if let Some(e) = &n.engine.spec {
            match e.id.as_str() {
                "mysql" | "mariadb" => {
                    if g {
                        resource("google_sql_database_instance","",format!("name = {name}\ndatabase_version = \"MYSQL_8_0\"\nsettings {{\ntier = \"db-custom-2-7680\"\n}}"))
                    } else {
                        resource("aws_db_instance","",format!("identifier = {name}\nengine = {}\ninstance_class = \"db.t3.medium\"\nallocated_storage = 20\nusername = \"syssim_admin\"\npassword = var.db_password",quote(&e.id)))
                    }
                    continue;
                }
                "dynamodb" if !g => {
                    resource("aws_dynamodb_table","",format!("name = {name}\nbilling_mode = \"PAY_PER_REQUEST\"\nhash_key = \"id\"\nattribute {{\nname = \"id\"\ntype = \"S\"\n}}"));
                    continue;
                }
                "mongodb" if !g => {
                    resource("aws_docdb_cluster","",format!("cluster_identifier = {name}\nmaster_username = \"syssim_admin\"\nmaster_password = var.db_password"));
                    continue;
                }
                "kafka" | "aws_msk" if !g => {
                    resource("aws_msk_serverless_cluster","",format!("cluster_name = {name}\nvpc_config {{\nsubnet_ids = var.subnet_ids\n}}\nclient_authentication {{\nsasl {{\niam {{\nenabled = true\n}}\n}}\n}}"));
                    continue;
                }
                _ if matches!(e.category.as_str(), "database" | "broker") && e.id != "postgres" => {
                    if g {
                        resource("google_cloud_run_v2_service","",format!("name = {name}\nlocation = {}\ntemplate {{\ncontainers {{\nimage = {}\n}}\n}}",quote(&i.hosts[n.host_id as usize].region),quote(&e.default_image)))
                    } else {
                        resource("aws_ecs_task_definition","",format!("family = {name}\ncontainer_definitions = jsonencode([{{ name = {name}, image = {}, memory = 1024 }}])",quote(&e.default_image)))
                    }
                    continue;
                }
                _ => (),
            }
        }
        match n.kind {
            ExternalApi { .. } => {}
            ObjectStore { .. } => {
                if g {
                    resource(
                        "google_storage_bucket",
                        "",
                        format!("name = {name}\nlocation = \"US\""),
                    )
                } else {
                    resource("aws_s3_bucket", "", format!("bucket_prefix = {name}"))
                }
            }
            Cdn { .. } => {
                if g {
                    resource(
                        "google_storage_bucket",
                        "_origin",
                        format!("name = {name}\nlocation = \"US\""),
                    );
                    resource("google_compute_backend_bucket","",format!("name = {name}\nbucket_name = google_storage_bucket.{id}_origin.name\nenable_cdn = true"))
                } else {
                    resource(
                        "aws_cloudfront_distribution",
                        "",
                        r#"enabled = true
origin {
domain_name = "origin.example.com"
origin_id = "origin"
custom_origin_config {
http_port = 80
https_port = 443
origin_protocol_policy = "https-only"
origin_ssl_protocols = ["TLSv1.2"]
}
}
default_cache_behavior {
allowed_methods = ["GET", "HEAD"]
cached_methods = ["GET", "HEAD"]
target_origin_id = "origin"
viewer_protocol_policy = "redirect-to-https"
forwarded_values {
query_string = false
cookies {
forward = "none"
}
}
}
restrictions {
geo_restriction {
restriction_type = "none"
}
}
viewer_certificate {
cloudfront_default_certificate = true
}"#
                        .into(),
                    )
                }
            }
            Gateway { timeout_us, .. } => {
                let seconds = timeout_us.div_ceil(1000000).max(1);
                if g {
                    resource(
                        "google_compute_backend_service",
                        "",
                        format!("name = {name}\nprotocol = \"HTTP\"\ntimeout_sec = {seconds}"),
                    );
                    output(
                        "backend",
                        format!("google_compute_backend_service.{id}.self_link"),
                    )
                } else {
                    resource("aws_lb","",format!("name = {name}\nload_balancer_type = \"application\"\nsubnets = var.subnet_ids\nsecurity_groups = var.security_group_ids\nidle_timeout = {seconds}"));
                    output("endpoint", format!("aws_lb.{id}.dns_name"))
                }
            }
            Service {
                base_mem_bytes,
                replicas,
                min_replicas,
                ref autoscale,
                ..
            } => {
                let min = autoscale
                    .as_ref()
                    .map_or(min_replicas.unwrap_or(1), |a| a.min);
                let max = autoscale.as_ref().map_or(replicas, |a| a.max);
                let image = if let Some(v) = n
                    .image
                    .as_ref()
                    .or_else(|| n.engine.spec.as_ref().map(|e| &e.default_image))
                {
                    quote(v)
                } else {
                    vars += &format!("\nvariable \"{id}_image\" {{\ntype = string\n}}\n");
                    format!("var.{id}_image")
                };
                let memory = base_mem_bytes.div_ceil(1048576).max(512);
                let cores = i.hosts[n.host_id as usize]
                    .cpu_cores
                    .div_ceil(replicas)
                    .max(1);
                if g {
                    let cpu = [1, 2, 4, 6, 8]
                        .into_iter()
                        .find(|&c| c >= cores.min(8) && memory <= 4096 * c as u64)
                        .ok_or("Cloud Run memory too large")?;
                    let mem = memory.max(match cpu {
                        4 => 2048,
                        6 | 8 => 4096,
                        _ => 512,
                    });
                    resource(
                        "google_cloud_run_v2_service",
                        "",
                        format!(
                            r#"name = {name}
location = var.region
labels = {{ environment = var.environment }}
template {{
scaling {{
min_instance_count = {min}
max_instance_count = {max}
}}
containers {{
image = {image}
resources {{
limits = {{ cpu = "{cpu}", memory = "{mem}Mi" }}
}}
}}
}}"#
                        ),
                    );
                    output("endpoint", format!("google_cloud_run_v2_service.{id}.uri"))
                } else {
                    let (c, low, step) = [(1, 2, 1), (2, 4, 1), (4, 8, 1), (8, 16, 4), (16, 32, 8)]
                        .into_iter()
                        .find(|&(c, _, _)| {
                            c >= cores.min(16)
                                && memory <= if c == 1 { 8192 } else { 7680 * c as u64 }
                        })
                        .ok_or("Fargate memory too large")?;
                    let mem = memory.div_ceil(step * 1024).max(low / step) * step * 1024;
                    let cpu = c * 1024;
                    resource(
                        "aws_ecs_task_definition",
                        "",
                        format!(
                            r#"family = {name}
requires_compatibilities = ["FARGATE"]
network_mode = "awsvpc"
cpu = "{cpu}"
memory = "{mem}"
container_definitions = jsonencode([{{
name = "{key}"
image = {image}
essential = true
}}])"#
                        ),
                    );
                    resource(
                        "aws_service_discovery_service",
                        "",
                        format!(
                            r#"name = "{key}"
dns_config {{
namespace_id = aws_service_discovery_private_dns_namespace.app.id
routing_policy = "MULTIVALUE"
dns_records {{
ttl = 10
type = "A"
}}
}}"#
                        ),
                    );
                    resource(
                        "aws_ecs_service",
                        "",
                        format!(
                            r#"name = {name}
cluster = aws_ecs_cluster.app.id
task_definition = aws_ecs_task_definition.{id}.arn
launch_type = "FARGATE"
desired_count = {replicas}
service_registries {{
registry_arn = aws_service_discovery_service.{id}.arn
}}
network_configuration {{
subnets = var.subnet_ids
security_groups = var.security_group_ids
}}"#
                        ),
                    );
                    resource(
                        "aws_appautoscaling_target",
                        "",
                        format!(
                            r#"min_capacity = {min}
max_capacity = {max}
resource_id = format("service/%s/%s", aws_ecs_cluster.app.name, aws_ecs_service.{id}.name)
scalable_dimension = "ecs:service:DesiredCount"
service_namespace = "ecs""#
                        ),
                    );
                    if let Some(a) = autoscale {
                        resource(
                            "aws_appautoscaling_policy",
                            "",
                            format!(
                                r#"name = {name}
policy_type = "TargetTrackingScaling"
resource_id = aws_appautoscaling_target.{id}.resource_id
scalable_dimension = aws_appautoscaling_target.{id}.scalable_dimension
service_namespace = aws_appautoscaling_target.{id}.service_namespace
target_tracking_scaling_policy_configuration {{
target_value = {}
scale_in_cooldown = {}
scale_out_cooldown = {}
predefined_metric_specification {{
predefined_metric_type = "ECSServiceAverageCPUUtilization"
}}
}}"#,
                                a.target_load_bps as f64 / 100.,
                                a.scale_down_delay_us.div_ceil(1000000),
                                a.scale_up_delay_us.div_ceil(1000000)
                            ),
                        );
                    }
                    output(
                        "endpoint",
                        format!(
                            r#"format("%s.%s", aws_service_discovery_service.{id}.name, aws_service_discovery_private_dns_namespace.app.name)"#
                        ),
                    )
                }
            }
            Redis {
                maxmemory_bytes,
                eviction_lru,
                ..
            } => {
                let mode = if n.policy.outage_mode == syssim_ir::OutageMode::FailClosed {
                    "fail_closed"
                } else {
                    "fail_open"
                };
                let gb = maxmemory_bytes.div_ceil(1 << 30).max(1);
                let eviction = if eviction_lru {
                    "allkeys-lru"
                } else {
                    "noeviction"
                };
                if g {
                    resource("google_redis_instance","",format!("name = {name}\nregion = var.region\nmemory_size_gb = {gb}\nlabels = {{ syssim_outage_mode = \"{mode}\" }}\nredis_configs = {{ maxmemory-policy = \"{eviction}\" }}"));
                    output("endpoint", format!("google_redis_instance.{id}.host"))
                } else {
                    let tier = match gb {
                        1 => "t4g.small",
                        2..=3 => "t4g.medium",
                        4..=12 => "r6g.large",
                        13..=25 => "r6g.xlarge",
                        26..=51 => "r6g.2xlarge",
                        52..=103 => "r6g.4xlarge",
                        104..=209 => "r6g.8xlarge",
                        210..=418 => "r6g.16xlarge",
                        _ => return Err("Redis needs sharding".into()),
                    };
                    resource("aws_elasticache_parameter_group","",format!("name = {name}\nfamily = \"redis7\"\nparameter {{\nname = \"maxmemory-policy\"\nvalue = \"{eviction}\"\n}}"));
                    resource("aws_elasticache_replication_group","",format!("replication_group_id = {name}\ntags = {{ syssim_outage_mode = \"{mode}\" }}\ndescription = {name}\nengine = \"redis\"\nengine_version = \"7.1\"\nnode_type = \"cache.{tier}\"\nnum_cache_clusters = 1\nparameter_group_name = aws_elasticache_parameter_group.{id}.name"));
                    output(
                        "endpoint",
                        format!("aws_elasticache_replication_group.{id}.primary_endpoint_address"),
                    )
                }
            }
            PostgresCluster {
                primary_count,
                replica_count,
                pool_max,
                ..
            } => {
                let total = primary_count + replica_count;
                if g {
                    let settings=format!("settings {{\ntier = \"db-custom-2-7680\"\ndatabase_flags {{\nname = \"max_connections\"\nvalue = \"{pool_max}\"\n}}\n}}");
                    resource("google_sql_database_instance","",format!("name = {name}\nregion = var.region\ndatabase_version = \"POSTGRES_15\"\nroot_password = var.db_password\n{}",settings.replace("settings {","settings {\nbackup_configuration {\nenabled = true\npoint_in_time_recovery_enabled = true\n}")));
                    resource("google_sql_database_instance","_read",format!("count = {}\nname = format(\"%s-read-%d\", {name}, count.index)\nregion = var.region\ndatabase_version = \"POSTGRES_15\"\nmaster_instance_name = google_sql_database_instance.{id}.name\n{settings}",total-1));
                    output(
                        "writer",
                        format!("google_sql_database_instance.{id}.connection_name"),
                    );
                    output(
                        "readers",
                        format!("google_sql_database_instance.{id}_read[*].connection_name"),
                    )
                } else {
                    resource("aws_rds_cluster_parameter_group","",format!("name = {name}\nfamily = \"aurora-postgresql15\"\nparameter {{\nname = \"max_connections\"\nvalue = \"{pool_max}\"\napply_method = \"pending-reboot\"\n}}"));
                    resource("aws_rds_cluster","",format!("cluster_identifier = {name}\nengine = \"aurora-postgresql\"\nengine_version = \"15\"\nmaster_username = \"syssim_admin\"\nmaster_password = var.db_password\nstorage_encrypted = true\ndb_cluster_parameter_group_name = aws_rds_cluster_parameter_group.{id}.name"));
                    resource("aws_rds_cluster_instance","",format!("count = {total}\ncluster_identifier = aws_rds_cluster.{id}.id\ninstance_class = \"db.r6g.large\"\nengine = aws_rds_cluster.{id}.engine"));
                    output("writer", format!("aws_rds_cluster.{id}.endpoint"));
                    output("reader", format!("aws_rds_cluster.{id}.reader_endpoint"))
                }
            }
            Queue { .. } => {
                if g {
                    resource("google_pubsub_topic", "", format!("name = {name}"));
                    resource(
                        "google_pubsub_subscription",
                        "",
                        format!("name = {name}\ntopic = google_pubsub_topic.{id}.id"),
                    )
                } else {
                    resource("aws_sqs_queue", "", format!("name = {name}"))
                }
            }
        }
    }
    Ok([
        ("providers.tf", providers),
        ("variables.tf", vars),
        ("main.tf", main),
        ("outputs.tf", outputs),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), pretty(&v)))
    .collect())
}
