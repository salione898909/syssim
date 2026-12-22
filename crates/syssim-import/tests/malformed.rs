use syssim_import::{convert, envoy};
#[test]
fn invalid_manifests() {
    for n in 1..=35 {
        assert!(convert(&format!("services:\n  app:\n    mem_limit: -{n}MB"), false).is_err());
        assert!(convert(&format!("kind: Deployment\nmetadata: {{name: app}}\nspec:\n  replicas: 10000000{n:02}\n  template:\n    spec:\n      containers: [{{image: app}}]"),true).is_err());
        assert!(envoy::gateway(&format!(
            "clusters: [{{name: app, outlier_detection: {{failure_percentage_threshold: {}}}}}]",
            100 + n
        ))
        .is_err());
    }
    for v in [
        "",
        "---",
        "services: []",
        "services: {a: {depends_on: [b]}, b: {depends_on: [a]}}",
        "services: {a: {image: []}}",
    ] {
        assert!(convert(v, false).is_err())
    }
    assert!(convert(&"[".repeat(65), true).is_err());
}
