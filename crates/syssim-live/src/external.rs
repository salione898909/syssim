//! Single-window partner commitments. No network requests are made.
use super::{
    blind::{hash, utc},
    *,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
const PROTOCOL: &[u8] = include_bytes!("../../../docs/EXTERNAL_SCORING_PROTOCOL.md");
const SPEC: &[u8] = include_bytes!("../../../docs/SCORING_SPEC_V14_1.md");
const LABEL: &str = "(n = 1 external incident; not a multi-trial statistical bound)";
#[derive(clap::Subcommand)]
pub enum Command {
    Lock {
        infra: String,
        #[arg(long)]
        profile: String,
        op: String,
        #[arg(long)]
        alias: String,
        #[arg(long,value_parser=["cache_outage","pool_saturation","retry_storm"])]
        event_type: String,
        #[arg(long)]
        consent_recorded: bool,
        #[arg(long)]
        out: PathBuf,
    },
    Score {
        #[arg(long)]
        lock: PathBuf,
        #[arg(long)]
        observed: PathBuf,
        #[arg(long)]
        witness_url: String,
        #[arg(long)]
        out: PathBuf,
    },
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Prediction {
    total_requests: u64,
    error_count: u64,
    error_bps: u64,
    ok_count: u64,
    p50_us: u64,
    p95_us: u64,
    p99_us: u64,
    p99_censored: bool,
    ok_p50_us: u64,
    ok_p99_us: u64,
    recovered: Option<bool>,
    db_busy_us: u64,
    db_zombie_slot_us: u64,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Lock {
    protocol: String,
    scoring_spec: String,
    protocol_sha256: String,
    scoring_spec_sha256: String,
    alias: String,
    created_utc: String,
    event_type: String,
    model_files_sha256: std::collections::BTreeMap<String, String>,
    prediction: Prediction,
    consent_recorded: bool,
}
#[derive(Deserialize, Default, Serialize)]
struct Observed {
    total_requests: Option<u64>,
    error_count: Option<u64>,
    error_bps: Option<u64>,
    ok_count: Option<u64>,
    p99_us: Option<u64>,
    ok_p99_us: Option<u64>,
    recovered: Option<bool>,
}
fn predict(ir: &SysSimIr, storm: bool) -> Result<Prediction> {
    if ir.scenarios.len() != 1 {
        return Err("expected one scenario".into());
    }
    let s = &ir.scenarios[0];
    let mut start = s.duration_us;
    let mut end = 0;
    for w in &s.workloads {
        if w.pattern == Pattern::Spike && w.hold_us > 0 {
            let until = if w.end_us == 0 {
                s.duration_us
            } else {
                w.end_us
            };
            let first = w.start_us + (until - w.start_us - w.hold_us) / 2;
            start = start.min(first);
            end = end.max(first + w.hold_us);
        }
    }
    for c in &s.chaos_events {
        start = start.min(c.at);
        end = end.max(c.end)
    }
    let mut ok = Histogram::<u64>::new(3)?;
    let mut all = ok.clone();
    let mut pins = ok.clone();
    let mut before = ok.clone();
    let mut after = ok.clone();
    let mut bad = 0;
    let r = syssim_core::run_observed(ir, s, s.seed, syssim_core::DEFAULT_MAX_INFLIGHT, |e| {
        if !matches!(e.event, "success" | "deadline" | "other_error") {
            return;
        }
        let dt = e.at_us - e.start_us;
        all.record(dt).unwrap();
        if e.event == "success" {
            ok.record(dt).unwrap()
        } else if e.event == "deadline" {
            pins.record(dt).unwrap()
        }
        if storm && e.start_us < start {
            before.record(dt).unwrap()
        }
        if storm && e.start_us >= end {
            after.record(dt).unwrap();
            bad += u64::from(e.event != "success")
        }
    })?;
    if r.requests == 0 || all.len() != r.requests {
        return Err("empty or incomplete incident".into());
    }
    let recovered = if storm {
        if end == 0 || before.is_empty() || after.is_empty() {
            return Err(
                "retry_storm requires healthy and recovery windows around a spike or timed fault"
                    .into(),
            );
        }
        Some(
            after.value_at_quantile(0.99) <= before.value_at_quantile(0.99).saturating_mul(2)
                && bad * 100 < after.len(),
        )
    } else {
        None
    };
    let below = all.count_between(0, r.p99_us) - all.count_at(r.p99_us);
    let rank = (r.requests * 99).div_ceil(100);
    Ok(Prediction {
        total_requests: r.requests,
        error_count: r.errors,
        error_bps: r.error_rate_bps,
        ok_count: ok.len(),
        p50_us: r.p50_us,
        p95_us: r.p95_us,
        p99_us: r.p99_us,
        p99_censored: below < rank && below + pins.count_at(r.p99_us) >= rank,
        ok_p50_us: ok.value_at_quantile(0.5),
        ok_p99_us: ok.value_at_quantile(0.99),
        recovered,
        db_busy_us: r.db_busy_us,
        db_zombie_slot_us: r.db_zombie_slot_us,
    })
}
fn error(p: u64, o: u64) -> &'static str {
    match o {
        0 if p > 100 => "FAIL (OUT_OF_BAND)",
        1.. if p == 0 => "FAIL (MISSED_OUTAGE)",
        100.. if p * 2 <= o => "FAIL (SEVERE_UNDERPREDICTION)",
        1.. if p.abs_diff(o) > o.div_ceil(2).clamp(200, 1000) => "FAIL (OUT_OF_BAND)",
        _ => "PASS",
    }
}
fn evaluate(p: &Prediction, o: &Observed) -> (&'static str, serde_json::Value) {
    let latency = |x: u64, y: Option<u64>| match y {
        Some(v) if x.abs_diff(v) > v.max(1) / 4 => "FAIL (LATENCY)",
        Some(_) => "PASS",
        None => "NOT_COLLECTED",
    };
    let rate = o
        .error_bps
        .map_or("INCONCLUSIVE", |v| error(p.error_bps, v));
    let overall = if p.p99_censored {
        "CENSORED"
    } else {
        latency(p.p99_us, o.p99_us)
    };
    let tail = if o.ok_p99_us.is_some() && (p.ok_count < 100 || o.ok_count.unwrap_or(0) < 100) {
        "INSUFFICIENT_SUCCESSES"
    } else {
        latency(p.ok_p99_us, o.ok_p99_us)
    };
    let recovery = match (p.recovered, o.recovered) {
        (None, _) => "NOT_APPLICABLE",
        (Some(_), None) => "INCONCLUSIVE",
        (Some(a), Some(b)) if a != b => "FAIL (WRONG_RECOVERY_REGIME)",
        _ => "PASS",
    };
    let gates = [rate, overall, tail, recovery];
    let verdict = if gates.iter().any(|x| x.starts_with("FAIL")) {
        "FAIL"
    } else if (overall != "PASS" && tail != "PASS")
        || gates.contains(&"INCONCLUSIVE")
        || o.total_requests.is_none()
        || o.ok_count.is_none()
    {
        "INCONCLUSIVE"
    } else {
        "PASS"
    };
    (
        verdict,
        json!({"error_bps":rate,"p99_us":overall,"ok_p99_us":tail,"recovered":recovery}),
    )
}
fn safe(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b))
}
fn create(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}
fn append(out: &Path, report: &serde_json::Value) -> Result<()> {
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out.join("external_attempt_log.jsonl"))?;
    log.write_all(format!("{report}\n").as_bytes())?;
    log.sync_all()?;
    Ok(())
}
fn score(path: &Path, observed: &Path, url: &str, out: &Path) -> Result<bool> {
    let raw = fs::read(path)?;
    let digest = hash(&raw);
    let mut side = path.as_os_str().to_owned();
    side.push(".sha256");
    if fs::read_to_string(side)?.trim() != digest {
        return Err("lock SHA-256 mismatch".into());
    }
    if !url.strip_prefix("https://").is_some_and(|s| {
        s.split(['/', '?', '#'])
            .next()
            .is_some_and(|host| !host.is_empty() && !host.contains('@'))
    }) || url
        .chars()
        .any(|c| c.is_whitespace() || c.is_control() || "`|<>\\".contains(c))
    {
        return Err("expected HTTPS witness URL".into());
    }
    let l: Lock = serde_json::from_slice(&raw)?;
    if !l.consent_recorded
        || !safe(&l.alias)
        || l.protocol != "v1.1"
        || l.scoring_spec != "v14.1"
        || l.protocol_sha256 != hash(PROTOCOL)
        || l.scoring_spec_sha256 != hash(SPEC)
        || !matches!(
            l.event_type.as_str(),
            "cache_outage" | "pool_saturation" | "retry_storm"
        )
        || (l.event_type == "retry_storm") != l.prediction.recovered.is_some()
        || l.prediction.error_bps > 10000
    {
        return Err("invalid protocol, incident or consent".into());
    }
    let bytes = fs::read(observed)?;
    let o: Observed = serde_json::from_slice(&bytes)?;
    if o.error_bps.is_some_and(|x| x > 10000)
        || o.total_requests.is_some_and(|n| {
            n == 0
                || o.ok_count.is_some_and(|x| x > n)
                || o.error_count
                    .is_some_and(|x| x > n || o.ok_count.is_some_and(|y| n - x != y))
        })
    {
        return Err("invalid observed counts".into());
    }
    let (verdict, gates) = evaluate(&l.prediction, &o);
    let row = format!(
        "| {} | {} | {} | {} | {verdict} | {LABEL} |",
        l.alias, l.created_utc, url, l.event_type
    );
    let report = json!({"verdict":verdict,"label":LABEL,"gates":gates,"prediction":l.prediction,"observed":o,"observed_sha256":hash(&bytes),"lock_sha256":digest,"witness_url":url,"ledger_row":row,"scored_utc":utc()?});
    append(out, &report)?;
    fs::write(
        out.join("external_report.json"),
        serde_json::to_vec_pretty(&report)?,
    )?;
    let mut md=format!("# {} | {verdict} {LABEL}\n\nLock `{digest}`\n\nWitness {url}\n\n| Metric | Predicted | Observed | Gate |\n|---|---:|---:|---|\n",l.alias);
    for key in [
        "total_requests",
        "ok_count",
        "error_bps",
        "p99_us",
        "ok_p99_us",
        "recovered",
    ] {
        let val = |side: &str| {
            let x = &report[side][key];
            if x.is_null() {
                "NOT_COLLECTED".to_string()
            } else {
                x.to_string()
            }
        };
        md += &format!(
            "| {key} | {} | {} | {} |\n",
            val("prediction"),
            val("observed"),
            gates[key].as_str().unwrap_or("-")
        );
    }
    fs::write(out.join("external_report.md"), md)?;
    println!("{row}");
    Ok(verdict == "PASS")
}
pub fn run(cmd: Command) -> Result<bool> {
    match cmd {
        Command::Lock {
            infra,
            profile,
            op,
            alias,
            event_type,
            consent_recorded,
            out,
        } => {
            if !consent_recorded || !safe(&alias) {
                return Err("require --consent-recorded and a simple alias".into());
            }
            fs::create_dir_all(&out)?;
            if fs::read_dir(&out)?.next().is_some() {
                return Err("use an empty lock directory".into());
            }
            let i = read_text(&infra)?;
            let p = read_text(&profile)?;
            let s = read_text(&op)?;
            let ir = syssim_lang::compile((&infra, &i), Some((&profile, &p)), Some((&op, &s)))?;
            let prediction = predict(&ir, event_type == "retry_storm")?;
            let l = Lock {
                protocol: "v1.1".into(),
                scoring_spec: "v14.1".into(),
                protocol_sha256: hash(PROTOCOL),
                scoring_spec_sha256: hash(SPEC),
                alias,
                created_utc: utc()?,
                event_type,
                model_files_sha256: [
                    ("infra".into(), hash(i.as_bytes())),
                    ("prof".into(), hash(p.as_bytes())),
                    ("op".into(), hash(s.as_bytes())),
                ]
                .into(),
                prediction,
                consent_recorded,
            };
            let raw = serde_json::to_vec_pretty(&l)?;
            let digest = hash(&raw);
            create(&out.join("external_lock.json"), &raw)?;
            create(
                &out.join("external_lock.json.sha256"),
                format!("{digest}\n").as_bytes(),
            )?;
            create(&out.join("WITNESS_POST.md"),format!("# SysSim commitment for {}\n\nEvent {} locked at {} before outcome disclosure.\n\n- Lock SHA-256 `{digest}`\n- Protocol SHA-256 `{}`\n- Scoring spec SHA-256 `{}`\n\n{LABEL}\n",l.alias,l.event_type,l.created_utc,l.protocol_sha256,l.scoring_spec_sha256).as_bytes())?;
            println!("{digest}");
            Ok(true)
        }
        Command::Score {
            lock,
            observed,
            witness_url,
            out,
        } => {
            fs::create_dir_all(&out)?;
            match score(&lock, &observed, &witness_url, &out) {
                Ok(pass) => Ok(pass),
                Err(err) => {
                    // A rejected attempt must remain auditable even without a trusted alias.
                    let invalid = json!({"verdict":"INVALID","label":LABEL,"scored_utc":utc()?,
                        "lock_sha256":fs::read(&lock).ok().map(|b|hash(&b)),
                        "observed_sha256":fs::read(&observed).ok().map(|b|hash(&b))});
                    append(&out, &invalid)?;
                    fs::write(
                        out.join("external_report.json"),
                        serde_json::to_vec_pretty(&invalid)?,
                    )?;
                    fs::write(out.join("external_report.md"),format!("# INVALID {LABEL}\n\nValidation failed. Check the supplied files, digests and witness URL.\n"))?;
                    Err(err)
                }
            }
        }
    }
}
#[test]
fn external_boundaries() {
    assert_eq!(error(100, 0), "PASS");
    assert_eq!(error(101, 0), "FAIL (OUT_OF_BAND)");
    assert_eq!(error(0, 100), "FAIL (MISSED_OUTAGE)");
    assert_eq!(error(80, 200), "FAIL (SEVERE_UNDERPREDICTION)");
    assert_eq!(error(100, 200), "FAIL (SEVERE_UNDERPREDICTION)");
    assert_eq!(error(101, 200), "PASS");
    assert_eq!(error(4632, 99), "FAIL (OUT_OF_BAND)");
    assert_eq!(error(0, 99), "FAIL (MISSED_OUTAGE)");
    assert_eq!(error(50, 99), "PASS");
    assert_eq!(error(300, 99), "FAIL (OUT_OF_BAND)");
    for o in 1..100 {
        assert_eq!(error(0, o), "FAIL (MISSED_OUTAGE)");
        assert_eq!(error(o + 200, o), "PASS");
        assert_eq!(error(o + 201, o), "FAIL (OUT_OF_BAND)");
    }
}

#[test]
fn mandatory_latency() {
    let mut p = Prediction {
        total_requests: 10000,
        error_count: 50,
        error_bps: 50,
        ok_count: 9950,
        p50_us: 10,
        p95_us: 20,
        p99_us: 30,
        p99_censored: false,
        ok_p50_us: 10,
        ok_p99_us: 25,
        recovered: None,
        db_busy_us: 0,
        db_zombie_slot_us: 0,
    };
    let mut o = Observed {
        total_requests: Some(10000),
        error_bps: Some(99),
        ok_count: Some(9901),
        ..Default::default()
    };
    assert_eq!(evaluate(&p, &o).0, "INCONCLUSIVE");
    p.error_bps = 4632;
    assert_eq!(evaluate(&p, &o).0, "FAIL");
    p.error_bps = 50;
    o.ok_p99_us = Some(25);
    assert_eq!(evaluate(&p, &o).0, "PASS");
    p.ok_count = 99;
    assert_eq!(evaluate(&p, &o).0, "INCONCLUSIVE");
    o.p99_us = Some(30);
    assert_eq!(evaluate(&p, &o).0, "PASS");
    p.p99_censored = true;
    assert_eq!(evaluate(&p, &o).0, "INCONCLUSIVE");
    p.ok_count = 100;
    assert_eq!(evaluate(&p, &o).0, "PASS");
}
