use serde_json::Value;
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('|', "&#124;")
}
pub fn render(v: &Value) -> (String, String) {
    let verdict = if v["CLOSED_LOOP_VERIFIED"] == true {
        "VERIFIED"
    } else {
        "OPEN"
    };
    let title = format!("Executive verdict · {verdict}");
    let t = &v["targets"];
    let info=format!("{} · SysSim {} · Simulation only. This report does not certify compliance. Targets are RTO ≤ {} ms, RPO ≤ {} writes and errors ≤ {} bps.",v["created_utc"].as_str().unwrap(),v["version"].as_str().unwrap(),t["rto_target_ms"],t["rpo_target_writes"],t["max_error_bps"]);
    let heading = "DORA Art. 24–25 hypothesis matrix";
    let proof = "Baseline findings and remediated re-test proof";
    let mut html=format!("<!doctype html><html lang=en><meta charset=utf-8><title>{title}</title><style>body{{max-width:1100px;margin:4% auto;font:15px/1.5 system-ui;color:#163344}}h1,h2{{color:#08645c}}table{{border-collapse:collapse;width:100%}}td,th{{padding:6px;border-bottom:1px solid #bdd;text-align:left}}pre{{white-space:pre-wrap;overflow-wrap:anywhere}}@media print{{body{{font-size:9pt;margin:0}}tr,h2{{break-inside:avoid}}h2{{break-after:avoid}}}}</style><body><h1>{title}</h1><p>{info}</p><h2>{heading}</h2><p>{proof}</p><table><thead><tr>");
    let cols = [
        "Hypothesis",
        "Seed",
        "Model",
        "RTO ms",
        "Recovered",
        "RPO writes",
        "Errors / total",
        "Error bps",
        "Result",
    ];
    let mut md = format!(
        "# {title}\n\n{info}\n\n## {heading}\n\n{proof}\n\n| {} |\n|{}\n",
        cols.join(" | "),
        "---|".repeat(cols.len())
    );
    for k in cols {
        html += &format!("<th>{k}</th>")
    }
    html += "</tr></thead><tbody>";
    for test in v["tests"].as_array().unwrap() {
        for side in ["baseline", "remediated"] {
            let r = &test[side];
            let row = [
                escape(test["hypothesis"].as_str().unwrap()),
                test["seed"].to_string(),
                side.into(),
                r["rto_ms"].to_string(),
                r["recovered"].to_string(),
                r["rpo_writes"].to_string(),
                format!("{} / {}", r["errors"], r["requests"]),
                format!("{:.3}", r["error_bps"].as_f64().unwrap()),
                if r["pass"] == true { "PASS" } else { "FAIL" }.into(),
            ];
            md += &format!("| {} |\n", row.join(" | "));
            html += &format!("<tr><td>{}</td></tr>", row.join("</td><td>"));
        }
    }
    html += "</tbody></table>";
    for (key, label) in [
        ("policy", "Policy delta P001–P013"),
        ("models", "Model SHA-256"),
    ] {
        let s = serde_json::to_string_pretty(&v[key]).unwrap();
        md += &format!("\n## {label}\n\n```json\n{s}\n```\n");
        html += &format!("<h2>{label}</h2><pre>{}</pre>", escape(&s));
    }
    (md, html + "</body></html>")
}
