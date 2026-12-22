use super::*;
use std::sync::mpsc::{self, Receiver, Sender};
use syssim_hunt::matrix;
pub type Files = std::collections::BTreeMap<String, String>;
#[derive(Clone)]
pub enum Job {
    RunSim,
    Capacity,
    ComputeBlastRadius,
    HuntCompound,
    RunOptimize {
        min_replicas: u32,
        ha_n_minus_1: bool,
    },
    RunIngest(String),
    ExportIac(usize),
    Write(Vec<(PathBuf, String)>),
}
impl Job {
    pub fn slot(&self) -> usize {
        match self {
            Self::Capacity => 6,
            Self::RunSim => 0,
            Self::ComputeBlastRadius | Self::HuntCompound => 1,
            Self::RunOptimize { .. } => 2,
            Self::RunIngest(_) => 3,
            Self::ExportIac(_) => 4,
            Self::Write(_) => 5,
        }
    }
    pub fn status(&self) -> &'static str {
        match self {
            Self::Capacity => "Computing capacity...",
            Self::RunSim => "Running simulation...",
            Self::ComputeBlastRadius => "Scanning blast-radius cells...",
            Self::HuntCompound => "Searching compound failures...",
            Self::RunOptimize {
                ha_n_minus_1: true, ..
            } => "Verifying N-1 HA frontier...",
            Self::RunOptimize { .. } => "Optimizing...",
            Self::RunIngest(_) => "Reading telemetry...",
            Self::ExportIac(_) => "Rendering manifests...",
            Self::Write(_) => "Saving files...",
        }
    }
}
pub struct Request {
    pub id: u64,
    pub job: Job,
    pub data: Sources,
    pub original: String,
    pub seed: Option<u64>,
}
pub struct Simulation {
    pub ir: SysSimIr,
    pub report: Report,
    pub base: Option<(SysSimIr, Report)>,
}
impl Simulation {
    pub fn baseline(&self) -> (&SysSimIr, &Report) {
        self.base
            .as_ref()
            .map_or((&self.ir, &self.report), |(i, r)| (i, r))
    }
}
pub enum Output {
    Simulation(Box<Simulation>),
    Blast(Matrix),
    Curve(syssim_hunt::capacity::Curve),
    Optimized(Frontier),
    Ingest(syssim_ingest::Output),
    Preview(Files),
    Saved(String),
}
pub struct Reply {
    pub id: u64,
    pub slot: usize,
    pub result: Result<Output, String>,
}
fn manifests(i: &SysSimIr, target: usize) -> Result<Files, String> {
    if target == 3 {
        return syssim_emit::terraform::render(i);
    }
    let mut files = Files::new();
    if target != 1 {
        files.extend(syssim_emit::configs(i)?)
    }
    if target != 2 {
        let (k, v) = syssim_emit::render(i, TARGETS[target])?;
        files.insert(k.into(), v);
    }
    if files.is_empty() {
        return Err("No gateway for Envoy export".into());
    }
    Ok(files)
}
fn save(files: &[(PathBuf, String)]) -> Result<Output, String> {
    for (path, text) in files {
        let dir = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let temp = dir.join(format!(".syssim-{}-tmp", std::process::id()));
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        let write = f.write_all(text.as_bytes()).and_then(|_| f.sync_all());
        drop(f);
        if let Err(e) = write.and_then(|_| fs::rename(&temp, path)) {
            let _ = fs::remove_file(temp);
            return Err(format!("{} {e}", path.display()));
        }
    }
    if files
        .first()
        .is_some_and(|(p, _)| p.ends_with("syssim_report.md"))
    {
        return Ok(Output::Saved(
            "Saved syssim_report.md + syssim_report.json".into(),
        ));
    }
    Ok(Output::Saved(format!(
        "Saved {} file(s) including {}",
        files.len(),
        files[0].0.display()
    )))
}
fn compute(req: &Request) -> Result<Output, String> {
    let data = &req.data;
    match &req.job {
        Job::Write(files) => return save(files),
        Job::RunIngest(input) => {
            let (a, b) = input.split_once('|').unwrap_or((input, ""));
            let read = |s: &str| {
                if s.trim().is_empty() {
                    Ok(String::new())
                } else {
                    syssim_ir::read_text(s.trim()).map_err(|e| e.to_string())
                }
            };
            let (mut traces, mut metrics) = if input.is_empty() {
                (
                    include_str!("../../../examples/telemetry/otel_flash_sale.json").into(),
                    include_str!("../../../examples/telemetry/prom_flash_sale.json").into(),
                )
            } else {
                (read(a)?, read(b)?)
            };
            if metrics.is_empty()
                && traces.contains("\"result\"")
                && !traces.contains("\"resourceSpans\"")
            {
                std::mem::swap(&mut traces, &mut metrics)
            }
            return syssim_ingest::ingest(&data[0], &traces, &metrics).map(Output::Ingest);
        }
        Job::ExportIac(target) => {
            return manifests(
                &syssim_lang::compile(("infra", &data[0]), None, None)?,
                *target,
            )
            .map(Output::Preview)
        }
        _ => (),
    }
    let ir = compile(data, req.seed)?;
    match req.job {
        Job::Capacity => {
            let rate = ir.scenarios[0]
                .workloads
                .first()
                .ok_or("missing workload")?
                .rps;
            syssim_hunt::capacity::run(&ir, (rate / 10).max(1), (rate * 4).clamp(100, 1000000), 8)
                .map(Output::Curve)
        }
        Job::RunSim => {
            let simulate = |i: &SysSimIr| syssim_core::run(i, &i.scenarios[0], i.scenarios[0].seed);
            let report = simulate(&ir)?;
            let base = if req.original == data[0] {
                None
            } else {
                let mut src = data.clone();
                src[0].clone_from(&req.original);
                let b = compile(&src, req.seed)?;
                let r = simulate(&b)?;
                Some((b, r))
            };
            Ok(Output::Simulation(Box::new(Simulation {
                ir,
                report,
                base,
            })))
        }
        Job::ComputeBlastRadius | Job::HuntCompound => matrix::matrix(
            &ir,
            if matches!(req.job, Job::HuntCompound) {
                80
            } else {
                0
            },
        )
        .map(Output::Blast),
        Job::RunOptimize {
            min_replicas,
            ha_n_minus_1,
        } => syssim_hunt::optimize_safe(&ir, &data[0], 8, min_replicas, ha_n_minus_1)
            .map(Output::Optimized),
        _ => unreachable!(),
    }
}
impl Request {
    pub fn run_blocking(self) -> Reply {
        Reply {
            id: self.id,
            slot: self.job.slot(),
            result: compute(&self),
        }
    }
}
pub struct Worker {
    tx: Sender<Request>,
    rx: Receiver<Reply>,
}
impl Worker {
    pub fn start() -> Self {
        let (tx, inbox) = mpsc::channel::<Request>();
        let (sender, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut queue = VecDeque::new();
            loop {
                if queue.is_empty() {
                    let Ok(req) = inbox.recv() else { break };
                    queue.push_back(req)
                }
                for req in inbox.try_iter() {
                    queue.retain(|old| old.job.slot() == 5 || old.job.slot() != req.job.slot());
                    queue.push_back(req)
                }
                if let Some(req) = queue.pop_front() {
                    if sender.send(req.run_blocking()).is_err() {
                        break;
                    }
                }
            }
        });
        Self { tx, rx }
    }
    pub fn poll(&self, state: &mut AppState) -> Result<(), String> {
        for r in self.rx.try_iter() {
            state.receive(r)
        }
        for job in state.pending.drain(..) {
            self.tx.send(job).map_err(|_| "worker disconnected")?
        }
        Ok(())
    }
}
