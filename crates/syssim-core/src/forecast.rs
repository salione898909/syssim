use super::*;
#[derive(Serialize)]
pub struct Forecast {
    pub monthly_error_budget_minutes: f64,
    pub simulated_error_ratio: f64,
    pub burn_rate: f64,
    pub budget_exhaustion_hours: Option<f64>,
    pub alert_tier_triggered: &'static str,
    pub late_successes: u64,
}
pub fn forecast(
    ir: &SysSimIr,
    s: &ScenarioIr,
    target: f64,
    ms: f64,
    days: u32,
) -> Result<(Report, Forecast), String> {
    if !(0. < target && target < 1. && ms.is_finite() && ms > 0. && days > 0 && days <= 3650) {
        return Err("invalid SLO limits".into());
    }
    let mut late = 0;
    let r = run_observed(ir, s, s.seed, DEFAULT_MAX_INFLIGHT, |e| {
        if e.event == "success" && (e.at_us - e.start_us) as f64 > ms * 1000. {
            late += 1
        }
    })?;
    if r.requests == 0 {
        return Err("no requests to forecast".into());
    }
    let ratio = (r.errors + late) as f64 / r.requests as f64;
    let budget = (1. - target) * days as f64 * 1440.;
    let burn = ratio / (1. - target);
    Ok((
        r,
        Forecast {
            monthly_error_budget_minutes: (budget * 1e9).round() / 1e9,
            simulated_error_ratio: ratio,
            burn_rate: burn,
            budget_exhaustion_hours: (burn > 0.).then(|| days as f64 * 24. / burn),
            alert_tier_triggered: if burn >= 14.4 {
                "PAGE_CRITICAL"
            } else if burn >= 6. {
                "PAGE_HIGH"
            } else if burn >= 3. {
                "TICKET_WARN"
            } else {
                "HEALTHY"
            },
            late_successes: late,
        },
    ))
}
