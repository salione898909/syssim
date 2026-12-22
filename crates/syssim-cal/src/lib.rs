use serde::Deserialize;
#[derive(Deserialize, Debug)]
pub struct Sample {
    pub concurrency: f64,
    pub rps: f64,
    #[serde(default)]
    pub p50_us: f64,
    #[serde(default)]
    pub p99_us: f64,
    #[serde(default)]
    pub ram_mb: f64,
    #[serde(default)]
    pub err_rate: f64,
}
pub fn parse(data: &str) -> Result<Vec<Sample>, String> {
    if data.trim_start().starts_with('[') {
        serde_json::from_str(data).map_err(|e| e.to_string())
    } else {
        csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .from_reader(data.as_bytes())
            .deserialize()
            .collect::<Result<_, _>>()
            .map_err(|e| e.to_string())
    }
}
#[derive(Debug)]
pub struct Fit {
    pub alpha: f64,
    pub beta: f64,
    pub baseline: f64,
    pub r_squared: f64,
}
impl Fit {
    pub fn profile(&self, node: &str) -> String {
        format!("profile calibrated {{\n  usl {node} {{ alpha: {:.12} beta: {:.12} r_squared: {:.8} }}\n}}\n",self.alpha,self.beta,self.r_squared)
    }
}
// Profile out the linear scale parameter at every simplex vertex.
pub fn fit(data: &[Sample]) -> Result<Fit, String> {
    let mut levels = vec![];
    for s in data {
        if !s.concurrency.is_finite() || !s.rps.is_finite() || s.concurrency < 1. || s.rps <= 0. {
            return Err("invalid sample".into());
        }
        if !levels.contains(&s.concurrency) {
            levels.push(s.concurrency)
        }
    }
    if levels.len() < 3 {
        return Err("need three distinct concurrency levels for baseline, alpha and beta".into());
    }
    let mean = data.iter().map(|s| s.rps).sum::<f64>() / data.len() as f64;
    let total = data.iter().map(|s| (s.rps - mean).powi(2)).sum::<f64>();
    if total == 0. {
        return Err("R² undefined for constant throughput".into());
    }
    let eval = |[a, b]: [f64; 2]| {
        let capacity = |n: f64| n / (1. + (a + b * n) * (n - 1.));
        let mut xy = 0.;
        let mut xx = 0.;
        for s in data {
            let x = capacity(s.concurrency);
            xy += x * s.rps;
            xx += x * x
        }
        let baseline = xy / xx;
        let loss = data
            .iter()
            .map(|s| (s.rps - baseline * capacity(s.concurrency)).powi(2))
            .sum::<f64>();
        (loss, baseline)
    };
    let mut v = [[0., 0.], [0.1, 0.], [0., 0.01]];
    let step = |x: [f64; 2], y: [f64; 2], k: f64| [0, 1].map(|i| (x[i] + k * (y[i] - x[i])).abs());
    for _ in 0..350 {
        v.sort_by(|a, b| eval(*a).0.total_cmp(&eval(*b).0));
        let [x, y, z] = v;
        let m = step(x, y, 0.5);
        let r = step(m, z, -1.);
        let f = eval(r).0;
        if f < eval(x).0 {
            let e = step(m, z, -2.);
            v[2] = if eval(e).0 < f { e } else { r }
        } else if f < eval(y).0 {
            v[2] = r
        } else {
            let c = step(m, z, if f < eval(z).0 { -0.5 } else { 0.5 });
            if eval(c).0 < f.min(eval(z).0) {
                v[2] = c
            } else {
                v[1] = step(x, y, 0.5);
                v[2] = step(x, z, 0.5)
            }
        }
    }
    let [alpha, beta] = v[0];
    let (loss, baseline) = eval(v[0]);
    let r_squared = 1. - loss / total;
    if !r_squared.is_finite() {
        return Err("ill-conditioned fit".into());
    }
    Ok(Fit {
        alpha,
        beta,
        baseline,
        r_squared,
    })
}
#[test]
fn recover() {
    let mut data = String::from("concurrency,rps\n");
    for n in [1., 2., 4., 8., 16., 32.] {
        data += &format!("{n},{}\n", 500. * n / (1. + (0.04 + 0.002 * n) * (n - 1.)))
    }
    let f = fit(&parse(&data).unwrap()).unwrap();
    assert!((f.alpha - 0.04).abs() < 1e-7 && (f.beta - 0.002).abs() < 1e-7 && f.r_squared > 0.99999)
}

/// A paced low-load cohort. Never supply holdout samples here.
#[derive(Clone, Debug, serde::Serialize, Deserialize)]
pub struct Probe {
    pub rps: u32,
    pub concurrency: u32,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub err_bps: u32,
}
pub struct TailFit {
    pub cpu_cost_us: u64,
    pub service_sigma: f64,
    pub base_err_bps: u32,
    pub usl: Fit,
}
pub fn calibrate(data: &[Probe], overhead: u64) -> Result<TailFit, String> {
    let mut points = Vec::new();
    let mut median = vec![];
    let mut spread = vec![];
    let mut errors = 0.;
    let mut weight = 0.;
    for p in data {
        if p.p50_us == 0
            || p.p50_us > p.p95_us
            || p.p95_us > p.p99_us
            || p.err_bps >= 10000
            || p.rps == 0
        {
            return Err("invalid low-load probe".into());
        }
        let m = p.p50_us as f64;
        median.push(p.p50_us.saturating_sub(overhead).max(1));
        spread.push(((p.p99_us as f64 / m).ln() / 2.3263).clamp(0., 1.5));
        errors += p.err_bps as f64 * p.rps as f64;
        weight += p.rps as f64;
        // Inverse median demand at the measured batch concurrency, not offered RPS.
        points.push(Sample {
            concurrency: p.concurrency as f64,
            rps: 1e6 * p.concurrency as f64 / m,
            p50_us: m,
            p99_us: p.p99_us as f64,
            ram_mb: 0.,
            err_rate: p.err_bps as f64 / 1e4,
        });
    }
    let usl = fit(&points)?;
    median.sort_unstable();
    spread.sort_by(f64::total_cmp);
    let j = data.len() / 2;
    Ok(TailFit {
        cpu_cost_us: median[j],
        service_sigma: spread[j],
        base_err_bps: (errors / weight).round() as u32,
        usl,
    })
}
#[test]
fn tail_fit() {
    let p: Vec<_> = (1..4)
        .map(|n| Probe {
            rps: 40 * n,
            concurrency: n,
            p50_us: 1000,
            p95_us: 1700,
            p99_us: 2000,
            err_bps: 12,
        })
        .collect();
    let x = calibrate(&p, 100).unwrap();
    assert_eq!((x.cpu_cost_us, x.base_err_bps), (900, 12));
    assert!((x.service_sigma - 0.298).abs() < 0.001);
    assert!(calibrate(&p[..2], 0).is_err())
}
