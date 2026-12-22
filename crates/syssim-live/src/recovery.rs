use super::*;
use std::sync::{atomic::AtomicUsize, Mutex};
use syssim_core::storm::{Budget, Plan, ResultSet, Sample};
#[derive(clap::Args)]
pub struct Options {
    #[arg(long, visible_alias = "reproduce-metastable")]
    pub metastable: bool,
    #[arg(long, default_value_t = 2.5)]
    spike_multiplier: f64,
    #[arg(long, default_value = "5s")]
    trigger_duration: String,
    #[arg(long, default_value = "20s")]
    recovery_window: String,
}
impl Options {
    fn plan(&self, ir: &SysSimIr) -> Result<Plan> {
        let seconds = |s: &str| {
            s.strip_suffix('s')
                .and_then(|x| x.parse().ok())
                .ok_or("expected whole seconds e.g. 5s")
        };
        Ok(Plan::new(
            ir,
            self.spike_multiplier,
            seconds(&self.trigger_duration)?,
            seconds(&self.recovery_window)?,
        )?)
    }
    pub fn check(
        &self,
        ir: &SysSimIr,
        base: Option<&SysSimIr>,
        md: Option<String>,
        json: Option<String>,
    ) -> Result<bool> {
        let p = self.plan(ir)?;
        let before = base
            .map(|b| self.plan(b))
            .transpose()?
            .map(|x| x.simulate());
        report(&p, &p.simulate(), before, false, md, json)
    }
}
fn report(
    p: &Plan,
    r: &ResultSet,
    base: Option<ResultSet>,
    live: bool,
    md: Option<String>,
    json: Option<String>,
) -> Result<bool> {
    let x = &r.recovery;
    let headline = if !r.baseline_ok {
        "INVALID: baseline violates SLA".into()
    } else if r.pass {
        "RECOVERED (PASS)".into()
    } else {
        format!("METASTABLE FAILURE: This retry change means a {}s spike never recovers (recovery p99 {:.2} ms, error {:.2}%, retries {}). Fix: add retry_budget: 10% or lower max_retries.",p.trigger,x.p99_us as f64/1000.,x.error_bps as f64/100.,x.retries)
    };
    let source = if live {
        "HTTP client observations"
    } else {
        "FIFO service simulation"
    };
    let mut text=format!("{headline}\n\n{source}. {} RPS for 5s, {} RPS for {}s, {} RPS for {}s. Verdict covers only the final 10s of that recovery window.\n\n",p.base,p.peak,p.trigger,p.base,p.window);
    if let Some(b) = &base {
        text += &format!(
            "Base recovery p99 {} us, errors {} bps, pass {}.\n\n",
            b.recovery.p99_us, b.recovery.error_bps, b.pass
        )
    }
    text+="Phase | Requests | p99 ms | Error % | Retries | Suppressed\n---|---:|---:|---:|---:|---:\n";
    for (label, a) in [
        ("Baseline", &r.baseline),
        ("Spike", &r.spike),
        ("Final 10s", x),
    ] {
        text += &format!(
            "{label} | {} | {:.2} | {:.2} | {} | {}\n",
            a.requests,
            a.p99_us as f64 / 1000.,
            a.error_bps as f64 / 100.,
            a.retries,
            a.retries_suppressed_by_budget
        );
    }
    if let Some(f) = md {
        fs::write(f, &text)?
    }
    if let Some(f) = json {
        fs::write(
            f,
            serde_json::to_vec_pretty(
                &json!({"headline":headline,"pass":r.pass,"source":source,"plan":p,"base":base,"result":r}),
            )?,
        )?
    }
    println!("{text}");
    if !r.baseline_ok {
        return Err("invalid baseline".into());
    }
    Ok(r.pass)
}
pub fn live(ir: &SysSimIr, args: Live) -> Result<bool> {
    let plan = args.recovery.plan(ir)?;
    if args.method != "GET" || args.body_file.is_some() || !args.header.is_empty() {
        return Err("recovery uses a local GET fixture".into());
    }
    let client = blind::client(&args.target_url, "GET")?;
    cancel(&client)?;
    let schedule = plan.schedule();
    let cursor = AtomicUsize::new(0);
    let budget = Mutex::new(Budget::default());
    let mut data = vec![Sample::default(); schedule.len()];
    // Establish transport before the timed baseline. No warmup HTTP requests.
    let sockets = (0..128)
        .map(|_| connect(client.addr))
        .collect::<io::Result<Vec<_>>>()?;
    let origin = Instant::now() + Duration::from_millis(500);
    let clock = || origin.elapsed().as_micros() as u64;
    let worker = |connection| {
        let mut socket = Some(connection);
        let mut rows = vec![];
        loop {
            let i = cursor.fetch_add(1, Ordering::Relaxed);
            if i >= schedule.len() || client.stop.load(Ordering::Relaxed) {
                break;
            }
            let due = origin + Duration::from_micros(schedule[i]);
            thread::sleep(due.saturating_duration_since(Instant::now()));
            if plan.budget < 10000 {
                budget.lock().unwrap().primary(clock())
            }
            let mut x = Sample::default();
            loop {
                let start = Instant::now();
                let ok = client.once(&mut socket);
                x.failed = !ok || start.elapsed().as_micros() > plan.timeout as u128;
                if !ok {
                    thread::sleep(
                        Duration::from_micros(plan.timeout).saturating_sub(start.elapsed()),
                    )
                }
                if !x.failed || x.retries >= plan.tries || client.stop.load(Ordering::Relaxed) {
                    break;
                }
                thread::sleep(Duration::from_micros(plan.delay(x.retries)));
                if !budget.lock().unwrap().retry(clock(), plan.budget) {
                    x.suppressed = true;
                    break;
                }
                x.retries += 1
            }
            x.us = due.elapsed().as_micros() as u64;
            rows.push((i, x));
        }
        rows
    };
    thread::scope(|scope| -> Result<()> {
        let handles = sockets
            .into_iter()
            .map(|s| scope.spawn(move || worker(s)))
            .collect::<Vec<_>>();
        for h in handles {
            for (i, x) in h.join().map_err(|_| "load worker failed")? {
                data[i] = x
            }
        }
        Ok(())
    })?;
    if client.stop.load(Ordering::Relaxed) {
        return Err("cancelled".into());
    }
    report(&plan, &plan.score(&data), None, true, args.md, args.json)
}
