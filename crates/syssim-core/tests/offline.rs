use syssim_ir::*;
fn trace(delay: u64) -> (syssim_core::Report, Vec<(u64, u64)>) {
    let mut ir = syssim_lang::compile(
        ("i", include_str!("../../../audit/original/hard.infra")),
        Some((
            "p",
            include_str!("../../../audit/original/blind_calibrated_v12.prof"),
        )),
        Some(("o", include_str!("../../../audit/original/blind.op"))),
    )
    .unwrap();
    if let NodeKindIr::Redis {
        offline_latency_us, ..
    } = &mut ir.nodes[2].kind
    {
        *offline_latency_us = delay;
    }
    let s = &mut ir.scenarios[0];
    s.workloads[0].rps = 1;
    s.chaos_events.push(ChaosEventIr {
        target: 2,
        fault: Fault::Kill,
        end: s.duration_us,
        ..Default::default()
    });
    let mut a = vec![];
    let r = syssim_core::run_observed(
        &ir,
        &ir.scenarios[0],
        577,
        syssim_core::DEFAULT_MAX_INFLIGHT,
        |e| {
            if e.event == "acquire" {
                a.push((e.at_us, e.deadline_us - e.at_us));
            }
        },
    )
    .unwrap();
    (r, a)
}
#[test]
fn fallback_delay() {
    let (r, a) = trace(0);
    let (s, b) = trace(10000);
    assert_eq!(r.cache_offline_overhead_us, 0);
    assert_eq!(s.cache_offline_overhead_us, 30000);
    assert_eq!(a.len(), 3);
    assert_eq!(b.len(), 3);
    for ((t, x), (u, y)) in a.into_iter().zip(b) {
        assert_eq!(u - t, 10000);
        assert_eq!(x - y, 10000);
    }
}
#[test]
fn expired_before_db() {
    let (r, a) = trace(60000);
    assert!(a.is_empty());
    assert_eq!(r.errors, 3);
    assert_eq!(r.db_busy_us, 0);
    assert!(r.cache_offline_overhead_us < 150000);
}
