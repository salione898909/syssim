//! Interactive project files, local incident capture and keyboard/mouse dialogs.
use super::*;
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};
use syssim_lang::open;

#[derive(Default)]
pub struct Project {
    pub paths: [Option<PathBuf>; 3],
    pub watch: bool,
    pub(super) files: Vec<(PathBuf, Option<SystemTime>)>,
    pub(super) retry: bool,
    pub original_op: Option<String>,
    pub panels: [usize; 4],
    pub report_pending: bool,
}
fn stamp(p: &Path) -> Option<SystemTime> {
    p.metadata().ok()?.modified().ok()
}
impl Project {
    pub fn load(&mut self, previous: &Sources) -> Result<Sources, String> {
        let mut src = previous.clone();
        let mut files = vec![];
        for (index, path) in self.paths.iter().enumerate() {
            if let Some(path) = path {
                let d = open(path)?;
                src[index] = d.text;
                files.extend(d.files);
            }
        }
        if self.paths[0].is_some() && self.paths[2].is_none() {
            let i = syssim_lang::compile(("infra", &src[0]), None, None)?;
            let ep = i
                .endpoints
                .first()
                .ok_or("provide an operation file or a route")?;
            src[2]=format!("scenario preview {{ duration: 10s workload {} constant 100rps assert error_rate < 1% }}",ep.path)
        }
        self.files = files
            .into_iter()
            .map(|p| {
                let t = stamp(&p);
                (p, t)
            })
            .collect();
        self.original_op = None;
        self.retry = false;
        Ok(src)
    }
}
pub enum Tool {
    Palette(String, usize),
    Chaos { row: usize, values: [usize; 4] },
    Files(PathBuf, Vec<PathBuf>, usize),
}
const COMMANDS: [&str; 11] = [
    "Blast radius",
    "Capacity curve",
    "Optimize services",
    "Save report",
    "Export IaC",
    "Preset picker",
    "Quick chaos",
    "Watch files",
    "HA mode toggle",
    "Open file",
    "Overview",
];
fn filtered(q: &str) -> Vec<&'static str> {
    let q = q.to_ascii_lowercase();
    let mut hits: Vec<_> = COMMANDS
        .into_iter()
        .filter(|cmd| cmd.to_ascii_lowercase().contains(&q))
        .collect();
    hits.sort_by_key(|cmd| !cmd.to_ascii_lowercase().starts_with(&q));
    hits
}
const FAULTS: [&str; 4] = ["kill", "delay", "loss", "kill_region"];
fn targets(s: &AppState, f: usize) -> Vec<String> {
    let Some(sim) = &s.sim else { return vec![] };
    let i = &sim.ir;
    match f {
        0 => i.nodes.iter().map(|n| n.name.clone()).collect(),
        1 | 2 => i.links.iter().map(|l| l.name.clone()).collect(),
        _ => i
            .hosts
            .iter()
            .map(|h| h.region.clone())
            .filter(|r| !r.is_empty())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect(),
    }
}
impl Tool {
    fn browser(dir: PathBuf) -> Result<Self, String> {
        let mut entries = fs::read_dir(&dir)
            .map_err(|e| e.to_string())?
            .flatten()
            .map(|e| e.path())
            .filter(|f| {
                !f.is_symlink()
                    && (f.is_dir()
                        || matches!(
                            f.extension().and_then(|e| e.to_str()),
                            Some("infra" | "prof" | "op")
                        ))
            })
            .collect::<Vec<_>>();
        entries.sort_by_cached_key(|p| (!p.is_dir(), p.clone()));
        if let Some(up) = dir.parent() {
            entries.insert(0, up.into())
        }
        Ok(Self::Files(dir, entries, 0))
    }
    pub fn rows(&self, s: &AppState, max: usize) -> (&'static str, Vec<String>, usize) {
        let (title, head, items, n) = match self {
            Self::Palette(q, n) => (
                "COMMAND PALETTE",
                format!("Filter > {q}_"),
                filtered(q)
                    .into_iter()
                    .map(String::from)
                    .collect::<Vec<_>>(),
                *n,
            ),
            Self::Files(dir, entries, n) => (
                "OPEN FILE",
                dir.display().to_string(),
                entries
                    .iter()
                    .map(|p| {
                        if Some(p.as_path()) == dir.parent() {
                            "../".into()
                        } else {
                            format!(
                                "{}{}",
                                p.file_name().unwrap_or_default().to_string_lossy(),
                                if p.is_dir() { "/" } else { "" }
                            )
                        }
                    })
                    .collect(),
                *n,
            ),
            Self::Chaos {
                row,
                values: [f, t, start, dur],
            } => {
                let list = targets(s, *f);
                (
                    "QUICK CHAOS",
                    "Up/down select   Left/right adjust   Enter apply".into(),
                    vec![
                        format!(
                            "Fault        < {} > {}",
                            FAULTS[*f],
                            ["", "50 ms", "10%", ""][*f]
                        ),
                        format!(
                            "Target       < {} >",
                            list.get(*t).map_or("Unavailable", String::as_str)
                        ),
                        format!("Start        < {start}s >"),
                        format!("Duration     < {dur}s >"),
                        "[ Inject & Run ]".into(),
                        "[ Clear Custom Faults ]".into(),
                    ],
                    *row,
                )
            }
        };
        let skip = n.saturating_sub(max.saturating_sub(1));
        let mut lines = vec![head];
        for (k, label) in items.iter().enumerate().skip(skip).take(max) {
            lines.push(format!("{} {label}", if n == k { ">" } else { " " }))
        }
        (title, lines, skip)
    }
}
impl AppState {
    pub fn watch_tick(&mut self) {
        if self.editor.insert
            || (self.src != self.original && self.project.original_op.is_none())
            || !self.project.watch
            || (!self.project.retry && self.project.files.iter().all(|(p, t)| stamp(p) == *t))
        {
            return;
        }
        match self.project.load(&self.original) {
            Ok(src) => {
                self.replace_source(src);
                let sec = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    % 86400;
                self.message = format!(
                    "Reloaded at {:02}:{:02}:{:02} UTC",
                    sec / 3600,
                    sec / 60 % 60,
                    sec % 60
                )
            }
            Err(e) => {
                self.project.retry = true;
                self.diagnostic = e.clone();
                self.message = e.lines().next().unwrap_or("Reload failed").into()
            }
        }
    }
    fn replace_source(&mut self, src: Sources) {
        self.editor = Default::default();
        self.original = src.clone();
        self.src = src;
        self.undo.clear();
        self.scroll = 0;
        self.node = 0;
        self.knob = 0;
        self.x = 0;
        self.y = 0;
        self.refresh()
    }
    pub fn open_file(&mut self, path: PathBuf) -> Result<(), String> {
        let index = match path.extension().and_then(|x| x.to_str()) {
            Some("infra") => 0,
            Some("prof") => 1,
            Some("op") => 2,
            _ => return Err("Select a SysSim source".into()),
        };
        let mut paths = self.project.paths.clone();
        let mut previous = self.original.clone();
        if index == 0 {
            previous[1].clear();
            let dir = path.parent().unwrap_or(Path::new("."));
            for (n, name) in [(1, "api.prof"), (2, "load.op")] {
                let p = dir.join(name);
                paths[n] = p.is_file().then_some(p)
            }
        }
        paths[index] = Some(path.clone());
        let mut project = Project {
            paths,
            watch: self.project.watch,
            ..Default::default()
        };
        let src = project.load(&previous)?;
        self.name = project.paths[0]
            .as_ref()
            .unwrap_or(&path)
            .display()
            .to_string();
        self.tab = crate::Tab::Overview;
        self.project = project;
        self.replace_source(src);
        Ok(())
    }
    // Requests may finish in a later bucket after the last arrival.
    fn last_traffic_second(&self) -> usize {
        self.sim
            .as_ref()
            .and_then(|a| a.report.timeseries.iter().rposition(|b| b.rps > 0))
            .unwrap_or(0)
    }
    pub fn action(&mut self, c: char) {
        match c {
            ':' => self.modal = Some(Modal::Tool(Tool::Palette(String::new(), 0))),
            'x' => {
                if self.sim.is_some() {
                    self.modal = Some(Modal::Tool(Tool::Chaos {
                        row: 0,
                        values: [0, 0, self.last_traffic_second().min(10), 5],
                    }))
                } else {
                    self.message = "Run a valid simulation first".into()
                }
            }
            'o' => {
                let dir = self
                    .project
                    .paths
                    .iter()
                    .flatten()
                    .next()
                    .and_then(|p| p.parent())
                    .and_then(|p| p.canonicalize().ok())
                    .or_else(|| std::env::current_dir().ok())
                    .unwrap_or_else(|| ".".into());
                match Tool::browser(dir) {
                    Ok(t) => self.modal = Some(Modal::Tool(t)),
                    Err(e) => self.message = e,
                }
            }
            'W' => {
                self.project.watch = !self.project.watch;
                self.message = if !self.project.watch {
                    "Watch OFF"
                } else if self.project.paths.iter().all(Option::is_none) {
                    "Watch ON - open files with o"
                } else {
                    "Watch ON"
                }
                .into();
                if self.project.watch {
                    self.watch_tick()
                }
            }
            'S' => self.report(),
            _ => (),
        }
    }
    pub fn choose(&mut self, n: usize) {
        if let Some(Modal::Tool(mut tool)) = self.modal.take() {
            let k = match &mut tool {
                Tool::Palette(_, v) | Tool::Files(_, _, v) => {
                    *v = n;
                    K::Enter
                }
                Tool::Chaos { row, .. } => {
                    *row = n % 10;
                    if n >= 10 {
                        K::Left
                    } else if n < 4 {
                        K::Right
                    } else {
                        K::Enter
                    }
                }
            };
            self.tool_key(tool, k)
        }
    }
    pub fn tool_key(&mut self, mut tool: Tool, k: K) {
        use K::*;
        if k == Esc {
            return;
        }
        let delta = match k {
            Up => -1,
            Down | Tab => 1,
            PageDown => 8,
            PageUp => -8,
            _ => 0,
        };
        let adjust = |n: &mut usize, len: usize| {
            *n = n.saturating_add_signed(delta).min(len.saturating_sub(1))
        };
        match &mut tool {
            Tool::Palette(q, n) => {
                match k {
                    Backspace => {
                        q.pop();
                        *n = 0
                    }
                    Char(c) if !c.is_control() && q.len() < 128 => {
                        q.push(c);
                        *n = 0
                    }
                    _ => (),
                }
                let choices = filtered(q);
                adjust(n, choices.len());
                if k == Enter {
                    if let Some(&cmd) = choices.get(*n) {
                        match cmd {
                            "Blast radius" => {
                                self.curve = None;
                                self.select(crate::Tab::Blast)
                            }
                            "Capacity curve" => {
                                self.tab = crate::Tab::Blast;
                                self.curve = None;
                                self.dispatch(Job::Capacity)
                            }
                            "Optimize services" => {
                                self.select(crate::Tab::Optimize);
                                self.optimize()
                            }
                            "Export IaC" => self.select(crate::Tab::Export),
                            "Preset picker" => self.modal = Some(Modal::Presets(0)),
                            "HA mode toggle" => {
                                self.select(crate::Tab::Optimize);
                                self.key(KeyEvent::new(Char('h'), Mod::NONE))
                            }
                            "Watch files" => self.action('W'),
                            "Open file" => self.action('o'),
                            "Quick chaos" => self.action('x'),
                            "Save report" => self.action('S'),
                            _ => self.select(crate::Tab::Overview),
                        }
                        return;
                    }
                }
            }
            Tool::Files(dir, entries, n) => {
                adjust(n, entries.len());
                let path = match k {
                    Backspace => dir.parent().map(Path::to_owned),
                    Enter => entries.get(*n).cloned(),
                    _ => None,
                };
                if let Some(path) = path {
                    if path.is_dir() {
                        match Tool::browser(path) {
                            Ok(t) => tool = t,
                            Err(e) => self.message = e,
                        }
                    } else {
                        if let Err(e) = self.open_file(path) {
                            self.message = e
                        }
                        return;
                    }
                }
            }
            Tool::Chaos { row, values } => {
                adjust(row, 6);
                if matches!(k, Left | Right | Char('+') | Char('-')) {
                    let d = if matches!(k, Left | Char('-')) { -1 } else { 1 };
                    match *row {
                        0 => {
                            values[0] = (values[0] as isize + d).rem_euclid(4) as usize;
                            values[1] = 0
                        }
                        1 => {
                            let len = targets(self, values[0]).len().max(1);
                            values[1] = (values[1] as isize + d).rem_euclid(len as isize) as usize
                        }
                        2 => {
                            values[2] = values[2]
                                .saturating_add_signed(d)
                                .min(self.last_traffic_second())
                        }
                        3 => {
                            values[3] = values[3].saturating_add_signed(d).clamp(1, self.last() + 1)
                        }
                        _ => (),
                    }
                }
                if k == Enter {
                    if *row == 5 {
                        if let Some(old) = self.project.original_op.take() {
                            self.src[2] = old;
                            self.refresh()
                        }
                        return;
                    }
                    let [f, t, start, dur] = *values;
                    if let Some(target) = targets(self, f).get(t) {
                        let target = if f == 3 {
                            format!("\"{target}\"")
                        } else {
                            target.clone()
                        };
                        let change = format!(
                            "\n  chaos at {start}s {} {target}{} for {dur}s\n",
                            FAULTS[f],
                            ["", " 50ms", " 10%", ""][f]
                        );
                        let mut op = self.src[2].clone();
                        if let Some((idx, _)) = syssim_lang::words(&op)
                            .unwrap_or_default()
                            .into_iter()
                            .find(|(_, v)| *v == "}")
                        {
                            op.insert_str(idx, &change);
                            self.project
                                .original_op
                                .get_or_insert_with(|| self.src[2].clone());
                            self.src[2] = op;
                            self.tab = crate::Tab::Overview;
                            self.refresh();
                            self.time = start;
                            self.message = format!("Injected {} at {start}s", FAULTS[f]);
                            return;
                        }
                    }
                }
            }
        }
        self.modal = Some(Modal::Tool(tool))
    }
    pub fn report(&mut self) {
        let Some(a) = &self.sim else {
            self.message = "Wait for a valid simulation".into();
            return;
        };
        if self.running[5].is_some() {
            return;
        }
        let Some(m) = &self.matrix else {
            self.project.report_pending = true;
            if self.running[1].is_none() {
                self.dispatch(Job::ComputeBlastRadius)
            }
            return;
        };
        let i = &a.ir;
        let r = &a.report;
        let errors = view::violations(self, a);
        let verdict = if r.pass && errors.is_empty() {
            "PASS"
        } else {
            "FAIL"
        };
        let mut highlights = m.cells.iter().collect::<Vec<_>>();
        highlights.sort_by_key(|c| std::cmp::Reverse((!c.sla_pass, c.error_rate_bps, c.p99_us)));
        highlights.truncate(5);
        let faults = i.scenarios[0]
            .chaos_events
            .iter()
            .filter(|c| view::active(c, self.time as u64))
            .collect::<Vec<_>>();
        let topology=i.nodes.iter().map(|n|json!({"node":n.name,"host":i.hosts[n.host_id as usize].name,"region":i.hosts[n.host_id as usize].region})).collect::<Vec<_>>();
        let mut md=format!("# {} incident report\n\n**{verdict}** at replay second {}. SLA {}. Policy {}.\n\n{} requests, {} errors, p99 {:.2} ms, ${:.2}/month.\n\n## Topology\n\n",i.cluster_name,self.time,if r.pass{"PASS"}else{"FAIL"},if errors.is_empty(){"PASS"}else{"FAIL"},r.requests,r.errors,r.p99_us as f64/1000.,r.cost.monthly_usd);
        for node in &topology {
            md += &format!(
                "- {} on {} {}\n",
                node["node"], node["host"], node["region"]
            )
        }
        md += "\n## Policy and active faults\n\n";
        if errors.is_empty() && faults.is_empty() {
            md += "No violations or active faults.\n"
        }
        for e in &errors {
            md += &format!("- {e}\n")
        }
        let mut details = vec![];
        for f in faults {
            let name = match f.fault {
                Fault::KillHost => &i.hosts[f.target as usize].name,
                Fault::KillRegion => &i.hosts[f.target as usize].region,
                Fault::Delay | Fault::Loss | Fault::Partition => &i.links[f.target as usize].name,
                _ => &i.nodes[f.target as usize].name,
            };
            md += &format!("- {:?} on {name} at {}s\n", f.fault, f.at / 1000000);
            details.push(json!({"name":name,"event":f}))
        }
        md += "\n## Blast radius\n\n";
        for c in &highlights {
            md += &format!(
                "- {} / {} | {} bps errors | p99 {} us\n",
                c.node, c.fault, c.error_rate_bps, c.p99_us
            )
        }
        let data = json!({"cluster":i.cluster_name,"second":self.time,"verdict":verdict,"sla_pass":r.pass,"policy_pass":errors.is_empty(),"violations":errors,"circuit_open_rejects":r.circuit_open_rejects,"requests":r.requests,"errors":r.errors,"p99_us":r.p99_us,"monthly_usd":r.cost.monthly_usd,"topology":topology,"active_faults":details,"blast_radius":highlights});
        self.dispatch(Job::Write(vec![
            ("syssim_report.md".into(), md),
            ("syssim_report.json".into(), format!("{data:#}\n")),
        ]));
    }
}
