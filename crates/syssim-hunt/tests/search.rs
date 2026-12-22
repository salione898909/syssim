use syssim_core::run;
use syssim_hunt::{hunt, optimize};
use syssim_lang::compile;
const SRC: &str = "cluster test {host h {} node app service on h { replicas: 3 } route /x: app }";
const OP: &str = "scenario s { duration:1s workload /x constant 5rps assert error_rate < 1% }";
#[test]
fn counterexample_replay() {
    let i = compile(("i", SRC), None, Some(("op", OP))).unwrap();
    let h = hunt(&i, 10).unwrap();
    let f = &h[0];
    assert!(f.adjacent_pass);
    assert_eq!(f.threshold, 3);
    assert_eq!(f.scenario, hunt(&i, 10).unwrap()[0].scenario);
    let j = compile(("i", SRC), None, Some(("replay", &f.scenario))).unwrap();
    assert!(!run(&j, &j.scenarios[0], f.seed).unwrap().pass)
}
#[test]
fn passing_frontier() {
    let i = compile(("i", SRC), None, Some(("op", OP))).unwrap();
    let r = optimize(&i, SRC, 6).unwrap();
    assert_eq!(r.recommendations.len(), 3);
    let best = &r.recommendations[0];
    assert!(best.monthly_usd < run(&i, &i.scenarios[0], 42).unwrap().cost.monthly_usd);
    assert!(best.infra.contains("replicas: 1"));
    assert!(best.diff.starts_with("--- original.infra"));
}
#[test]
fn delay_and_load_search() {
    let infra="cluster demo {host h {} node edge gateway on h {max_rps:25rps} node cache redis on h {} link read edge -> cache {} route /x: edge -> cache}";
    let scenario="scenario simple {duration:1s workload /x constant 10rps assert p99 < 7ms assert error_rate < 1%}";
    let i = compile(("i", infra), None, Some(("op", scenario))).unwrap();
    let hits = hunt(&i, 24).unwrap();
    assert!(hits
        .iter()
        .any(|h| h.fault == "delay read 7ms" && h.adjacent_pass));
    assert!(hits.iter().any(|h| h.fault == "load 3x" && h.adjacent_pass));
    for h in hits {
        let j = compile(("i", infra), None, Some(("replay", &h.scenario))).unwrap();
        assert!(!run(&j, &j.scenarios[0], h.seed).unwrap().pass)
    }
}
