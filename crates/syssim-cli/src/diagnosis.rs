use super::*;
use serde_json::{json, Value};
#[derive(clap::Args)]
pub struct Args {
    #[arg(long)]
    blind_report: String,
    #[arg(long)]
    infra: String,
    #[arg(long)]
    profile: String,
    #[arg(long)]
    md: String,
    #[arg(long)]
    json: String,
}
pub fn explain(a: Args) -> ResultOf<bool> {
    let ir = load(a.infra, Some(a.profile), None)?;
    let report: Value = serde_json::from_slice(&fs::read(a.blind_report)?)?;
    let predicted = &report["prediction"];
    let step = predicted["step_rps"]
        .as_u64()
        .or_else(|| report["step_rps"].as_u64())
        .ok_or("missing capacity resolution")?;
    let mut rows = vec![];
    let mut md=String::from("# Drift diagnosis\n\nThese are hypotheses. Change one parameter per experiment and validate on fresh holdouts.\n");
    let mut note = |phase: &str, code: &str, reason: String, patch: &str| {
        md += &format!("\n- **{phase} · {code}** {reason} {patch}\n");
        rows.push(json!({"phase":phase,"code":code,"reason":reason,"recommendation":patch}));
    };
    let live = report["trials"]
        .as_array()
        .map_or_else(|| vec![&report["live"]], |x| x.iter().collect());
    if live.is_empty() {
        return Err("missing trial data".into());
    }
    let median = |phase: &str, key: &str| -> ResultOf<f64> {
        let mut vals = live
            .iter()
            .map(|r| {
                if phase.is_empty() {
                    &r[key]
                } else {
                    &r[phase][key]
                }
                .as_f64()
                .ok_or("missing observation")
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        vals.sort_by(f64::total_cmp);
        Ok((vals[(vals.len() - 1) / 2] + vals[vals.len() / 2]) / 2.)
    };
    let pool = ir
        .nodes
        .iter()
        .find_map(|n| {
            if let NodeKindIr::PostgresCluster { pool_max, .. } = n.kind {
                Some(format!("{} pool_max {pool_max}", n.name))
            } else {
                None
            }
        })
        .unwrap_or_else(|| "database".into());
    for (phase, name) in [
        ("high", "High"),
        ("fault", "Cache offline"),
        ("recovery", "Recovery"),
    ] {
        if predicted[phase].is_null() {
            continue;
        }
        if phase == "fault"
            && predicted[phase]["error_bps"]
                .as_u64()
                .is_some_and(|e| e < 5000)
            && median(phase, "error_bps")? >= 9500.
            && median(phase, "ok_count").is_ok_and(|v| v < 50.)
            && ir.nodes.iter().any(|n| {
                matches!(n.kind, NodeKindIr::Redis { .. })
                    && n.policy.outage_mode == syssim_ir::OutageMode::FailOpen
            })
        {
            note(name,"CACHE_FAIL_CLOSED_QUEUE","A mandatory Redis client may queue requests past the deadline (ioredis enableOfflineQueue: true).".into(),"Check client policy and test outage_mode: fail_closed on fresh data.")
        }
        let mut d = vec![];
        for metric in ["p50_us", "p95_us", "p99_us", "error_bps"] {
            let p = predicted[phase][metric]
                .as_f64()
                .ok_or("missing prediction")?;
            let obs = median(phase, metric)?;
            d.push((obs - p) / obs.max(1.));
        }
        let why=format!("Median p50/p95/p99 and error offsets (observed minus predicted over observed) {:.1}%, {:.1}%, {:.1}%, {:.1}%.",100.*d[0],100.*d[1],100.*d[2],100.*d[3]);
        let zombie = predicted[phase]["db_zombie_pct"]
            .as_f64()
            .or_else(|| report["deadline_evidence"][phase]["db_zombie_pct"].as_f64());
        let censored = report["deadline_evidence"][phase]["censored"]["p99_us"] == true
            || report["scores"].as_array().is_some_and(|rows| {
                rows.iter().any(|r| {
                    r["phase"] == phase && r["metric"] == "p99_us" && r["status"] == "CENSORED"
                })
            });
        let excess = predicted[phase]["error_bps"]
            .as_f64()
            .ok_or("missing error rate")?
            - median(phase, "error_bps")?;
        let p = &predicted[phase];
        if phase == "fault"
            && excess > 500.
            && p["db_busy_us"]
                .as_f64()
                .zip(p["db_zombie_slot_us"].as_f64())
                .is_some_and(|(busy, lost)| busy > 0. && lost / busy >= 0.30)
            && p["ok_p50_us"]
                .as_f64()
                .zip(median(phase, "ok_p50_us").ok())
                .is_some_and(|(sim, obs)| obs > 0. && sim >= 1.25 * obs)
        {
            note(name,"POOL_DISCIPLINE_MISMATCH",format!("Excess {excess} bps, at least 30% doomed DB time and success median at least 25% too high."),"FIFO may admit requests near their deadlines. Check the runtime. Go database/sql uses TakeRandom() (pool_discipline: random). Use pool_discipline: lifo only for newest-first pools.");
        }
        if acquire_drift(excess, zombie, censored) {
            note(name,"DB_POOL_ACQUIRE_TIMEOUT_DRIFT",format!("Excess {excess} bps, db_zombie_pct {}, p99 censored {censored}.",zombie.map_or("unavailable".into(),|z|z.to_string())),&format!("Inspect postgres {pool}. Match pool_acquire_timeout to the application's DB connection acquisition timeout."))
        }
        if phase == "fault"
            && d.iter().any(|x| *x > 0.)
            && ir.nodes.iter().any(|n| {
                matches!(
                    n.kind,
                    NodeKindIr::Redis {
                        offline_latency_us: 0,
                        ..
                    }
                )
            })
        {
            note(name,"CACHE_OFFLINE_TIMEOUT_DRIFT",why.clone(),"A stopped Redis client still pays DNS/TCP/DialTimeout before DB fallback. Measure healthy misses and stopped-cache calls at 1 RPS and set offline_latency on the redis node.")
        }
        let tail = d[2].abs() > 0.25;
        let errors = d[3].abs() > 0.25;
        if tail && d[0].abs() <= 0.15 {
            note(name,"TAIL_DISPERSION_DRIFT",why.clone(),"Refit endpoint service_sigma from isolated low-load percentiles. Check for unmodeled pauses.")
        }
        if d[0].abs() > 0.15 && d[..3].iter().all(|x| (x - d[0]).abs() < 0.12) {
            note(
                name,
                "BASELINE_OFFSET_DRIFT",
                why.clone(),
                "Scale profile cpu_cost by measured/predicted p50 after subtracting link latency.",
            )
        }
        if (errors || tail) && (phase == "fault" || (phase == "high" && d[0].abs() <= 0.15)) {
            note(name,"DB_POOL_WAIT_DRIFT",why.clone(),&format!("Inspect {pool}. Set pool_max to measured connections and max_iops to per-lane throughput. Check lock_contention and cancellation while waiting."))
        }
        if errors || (phase == "recovery" && tail) {
            note(name,"RETRY_AMPLIFICATION_DRIFT",why,"Compare attempt counters before attributing errors to retries. If amplified, test retry_budget: 10% or max_retries: 0.")
        }
    }
    let delta = (median("", "max_sustainable_rps")?
        - predicted["max_sustainable_rps"]
            .as_f64()
            .ok_or("missing capacity")?)
    .abs();
    let within = delta <= step as f64;
    note(
        "Capacity",
        if within {
            "WITHIN_GRID_RESOLUTION"
        } else {
            "CAPACITY_DRIFT"
        },
        format!("Absolute difference {delta} RPS at ±{step} RPS."),
        if within {
            "Use a finer grid before changing the model."
        } else {
            "Check workers_per_replica and measured CPU limits."
        },
    );
    fs::write(a.json, serde_json::to_vec_pretty(&rows)?)?;
    fs::write(a.md, &md)?;
    println!("{md}");
    Ok(true)
}

fn acquire_drift(excess: f64, zombie: Option<f64>, censored: bool) -> bool {
    excess > 1000. && (zombie.is_some_and(|z| z >= 15.) || censored)
}
#[test]
fn acquisition_signal() {
    assert!(acquire_drift(1001., Some(15.), false));
    assert!(acquire_drift(1001., None, true));
    assert!(!acquire_drift(1000., Some(80.), true));
    assert!(!acquire_drift(-1200., Some(90.), true));
}
