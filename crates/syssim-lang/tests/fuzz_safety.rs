use syssim_lang::compile;
const I: &str = include_str!("../../../examples/multi_region/global_shop.infra");
#[test]
fn invalid_quantities_and_references() {
    for j in 1..=101 {
        let infra = I.replace("8GB", &format!("{j}18446744073709551616TB"));
        let profile = format!("profile shop {{ endpoint /buy {{ cpu_cost: {j}unknown }} }}");
        let scenario = format!("scenario load {{duration: 2s workload /unknown{j} constant 1rps}}");
        assert!(compile(("i", &infra), None, None).is_err());
        assert!(compile(("i", I), Some(("p", &profile)), None).is_err());
        assert!(compile(("i", I), None, Some(("s", &scenario))).is_err());
    }
    let trimmed = I.trim_end();
    for cut in [1, 4, 24, 88, trimmed.len() - 1] {
        assert!(compile(("i", &trimmed[..cut]), None, None).is_err())
    }
    for x in ["{".repeat(65), " ".repeat(16777217)] {
        assert!(compile(("i", &x), None, None).unwrap_err().contains("E013"))
    }
}
#[test]
fn scale_bounds() {
    for f in [
        "min: 13 max: 12",
        "min: 1 max: 12",
        "min: 2 max: 12 target_load: 0%",
        "min: 2 max: 12 target_load: 100%",
    ] {
        let src = I.replace("min: 2 max: 12 target_load: 60%", f);
        assert!(compile(("i", &src), None, None)
            .unwrap_err()
            .contains("E012"))
    }
}
