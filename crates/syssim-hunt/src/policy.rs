use syssim_ir::{NodeKindIr, SysSimIr};
type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;
use syssim_core::Report;
#[derive(serde::Deserialize, Default, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    pub max_monthly_cost_usd: Option<f64>,
    pub min_service_replicas: Option<u32>,
    pub require_gateway_circuit_breaker: bool,
    pub max_service_retries: Option<u32>,
    pub require_exponential_backoff_on_retry: bool,
    pub forbid_oom: bool,
    pub max_p99_regression_pct: Option<f64>,
    pub max_cost_regression_pct: Option<f64>,
}
impl Policy {
    pub fn read(path: Option<String>) -> ResultOf<Self> {
        let Some(p) = path else {
            return Ok(Self::default());
        };
        Self::parse(&syssim_ir::read_text(p)?)
    }
    pub fn parse(text: &str) -> ResultOf<Self> {
        syssim_ir::check_input(text, false)?;
        let rules: Self = serde_json::from_str(text)?;
        if [
            rules.max_monthly_cost_usd,
            rules.max_cost_regression_pct,
            rules.max_p99_regression_pct,
        ]
        .into_iter()
        .flatten()
        .any(|v| v < 0.)
        {
            return Err("policy limits must be nonnegative".into());
        }
        Ok(rules)
    }
    pub fn limits(&self) -> (f64, f64) {
        (
            self.max_p99_regression_pct.unwrap_or_default(),
            self.max_cost_regression_pct.unwrap_or_default(),
        )
    }
    pub fn nodes(&self, i: &SysSimIr) -> Vec<String> {
        let mut errors = vec![];
        for n in &i.nodes {
            let name = &n.name;
            match n.kind {
                NodeKindIr::Service {
                    replicas,
                    max_retries,
                    exponential_backoff,
                    ..
                } => {
                    if let Some(m) = self.min_service_replicas.filter(|m| replicas < *m) {
                        errors.push(format!("P002 {name} replicas {replicas}, minimum {m}"))
                    }
                    if let Some(m) = self.max_service_retries.filter(|m| max_retries > *m) {
                        errors.push(format!("P004 {name} retries {max_retries}, maximum {m}"))
                    }
                    if self.require_exponential_backoff_on_retry
                        && max_retries > 0
                        && !exponential_backoff
                    {
                        errors.push(format!("P005 {name} exponential_backoff false, required true for {max_retries} retries"))
                    }
                }
                NodeKindIr::Gateway {
                    circuit_breaker: false,
                    ..
                } if self.require_gateway_circuit_breaker => {
                    errors.push(format!("P003 {name} circuit_breaker false, required true"))
                }
                _ => (),
            }
        }
        errors
    }
    pub fn check(
        &self,
        scenario: &str,
        cost: f64,
        run: Option<&Report>,
        base: Option<&Report>,
    ) -> Vec<String> {
        let mut e = vec![];
        if let Some(m) = self.max_monthly_cost_usd.filter(|m| cost > *m) {
            e.push(format!(
                "P001 {scenario} monthly USD {cost:.2}, maximum {m:.2}"
            ))
        }
        if let Some(r) = run {
            if self.forbid_oom && r.oom_kills > 0 {
                e.push(format!(
                    "P006 {scenario} OOM kills {}, maximum 0",
                    r.oom_kills
                ))
            }
            if let Some(b) = base {
                for (id, metric, x, y, limit) in [
                    (
                        "P007",
                        "p99 us",
                        b.p99_us as f64,
                        r.p99_us as f64,
                        self.max_p99_regression_pct,
                    ),
                    (
                        "P008",
                        "monthly USD",
                        b.cost.monthly_usd,
                        cost,
                        self.max_cost_regression_pct,
                    ),
                ] {
                    if let Some(m) = limit.filter(|m| y > x * (1. + m / 100.)) {
                        e.push(format!(
                            "{id} {scenario} {metric} {x} -> {y}, maximum increase {m}%"
                        ))
                    }
                }
            }
        }
        e
    }
}
