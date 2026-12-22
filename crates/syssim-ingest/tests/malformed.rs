use serde_json::json;
use syssim_ingest::ingest;
const I: &str = include_str!("../../../examples/multi_region/global_shop.infra");
#[test]
fn invalid_telemetry() {
    for n in 1..=51 {
        let span =
            json!({"traceId":"t","spanId":"id","startTimeUnixNano":n*10000,"endTimeUnixNano":0});
        let trace = json!({"resourceSpans":[{"scopeSpans":[{"spans":[span]}]}]});
        assert!(ingest(I, &trace.to_string(), "")
            .unwrap_err()
            .contains("ends before"));
        let data =
            json!({"data":{"result":[{"metric":{"__name__":"rps"},"values":[[0,4],[n,"NaN"]]}]}});
        assert!(ingest(I, "", &data.to_string()).is_err());
    }
    for s in ["{}", "{\"resourceSpans\":[]}", "{\"data\":{\"result\":[]}}"] {
        assert!(ingest(I, s, "").is_err());
        assert!(ingest(I, "", s).is_err())
    }
    assert!(ingest(I, "", &"[".repeat(65)).is_err());
}
