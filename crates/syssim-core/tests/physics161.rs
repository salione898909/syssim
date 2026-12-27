use syssim_core::{run_with_db_execution, DbExecution, Report};
use syssim_ir::SysSimIr;

fn model(pool: u32, cores: u32, policy: &str, acquire: u32, replica: bool) -> SysSimIr {
    let infra = include_str!("../../../benchmarks/blind_test_stack/stack.infra")
        .replace(
            "storage { cpu_cores: 4",
            &format!("storage {{ cpu_cores: {cores}"),
        )
        .replace(
            "pool_max: 1 pool_acquire_timeout: 35ms",
            &format!(
                "pool_max: {pool} pool_discipline: {policy} pool_acquire_timeout: {acquire}ms"
            ),
        )
        .replace("hit_rate: 95%", "hit_rate: 0%")
        .replace("max_iops: 300", "max_iops: 220")
        .replace(
            "read_from_replicas: true",
            &format!("read_from_replicas: {replica}"),
        );
    let prof = include_str!("../../../benchmarks/blind_test_stack/stack.prof")
        .replace("cpu_cost: 5ms", "cpu_cost: 100us db_reads: 1");
    let op =
        include_str!("../../../benchmarks/blind_test_stack/blind.op").replace("450rps", "1000rps");
    syssim_lang::compile(("i", &infra), Some(("p", &prof)), Some(("s", &op))).unwrap()
}
fn run(m: &SysSimIr, mode: DbExecution) -> Report {
    run_with_db_execution(m, &m.scenarios[0], 577, 10000, mode, |_| {}).unwrap()
}
#[test]
fn single_connection_identical() {
    for replica in [true, false] {
        let i = model(1, 8, "fifo", 35, replica);
        assert_eq!(
            serde_json::to_vec(&run(&i, DbExecution::Parallel)).unwrap(),
            serde_json::to_vec(&run(&i, DbExecution::ArchivedSerial)).unwrap()
        );
    }
}
#[test]
fn capacity_follows_connections_and_cores() {
    for replica in [false, true] {
        let throughput = |pool, cores| {
            let i = model(pool, cores, "fifo", 1, replica);
            // Only completions inside the measurement window count. The simulator
            // also drains in-flight requests after arrivals stop.
            let mut completed = 0u64;
            let r = run_with_db_execution(
                &i,
                &i.scenarios[0],
                577,
                10000,
                DbExecution::Parallel,
                |e| {
                    if e.event == "success" && e.at_us <= 3_000_000 {
                        completed += 1;
                    }
                },
            )
            .unwrap();
            assert!(completed * 4546 <= 3_000_000 * u64::from(cores.min(pool)));
            assert_eq!(r.db_zombie_slot_us, 0);
            let ok = r.requests - r.errors;
            if pool <= cores || cores >= 5 {
                assert_eq!(r.db_busy_us, ok * 4546);
            } else {
                assert!(r.db_busy_us > ok * 4546);
            }
            completed as f64 / 3.
        };
        let one = throughput(1, 8);
        let three = throughput(3, 8);
        let four = throughput(10, 4);
        let eight = throughput(10, 8);
        println!(
            "replica={replica} single={one} pool3={three} pool10/core4={four} pool10/core8={eight}"
        );
        assert!((195.0..=221.0).contains(&one));
        assert!((2.5..=3.01).contains(&(three / one)));
        assert!((850.0..=881.0).contains(&four));
        assert!((995.0..=1000.).contains(&eight));
        assert!((throughput(10, 1) - one).abs() <= 21.);
    }
}
#[test]
fn concurrent_deadline_accounting() {
    for policy in ["fifo", "random", "lifo"] {
        let mut i = model(10, 2, policy, 45, false);
        i.endpoints[0].cpu_cost_us = 12000;
        let mut held = std::collections::HashMap::new();
        let (mut busy, mut waste, mut peak) = (0, 0, 0);
        let r = run_with_db_execution(
            &i,
            &i.scenarios[0],
            577,
            10000,
            DbExecution::Parallel,
            |e| {
                let key = (e.slot, e.start_us);
                match e.event {
                    "acquire" => {
                        assert!(held.insert(key, e.at_us).is_none());
                        peak = peak.max(held.len());
                    }
                    "release" => {
                        let duration = e.at_us - held.remove(&key).unwrap();
                        busy += duration;
                        if e.at_us == e.deadline_us {
                            waste += duration;
                        }
                    }
                    _ => {}
                }
            },
        )
        .unwrap();
        println!("{policy} peak={peak} busy={busy} waste={waste}");
        assert!(held.is_empty() && peak == 10 && waste > 0 && waste <= busy);
        assert_eq!((busy, waste), (r.db_busy_us, r.db_zombie_slot_us));
        assert_eq!(r.pool_waits, r.pool_timeouts + r.pool_wakes);
        assert_eq!(
            serde_json::to_vec(&r).unwrap(),
            serde_json::to_vec(&run(&i, DbExecution::Parallel)).unwrap()
        );
    }
}
