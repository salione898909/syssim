//! Embedded registry. Custom entries are registered once before starting CLI workers.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct EngineSpec {
    pub id: String,
    pub category: String,
    pub family: String,
    pub default_protocol: String,
    pub default_port: u16,
    pub default_image: String,
    pub concurrency_model: String,
    pub base_latency_us: u64,
    pub tail_multiplier: f64,
    pub base_mem_bytes: u64,
    pub usl_alpha: f32,
    pub usl_beta: f32,
    pub cost_profile: String,
    pub iac_hint: String,
    #[serde(default = "workers")]
    pub workers: u32,
}
fn workers() -> u32 {
    32
}
static ALL: OnceLock<Vec<EngineSpec>> = OnceLock::new();
fn builtin() -> Vec<EngineSpec> {
    serde_json::from_str(include_str!("../engines.json")).expect("embedded catalog")
}
pub fn all() -> &'static [EngineSpec] {
    ALL.get_or_init(builtin)
}
pub fn register(text: &str) -> Result<(), String> {
    if text.len() > 2_000_000 {
        return Err("catalog too large".into());
    }
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let items: Vec<EngineSpec> = serde_json::from_value(if v.is_array() {
        v
    } else if v.get("engines").is_some() {
        v["engines"].clone()
    } else {
        serde_json::json!([v])
    })
    .map_err(|e| e.to_string())?;
    let mut a = builtin();
    if items.is_empty() || items.len() > 1024 {
        return Err("invalid catalog length".into());
    }
    for e in items {
        if e.id.is_empty()
            || e.id.len() > 64
            || !e.id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
            || !a.iter().any(|x| x.category == e.category)
            || a.iter().any(|x| x.id == e.id)
            || !(1..=65535).contains(&e.workers)
            || e.default_port == 0
            || e.base_latency_us > 60000000
            || e.base_mem_bytes > 1 << 50
            || !(1.0..=1000.).contains(&e.tail_multiplier)
            || !(0.0..=1.).contains(&e.usl_alpha)
            || !(0.0..=1.).contains(&e.usl_beta)
            || e.default_image.is_empty()
            || !e
                .default_image
                .bytes()
                .all(|x| x.is_ascii_alphanumeric() || b"./_:-@".contains(&x))
        {
            return Err("invalid or duplicate engine spec".into());
        }
        a.push(e)
    }
    ALL.set(a).map_err(|_| "catalog already loaded".into())
}
pub fn get(id: &str) -> Option<&'static EngineSpec> {
    all().iter().find(|e| e.id == id)
}
pub fn suggest(id: &str) -> &'static str {
    all()
        .iter()
        .min_by_key(|e| {
            let mut d = (0..=e.id.len()).collect::<Vec<_>>();
            for (i, a) in id.bytes().take(64).enumerate() {
                let mut prev = i;
                d[0] = i + 1;
                for (j, b) in e.id.bytes().enumerate() {
                    let n = (prev + usize::from(a != b)).min(d[j] + 1).min(d[j + 1] + 1);
                    prev = d[j + 1];
                    d[j + 1] = n
                }
            }
            d[e.id.len()]
        })
        .map_or("custom", |x| x.id.as_str())
}
impl EngineSpec {
    pub fn snippet(&self) -> String {
        if self.category == "mesh" {
            return format!("mesh: \"{}\"", self.id);
        }
        format!(
            "node {}_node {} on app {{ engine: \"{}\" }}",
            self.id, self.category, self.id
        )
    }
}
#[test]
fn embedded() {
    assert!(all().len() >= 200);
    assert_eq!(suggest("kafak"), "kafka");
    assert!(register("[]").is_err())
}

/// Dense tensor peaks, decimal bandwidth and an illustrative USD/hour snapshot.
#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Gpu {
    pub id: &'static str,
    pub memory_gb: u64,
    pub bandwidth_gbs: u64,
    pub fp16_tflops: f64,
    pub fp8_tflops: Option<f64>,
    pub usd_hour: f64,
}
pub const GPUS: [Gpu; 3] = [
    Gpu {
        id: "nvidia_h100_sxm",
        memory_gb: 80,
        bandwidth_gbs: 3350,
        fp16_tflops: 989.5,
        fp8_tflops: Some(1979.),
        usd_hour: 4.39,
    },
    Gpu {
        id: "nvidia_a100_80gb",
        memory_gb: 80,
        bandwidth_gbs: 2000,
        fp16_tflops: 312.,
        fp8_tflops: None,
        usd_hour: 2.19,
    },
    Gpu {
        id: "nvidia_l40s",
        memory_gb: 48,
        bandwidth_gbs: 864,
        fp16_tflops: 362.05,
        fp8_tflops: Some(733.),
        usd_hour: 1.09,
    },
];
pub fn gpu(id: &str) -> Option<Gpu> {
    GPUS.into_iter().find(|g| g.id == id)
}
