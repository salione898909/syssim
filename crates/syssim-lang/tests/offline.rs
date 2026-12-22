use syssim_lang::{compile, format_source};
const D: &str =
    "cluster c {host h {} node cache redis on h { offline_latency: 10ms } route /x: cache }";
#[test]
fn redis_round_trip() {
    let fmt = format_source(D).unwrap();
    assert_eq!(
        fmt,
        format_source(&D.replace("offline_latency", "client_timeout")).unwrap()
    );
    assert_eq!(fmt, format_source(&fmt).unwrap());
    assert_eq!(
        compile(("i", D), None, None),
        compile(("i", &fmt), None, None)
    );
    assert!(!format_source(&D.replace("10ms", "0ms"))
        .unwrap()
        .contains("offline_latency"));
}
#[test]
fn invalid_delay() {
    for val in ["-1ms", "10GB", "1ms client_timeout: 2ms"] {
        assert!(compile(("i", &D.replace("10ms", val)), None, None).is_err());
    }
}

#[test]
fn explicit_zero_preserves_legacy_redis() {
    let omitted = D.replace("offline_latency: 10ms", "");
    let original = compile(("i", &omitted), None, None).unwrap();
    for value in ["0", "0ms", "0us"] {
        let explicit = D.replace("10ms", value);
        assert_eq!(original, compile(("i", &explicit), None, None).unwrap());
        assert_eq!(format_source(&omitted), format_source(&explicit));
    }
}
