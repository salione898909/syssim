//! Native terminal frontend. AppState contains no terminal handles.
use crossterm::{
    cursor::Show,
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode as K, KeyEvent,
        KeyModifiers as Mod,
    },
    execute,
    terminal::{self, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{CrosstermBackend, TestBackend},
    Terminal,
};
use std::{
    collections::VecDeque,
    fs,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use syssim_core::Report;
use syssim_hunt::{
    matrix::{Cell, Matrix},
    policy::Policy,
    Frontier,
};
use syssim_ir::{NodeKindIr::*, *};
pub mod worker;
use worker::*;
mod view;
pub use view::render;
mod ide;
mod keys;
mod tools;
pub use tools::{Project, Tool};
pub mod mouse;
use mouse::{Action, LayoutHitMap};
pub type Sources = [String; 3];
const TARGETS: [&str; 4] = ["docker", "k8s", "envoy", "terraform"];
const PRESETS: [&str; 11] = [
    "flash_sale",
    "oom_stress",
    "production",
    "fault_lab",
    "global_shop",
    "ecommerce_payments",
    "ai_inference_pipeline",
    "fintech_ledger",
    "fullstack_vite_go_kafka",
    "polyglot_microservices",
    "edge_ai_realtime",
];
#[derive(clap::ValueEnum, Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Tab {
    #[default]
    Overview,
    Blast,
    Optimize,
    Policy,
    Source,
    Export,
    Map,
}
const TABS: [Tab; 7] = [
    Tab::Overview,
    Tab::Blast,
    Tab::Optimize,
    Tab::Policy,
    Tab::Source,
    Tab::Export,
    Tab::Map,
];
#[derive(clap::Args)]
pub struct Options {
    #[arg(long,default_value_t=0,value_parser=clap::value_parser!(u8).range(0..=2))]
    pub map_view: u8,
    #[arg(long)]
    pub no_fx: bool,
    #[arg(long)]
    pub watch: bool,
    pub infra: Option<PathBuf>,
    #[arg(long)]
    pub profile: Option<PathBuf>,
    pub op: Option<PathBuf>,
    #[arg(long)]
    pub policy: Option<String>,
    #[arg(long)]
    pub seed: Option<u64>,
    #[arg(long)]
    pub no_color: bool,
    #[arg(long)]
    pub ascii: bool,
    #[arg(long, conflicts_with = "ascii")]
    pub unicode: bool,
    #[arg(long,default_value_t=200,value_parser=clap::value_parser!(u64).range(1..=60000))]
    pub tick_ms: u64,
    #[arg(long, value_name = "WxH")]
    pub snapshot: Option<String>,
    #[arg(long,value_enum,default_value_t=Tab::Overview)]
    pub tab: Tab,
}
pub fn preset(n: usize) -> Sources {
    let mut files = [
        include_str!("../../../examples/flash_sale/flash_sale.infra"),
        include_str!("../../../examples/flash_sale/order_api.prof"),
        include_str!("../../../examples/flash_sale/black_friday.op"),
    ];
    match n {
        1 => {
            files = [
                include_str!("../../../examples/oom_stress/stress.infra"),
                include_str!("../../../examples/oom_stress/stress.prof"),
                include_str!("../../../examples/oom_stress/stress.op"),
            ]
        }
        2 => files[0] = include_str!("../../../examples/policy/production.infra"),
        4 => {
            files = [
                include_str!("../../../examples/multi_region/global_shop.infra"),
                include_str!("../../../examples/multi_region/global_shop.prof"),
                include_str!("../../../examples/multi_region/region_failover.op"),
            ]
        }
        5 => {
            files = [
                include_str!("../../../examples/real_world/ecommerce_payments/cluster.infra"),
                include_str!("../../../examples/real_world/ecommerce_payments/api.prof"),
                include_str!("../../../examples/real_world/ecommerce_payments/load.op"),
            ]
        }
        6 => {
            files = [
                include_str!("../../../examples/real_world/ai_inference_pipeline/cluster.infra"),
                include_str!("../../../examples/real_world/ai_inference_pipeline/api.prof"),
                include_str!("../../../examples/real_world/ai_inference_pipeline/load.op"),
            ]
        }
        7 => {
            files = [
                include_str!("../../../examples/real_world/fintech_ledger/cluster.infra"),
                include_str!("../../../examples/real_world/fintech_ledger/api.prof"),
                include_str!("../../../examples/real_world/fintech_ledger/load.op"),
            ]
        }
        8 => {
            files = [
                include_str!("../../../examples/fullstack_vite_go_kafka/cluster.infra"),
                include_str!("../../../examples/fullstack_vite_go_kafka/api.prof"),
                include_str!("../../../examples/fullstack_vite_go_kafka/load.op"),
            ]
        }
        9 => {
            files = [
                include_str!("../../../examples/polyglot_microservices/cluster.infra"),
                include_str!("../../../examples/polyglot_microservices/api.prof"),
                include_str!("../../../examples/polyglot_microservices/load.op"),
            ]
        }
        10 => {
            files = [
                include_str!("../../../examples/edge_ai_realtime/cluster.infra"),
                include_str!("../../../examples/edge_ai_realtime/api.prof"),
                include_str!("../../../examples/edge_ai_realtime/load.op"),
            ]
        }
        3 => files[2] = include_str!("../../../examples/policy/compound.op"),
        _ => (),
    }
    files.map(str::to_owned)
}
fn compile(src: &Sources, seed: Option<u64>) -> Result<SysSimIr, String> {
    let mut ir = syssim_lang::compile(
        ("infra", &src[0]),
        (!src[1].trim().is_empty()).then_some(("prof", &src[1])),
        Some(("op", &src[2])),
    )?;
    if ir.scenarios.is_empty() {
        return Err("op:1:1 E005 scenario required".into());
    }
    if let Some(value) = seed {
        for s in &mut ir.scenarios {
            s.seed = value
        }
    }
    Ok(ir)
}
pub enum Modal {
    Tool(Tool),
    Help,
    Presets(usize),
    Confirm(Vec<(PathBuf, String)>),
    Input(String),
    Review,
}
pub struct AppState {
    pub map_view: usize,
    pub editor: ide::Editor,
    pub no_fx: bool,
    pub theme: usize,
    pub frame_tick: usize,
    pub project: Project,
    pub hits: std::cell::RefCell<LayoutHitMap>,
    last_click: Option<(Action, Instant)>,
    pub src: Sources,
    original: Sources,
    pub name: String,
    pub policy: Policy,
    pub seed: Option<u64>,
    pub tab: Tab,
    pub modal: Option<Modal>,
    pub ascii: bool,
    pub mono: bool,
    pub quit: bool,
    pub sim: Option<Box<Simulation>>,
    pub time: usize,
    pub playing: bool,
    pub curve: Option<syssim_hunt::capacity::Curve>,
    pub matrix: Option<Matrix>,
    pub x: usize,
    pub y: usize,
    pub pair: bool,
    pub frontier: Option<Frontier>,
    pub pick: usize,
    pub ha: bool,
    pub floor: u32,
    pub node: usize,
    pub knob: usize,
    pub buffer: usize,
    pub scroll: usize,
    pub offset: usize,
    pub target: usize,
    pub preview: Files,
    pub ingest: Option<syssim_ingest::Output>,
    pub diagnostic: String,
    pub message: String,
    undo: Vec<String>,
    pub pending: VecDeque<Request>,
    next: u64,
    pub latest: [u64; 7],
    running: [Option<&'static str>; 7],
    phase: usize,
    jump: bool,
}
impl AppState {
    pub fn new(src: Sources, name: String) -> Self {
        Self {
            map_view: 0,
            editor: Default::default(),
            no_fx: false,
            theme: 0,
            frame_tick: 0,
            project: Project::default(),
            original: src.clone(),
            hits: Default::default(),
            last_click: None,
            src,
            name,
            policy: Policy::parse(include_str!(
                "../../../examples/policy/production_policy.json"
            ))
            .expect("embedded policy"),
            seed: None,
            tab: Tab::Overview,
            modal: None,
            ascii: true,
            mono: false,
            quit: false,
            sim: None,
            time: 0,
            playing: false,
            curve: None,
            matrix: None,
            x: 0,
            y: 0,
            pair: false,
            frontier: None,
            pick: 0,
            ha: true,
            floor: 1,
            node: 0,
            knob: 0,
            buffer: 0,
            scroll: 0,
            offset: 0,
            target: 0,
            preview: Files::new(),
            ingest: None,
            diagnostic: String::new(),
            message: String::new(),
            undo: vec![],
            pending: VecDeque::new(),
            next: 0,
            latest: [0; 7],
            running: [None; 7],
            phase: 0,
            jump: false,
        }
    }
    pub fn dispatch(&mut self, job: Job) {
        let slot = job.slot();
        self.next += 1;
        self.latest[slot] = self.next;
        self.running[slot] = Some(job.status());
        self.message.clear();
        self.pending.push_back(Request {
            job,
            id: self.next,
            data: self.src.clone(),
            original: self.original[0].clone(),
            seed: self.seed,
        })
    }
    fn clear_slot(&mut self, k: usize) {
        self.latest[k] = 0;
        self.running[k] = None;
        self.pending.retain(|req| req.job.slot() != k)
    }
    pub fn refresh(&mut self) {
        for k in 0..5 {
            self.clear_slot(k)
        }
        self.project.panels = [0; 4];
        self.project.report_pending = false;
        self.sim = None;
        self.clear_slot(6);
        self.curve = None;
        self.matrix = None;
        self.frontier = None;
        self.preview.clear();
        self.ingest = None;
        self.diagnostic.clear();
        self.time = 0;
        self.playing = false;
        self.pick = 0;
        self.pair = false;
        self.jump = false;
        self.dispatch(Job::RunSim);
        self.select(self.tab);
    }
    pub fn select(&mut self, tab: Tab) {
        self.hits.get_mut().0.clear();
        self.tab = tab;
        self.offset = 0;
        match tab {
            Tab::Blast if self.matrix.is_none() && self.running[1].is_none() => {
                self.dispatch(Job::ComputeBlastRadius)
            }
            Tab::Export if self.preview.is_empty() && self.running[4].is_none() => {
                self.dispatch(Job::ExportIac(self.target))
            }
            _ => (),
        }
    }
    pub fn optimize(&mut self) {
        self.pick = 0;
        self.frontier = None;
        self.dispatch(Job::RunOptimize {
            min_replicas: self.floor.max(if self.ha { 2 } else { 1 }),
            ha_n_minus_1: self.ha,
        })
    }
    pub fn run_blocking(&mut self) {
        while let Some(job) = self.pending.pop_front() {
            self.receive(job.run_blocking())
        }
    }
    pub fn receive(&mut self, r: Reply) {
        if self.latest[r.slot] != r.id {
            return;
        }
        self.running[r.slot] = None;
        match r.result {
            Err(e) => {
                if r.slot == 0 {
                    self.show_diagnostic(&e)
                }
                self.message = e.lines().next().unwrap_or("Job failed").into()
            }
            Ok(Output::Simulation(sim)) => {
                if self.jump {
                    self.time = sim.ir.scenarios[0]
                        .chaos_events
                        .first()
                        .map_or(0, |c| (c.at / 1000000) as usize)
                        .min(sim.report.timeseries.len().saturating_sub(1));
                    self.jump = false
                }
                self.sim = Some(sim)
            }
            Ok(Output::Curve(c)) => {
                self.offset = 0;
                self.curve = Some(c)
            }
            Ok(Output::Blast(m)) => {
                self.pair = m.synergy.is_some();
                self.matrix = Some(m);
                if std::mem::take(&mut self.project.report_pending) {
                    self.report()
                }
            }
            Ok(Output::Optimized(f)) => self.frontier = Some(f),
            Ok(Output::Preview(files)) => self.preview = files,
            Ok(Output::Ingest(v)) => {
                self.ingest = Some(v);
                self.modal = Some(Modal::Review)
            }
            Ok(Output::Saved(msg)) => self.message = msg,
        }
    }
    fn show_diagnostic(&mut self, e: &str) {
        self.diagnostic = e.into();
        if self.editor.insert {
            return;
        }
        self.buffer = if e.starts_with("prof:") {
            1
        } else if e.starts_with("op:") {
            2
        } else {
            0
        };
        self.scroll = self.error_line().saturating_sub(3)
    }
    fn error_line(&self) -> usize {
        self.diagnostic
            .split(':')
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0)
    }
    pub fn cell(&self) -> Option<&Cell> {
        let matrix = self.matrix.as_ref()?;
        if self.pair {
            return matrix.synergy.as_ref();
        }
        matrix.cells.iter().find(|c| {
            Some(&c.node) == matrix.nodes.get(self.y) && Some(&c.fault) == matrix.faults.get(self.x)
        })
    }
    pub fn tick(&mut self) {
        self.phase = self.phase.wrapping_add(1);
        if !self.no_fx {
            self.frame_tick = self.frame_tick.wrapping_add(1)
        }
        if self
            .editor
            .pending
            .is_some_and(|t| t.elapsed() >= Duration::from_millis(160))
        {
            self.editor.pending = None;
            self.refresh()
        }
        if self.playing && self.modal.is_none() {
            self.step(1);
            if self.time >= self.last() {
                self.playing = false
            }
        }
    }
    fn last(&self) -> usize {
        self.sim
            .as_ref()
            .map_or(0, |s| s.report.timeseries.len().saturating_sub(1))
    }
    fn step(&mut self, n: isize) {
        self.time = self.time.saturating_add_signed(n).min(self.last())
    }
    pub fn snapshot(&self, w: u16, h: u16) -> io::Result<String> {
        if w == 0 || h == 0 || u32::from(w) * u32::from(h) > 65535 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "snapshot requires positive dimensions with at most 65535 cells",
            ));
        }
        let mut t = Terminal::new(TestBackend::new(w, h))?;
        t.draw(|f| render(f, self))?;
        let mut out = String::new();
        for row in t.backend().buffer().content().chunks(w as usize) {
            for c in row {
                out += c.symbol()
            }
            out.push('\n')
        }
        Ok(out)
    }
}
struct TerminalGuard;
fn restore() {
    let _ = terminal::disable_raw_mode();
    let _ = execute!(
        io::stdout(),
        DisableMouseCapture,
        LeaveAlternateScreen,
        Show,
        crossterm::style::ResetColor
    );
}
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        restore()
    }
}
fn interactive(s: &mut AppState, ms: u64) -> Result<(), Box<dyn std::error::Error>> {
    let prev = std::sync::Arc::new(std::panic::take_hook());
    let hook = prev.clone();
    std::panic::set_hook(Box::new(move |info| {
        restore();
        hook(info)
    }));
    let result = (|| {
        let _guard = TerminalGuard;
        terminal::enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, EnableMouseCapture)?;
        let mut term = Terminal::new(CrosstermBackend::new(io::stdout()))?;
        term.clear()?;
        let worker = Worker::start();
        let interval = Duration::from_millis(ms);
        let mut start = Instant::now();
        let mut poll = start;
        loop {
            worker.poll(s)?;
            if poll.elapsed() >= Duration::from_millis(500) {
                s.watch_tick();
                poll = Instant::now()
            }
            if s.quit && s.running[5].is_none() {
                break;
            }
            if start.elapsed() >= interval {
                s.tick();
                start = Instant::now()
            }
            term.draw(|f| render(f, s))?;
            if event::poll(
                interval
                    .saturating_sub(start.elapsed())
                    .min(Duration::from_millis(80)),
            )? {
                match event::read()? {
                    Event::Key(key) if key.kind == event::KeyEventKind::Press && !s.quit => {
                        s.key(key)
                    }
                    Event::Mouse(m) if !s.quit => s.mouse(m),
                    Event::Resize(_, _) => {
                        term.autoresize()?;
                        term.clear()?
                    }
                    _ => (),
                }
            }
        }
        Ok(())
    })();
    std::panic::set_hook(Box::new(move |info| prev(info)));
    result
}
pub fn check_tty(snapshot: bool, stdin: bool, stdout: bool) -> Result<(), String> {
    if !snapshot && (!stdin || !stdout) {
        Err("syssim tui needs a TTY on stdin and stdout. Use --snapshot 120x36 for headless output.".into())
    } else {
        Ok(())
    }
}
pub fn launch(o: Options) -> Result<(), Box<dyn std::error::Error>> {
    check_tty(
        o.snapshot.is_some(),
        io::stdin().is_terminal(),
        io::stdout().is_terminal(),
    )?;
    let zero = o.infra.is_none() && o.profile.is_none() && o.op.is_none();
    let name = o
        .infra
        .as_ref()
        .map_or_else(|| PRESETS[0].into(), |p| p.display().to_string());
    let mut src = preset(0);
    if o.infra.is_some() {
        src[1].clear()
    }
    let mut project = Project {
        paths: [o.infra, o.profile, o.op],
        watch: o.watch,
        ..Default::default()
    };
    let mut diagnostic = None;
    match project.load(&src) {
        Ok(v) => src = v,
        Err(e) if o.watch && o.snapshot.is_none() => {
            project.retry = true;
            diagnostic = Some(e)
        }
        Err(e) => return Err(e.into()),
    }
    let mut s = AppState::new(src, name);
    s.project = project;
    s.no_fx = o.no_fx || o.snapshot.is_some();
    if o.policy.is_some() {
        s.policy = Policy::read(o.policy)?
    }
    s.seed = o.seed;
    s.mono = o.no_color || std::env::var_os("NO_COLOR").is_some();
    s.ascii = !o.unicode;
    s.tab = o.tab;
    s.map_view = o.map_view as usize;
    if let Some(size) = o.snapshot {
        let (a, b) = size
            .split_once(['x', 'X'])
            .ok_or("expected --snapshot WxH")?;
        let (w, h) = (a.parse::<u16>()?, b.parse::<u16>()?);
        if w >= 60 && h >= 18 && u32::from(w) * u32::from(h) <= 65535 {
            s.refresh();
            if s.tab == Tab::Optimize {
                s.optimize()
            }
            s.run_blocking()
        }
        io::stdout().write_all(s.snapshot(w, h)?.as_bytes())?;
        return Ok(());
    }
    if let Some(e) = diagnostic {
        s.show_diagnostic(&e);
        s.message = e
    } else {
        s.refresh()
    }
    if zero && s.tab == Tab::Overview {
        s.modal = Some(Modal::Presets(0))
    }
    interactive(&mut s, o.tick_ms)
}
