use syssim_ir::*;
const INF: &str = include_str!("../../../docker-evidence/stack.infra");
const PROF: &str = include_str!("../../../docker-evidence/docker_calibrated.prof");
const OP: &str = include_str!("../../../benchmarks/blind_test_stack/blind.op");
fn fixture(src: &str) -> SysSimIr {
    let mut i = syssim_lang::compile(("i", src), Some(("p", PROF)), Some(("o", OP))).unwrap();
    let s = &mut i.scenarios[0];
    s.workloads[0].rps = 480;
    s.chaos_events.push(ChaosEventIr {
        target: 2,
        fault: Fault::Kill,
        end: s.duration_us,
        ..Default::default()
    });
    i
}
fn measure(i: &SysSimIr, seed: u64) -> (String, u64, u64, u64) {
    let mut ok = hdrhistogram::Histogram::<u64>::new(3).unwrap();
    let r = syssim_core::run_observed(i, &i.scenarios[0], seed, 10000, |e| {
        if e.event == "success" {
            ok.record(e.at_us - e.start_us).unwrap()
        }
    })
    .unwrap();
    assert_eq!(r.pool_waits, r.pool_wakes + r.pool_timeouts);
    assert_eq!(ok.len(), r.requests - r.errors);
    (
        serde_json::to_string(&r).unwrap(),
        ok.value_at_quantile(0.5),
        ok.len(),
        r.db_zombie_slot_us,
    )
}
#[test]
fn compatibility15() {
    let mut i = fixture(INF);
    let j = fixture(
        &INF.replace("pool_max:", "pool_discipline: fifo pool_max:")
            .replace("replicas: 1", "replicas: 1 max_in_flight: 0"),
    );
    assert_eq!(i.binary().unwrap(), j.binary().unwrap());
    assert_eq!(measure(&i, 577), measure(&j, 577));
    assert_eq!(SysSimIr::from_binary(&i.binary().unwrap()).unwrap(), i);
    if let NodeKindIr::Redis {
        offline_latency_us, ..
    } = &mut i.nodes[2].kind
    {
        *offline_latency_us = 0
    }
    for old in [false, true] {
        if old {
            if let NodeKindIr::PostgresCluster {
                pool_acquire_timeout_us,
                ..
            } = &mut i.nodes[3].kind
            {
                *pool_acquire_timeout_us = 0
            }
        }
        assert_eq!(
            SysSimIr::from_binary(&i.audit_binary(old).unwrap()).unwrap(),
            i
        );
    }
    for bad in [
        "pool_discipline: bad pool_max:",
        "pool_discipline: RANDOM pool_max:",
        "pool_discipline: foo pool_max:",
    ] {
        assert!(
            syssim_lang::compile(("i", &INF.replace("pool_max:", bad)), None, None)
                .unwrap_err()
                .contains("fifo, random, lifo")
        );
    }
    assert!(syssim_lang::compile(
        (
            "i",
            &INF.replace(
                "workers_per_replica:",
                "max_in_flight: 7 workers_per_replica:"
            )
        ),
        None,
        None
    )
    .unwrap_err()
    .contains("E003"));
}
#[test]
fn discipline15() {
    for fixed in [false, true] {
        let mut previous = (u64::MAX, 0, u64::MAX);
        for d in ["fifo", "random", "lifo"] {
            let mut i =
                fixture(&INF.replace("pool_max:", &format!("pool_discipline: {d} pool_max:")));
            if fixed {
                i.endpoints[0].cpu_cost_us = 12000;
            }
            assert_eq!(SysSimIr::from_binary(&i.binary().unwrap()).unwrap(), i);
            let result = measure(&i, 577);
            assert_eq!(result, measure(&i, 577));
            let (json, p50, count, lost) = result;
            let data: serde_json::Value = serde_json::from_str(&json).unwrap();
            println!(
                "{d} fixed={fixed} p50={p50} ok={count} lost={lost} busy={} pct={} bps={}",
                data["db_busy_us"], data["db_zombie_pct"], data["error_rate_bps"]
            );
            if d == "fifo" {
                assert!(p50 > 45000 && data["db_zombie_pct"].as_f64().unwrap() > 45.);
                if !fixed {
                    assert_eq!((p50, count, lost), (49279, 368, 1801029))
                }
            } else {
                assert!(p50 < previous.0 && lost < previous.2 && count > 368);
                assert!(i.audit_binary(true).is_err())
            }
            if d == "random" {
                let other = measure(&i, 578);
                assert!(other.2.abs_diff(count) < 60 && other.1.abs_diff(p50) < 4000);
            }
            previous = (p50, count, lost);
        }
    }
}
#[test]
fn bulkhead15() {
    for retries in [0, 2] {
        let mut i = fixture(&INF.replace(
            "workers_per_replica: 40",
            &format!("workers_per_replica: 8 max_in_flight: 40 max_retries: {retries}"),
        ));
        i.scenarios[0].workloads[0].rps = 1600;
        let mut fast = 0;
        let r = syssim_core::run_observed(&i, &i.scenarios[0], 577, 10000, |e| {
            if e.event == "other_error" && e.at_us - e.start_us < 500 {
                fast += 1
            }
        })
        .unwrap();
        assert!(r.admission_rejects > 0 && fast > 0 && r.db_busy_us > 0 && r.requests > r.errors);
        assert_eq!(r.retries > 0, retries > 0);
    }
}

#[test]
fn reconnect_after_cancel() {
    for d in ["fifo", "random"] {
        let src = INF.replace("pool_max:", &format!("pool_discipline: {d} pool_max:"));
        let base = fixture(&src);
        let explicit = fixture(&src.replace("pool_max:", "pool_reconnect: 0us pool_max:"));
        assert_eq!(base.binary().unwrap(), explicit.binary().unwrap());
        let changed = fixture(&src.replace("pool_max:", "pool_reconnect: 2700us pool_max:"));
        for i in [&base, &changed] {
            assert_eq!(SysSimIr::from_binary(&i.binary().unwrap()).unwrap(), *i);
        }
        assert_ne!(measure(&base, 577).0, measure(&changed, 577).0);
    }
}
