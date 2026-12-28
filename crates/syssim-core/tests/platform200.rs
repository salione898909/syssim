use syssim_core::{replay, run, Arrival};
use syssim_ir::SysSimIr;
fn fixture(infra: &str, profile: &str, op: &str) -> SysSimIr {
    let model = syssim_lang::compile(
        ("infra", infra),
        Some(("profile", profile)),
        Some(("op", op)),
    )
    .unwrap();
    assert_eq!(
        SysSimIr::from_binary(&model.binary().unwrap()).unwrap(),
        model
    );
    model
}
#[test]
fn transfer_time() {
    let gpu = include_str!("../../../examples/ai_pd_disagg/disagg_rdma.infra");
    for (wire, delay) in [
        ("rdma_400g", 15 + 6554),
        ("tcp_25g", 250 + 104858),
        ("nvlink", 5 + 365),
    ] {
        let model = fixture(
            &gpu.replace("rdma_400g", wire).replace("60%", "50%"),
            "profile p {endpoint /context {call llm {prompt_tokens: 2000 output_tokens: 2}}}",
            "scenario s {duration: 1s workload /context constant 1rps}",
        );
        let m = run(&model, &model.scenarios[0], 42).unwrap().scale.unwrap();
        assert_eq!(m.prefix_cache_saved_tokens, 1000);
        assert_eq!(m.kv_transfer_p99_us, delay);
    }
}
#[test]
fn replay_preserves_simultaneous_arrivals() {
    let model = syssim_lang::compile(
        (
            "i",
            include_str!("../../../examples/incident_replay/before.infra"),
        ),
        Some((
            "p",
            include_str!("../../../examples/incident_replay/app.prof"),
        )),
        None,
    )
    .unwrap();
    let mut rows:Vec<Arrival>=serde_json::from_str(r#"[{"timestamp_us":1,"endpoint":"/buy"},{"timestamp_us":1,"endpoint":"/buy"},{"timestamp_us":1,"endpoint":"/buy"}]"#).unwrap();
    assert_eq!(replay(&model, &rows).unwrap().errors, 1);
    rows[2].timestamp_us = 60001;
    assert_eq!(replay(&model, &rows).unwrap().errors, 0);
    rows.reverse();
    assert!(replay(&model, &rows).is_err());
}
#[test]
fn only_unapplied_commits_are_lost() {
    let db = include_str!("../../../examples/db_failover_rpo/async.infra");
    let prof = include_str!("../../../examples/db_failover_rpo/app.prof");
    for (delay, expected) in [("0ms", 0), ("200ms", 2)] {
        let model = fixture(
            &db.replace(
                "critical_writes:",
                &format!("replication_delay: {delay} critical_writes:"),
            ),
            prof,
            "scenario s {duration: 3s workload /pay constant 10rps at 1s kill primary pg_main}",
        );
        assert_eq!(
            run(&model, &model.scenarios[0], 42)
                .unwrap()
                .scale
                .unwrap()
                .rpo_lost_writes,
            expected
        );
    }
}
