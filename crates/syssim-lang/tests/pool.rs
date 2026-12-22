use syssim_lang::{compile, format_source};
const SRC:&str="cluster c { host h {} node db postgres on h { pool_max: 1 pool_acquire_timeout: 34ms } route /x: db }";
#[test]
fn roundtrip_timeout() {
    let once = format_source(SRC).unwrap();
    assert!(once.contains("pool_acquire_timeout: 34ms"));
    assert_eq!(once, format_source(&once).unwrap());
    let i = compile(("i", &once), None, None).unwrap();
    assert!(matches!(
        i.nodes[0].kind,
        syssim_ir::NodeKindIr::PostgresCluster {
            pool_acquire_timeout_us: 34000,
            ..
        }
    ));
    let zero = SRC.replace("34ms", "0ms");
    let no = format_source(&zero).unwrap();
    assert!(!no.contains("pool_acquire_timeout"));
    assert_eq!(
        compile(("i", &zero), None, None),
        compile(("i", &no), None, None)
    );
}
#[test]
fn reject_bad_timeout() {
    for x in ["-1ms", "12GB", "abc", "1.2us"] {
        assert!(compile(("i", &SRC.replace("34ms", x)), None, None).is_err())
    }
}
