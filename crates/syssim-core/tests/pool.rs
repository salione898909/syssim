use syssim_ir::*;
fn outage(timeout: u64) -> syssim_core::Report {
    let mut ir = syssim_lang::compile(
        ("i", include_str!("../../../audit/original/hard.infra")),
        Some((
            "p",
            include_str!("../../../audit/original/blind_calibrated_v12.prof"),
        )),
        Some(("o", include_str!("../../../audit/original/blind.op"))),
    )
    .unwrap();
    if let NodeKindIr::PostgresCluster {
        pool_acquire_timeout_us,
        ..
    } = &mut ir.nodes[3].kind
    {
        *pool_acquire_timeout_us = timeout
    }
    let s = &mut ir.scenarios[0];
    s.workloads[0].rps = 480;
    s.chaos_events.push(ChaosEventIr {
        target: 2,
        fault: Fault::Kill,
        end: s.duration_us,
        ..Default::default()
    });
    syssim_core::run(&ir, &ir.scenarios[0], ir.scenarios[0].seed).unwrap()
}
#[test]
fn legacy_waits() {
    let old = outage(0);
    assert_eq!(
        (old.errors, old.db_busy_us, old.db_zombie_slot_us),
        (1148, 3027802, 2067610)
    );
    assert!(old.db_zombie_pct > 50.);
    assert_eq!(outage(1000000).db_zombie_slot_us, old.db_zombie_slot_us);
}
#[test]
fn timed_queue_drains() {
    let r = outage(34000);
    println!("errors {}, zombie {}", r.errors, r.db_zombie_pct);
    assert!(r.db_zombie_pct < 10. && r.errors < outage(0).errors);
    assert_eq!(r.pool_waits, r.pool_wakes + r.pool_timeouts);
    assert!(r.pool_timeouts > 0 && r.db_busy_us > 2950000);
}
