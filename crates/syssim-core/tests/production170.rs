use syssim_core::{run_observed, Report};
use syssim_ir::SysSimIr;
fn simulate(policy: &str, cache: &str, work: &str, recovery: u64) -> (Report, u64) {
    let infra = include_str!("../../../benchmarks/blind_test_stack/stack.infra")
        .replace(
            "workers_per_replica: 40",
            &format!("workers_per_replica: 100 {policy}"),
        )
        .replace("hit_rate: 95%", &format!("hit_rate: 0% {cache}"))
        .replace("pool_acquire_timeout: 35ms max_iops: 300", "max_iops: 100");
    let prof = "profile app { endpoint /api/order { cpu_cost: 100us db_reads: 1 } }";
    let op = format!("scenario load {{ duration: 4s workload /api/order {work} }}");
    let m = syssim_lang::compile(("i", &infra), Some(("p", prof)), Some(("o", &op))).unwrap();
    assert_eq!(SysSimIr::from_binary(&m.binary().unwrap()).unwrap(), m);
    let mut ok = Vec::new();
    let r = run_observed(&m, &m.scenarios[0], 42, 10000, |e| {
        if e.event == "success" && e.start_us >= recovery {
            ok.push(e.at_us - e.start_us)
        }
    })
    .unwrap();
    ok.sort();
    let p = ok.get(ok.len() * 99 / 100).copied().unwrap_or(u64::MAX);
    println!(
        "{policy} errors {} busy {} zombie {} rejects {} shed {} successes {} p99 {p}",
        r.errors,
        r.db_busy_us,
        r.db_zombie_slot_us,
        r.circuit_open_rejects,
        r.shed,
        ok.len()
    );
    (r, p)
}
#[test]
fn fail_closed() {
    let load = "constant 50rps chaos at 0s kill hot for 4s";
    let (r, _) = simulate(
        "",
        "outage_mode: fail_closed offline_latency: 12ms",
        load,
        0,
    );
    assert_eq!(r.errors, r.requests);
    assert_eq!(r.db_busy_us, 0);
    assert_eq!(r.cache_offline_overhead_us, r.cache_offline_errors * 12000);
    assert!(simulate("", "", load, 0).0.db_busy_us > 0);
}
#[test]
fn storm() {
    let load = "constant 80rps chaos at 1s delay query 45ms for 1s";
    let (a, x) = simulate("max_retries: 2", "", load, 2000000);
    let (b,y)=simulate("max_retries: 2 circuit_breaker { failure_threshold: 50% window: 500ms min_requests: 10 open_duration: 200ms half_open_probes: 3 }","",load,2000000);
    assert!(
        b.circuit_open_rejects > 0
            && b.db_busy_us < a.db_busy_us
            && b.db_zombie_slot_us < a.db_zombie_slot_us
            && y < x
    );
}
#[test]
fn shedding() {
    let (a, x) = simulate("", "", "constant 200rps", 0);
    let (b, y) = simulate("max_inflight: 2", "", "constant 200rps", 0);
    assert!(a.shed == 0 && b.shed > 0 && b.shed == b.http_503 && y < x && y < 25000);
}
#[test]
fn backpressure() {
    let src = include_str!("../../../examples/async_checkout/cluster.infra");
    let op = include_str!("../../../examples/async_checkout/outage.op");
    let run = |s: &str, o: &str| {
        let i = syssim_lang::compile(
            ("i", s),
            Some((
                "p",
                include_str!("../../../examples/async_checkout/app.prof"),
            )),
            Some(("o", o)),
        )
        .unwrap();
        syssim_core::run(&i, &i.scenarios[0], 42).unwrap()
    };
    let a = run(src, op);
    let b = run(&src.replace("partitions: 2", "partitions: 4"), op);
    println!(
        "depth {} lag {} dlq {} vs {}",
        a.max_queue_depth, a.max_consumer_lag_us, a.dlq_count, b.dlq_count
    );
    assert!(
        a.pass
            && a.max_queue_depth > b.max_queue_depth
            && a.max_consumer_lag_us > b.max_consumer_lag_us
            && a.dlq_count > b.dlq_count
    );
    assert!(!run(src, &op.replace("<= 600", "== 0")).pass);
}
