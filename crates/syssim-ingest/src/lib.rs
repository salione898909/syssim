//! Offline OTLP trace reconstruction and Prometheus range-query import.
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use syssim_ir::{NodeKindIr, SysSimIr};
type R<T> = Result<T, String>;
#[derive(Serialize, Debug)]
pub struct Output {
    pub profile: String,
    pub operation: String,
    pub calls: BTreeMap<String, BTreeSet<String>>,
    pub shape: String,
    pub spans: usize,
    pub failed_spans: usize,
}
fn string(v: &Value) -> String {
    v.as_str()
        .map(str::to_string)
        .unwrap_or_else(|| v.to_string())
}
fn attr(v: &Value, keys: &[&str]) -> Option<String> {
    for k in keys {
        for a in v["attributes"].as_array().into_iter().flatten() {
            if a["key"] == *k {
                for name in ["stringValue", "intValue", "doubleValue", "boolValue"] {
                    let x = &a["value"][name];
                    if !x.is_null() {
                        return Some(string(x));
                    }
                }
            }
        }
    }
    None
}
fn median(mut x: Vec<u64>) -> u64 {
    x.sort_unstable();
    x.get(x.len() / 2).copied().unwrap_or(0)
}
struct Span<'a> {
    v: &'a Value,
    id: String,
    parent: String,
    start: u64,
    end: u64,
    service: String,
    kind: String,
}
fn time(v: &Value) -> R<u64> {
    string(v)
        .parse()
        .map_err(|_| "invalid OTLP timestamp".into())
}
fn traces(ir: &SysSimIr, doc: &Value, out: &mut Output) -> R<()> {
    let mut traces = BTreeMap::<String, Vec<Span>>::new();
    for r in doc["resourceSpans"]
        .as_array()
        .ok_or("expected OTLP resourceSpans")?
    {
        let service = attr(&r["resource"], &["service.name"]).unwrap_or("app".into());
        for scope in r["scopeSpans"].as_array().into_iter().flatten() {
            for v in scope["spans"].as_array().into_iter().flatten() {
                let start = time(&v["startTimeUnixNano"])?;
                let end = time(&v["endTimeUnixNano"])?;
                if end < start {
                    return Err("span ends before it starts".into());
                }
                let id = v["spanId"].as_str().ok_or("spanId required")?.to_owned();
                if matches!(
                    string(&v["status"]["code"]).as_str(),
                    "2" | "STATUS_CODE_ERROR" | "ERROR"
                ) {
                    out.failed_spans += 1
                }
                let key = v["traceId"].as_str().ok_or("traceId required")?.to_owned();
                let group = traces.entry(key).or_default();
                if out.spans >= 100000
                    || group.len() >= 1024
                    || service.len() > 256
                    || id.len() > 256
                {
                    return Err("span or trace limit".into());
                }
                group.push(Span {
                    v,
                    id,
                    parent: v["parentSpanId"].as_str().unwrap_or("").into(),
                    start,
                    end,
                    service: service.clone(),
                    kind: string(&v["kind"]).to_uppercase(),
                });
                out.spans += 1
            }
        }
    }
    let mut samples = BTreeMap::<String, Vec<[u64; 6]>>::new();
    for spans in traces.values_mut() {
        if spans.iter().map(|s| &s.id).collect::<BTreeSet<_>>().len() != spans.len() {
            return Err("duplicate span ID".into());
        }
        spans.sort_by_key(|s| (s.start, s.id.clone()));
        for root in spans.iter().filter(|s| {
            (s.parent.is_empty()
                || s.parent.chars().all(|x| x == '0')
                || !spans.iter().any(|x| x.id == s.parent))
                && (s.kind.contains("SERVER") || s.kind == "2" || s.kind == "NULL")
        }) {
            let Some(path) =
                attr(root.v, &["http.route", "http.target", "url.path"]).or_else(|| {
                    root.v["name"]
                        .as_str()?
                        .split_whitespace()
                        .find(|s| s.starts_with('/'))
                        .map(str::to_string)
                })
            else {
                continue;
            };
            let path = path.split('?').next().unwrap_or("").to_string();
            if !ir.endpoints.iter().any(|e| e.path == path) {
                continue;
            }
            out.calls.entry(path.clone()).or_default();
            let mut ids = BTreeSet::from([root.id.as_str()]);
            loop {
                let size = ids.len();
                for s in spans.iter() {
                    if ids.contains(s.parent.as_str()) {
                        ids.insert(&s.id);
                    }
                }
                if ids.len() == size {
                    break;
                }
            }
            let bytes = |keys: &[&str], default| {
                attr(root.v, keys)
                    .and_then(|x| x.parse().ok())
                    .unwrap_or(default)
            };
            let mut row = [
                0,
                bytes(
                    &["http.request.body.size", "http.request_content_length"],
                    512,
                ),
                bytes(
                    &["http.response.body.size", "http.response_content_length"],
                    1024,
                ),
                0,
                0,
                0,
            ];
            let mut intervals = vec![];
            for s in spans
                .iter()
                .filter(|x| ids.contains(x.id.as_str()) && x.id != root.id)
            {
                let parent = spans
                    .iter()
                    .find(|p| p.id == s.parent)
                    .ok_or("missing parent")?;
                if parent.id == root.id && s.end > root.start && s.start < root.end {
                    intervals.push((s.start.max(root.start), s.end.min(root.end)))
                }
                let system = attr(s.v, &["db.system", "db.system.name"])
                    .unwrap_or_default()
                    .to_lowercase();
                let op = attr(
                    s.v,
                    &[
                        "db.operation",
                        "db.operation.name",
                        "db.statement",
                        "db.query.text",
                    ],
                )
                .unwrap_or_else(|| string(&s.v["name"]))
                .to_uppercase();
                if system == "redis" {
                    row[3] += 1
                }
                if matches!(system.as_str(), "postgresql" | "postgres") {
                    if op.contains("SELECT") || op.contains("READ") {
                        row[4] += 1
                    } else {
                        row[5] += 1
                    }
                }
                let dest = attr(
                    s.v,
                    &[
                        "peer.service",
                        "server.address",
                        "messaging.destination.name",
                        "net.peer.name",
                    ],
                )
                .unwrap_or_else(|| {
                    if system.is_empty() {
                        s.service.clone()
                    } else {
                        system
                    }
                });
                let asynchronous = s.kind.contains("PRODUCER")
                    || s.kind == "4"
                    || s.end > parent.end
                    || s.start >= parent.end;
                if dest != parent.service {
                    let mode = if asynchronous { "Async" } else { "Sync" };
                    out.calls.entry(path.clone()).or_default().insert(
                        format!("{mode} {} -> {dest}", parent.service).replace(['\n', '\r'], " "),
                    );
                }
            }
            // Subtract the union of direct child intervals exactly once.
            let mut cursor = root.start;
            let mut covered = 0;
            for (start, end) in intervals {
                covered += end.saturating_sub(cursor.max(start));
                cursor = cursor.max(end)
            }
            row[0] = ((root.end - root.start - covered) / 1000).max(1);
            samples.entry(path).or_default().push(row);
        }
    }
    if samples.is_empty() {
        return Err("no HTTP root matches an infrastructure route".into());
    }
    for (path, rows) in samples {
        if let Some(steps) = out.calls.get(&path) {
            for step in steps {
                out.profile += &format!("  # {step}\n")
            }
        }
        let [cpu, input, output, cache, reads, writes] =
            std::array::from_fn(|i| median(rows.iter().map(|r| r[i]).collect()));
        out.profile+=&format!("  endpoint {path} {{\n    cpu_cost: {cpu}us payload_in: {input}B payload_out: {output}B\n    redis_ops: {cache} db_reads: {reads} db_writes: {writes}\n  }}\n")
    }
    Ok(())
}
type Series = BTreeMap<i64, f64>;
fn metrics(i: &SysSimIr, v: &Value, out: &mut Output, path: &str) -> R<()> {
    let mut traffic = Series::new();
    let mut throughput = Series::new();
    let mut conc = Series::new();
    let mut p99 = 0f64;
    let mut errors = 0f64;
    let mut service = None;
    for r in v["data"]["result"]
        .as_array()
        .ok_or("expected Prometheus data.result")?
    {
        let m = &r["metric"];
        let key = string(&m["__name__"]).to_lowercase();
        for pair in r["values"].as_array().into_iter().flatten() {
            let number = |x: &Value| string(x).parse::<f64>().ok().filter(|n| n.is_finite());
            let t = number(&pair[0])
                .filter(|t| t.abs() < 9e12)
                .ok_or("invalid metric timestamp")?;
            let y = number(&pair[1])
                .filter(|v| (0.0..=1e18).contains(v))
                .ok_or("invalid metric value")?;
            let k = (t * 1e6).round() as i64;
            if key.contains("concurr") || key.contains("inflight") {
                conc.insert(k, y);
                service = m["service"].as_str().map(str::to_string)
            } else if key.contains("error") {
                errors = errors.max(if key.contains("bps") {
                    y
                } else if key.contains("percent") {
                    y * 100.
                } else {
                    y * 10000.
                })
            } else if key.contains("p99")
                || m["quantile"] == "0.99"
                || key.contains("latency")
                || key.contains("duration")
            {
                p99 = p99.max(
                    y * if key.contains("seconds")
                        && !key.contains("milliseconds")
                        && !key.contains("microseconds")
                    {
                        1e6
                    } else if key.contains("_ms") || key.contains("milliseconds") {
                        1000.
                    } else {
                        1.
                    },
                )
            } else if key.contains("throughput") {
                throughput.insert(k, y);
            } else if key.contains("rps")
                || key.contains("request")
                || key.contains("traffic")
                || key == "null"
            {
                *traffic.entry(k).or_default() += y
            }
        }
    }
    if traffic.is_empty() {
        traffic.clone_from(&throughput)
    }
    if throughput.is_empty() {
        throughput.clone_from(&traffic)
    }
    if traffic.is_empty() {
        return Err("no usable request rate series".into());
    }
    let sample = |v: f64| v.round().clamp(1., 1000000.) as u64;
    let vals: Vec<_> = traffic.values().copied().map(sample).collect();
    let median = median(vals.clone());
    let peak = *vals.iter().max().unwrap();
    let start = vals[0];
    let end = *vals.last().unwrap();
    let step = traffic.keys().nth(1).map_or(1000000, |k| {
        k.saturating_sub(*traffic.keys().next().unwrap()) as u64
    });
    let duration = traffic
        .last_key_value()
        .unwrap()
        .0
        .saturating_sub(*traffic.first_key_value().unwrap().0) as u64;
    let duration = duration.saturating_add(step);
    let n = vals.len();
    let rising = vals
        .windows(2)
        .filter(|x| {
            if start < end {
                x[0] <= x[1]
            } else {
                x[0] >= x[1]
            }
        })
        .count();
    let pattern = if start.abs_diff(end) * 100 >= median * 30 && rising * 5 >= (n - 1) * 4 && n >= 2
    {
        out.shape = "Ramp".into();
        format!("ramp {start}rps {end}rps")
    } else if peak * 2 >= median * 3 {
        out.shape = "Spike".into();
        let hold = step
            .saturating_mul(vals.iter().filter(|&&x| x * 2 >= median * 3).count() as u64)
            .min(duration);
        format!("spike {median}rps {peak}rps hold {hold}us")
    } else {
        out.shape = "Constant".into();
        format!("constant {median}rps")
    };
    let limit = if p99 > 0. {
        (p99 * 1.25).ceil() as u64
    } else {
        100000
    };
    let err = ((errors * 1.25).ceil() as u64)
        .saturating_add(10)
        .min(10000);
    out.operation=format!("scenario observed {{\n  duration: {duration}us seed: 42\n  workload {path} {pattern}\n  assert p99 <= {limit}us\n  assert error_rate <= {}.{:02}%\n}}\n",err/100,err%100);
    let data = conc
        .iter()
        .filter_map(|(t, &n)| {
            Some(syssim_cal::Sample {
                concurrency: n,
                rps: *throughput.get(t)?,
                p50_us: 0.,
                p99_us: p99,
                ram_mb: 0.,
                err_rate: errors,
            })
        })
        .collect::<Vec<_>>();
    let mut nodes = i
        .nodes
        .iter()
        .filter(|x| matches!(x.kind, NodeKindIr::Service { .. }));
    if !data.is_empty() {
        let fit = syssim_cal::fit(&data)?;
        let node = nodes
            .clone()
            .find(|x| Some(&x.name) == service.as_ref())
            .or_else(|| nodes.next())
            .ok_or("USL needs service")?;
        out.profile += &format!(
            "  usl {} {{ alpha: {:.12} beta: {:.12} r_squared: {:.8} }}\n",
            node.name, fit.alpha, fit.beta, fit.r_squared
        )
    }
    Ok(())
}
pub fn ingest(infra: &str, otel: &str, prom: &str) -> R<Output> {
    syssim_ir::check_input(otel, false)?;
    syssim_ir::check_input(prom, false)?;
    let i = syssim_lang::compile(("infra", infra), None, None)?;
    let mut out = Output {
        shape: "Constant".into(),
        spans: 0,
        failed_spans: 0,
        calls: BTreeMap::new(),
        profile: "profile observed {\n  provenance: \"telemetry_ingested\"\n".into(),
        operation: String::new(),
    };
    if !otel.trim().is_empty() {
        traces(
            &i,
            &serde_json::from_str(otel).map_err(|e| e.to_string())?,
            &mut out,
        )?
    }
    let path = out
        .calls
        .keys()
        .next()
        .cloned()
        .or_else(|| i.endpoints.first().map(|x| x.path.clone()))
        .ok_or("infra needs route")?;
    if !prom.trim().is_empty() {
        metrics(
            &i,
            &serde_json::from_str(prom).map_err(|e| e.to_string())?,
            &mut out,
            &path,
        )?
    } else if otel.trim().is_empty() {
        return Err("supply traces or metrics".into());
    } else {
        out.operation =
            format!("scenario observed {{ duration: 10s workload {path} constant 1rps }}\n")
    }
    out.profile += "}\n";
    syssim_lang::compile(
        ("infra", infra),
        Some(("observed.prof", &out.profile)),
        Some(("observed.op", &out.operation)),
    )?;
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    const I: &str = include_str!("../../../examples/flash_sale/flash_sale.infra");
    #[test]
    fn otlp_overlap_operations_and_usl() {
        let o = ingest(
            I,
            include_str!("../../../examples/telemetry/otel_flash_sale.json"),
            include_str!("../../../examples/telemetry/prom_flash_sale.json"),
        )
        .unwrap();
        assert_eq!(o.spans, 108);
        assert_eq!(o.shape, "Spike");
        for key in [
            "cpu_cost: 290us",
            "redis_ops: 1 db_reads: 1 db_writes: 1",
            "Async orders -> events_queue",
            "usl orders",
        ] {
            assert!(o.profile.contains(key))
        }
    }
    #[test]
    fn range_shapes() {
        for (vals, expected) in [
            ([1, 2, 3], "Ramp"),
            ([5, 5, 5], "Constant"),
            ([1, 5, 1], "Spike"),
        ] {
            let values = vals
                .iter()
                .enumerate()
                .map(|(k, v)| (k, v.to_string()))
                .collect::<Vec<_>>();
            let doc = serde_json::json!({"data":{"result":[{"metric":{"__name__":"rps"},"values":values}]}});
            assert_eq!(ingest(I, "", &doc.to_string()).unwrap().shape, expected)
        }
        assert!(ingest(I, "{}", "").is_err());
        assert!(ingest(I, "", "").is_err());
    }
}
