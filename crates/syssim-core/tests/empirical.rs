use syssim_core::run;
use syssim_lang::compile;
#[test]
fn profiles_are_neutral_by_default() {
    let i=("infra","cluster a {host h {ram: 2GB} node api service on h {} node web gateway on h {} link l web -> api {} route /x: web -> api }");
    let o = Some((
        "op",
        "scenario demo {duration: 1s workload /x constant 100rps}",
    ));
    let load = |profile| compile(i, Some(("prof", profile)), o);
    let a = load("profile test {endpoint /x {}}").unwrap();
    let b=load("profile test {provenance: \"catalog_estimate\" endpoint /x {service_sigma: 0 base_err_bps: 0}}").unwrap();
    assert_eq!(a, b);
    let c=load("profile test {provenance: \"empirical_calibrated\" endpoint /x {service_sigma: 0.31 base_err_bps: 10000}}").unwrap();
    assert_eq!(c.badge(), "CALIBRATED");
    let r = run(&c, &c.scenarios[0], 42).unwrap();
    assert_eq!(r.errors, 100);
    assert!(load("profile test {endpoint /x {service_sigma: NaN}}").is_err());
    assert!(load("profile test {endpoint /x {base_err_bps: 10001}}").is_err());
}
