use syssim_lang::compile;
const BASE:&str="cluster c { host h {} node a service on h {timeout:0us} node b redis on h {} link ab a -> b {} route /: a -> b }";
fn check(i: &str, p: &str, o: &str) -> String {
    compile(
        ("i", i),
        (!p.is_empty()).then_some(("p", p)),
        (!o.is_empty()).then_some(("o", o)),
    )
    .unwrap_err()
}
macro_rules! test {
    ($id:ident,$i:expr,$p:expr,$o:expr) => {
        #[test]
        #[allow(non_snake_case)]
        fn $id() {
            let e = check($i, $p, $o);
            assert!(e.contains(stringify!($id)) && e.contains('^'), "{e}")
        }
    };
}
test!(E001, "cluster c {node a service on x {}}", "", "");
test!(E002, "cluster c {host h {} host h {}}", "", "");
test!(E003, &BASE.replace("timeout:0us", "replicas:0"), "", "");
test!(E004, &BASE.replace("host h {}", "host h {ram:1MB}"), "", "");
test!(
    E005,
    BASE,
    "",
    "scenario c {duration:1s workload /x constant 1rps}"
);
test!(
    E006,
    &BASE.replace("route", "link ba b -> a {} route"),
    "",
    ""
);
test!(
    E007,
    BASE,
    "",
    "scenario c {duration:1s workload / constant 1rps chaos at 2s kill a}"
);
test!(E008, BASE, "profile p {usl a {alpha:-1 beta:0}}", "");
test!(E009, BASE, "profile p {endpoint /x {}}", "");
test!(
    E010,
    &BASE.replace("b {} route", "b {protocol:http} route"),
    "",
    ""
);
#[test]
fn units() {
    let i = compile(
        (
            "i",
            &BASE.replace("host h {}", "host h { ram:1000GB page_cache:85.5% }"),
        ),
        None,
        None,
    )
    .unwrap();
    assert_eq!(i.hosts[0].ram_bytes, 1000 << 30);
    assert_eq!(i.hosts[0].page_cache_bps, 8550)
}
#[test]
fn exact_location() {
    let msg = check("cluster c {\n  node a service on missing {}\n}", "", "");
    assert_eq!(
        msg,
        "i:2:21 E001 undefined reference\n  node a service on missing {}\n                    ^"
    );
}
#[test]
fn bad_bounds() {
    for src in [
        "cluster c { host h {page_cache:100.01%} }",
        "cluster c {host h {} node db postgres on h { pool_max:0 }}",
    ] {
        assert!(check(src, "", "").contains("E003"))
    }
}
#[test]
fn window_bounds() {
    for (pattern, code) in [
        ("window 1s..1s constant 1rps", "E003"),
        ("window 1s..3s ramp 1rps 2rps", "E007"),
        ("window 1s..2s spike 1rps 2rps hold 2s", "E003"),
    ] {
        assert!(check(
            BASE,
            "",
            &format!("scenario x {{duration:2s workload / {pattern}}}")
        )
        .contains(code))
    }
}
#[test]
fn comments_and_redis_budget() {
    assert!(check("cluster c {/* unfinished", "", "").contains("unterminated block comment"));
    assert!(check(&BASE.replace("host h {}", "host h {ram:1GB}"), "", "").contains("E004"));
    let i = compile(
        (
            "i",
            &BASE.replace(
                "timeout:0us",
                r#"image:"acme.io/orders:2" /* hello */ timeout:0us"#,
            ),
        ),
        None,
        None,
    )
    .unwrap();
    assert_eq!(i.nodes[0].image.as_deref(), Some("acme.io/orders:2"));
}
#[test]
fn cyclic_call_plan() {
    let input="cluster c {host h {} node a service on h {} node b service on h {} link ab a -> b {} link ba b -> a {} route /x {a -> b; b -> a}}";
    assert!(check(input, "", "").contains("E006"))
}
