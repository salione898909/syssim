const I: &str = include_str!("../../../examples/flash_sale/flash_sale.infra");
const P: &str = include_str!("../../../examples/flash_sale/order_api.prof");
const O: &str = include_str!("../../../examples/policy/compound.op");
fn parse(i: &str, o: &str) -> syssim_ir::SysSimIr {
    syssim_lang::compile(("i", i), Some(("p", P)), Some(("o", o))).unwrap()
}
#[test]
fn floors_and_spof() {
    let bad = I.replace("replicas: 4", "replicas: 1 min_replicas: 2");
    assert!(syssim_lang::compile(("i", &bad), None, None)
        .unwrap_err()
        .contains("E011"));
    let ir = parse(&I.replace("replicas: 4", "replicas: 1"), O);
    let r = syssim_core::run(&ir, &ir.scenarios[0], 42).unwrap();
    assert_eq!(r.assertions.last().unwrap().1, 1);
    for (floor, local) in [(3, 2), (2, 3)] {
        let src = I.replace("replicas: 4", &format!("replicas: 4 min_replicas: {local}"));
        let res = syssim_hunt::optimize_safe(&parse(&src, O), &src, 5, floor, true).unwrap();
        assert!(res.ha_n_minus_1_verified && !res.frontier.is_empty());
        for p in res.frontier {
            assert!(matches!(
                parse(&p.infra, O).nodes[1].kind,
                syssim_ir::NodeKindIr::Service { replicas: 3.., .. }
            ))
        }
    }
}
#[test]
fn replay_every_cell_and_pair() {
    let matrix = syssim_hunt::matrix::matrix(&parse(I, O), 16).unwrap();
    assert!(matrix.pairs_tested <= 16);
    let pair = matrix.synergy.unwrap();
    assert!(!pair.sla_pass);
    for c in matrix.cells.iter().chain([&pair]) {
        let ir = parse(I, &c.replay_op);
        let s = &ir.scenarios[0];
        let r = syssim_core::run(&ir, s, s.seed).unwrap();
        assert_eq!(
            (r.p99_us, r.error_rate_bps, r.pass),
            (c.p99_us, c.error_rate_bps, c.sla_pass)
        )
    }
}
#[test]
fn reject_candidate_that_only_passes_with_both_replicas() {
    let src = I
        .replace("replicas: 4", "replicas: 2")
        .replace("workers_per_replica: 512", "workers_per_replica: 1")
        .replace("max_retries: 4", "max_retries: 0");
    let scenario="scenario workers { seed: 1 duration: 1s workload /order constant 2000rps assert error_rate < 1% }";
    let ir = parse(&src, scenario);
    assert!(syssim_core::run(&ir, &ir.scenarios[0], 1).unwrap().pass);
    let res = syssim_hunt::optimize_safe(&ir, &src, 1, 2, true).unwrap();
    assert!(res.frontier.is_empty() && !res.ha_n_minus_1_verified);
}
