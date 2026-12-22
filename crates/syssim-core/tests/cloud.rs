fn simulate(edge: &str, steps: &str) -> syssim_core::Report {
    let infra=format!("cluster test {{ host app {{ram: 8GB}} node cd cdn on app {{hit_rate: {edge} edge_latency: 1ms}} node api external_api on app {{error_rate: 0% rate_limit: 10rps}} node other service on app {{}} link x cd -> api {{}} link y cd -> other {{}} route /q {{ {steps} }} }}");
    let i = syssim_lang::compile(
        ("i", &infra),
        None,
        Some((
            "o",
            "scenario test {duration: 1s workload /q constant 100rps}",
        )),
    )
    .unwrap();
    syssim_core::run(&i, &i.scenarios[0], 42).unwrap()
}
#[test]
fn origin_and_rate() {
    let a = simulate("100%", "cd -> api");
    let b = simulate("0%", "cd -> api");
    assert_eq!(a.errors, 0);
    assert_eq!(b.errors, 90);
    assert!(b.cost.nodes[1] > a.cost.nodes[1]);
}
#[test]
fn rollouts() {
    let a = simulate("0%", "cd -> other");
    let b = simulate("0%", "cd -> other shadow cd -> api");
    assert_eq!(a.p99_us, b.p99_us);
    assert_eq!(b.errors, 0);
    assert!(b.cost.nodes[1] > 0.);
    let c = simulate("0%", "cd -> other canary 50% cd -> api");
    assert!((20..60).contains(&c.errors));
}
