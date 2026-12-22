use syssim_core::run;
use syssim_lang::compile;
#[test]
fn budget_in_cents_and_region_override() {
    let infra = r#"cluster c {cloud:"aws" region:"us-east-1" host h {cloud:"azure" region:"westeurope" ram:4GB} node api service on h {} route /a: api}"#;
    let op="scenario budget {duration:1s workload /a constant 1rps assert c.monthly_cost < 1.50 assert monthly_cost > 1.50}";
    let ir = compile(("i", infra), None, Some(("o", op))).unwrap();
    assert_eq!(ir.hosts[0].cloud, "azure");
    let r = run(&ir, &ir.scenarios[0], 42).unwrap();
    assert!(!r.pass && !r.assertions[0].2 && r.assertions[1].2);
    assert_eq!(
        r.assertions[1].1,
        (r.cost.monthly_usd * 100.).round() as u64
    );
    assert_eq!(r.cost.nodes.len(), 1);
    assert!(r.cost.usd_per_million_success.is_some());
}
