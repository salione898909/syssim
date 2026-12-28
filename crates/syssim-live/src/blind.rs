//! Local, pre-registered holdout experiment. Fitting is complete before lock().
use super::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use syssim_cal::{calibrate, Probe};
use syssim_core::DbExecution;
use NodeKindIr::*;

#[derive(clap::Args)]
pub struct Options {
    pub infra: String,
    #[arg(long)]
    pub profile: String,
    pub op: String,
    #[arg(long)]
    target_url: String,
    #[arg(long,default_value="blind",value_parser=["blind","retrospective","UNWITNESSED_LOCAL_EXPERIMENT"])]
    run_kind: String,
    #[arg(long,default_value="v14.1",value_parser=["v14.1","v14","v13-audit"])]
    scoring_profile: String,
    #[arg(long, requires = "score_from_lock")]
    witness_url: Option<String>,
    #[arg(long,conflicts_with_all=["score_from_lock","lock_only","from_low"])]
    calibration_only: Option<String>,
    #[arg(long, requires = "lock_only")]
    from_low: Option<String>,
    /// Reconstruct pre-1.6.1 retrospective locks from archived healthy cohorts only.
    #[arg(long, requires = "from_low")]
    legacy_serial_db: bool,
    #[arg(long, requires = "score_from_lock")]
    commit_ref: Option<String>,
    /// Re-evaluate saved trials against their lock without contacting any server.
    #[arg(
        long,
        requires = "score_from_lock",
        conflicts_with = "fault_trigger_url"
    )]
    rescore: Option<String>,
    /// Write simulated high and fault deadline/DB events to JSON Lines.
    #[arg(long, conflicts_with = "lock_only")]
    trace_timeouts: Option<String>,
    #[arg(long)]
    form_file: Option<String>,
    #[arg(long, conflicts_with = "score_from_lock")]
    lock_only: bool,
    #[arg(long)]
    score_from_lock: Option<String>,
    #[arg(long,visible_alias="trials",value_parser=clap::value_parser!(u32).range(1..=100),default_value_t=1)]
    repeats: u32,
    #[arg(long,value_parser=clap::value_parser!(u32).range(1..=1000))]
    step_rps: Option<u32>,
    #[arg(long, value_delimiter = ',', default_value = "80,140,200")]
    low_rps: Vec<u32>,
    #[arg(long, default_value_t = 450)]
    high_rps: u32,
    #[arg(long, default_value_t = 900)]
    max_rps: u32,
    #[arg(long, requires = "fault_restore_url")]
    fault_trigger_url: Option<String>,
    #[arg(long, requires = "fault_trigger_url")]
    fault_restore_url: Option<String>,
    #[arg(long, default_value = "blind_prediction.lock.json")]
    lock_out: String,
    #[arg(long, default_value = "blind_calibrated.prof")]
    calibrated_prof: String,
    #[arg(long, default_value = "blind_test_report.json")]
    json: String,
    #[arg(long, default_value = "blind_test_report.md")]
    md: String,
    #[arg(long, default_value_t = 25.)]
    max_p99_delta_pct: f64,
    #[arg(long, default_value_t = 20.)]
    max_rps_delta_pct: f64,
}
pub(super) fn client(url: &str, method: &str) -> Result<Client> {
    let (host, path) = url
        .strip_prefix("http://")
        .and_then(|s| s.split_once('/'))
        .ok_or("use loopback HTTP with port and path")?;
    let addr: SocketAddr = host.replace("localhost:", "127.0.0.1:").parse()?;
    if !addr.ip().is_loopback() || addr.port() == 0 || !url.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("only local HTTP fixtures supported".into());
    }
    Ok(Client{addr,request:format!("{method} /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Length: 0\r\nConnection: keep-alive\r\n\r\n").into_bytes(),stop:Arc::new(AtomicBool::new(false))})
}
fn admin(c: &Client) -> bool {
    let Ok(mut stream) = connect(c.addr) else {
        return false;
    };
    let _ = stream
        .get_mut()
        .set_read_timeout(Some(Duration::from_secs(35)));
    exchange(&mut stream, &c.request).is_ok_and(|x| x.0)
}
struct Restore(Option<Client>);
impl Restore {
    fn restore(&mut self) -> Result<()> {
        if let Some(c) = &self.0 {
            if !admin(c) {
                return Err("restore failed. Check the local cache".into());
            }
        }
        self.0 = None;
        Ok(())
    }
}
impl Drop for Restore {
    fn drop(&mut self) {
        if let Err(e) = self.restore() {
            eprintln!("{e}")
        }
    }
}

#[derive(Serialize, Debug)]
struct Reading {
    ok_p50_us: u64,
    ok_p95_us: u64,
    ok_p99_us: u64,
    ok_count: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_offline_overhead_us: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    db_busy_us: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    db_zombie_slot_us: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    db_zombie_pct: Option<f64>,
    rps: u32,
    p50_us: u64,
    p95_us: u64,
    p99_us: u64,
    error_bps: u64,
    completed_rps: f64,
}
impl Reading {
    fn sustainable(&self) -> bool {
        self.error_bps <= 100
            && self.p99_us <= 50000
            && self.completed_rps >= self.rps as f64 * 0.95
    }
}
fn probe(c: &Client, rate: u32, seconds: u32, batch: u32) -> Result<Reading> {
    let workers = if batch == 0 { 40 } else { batch as usize };
    let batch = batch.max(1);
    let schedule = (0..rate * seconds)
        .map(|i| (i / batch * batch) as u64 * 1000000 / rate as u64)
        .collect::<Vec<_>>();

    let (h, bad, elapsed, ok) = c.bench(&schedule, workers)?;
    if h.is_empty() {
        return Err("no HTTP attempts recorded".into());
    }
    Ok(Reading {
        ok_count: ok.len(),
        ok_p50_us: ok.value_at_quantile(0.5),
        ok_p95_us: ok.value_at_quantile(0.95),
        ok_p99_us: ok.value_at_quantile(0.99),
        rps: rate,
        db_busy_us: None,
        cache_offline_overhead_us: None,
        db_zombie_slot_us: None,
        db_zombie_pct: None,
        p50_us: h.value_at_quantile(0.5),
        p95_us: h.value_at_quantile(0.95),
        p99_us: h.value_at_quantile(0.99),
        error_bps: bad as u64 * 10000 / h.len(),
        completed_rps: h.len() as f64 / elapsed.max(seconds as f64),
    })
}
fn predict(
    execution: DbExecution,
    i: &SysSimIr,
    rate: u32,
    seconds: u32,
    outage: bool,
) -> Result<Reading> {
    predict_observed(execution, i, rate, seconds, outage, |_| {})
}
fn predict_observed(
    execution: DbExecution,
    i: &SysSimIr,
    rate: u32,
    seconds: u32,
    outage: bool,
    mut observe: impl FnMut(syssim_core::Observation),
) -> Result<Reading> {
    let mut s = i.scenarios[0].clone();
    s.duration_us = seconds as u64 * 1000000;
    s.workloads[0] = WorkloadIr {
        target: s.workloads[0].target,
        rps: rate,
        ..Default::default()
    };
    if outage {
        let cache = i
            .nodes
            .iter()
            .find(|n| matches!(n.kind, Redis { .. }))
            .ok_or("fault mode requires a cache")?;
        s.chaos_events.push(ChaosEventIr {
            target: cache.id,
            fault: Fault::Kill,
            end: if cache.policy.outage_mode == syssim_ir::OutageMode::FailClosed {
                u64::MAX
            } else {
                s.duration_us
            },
            ..Default::default()
        })
    }
    let mut ok = Histogram::<u64>::new(3)?;
    let r = syssim_core::run_with_db_execution(
        i,
        &s,
        s.seed,
        syssim_core::DEFAULT_MAX_INFLIGHT,
        execution,
        |e| {
            if e.event == "success" {
                let _ = ok.record(e.at_us - e.start_us);
            }
            observe(e)
        },
    )?;
    Ok(Reading {
        ok_count: ok.len(),
        ok_p50_us: ok.value_at_quantile(0.5),
        ok_p95_us: ok.value_at_quantile(0.95),
        ok_p99_us: ok.value_at_quantile(0.99),
        rps: rate,
        db_busy_us: Some(r.db_busy_us),
        cache_offline_overhead_us: Some(r.cache_offline_overhead_us),
        db_zombie_slot_us: Some(r.db_zombie_slot_us),
        db_zombie_pct: Some(r.db_zombie_pct),
        p50_us: r.p50_us,
        p95_us: r.p95_us,
        p99_us: r.p99_us,
        error_bps: r.error_rate_bps,
        completed_rps: r.requests as f64 / seconds as f64,
    })
}
fn fit_low(ir: &mut SysSimIr, low: &[Probe]) -> Result<String> {
    let endpoint = &mut ir.endpoints[ir.scenarios[0].workloads[0].target as usize];
    let mut overhead = 0;
    let mut service = None;
    let mut services = 0;
    for step in &endpoint.steps {
        if !matches!(step.call, Call::Sync) {
            continue;
        }
        if let Some(l) = step.link {
            overhead += ir.links[l as usize].base_latency_us
        }
        let node = &ir.nodes[step.node as usize];
        overhead += match node.kind {
            Service { .. } => {
                service.get_or_insert(node.id);
                services += 1;
                node.engine.spec.as_ref().map_or(0, |s| s.base_latency_us)
            }
            Redis {
                base_latency_us, ..
            } => base_latency_us * endpoint.redis_ops as u64,
            PostgresCluster { max_iops, .. } => 1000000 / max_iops as u64,
            ExternalApi {
                base_latency_us, ..
            } => base_latency_us,
            ObjectStore { get_latency_us, .. } => get_latency_us,
            Cdn {
                edge_latency_us, ..
            } => edge_latency_us,
            _ => 0,
        };
    }
    let fit = calibrate(low, overhead)?;
    let node = &mut ir.nodes[service.ok_or("missing calibration service")? as usize];
    let u = fit.usl;
    // Do not extrapolate curvature below a pre-specified 5% noise floor.
    let spread = low.iter().map(|x| x.p50_us).max().unwrap() as f64
        / low.iter().map(|x| x.p50_us).min().unwrap() as f64;
    let identified = spread >= 1.05 && u.r_squared >= 0.9;
    node.usl_alpha = if identified { u.alpha as f32 } else { 0. };
    node.usl_beta = if identified { u.beta as f32 } else { 0. };
    endpoint.cpu_cost_us = (fit.cpu_cost_us / services).max(1);
    endpoint.service_sigma = fit.service_sigma as f32;
    endpoint.base_err_bps = fit.base_err_bps;
    ir.provenance = "empirical_calibrated".into();
    let rates = low.iter().map(|p| p.rps).collect::<Vec<_>>();
    Ok(format!(
        r#"profile calibrated {{
  provenance: "empirical_calibrated"
  # calibrated_at_rps {rates:?}
  # r_squared {} raw_alpha {} raw_beta {} contention_identified {identified}
  usl {} {{ alpha: {} beta: {} r_squared: {} }}
  endpoint {} {{
    cpu_cost: {}us service_sigma: {} base_err_bps: {}
    ram_alloc: {}B ram_leak_on_err: {}B payload_in: {}B payload_out: {}B
    redis_ops: {} db_reads: {} db_writes: {}
  }}
}}
"#,
        u.r_squared,
        u.alpha,
        u.beta,
        node.name,
        node.usl_alpha,
        node.usl_beta,
        u.r_squared,
        endpoint.path,
        endpoint.cpu_cost_us,
        endpoint.service_sigma,
        endpoint.base_err_bps,
        endpoint.ram_alloc_bytes,
        endpoint.ram_leak_on_err_bytes,
        endpoint.payload_in_bytes,
        endpoint.payload_out_bytes,
        endpoint.redis_ops,
        endpoint.db_reads,
        endpoint.db_writes
    ))
}
pub fn hash(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}
fn write(path: &str, data: &[u8]) -> io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(data)?;
    file.sync_all()
}
fn capacity(rows: &[Reading]) -> u32 {
    rows.iter()
        .take_while(|r| r.sustainable())
        .last()
        .map_or(0, |r| r.rps)
}
pub fn run(mut ir: SysSimIr, mut o: Options) -> Result<bool> {
    let strict = o.scoring_profile == "v14.1";
    let v14 = strict || o.scoring_profile == "v14";
    if v14 {
        if o.step_rps.is_some_and(|x| x != 25) || o.max_p99_delta_pct != 25. {
            return Err("v14 profiles require a 25 RPS step and 25 percent p99 limit".into());
        }
        o.step_rps = Some(25);
    }
    let rates = &o.low_rps;
    if !(3..=8).contains(&rates.len())
        || rates[0] < 10
        || rates.windows(2).any(|p| p[0] >= p[1])
        || o.max_rps > 1000
        || o.max_rps <= o.high_rps
        || rates[rates.len() - 1] >= o.high_rps
        || rates[rates.len() - 1] as u64 * 100 > o.max_rps as u64 * 35
        || ![o.max_p99_delta_pct, o.max_rps_delta_pct]
            .iter()
            .all(|x| (0.0..=100.).contains(x))
    {
        return Err(
            "expected 3-8 ascending low rates, low < high < max <= 1000, low <= 35% of max".into(),
        );
    }
    if ir.scenarios.len() != 1
        || ir.scenarios[0].workloads.len() != 1
        || !ir.scenarios[0].chaos_events.is_empty()
    {
        return Err("provide one fault-free scenario with one workload".into());
    }
    let path = o.score_from_lock.as_ref().unwrap_or(&o.lock_out);
    let sidecar = format!("{path}.sha256");
    let mut paths = vec![
        &sidecar,
        &o.infra,
        &o.profile,
        &o.op,
        path,
        if o.score_from_lock.is_some() {
            &o.lock_out
        } else {
            &o.calibrated_prof
        },
        &o.md,
        &o.json,
    ];
    if o.score_from_lock.is_some() {
        paths.remove(5);
    }
    paths.extend(o.rescore.iter());
    paths.extend(o.calibration_only.iter());
    paths.extend(o.from_low.iter());
    paths.extend(o.trace_timeouts.iter());
    paths.extend(o.form_file.iter());
    if paths.iter().collect::<std::collections::HashSet<_>>().len() != paths.len() {
        return Err("use distinct input and output paths".into());
    }
    let mut c = client(
        &o.target_url,
        if o.form_file.is_some() { "POST" } else { "GET" },
    )?;
    if let Some(file) = &o.form_file {
        let data = fs::read(file)?;
        if data.len() > 65536 {
            return Err("form too large".into());
        }
        c.request = String::from_utf8(c.request)?
            .replace(
                "Content-Length: 0",
                &format!(
                    "Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}",
                    data.len()
                ),
            )
            .into_bytes();
        c.request.extend(data);
    }
    cancel(&c)?;
    let trigger = o
        .fault_trigger_url
        .as_ref()
        .map(|x| client(x, "POST"))
        .transpose()?;
    let reset = o
        .fault_restore_url
        .as_ref()
        .map(|x| client(x, "POST"))
        .transpose()?;
    let execution = if o.legacy_serial_db {
        if o.run_kind != "retrospective" {
            return Err("legacy serial DB is retrospective only".into());
        }
        DbExecution::ArchivedSerial
    } else {
        DbExecution::Parallel
    };
    let model = if o.score_from_lock.is_some() {
        ir
    } else {
        println!("1/4 Low-load calibration only");
        let low = if let Some(path) = &o.from_low {
            let rows: Vec<Probe> = serde_json::from_slice(&fs::read(path)?)?;
            if rows.len() != rates.len()
                || rows.iter().enumerate().any(|(j, r)| {
                    r.rps != rates[j]
                        || r.concurrency != j as u32 + 1
                        || r.err_bps > 100
                        || r.p99_us > 50000
                })
            {
                return Err("invalid low cohorts".into());
            }
            rows
        } else {
            let _warmup = probe(&c, 20, 1, 1)?;
            let mut low = vec![];
            for (j, &rate) in rates.iter().enumerate() {
                let batch = j as u32 + 1;
                let r = probe(&c, rate, 3, batch)?;
                if r.ok_count == 0 {
                    return Err("no successful HTTP responses".into());
                }
                if !r.sustainable() {
                    return Err("low-load probe already violates SLA. Reduce --low-rps".into());
                }
                low.push(Probe {
                    rps: rate,
                    concurrency: batch,
                    p50_us: r.p50_us,
                    p95_us: r.p95_us,
                    p99_us: r.p99_us,
                    err_bps: r.error_bps as u32,
                })
            }
            low
        };
        let profile = fit_low(&mut ir, &low)?;
        write(&o.calibrated_prof, profile.as_bytes())?;
        if let Some(path) = &o.calibration_only {
            write(path, &serde_json::to_vec_pretty(&low)?)?;
            return Ok(true);
        }
        let ir = syssim_lang::compile_documents(
            &syssim_lang::open(o.infra.as_ref())?,
            Some(&syssim_lang::open(o.calibrated_prof.as_ref())?),
            Some(&syssim_lang::open(o.op.as_ref())?),
        )?;
        let step = o.step_rps.unwrap_or(50);
        let first = if o.step_rps.is_some() {
            o.high_rps / step * step
        } else {
            rates[rates.len() - 1].div_ceil(step) * step
        };
        if first == 0 || first + step > o.max_rps {
            return Err("grid too coarse".into());
        }
        let grid = (first..=o.max_rps)
            .step_by(step as usize)
            .collect::<Vec<_>>();
        let high = predict(execution, &ir, o.high_rps, 3, false)?;
        let seconds = if o.step_rps.is_some() { 1 } else { 2 };
        let sweep = grid
            .iter()
            .map(|&x| predict(execution, &ir, x, seconds, false))
            .collect::<Result<Vec<_>>>()?;
        let fault = (trigger.is_some()
            || (o.lock_only && ir.nodes.iter().any(|n| matches!(n.kind, Redis { .. }))))
        .then_some(())
        .map(|_| predict(execution, &ir, o.high_rps, 3, true))
        .transpose()?;
        let predicted = capacity(&sweep);
        let mut lock = json!({"protocol":"syssim-blind-v2","request_sha256":hash(&c.request),"created_utc":utc()?,"step_rps":step,"target":o.target_url,"low":low,"profile_sha256":hash(profile.as_bytes()),"model_sha256":hash(&ir.binary()?),"seed":ir.scenarios[0].seed,"high":high,"fault":fault,"sweep":sweep,"max_sustainable_rps":predicted,"sla":{"max_error_bps":100,"max_p99_us":50000,"min_delivery_pct":95},"limits_pct":[o.max_p99_delta_pct,o.max_rps_delta_pct],"seconds":{"high":3,"sweep":seconds,"fault":3}});
        lock["scoring_policy"] = policy(&o.scoring_profile);
        lock["run_kind"] = json!(o.run_kind);
        if execution == DbExecution::Parallel {
            lock["db_execution"] = json!("host_parallel_v1");
        }
        lock["prediction_sha256"] = json!(hash(&serde_json::to_vec(&lock)?));
        let bytes = serde_json::to_vec_pretty(&lock)?;
        write(&o.lock_out, &bytes)?;
        let digest = hash(&bytes);

        write(&sidecar, format!("{digest}\n").as_bytes())?;
        println!("2/4 Predictions locked SHA-256 {digest}");
        io::stdout().flush()?;
        if o.lock_only {
            return Ok(true);
        }
        ir
    };
    let bytes = fs::read(path)?;
    let digest = hash(&bytes);
    let lock: serde_json::Value = serde_json::from_slice(&bytes)?;
    let mut payload = lock.clone();
    let committed = payload
        .as_object_mut()
        .ok_or("invalid lock")?
        .remove("prediction_sha256")
        .ok_or("missing prediction digest")?;
    let profile = if o.score_from_lock.is_some() {
        &o.profile
    } else {
        &o.calibrated_prof
    };
    let legacy = lock["high"].get("ok_count").is_none();
    if legacy && o.rescore.is_none() {
        return Err("historical locks require offline rescore".into());
    }
    let historical = lock["fault"].get("cache_offline_overhead_us").is_none()
        && lock["high"].get("cache_offline_overhead_us").is_none();
    if historical && (v14 || o.rescore.is_none()) {
        return Err("historical locks require --scoring-profile v13-audit and --rescore".into());
    }
    let model_hash = if historical {
        hash(&model.audit_binary(legacy)?)
    } else {
        hash(&model.binary()?)
    };
    let verify = || -> Result<()> {
        if hash(&fs::read(path)?) != digest
            || fs::read_to_string(&sidecar)?.trim() != digest
            || lock["profile_sha256"] != hash(&fs::read(profile)?)
            || lock["model_sha256"] != model_hash
            || lock["request_sha256"] != hash(&c.request)
            || lock["target"] != o.target_url
            || lock["protocol"] != "syssim-blind-v2"
            || committed != hash(&serde_json::to_vec(&payload)?)
        {
            return Err("commitment changed or inputs differ".into());
        }
        Ok(())
    };
    verify()?;
    let num = |v: &serde_json::Value| {
        v.as_u64()
            .filter(|x| (1..=1000).contains(x))
            .map(|n| n as u32)
            .ok_or("invalid locked rate")
    };
    let step = num(&lock["step_rps"])?;
    let high = num(&lock["high"]["rps"])?;
    let grid = lock["sweep"]
        .as_array()
        .ok_or("missing sweep")?
        .iter()
        .map(|x| num(&x["rps"]))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let seconds = num(&lock["seconds"]["sweep"])?;
    if !matches!(seconds, 1 | 2)
        || grid.len() < 2
        || grid.windows(2).any(|w| w[0] + step != w[1])
        || o.step_rps.is_some_and(|s| s != step)
        || (o.rescore.is_none() && trigger.is_some() == lock["fault"].is_null())
    {
        return Err("grid or fault mode differs from lock".into());
    }
    let low = num(lock["low"]
        .as_array()
        .and_then(|x| x.last())
        .and_then(|x| x.get("rps"))
        .ok_or("missing calibration")?)?;
    let retrospective = legacy
        || o.rescore.is_some()
        || o.run_kind == "retrospective"
        || lock["run_kind"] == "retrospective";
    const LOCAL: &str = "UNWITNESSED_LOCAL_EXPERIMENT";
    let local = lock["run_kind"] == LOCAL || o.run_kind == LOCAL;
    if local && o.witness_url.is_some() {
        return Err("Local experiments cannot be witnessed".into());
    }
    let kind = if local {
        LOCAL
    } else if retrospective {
        "retrospective"
    } else {
        "blind"
    };
    // A different scoring policy is permitted only on saved v14 observations.
    let comparison = strict && o.rescore.is_some() && lock["scoring_policy"] == policy("v14");
    if !legacy && !comparison && lock["scoring_policy"] != policy(&o.scoring_profile) {
        return Err("unsupported scoring policy".into());
    }
    let replay_mode = match lock.get("db_execution") {
        Some(v) if v == "host_parallel_v1" => DbExecution::Parallel,
        None if o.rescore.is_some() => DbExecution::ArchivedSerial,
        _ => return Err("unknown DB execution mode or historical lock without --rescore".into()),
    };
    let mut trace = Vec::new();
    let mut evidence = json!({});
    for phase in ["high", "fault"] {
        if lock[phase].is_null() {
            continue;
        }
        let mut events = Vec::new();
        let replay = predict_observed(replay_mode, &model, high, 3, phase == "fault", |e| {
            events.push(e)
        })?;
        let mut reading = serde_json::to_value(replay)?;
        if historical {
            reading
                .as_object_mut()
                .ok_or("bad reading")?
                .remove("cache_offline_overhead_us");
        }
        let zombie = reading["db_zombie_pct"].clone();
        if legacy {
            reading
                .as_object_mut()
                .ok_or("invalid reading")?
                .retain(|k, _| !k.starts_with("ok_") && !k.starts_with("db_"));
        }
        if reading != lock[phase] {
            return Err("replay does not reproduce committed prediction".into());
        }
        evidence[phase] = attribution(&events, &lock[phase])?;
        evidence[phase]["db_zombie_pct"] = zombie;
        if o.trace_timeouts.is_some() {
            for event in events {
                serde_json::to_writer(&mut trace, &json!({"phase":phase,"event":event}))?;
                trace.push(b'\n');
            }
        }
    }
    let mut trials = vec![];
    let mut source_hash = None;
    let mut misses = vec![];
    let mut valid = true;
    if let Some(file) = &o.rescore {
        let raw = fs::read(file)?;
        source_hash = Some(hash(&raw));
        let original: serde_json::Value = serde_json::from_slice(&raw)?;
        if original["prediction"] != lock
            || original["lock_sha256"] != digest
            || original["verified"] != true
        {
            return Err("report and commitment differ".into());
        }
        trials = original["trials"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or("missing trials")?
            .clone();
    } else {
        for j in 1..=o.repeats {
            println!("3/4 Holdout {j} of {}", o.repeats);
            verify()?;
            let actual = probe(&c, high, 3, 0)?;
            let mut observed = vec![];
            for &rate in &grid {
                let row = probe(&c, rate, seconds, 0)?;
                let ok = row.sustainable();
                observed.push(row);
                if !ok {
                    break;
                }
            }
            let measured = capacity(&observed);
            let outage = if let Some(t) = &trigger {
                let mut guard = Restore(reset.as_ref().map(|x| Client {
                    addr: x.addr,
                    request: x.request.clone(),
                    stop: x.stop.clone(),
                }));
                if !admin(t) {
                    return Err("fault trigger failed".into());
                }
                let reading = probe(&c, high, 3, 0)?;
                guard.restore()?;
                Some(reading)
            } else {
                None
            };
            verify()?;
            trials.push(
            json!({"high":actual,"sweep":observed,"max_sustainable_rps":measured,"fault":outage}),
        );
        }
    }
    for (index, trial) in trials.iter().enumerate() {
        let j = index + 1;
        for phase in ["high", "fault"] {
            if lock[phase].is_null() && trial[phase].is_null() {
                continue;
            }
            let x = &trial[phase];
            if !legacy
                && ["ok_count", "ok_p50_us", "ok_p95_us", "ok_p99_us"]
                    .iter()
                    .any(|k| x[k].as_u64().is_none())
            {
                return Err("success-only metrics missing".into());
            }
            if x["rps"] != high
                || x["error_bps"].as_u64().is_none_or(|b| b > 10000)
                || ["p50_us", "p95_us", "p99_us"]
                    .iter()
                    .any(|k| x[k].as_u64().is_none())
            {
                return Err("invalid trial reading".into());
            }
        }
        let measured = trial["max_sustainable_rps"]
            .as_u64()
            .filter(|&x| x <= 1000)
            .ok_or("invalid capacity")? as u32;
        if low * 100 > measured * 35
            || measured >= *grid.last().unwrap()
            || lock["max_sustainable_rps"] == *grid.last().unwrap()
            || lock["max_sustainable_rps"] == 0
        {
            valid = false;
            misses.push(format!(
                "Trial {j} invalid. Capacity not bracketed or low load exceeded 35%."
            ));
        }
    }
    verify()?;
    if let Some(file) = &o.trace_timeouts {
        write(file, &trace)?
    }
    let mut md=format!("# Blind validation • {} trials\n\nLocked {} UTC · SHA-256 `{digest}`\n\nHoldout {high} RPS. Capacity grid step_rps = {step} (±{step} RPS). Last passing point before p99 exceeds 50 ms, errors exceed 1% or delivery drops below 95%.\n\nPhase | Metric | Prediction | Median | Min–max | Spread % | Median delta | Worst absolute delta | Verdict\n---|---|---:|---:|---:|---:|---:|---:|---\n",trials.len(),lock["created_utc"]);
    if retrospective {
        md = md.replace(
            "# Blind validation",
            "# Retrospective validation (NOT A BLIND TEST)",
        );
    }
    let commit = o
        .commit_ref
        .as_deref()
        .unwrap_or("local_unlocked_timestamp");
    md = md.replace(
        "Holdout ",
        &format!(
            "Commit reference `{}` (operator supplied).\n\nHoldout ",
            commit.replace(['\n', '\r', '`'], " ")
        ),
    );
    let witness = o.witness_url.as_deref().unwrap_or("none");
    if v14 {
        md = md.replace(
            "Holdout ",
            &format!(
                "Scoring {} · Witness `{witness}` (operator supplied)\n\nHoldout ",
                o.scoring_profile
            ),
        );
    }
    let mut details = String::new();
    if strict {
        details.push_str("\nAt 100 bps observed or above, predicting half or less fails independently of the band.\n");
        if comparison {
            details.push_str("\nRetrospective comparison of a v14 lock under v14.1. Original verdict preserved.\n");
        }
    }
    let mut scores = vec![];
    let mut pass = valid;
    for (phase, label) in [
        ("high", "High"),
        ("capacity", "Capacity"),
        ("fault", "Cache offline"),
    ] {
        let cap = phase == "capacity";
        if phase == "fault" && lock[phase].is_null() {
            continue;
        }
        for metric in if cap {
            vec!["max_sustainable_rps"]
        } else if legacy {
            vec!["p50_us", "p95_us", "p99_us", "error_bps"]
        } else {
            vec![
                "p50_us",
                "p95_us",
                "p99_us",
                "ok_p50_us",
                "ok_p95_us",
                "ok_p99_us",
                "error_bps",
            ]
        } {
            let get = |v: &serde_json::Value| {
                if cap { &v[metric] } else { &v[phase][metric] }
                    .as_f64()
                    .unwrap()
            };
            if metric.starts_with("ok_")
                && (lock[phase]["ok_count"].as_u64().unwrap_or(0) < 50
                    || trials
                        .iter()
                        .any(|x| x[phase]["ok_count"].as_u64().unwrap_or(0) < 50))
            {
                if lock[phase]["ok_count"] == 0 || trials.iter().any(|x| x[phase]["ok_count"] == 0)
                {
                    scores.push(json!({"phase":phase,"metric":metric,"status":"CENSORED","reason":"zero successes"}));
                    md += &format!(
                        "{label} | {metric} | - | - | - | - | - | - | CENSORED (zero successes)\n"
                    );
                    continue;
                }
                scores.push(json!({"phase":phase,"metric":metric,"status":"INSUFFICIENT_OK"}));
                md += &format!("{label} | {metric} | - | - | - | - | - | - | INSUFFICIENT_OK\n");
                continue;
            }
            let p = get(&lock);
            let mut values = trials.iter().map(get).collect::<Vec<_>>();
            let is_error = metric == "error_bps";
            let censored = evidence[phase]["censored"][metric] == true;
            let limit = if is_error {
                ERROR_PP
            } else {
                lock["limits_pct"][usize::from(cap)]
                    .as_f64()
                    .ok_or("invalid limits")?
            };
            let delta = |a: f64| {
                if is_error {
                    (p - a) / 100.
                } else {
                    100. * (p - a) / a.max(1.)
                }
            };
            let unit = if is_error { " pp" } else { "%" };
            let mut worst = 0f64;
            for (k, &a) in values.iter().enumerate() {
                let err = delta(a).abs();
                worst = worst.max(err);
                if err > limit && !(v14 && is_error) {
                    misses.push(format!("Trial {} {label} {metric} predicted {p}, observed {a} ({err:.3}{unit} absolute deviation).",k+1))
                }
            }
            values.sort_by(f64::total_cmp);
            let n = values.len();
            let med = (values[n / 2] + values[(n - 1) / 2]) / 2.;
            let (min, max) = (values[0], values[n - 1]);
            let spread = 100. * (max - min) / med.max(1.);
            let gate = (is_error && v14).then(|| assess_errors(p, med, &values, strict));
            let status = if let Some(g) = &gate {
                details+=&format!("\n{label} error limit at median {} bps, median margin {:+.2} bps, tightest trial margin {:+.2} bps. {}\n",g.limit,g.margin,g.worst,g.reason());
                if g.pass() {
                    "PASS"
                } else {
                    misses.push(format!(
                        "{label} error gate failed. Minimum margin {:.2} bps {}",
                        g.worst.min(g.margin),
                        g.reason()
                    ));
                    "FAIL"
                }
            } else if cap && !legacy && values.iter().any(|a| (a - p).abs() > step as f64) {
                misses.push(format!(
                    "Capacity outside ±{step} RPS, observed {min}–{max} RPS."
                ));
                "FAIL"
            } else {
                verdict(metric, cap, censored, delta(med).abs(), worst, limit)
            };
            if status == "FAIL" {
                pass = false;
            }
            let resolution = format!("within 1 step (±{step} RPS)");
            let d = if cap && p == med {
                resolution.clone()
            } else {
                format!("{:+.3}{unit}", delta(med))
            };
            let w = if cap && worst == 0. {
                resolution
            } else {
                format!("{worst:.3}{unit}")
            };
            md+=&format!("{label} | {metric} | {p} | {med} | {min}–{max} | {spread:.2} | {d} | {w} | {status}\n");
            let mut row = json!({"phase":phase,"metric":metric,"prediction":p,"median":med,"min":min,"max":max,"spread_pct":spread,"status":status});
            if is_error {
                row["median_delta_pp"] = json!(delta(med));
                row["worst_case_delta_pp"] = json!(worst);
                if let Some(g) = gate {
                    row["gate"] = json!(g);
                } else {
                    row["limit_pp"] = json!(limit);
                }
            } else {
                row["median_delta_pct"] = json!(delta(med));
                row["worst_case_delta_pct"] = json!(worst);
            }
            scores.push(row);
        }
    }
    let status = |metric: &str| {
        scores
            .iter()
            .find(|r| r["metric"] == metric && r["phase"] == "fault")
            .and_then(|r| r["status"].as_str())
            .unwrap_or("")
    };
    let min_ok = trials
        .iter()
        .map(|t| t["fault"]["ok_count"].as_u64().unwrap_or(0))
        .chain([lock["fault"]["ok_count"].as_u64().unwrap_or(0)])
        .min()
        .unwrap_or(0);
    let via = v14
        && via_ok(
            min_ok,
            status("p99_us"),
            status("ok_p99_us"),
            status("error_bps"),
        );
    if v14 && status("p99_us") == "CENSORED" {
        details += &format!(
            "\nCache offline p99_us: CENSORED · ok_p99_us: {} · minimum successes {} · {}\n",
            status("ok_p99_us"),
            min_ok,
            if via {
                "PASS (via ok_p99 + error gate)"
            } else {
                "No substitute pass"
            }
        );
    }
    let incomplete = scores.iter().any(|r| {
        r["metric"] == "p99_us" && r["status"] == "CENSORED" && !(via && r["phase"] == "fault")
            || r["metric"] == "ok_p99_us"
                && (r["status"] == "INSUFFICIENT_OK" || r["status"] == "CENSORED")
    });
    let outcome = if !valid {
        "INVALID"
    } else if !pass {
        "FAIL"
    } else if incomplete {
        "INCONCLUSIVE"
    } else {
        "PASS"
    };
    pass = outcome == "PASS";
    if v14 {
        md+=&format!("\n**{outcome}**\n{details}\n## Known Misses & Scope\n\nError limits use each observation independently. Healthy zero allows 100 bps. Otherwise use half rounded to nearest, bounded to 200–1000 bps. A zero prediction at 100 bps observed or above always fails. CENSORED earns no latency credit.\n");
    } else {
        md+=&format!("\n**{outcome}**\n\n## Known Misses & Scope\n\nBoth median and worst absolute error-rate differences must be within 10 percentage points (1,000 basis points) in each phase. Latency and capacity deltas are relative. CENSORED means deadline failures occupy the simulated quantile bucket and reach that rank. It provides no latency accuracy credit. A censored p99 alone makes the result inconclusive. Live percentiles mix successes and failures. All trials share one local fixture and calibration.\n");
    }
    if !legacy {
        md+="\nSuccess-only percentiles use HTTP 2xx or simulated successes. Each side needs at least 50 successes per trial. Capacity requires every trial within one step.\n";
        for phase in ["high", "fault"] {
            if !lock[phase].is_null() {
                md+=&format!("\n{phase} simulated DB busy {} us, doomed {} us ({:.4}%). Success count predicted {}, measured {:?}.\n",lock[phase]["db_busy_us"],lock[phase]["db_zombie_slot_us"],lock[phase]["db_zombie_pct"].as_f64().unwrap_or_default(),lock[phase]["ok_count"],trials.iter().filter_map(|x|x[phase]["ok_count"].as_u64()).collect::<Vec<_>>());
            }
        }
    }
    if legacy {
        md+="\nThe error gate and censoring rule were added after the original commitment. This is a retrospective assessment, with the original predictions unchanged.\n"
    }
    if let Some(sha) = &source_hash {
        md += &format!("\nSaved observations SHA-256 `{sha}`. No new HTTP requests.\n");
    }
    if misses.is_empty() {
        md += "\nNo out-of-tolerance trials.\n"
    }
    for miss in &misses {
        md += &format!("\n- {miss}")
    }
    if local {
        md = format!("# {LOCAL}\n\n{md}");
    }
    let report = json!({"scoring_profile":o.scoring_profile,"fault_via_ok":via,"run_kind":kind,"lock_provenance":{"witness_url":o.witness_url,"lock_sha256":digest,"locked_at_utc":lock["created_utc"],"commit_ref":commit},"outcome":outcome,"scoring_policy":policy(&o.scoring_profile),"retrospective":retrospective,"source_sha256":source_hash,"deadline_evidence":evidence,"lock_sha256":digest,"verified":true,"pass":pass,"valid":valid,"scores":scores,"live":trials[0],"trials":trials,"prediction":lock,"step_rps":step,"known_misses":misses});
    write(&o.json, &serde_json::to_vec_pretty(&report)?)?;
    write(&o.md, md.as_bytes())?;
    println!("4/4 {md}");
    Ok(pass)
}
pub fn utc() -> Result<String> {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    let mut days = t / 86400;
    let mut y = 1970;
    let leap = |y: u64| u64::from(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0));
    while days >= 365 + leap(y) {
        days -= 365 + leap(y);
        y += 1
    }
    for (m, d) in [31, 28 + leap(y), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        .into_iter()
        .enumerate()
    {
        if days < d {
            return Ok(format!(
                "{y}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
                m + 1,
                days + 1,
                t / 3600 % 24,
                t / 60 % 60,
                t % 60
            ));
        }
        days -= d;
    }
    Err("invalid clock".into())
}

const ERROR_PP: f64 = 10.;
fn policy(profile: &str) -> serde_json::Value {
    if profile == "v14.1" {
        let mut spec = policy("v14");
        spec["profile"] = json!(profile);
        spec["spec_sha256"] = json!(hash(include_bytes!("../../../docs/SCORING_SPEC_V14_1.md")));
        spec["severe_underprediction"] = json!("obs >= 100 && 2 * pred <= obs");
        return spec;
    }
    if profile == "v14" {
        return json!({"profile":"v14","spec_sha256":hash(include_bytes!("../../../docs/SCORING_SPEC_V14.md")),"error_bps":"zero observed 100, otherwise clamp(round(obs/2),200,1000)","missed_outage_bps":100,"error_aggregation":"median_and_each_trial","capacity_step_rps":25,"minimum_ok":50,"censored_fault_min_ok":100,"p99_limits_pct":[25,35],"censoring":"deadline_hdr_rank_v1"});
    }
    json!({"minimum_ok":50,"capacity_steps":1,"ok_p99_gated":true,"error_limit_pp":ERROR_PP,"error_aggregation":"median_and_worst","censoring":"deadline_hdr_rank_v1","censored_p99":"inconclusive_unless_failed"})
}
fn verdict(
    metric: &str,
    cap: bool,
    censored: bool,
    median: f64,
    worst: f64,
    limit: f64,
) -> &'static str {
    if censored {
        return "CENSORED";
    }
    let worst_limit = if metric == "error_bps" {
        limit
    } else if cap || metric == "p99_us" || metric == "ok_p99_us" {
        limit + 10.
    } else {
        return "INFO";
    };
    if median <= limit && worst <= worst_limit {
        "PASS"
    } else {
        "FAIL"
    }
}
fn attribution(
    events: &[syssim_core::Observation],
    prediction: &serde_json::Value,
) -> Result<serde_json::Value> {
    let hdr = Histogram::<u64>::new_with_bounds(1, 1 << 56, 3)?;
    let completed: Vec<_> = events
        .iter()
        .filter(|e| matches!(e.event, "success" | "deadline" | "other_error"))
        .map(|e| {
            (
                hdr.highest_equivalent(e.at_us - e.start_us),
                e.event == "deadline",
            )
        })
        .collect();
    let mut result = json!({"requests":completed.len(),"deadline_failures":completed.iter().filter(|x|x.1).count(),"censored":{}});
    for (key, q) in [("p50_us", 50), ("p95_us", 95), ("p99_us", 99)] {
        let bucket = prediction[key]
            .as_u64()
            .ok_or("missing predicted quantile")?;
        let rank = (completed.len() * q).div_ceil(100);
        let below = completed.iter().filter(|x| x.0 < bucket).count();
        let pins = completed.iter().filter(|x| x.0 == bucket && x.1).count();
        result["censored"][key] = json!(below < rank && below + pins >= rank);
        result[key] = json!({"rank":rank,"below_bucket":below,"deadline_in_bucket":pins});
    }
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn absolute_error_bound() {
        assert_eq!(
            verdict("error_bps", false, false, 10., 10., ERROR_PP),
            "PASS"
        );
        assert_eq!(
            verdict("error_bps", false, false, 0., 10.01, ERROR_PP),
            "FAIL"
        );
        assert_eq!(
            verdict("error_bps", false, false, 41.985, 42.64, ERROR_PP),
            "FAIL"
        );
    }
    #[test]
    fn deadline_is_not_latency_accuracy() {
        assert_eq!(verdict("p99_us", false, true, 0., 0., 25.), "CENSORED");
        assert_eq!(verdict("p99_us", false, false, 0., 0., 25.), "PASS");
    }
}

#[derive(Serialize)]
struct ErrorGate {
    limit: f64,
    margin: f64,
    worst: f64,
    missed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    severe_underprediction: Option<bool>,
}
impl ErrorGate {
    fn reason(&self) -> &'static str {
        if self.missed {
            "MISSED_OUTAGE"
        } else if self.severe_underprediction == Some(true) {
            "SEVERE_UNDERPREDICTION"
        } else {
            ""
        }
    }
    fn pass(&self) -> bool {
        self.reason().is_empty() && self.margin >= 0. && self.worst >= 0.
    }
}
#[cfg(test)]
fn error_gate(pred: f64, med: f64, values: &[f64]) -> ErrorGate {
    assess_errors(pred, med, values, false)
}
fn assess_errors(pred: f64, med: f64, values: &[f64], strict: bool) -> ErrorGate {
    let limit = |v: f64| {
        if v == 0. {
            100.
        } else {
            (v * 0.5).round().clamp(200., 1000.)
        }
    };
    let margin = |v: f64| limit(v) - (pred - v).abs();
    ErrorGate {
        limit: limit(med),
        margin: margin(med),
        worst: values
            .iter()
            .copied()
            .map(margin)
            .fold(f64::INFINITY, f64::min),
        severe_underprediction: strict.then(|| {
            std::iter::once(med)
                .chain(values.iter().copied())
                .any(|obs| obs >= 100. && 2. * pred <= obs)
        }),
        missed: pred == 0. && (med >= 100. || values.iter().any(|v| *v >= 100.)),
    }
}
fn via_ok(count: u64, overall: &str, ok: &str, error: &str) -> bool {
    count >= 100 && overall == "CENSORED" && ok == "PASS" && error == "PASS"
}
#[test]
fn v14_error_boundaries() {
    assert!(error_gate(100., 0., &[0.]).pass());
    assert!(!error_gate(101., 0., &[0.]).pass());
    assert!(error_gate(0., 100., &[100.]).missed);
    assert!(!error_gate(0., 0., &[0., 100.]).pass());
    let g = error_gate(388., 857.5, &[798., 902.]);
    assert_eq!(g.limit, 429.);
    assert!(!g.pass());
    assert!(error_gate(3000., 2000., &[2000.]).pass());
    assert!(!error_gate(3001., 2000., &[2000.]).pass());
    assert!(!error_gate(400., 500., &[200., 1000.]).pass());
}
#[test]
fn v14_censor_rules() {
    assert!(via_ok(100, "CENSORED", "PASS", "PASS"));
    assert!(!via_ok(99, "CENSORED", "PASS", "PASS"));
    assert!(!via_ok(100, "CENSORED", "CENSORED", "PASS"));
    assert!(!via_ok(100, "CENSORED", "PASS", "FAIL"));
}

#[cfg(test)]
mod v141 {
    use super::*;
    #[test]
    fn one_basis_point_fails() {
        assert!(error_gate(1., 200., &[200.]).pass());
        let g = assess_errors(1., 200., &[200.], true);
        assert!(!g.pass());
        assert_eq!(g.reason(), "SEVERE_UNDERPREDICTION");
    }
    #[test]
    fn half_fails() {
        let g = assess_errors(100., 200., &[200.], true);
        assert!(!g.pass());
        assert_eq!(g.reason(), "SEVERE_UNDERPREDICTION");
        assert!(error_gate(100., 200., &[200.]).pass());
    }
    #[test]
    fn above_half_passes() {
        assert!(assess_errors(101., 200., &[200.], true).pass());
    }
    #[test]
    fn saved_medians() {
        for (pred, obs) in [(2777., 2968.5), (2097., 1919.5)] {
            assert!(assess_errors(pred, obs, &[obs], true).pass());
        }
    }
    #[test]
    fn individual_outage_and_zero() {
        assert!(!assess_errors(101., 200., &[199., 200., 202.], true).pass());
        assert!(assess_errors(0., 99., &[99.], true).pass());
        assert_eq!(
            assess_errors(0., 99., &[98., 100.], true).reason(),
            "MISSED_OUTAGE"
        );
        assert!(assess_errors(100., 0., &[0.], true).pass());
        assert!(!assess_errors(101., 0., &[0.], true).pass());
        assert_eq!(
            assess_errors(50., 100., &[100.], true).reason(),
            "SEVERE_UNDERPREDICTION"
        );
    }
}

#[test]
fn zero_2xx_probe() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let c = client(&format!("http://{}/", server.local_addr().unwrap()), "GET").unwrap();
    let task = std::thread::spawn(move || {
        use std::io::{Read, Write};
        let (mut s, _) = server.accept().unwrap();
        let mut buf = [0; 1024];
        assert!(s.read(&mut buf).unwrap() > 0);
        s.write_all(b"HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            .unwrap();
    });
    let row = probe(&c, 1, 1, 1).unwrap();
    task.join().unwrap();
    assert_eq!((row.ok_count, row.error_bps), (0, 10000));
    assert!(!row.sustainable());
}
