use syssim_core::{run, Report};
const I: &str = include_str!("../../../examples/multi_region/global_shop.infra");
const P: &str = include_str!("../../../examples/multi_region/global_shop.prof");
const O: &str = include_str!("../../../examples/multi_region/region_failover.op");
fn simulate(i: &str, o: &str) -> Report {
    let ir = syssim_lang::compile(("i", i), Some(("p", P)), Some(("o", o))).unwrap();
    run(&ir, &ir.scenarios[0], 42).unwrap()
}
#[test]
fn host_and_region_recover_with_delayed_scaling() {
    for event in ["kill_host host_east", "kill_region \"us-east-1\""] {
        let r = simulate(I, &O.replace("kill_region \"us-east-1\"", event));
        assert!(r.pass);
        let ts = &r.timeseries;
        assert!(ts[20..40]
            .iter()
            .all(|b| b.active_replicas[1] == 0 && b.failover_requests == 2000));
        assert_eq!(ts[22].active_replicas[2], 2);
        assert_eq!(ts[23].active_replicas[2], 3);
        assert_eq!(ts[40].failover_requests, 0);
        assert_eq!(ts[45].active_replicas[2], 2);
        assert_eq!(ts[45].active_replicas[1], 2);
        assert!(ts[30].p99_us > ts[10].p99_us + 20000);
        let fixed = simulate(&I.replace("max: 12", "max: 2"), O);
        assert!(r.cost.monthly_usd > fixed.cost.monthly_usd);
    }
}
#[test]
fn open_breaker_bypasses_primary() {
    let r=simulate(I,"scenario broken { duration: 5s workload /buy constant 1000rps chaos at 1s partition near for 1s assert pool_timeouts == 0 }");
    assert!(r.timeseries[1].failover_requests > 900);
    assert_eq!(r.timeseries[4].failover_requests, 0);
}
