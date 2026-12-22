use super::*;
use K::{BackTab, Backspace, Char, Down, Enter, Esc, Left, PageDown, PageUp, Right, Up};
pub struct Knob(pub &'static str, pub u64, pub u64, pub &'static str);
impl Knob {
    pub fn value(&self, delta: i32) -> String {
        if self.3 == "bool" {
            return ((self.1 == 1) ^ (delta != 0)).to_string();
        }
        let x = match delta {
            1 => self.1.saturating_add(self.2),
            -1 => self.1.saturating_sub(self.2),
            _ => self.1,
        };
        let x = if self.3 == "%" { x.min(100) } else { x };
        format!("{x}{}", self.3)
    }
}
pub fn knobs(n: &NodeIr) -> Vec<Knob> {
    let count = |k, v: u32| Knob(k, v.into(), 1, "");
    let flag = |k, b: bool| Knob(k, b.into(), 1, "bool");
    match n.kind {
        Cdn { .. } | ObjectStore { .. } | ExternalApi { .. } => vec![],
        Service {
            replicas,
            min_replicas,
            workers_per_replica,
            max_retries,
            retry_budget_bps,
            exponential_backoff,
            ..
        } => vec![
            count("replicas", replicas),
            count("min_replicas", min_replicas.unwrap_or(1)),
            count("workers_per_replica", workers_per_replica),
            count("max_retries", max_retries),
            flag("exponential_backoff", exponential_backoff),
            Knob("retry_budget", u64::from(retry_budget_bps / 100), 5, "%"),
        ],
        Gateway {
            circuit_breaker,
            max_rps,
            timeout_us,
            ..
        } => vec![
            flag("circuit_breaker", circuit_breaker),
            Knob("max_rps", max_rps.into(), 100, "rps"),
            Knob("timeout", timeout_us, 1000, "us"),
        ],
        Redis {
            maxmemory_bytes,
            eviction_lru,
            ..
        } => vec![
            Knob("maxmemory", maxmemory_bytes, 64 << 20, "B"),
            flag("eviction_lru", eviction_lru),
        ],
        PostgresCluster {
            replica_count,
            pool_max,
            read_from_replicas,
            ..
        } => vec![
            count("replica_count", replica_count),
            count("pool_max", pool_max),
            flag("read_from_replicas", read_from_replicas),
        ],
        Queue { .. } => vec![],
    }
}
fn rotate(v: usize, n: usize, sign: isize) -> usize {
    (v as isize + sign).rem_euclid(n.max(1) as isize) as usize
}
impl AppState {
    fn apply(&mut self, src: String) {
        let mut next = self.src.clone();
        next[0] = src;
        match compile(&next, self.seed) {
            Ok(_) => {
                self.undo.push(self.src[0].clone());
                self.src = next;
                self.refresh()
            }
            Err(e) => {
                self.show_diagnostic(&e);
                self.message = "Rejected edit. Original source retained.".into()
            }
        }
    }
    fn tune(&mut self, d: i32) {
        let Some(n) = self.sim.as_ref().and_then(|s| s.ir.nodes.get(self.node)) else {
            return;
        };
        if let Some(k) = knobs(n).get(self.knob) {
            if let Some(src) = syssim_lang::patch_node(&self.src[0], &n.name, k.0, &k.value(d)) {
                self.apply(src)
            }
        }
    }
    fn overlay(&mut self, k: K, modal: Modal) {
        match modal {
            Modal::Tool(t) => self.tool_key(t, k),
            Modal::Help => {
                if !matches!(k, Esc | Char('?')) {
                    self.modal = Some(Modal::Help)
                }
            }
            Modal::Presets(n) => {
                let len = PRESETS.len();
                match k {
                    Esc | Char('p') => (),
                    Enter | Char('1'..='9') => {
                        let index = if let Char(c) = k {
                            (c as u8 - b'1') as usize
                        } else {
                            n
                        };
                        self.project = Project::default();
                        self.editor = Default::default();
                        self.src = preset(index);
                        self.original = self.src.clone();
                        self.name = PRESETS[index].into();
                        self.undo.clear();
                        self.tab = Tab::Overview;
                        self.node = 0;
                        self.knob = 0;
                        self.scroll = 0;
                        self.buffer = 0;
                        self.x = 0;
                        self.y = 0;
                        self.refresh()
                    }
                    _ => {
                        self.modal = Some(Modal::Presets(match k {
                            Up | Char('k') => rotate(n, len, -1),
                            Down | Char('j') => rotate(n, len, 1),
                            _ => n,
                        }))
                    }
                }
            }
            Modal::Confirm(paths) => match k {
                Char('y') => self.dispatch(Job::Write(paths)),
                Char('n') | Esc => self.message = "Cancelled".into(),
                _ => self.modal = Some(Modal::Confirm(paths)),
            },
            Modal::Input(mut v) => {
                match k {
                    Esc => return,
                    Enter => {
                        self.dispatch(Job::RunIngest(v));
                        return;
                    }
                    Backspace => {
                        v.pop();
                    }
                    Char(c) if !c.is_control() => v.push(c),
                    _ => (),
                }
                self.modal = Some(Modal::Input(v))
            }
            Modal::Review => match k {
                Enter => {
                    if let Some(o) = self.ingest.take() {
                        self.src[1] = o.profile;
                        self.project.original_op = None;
                        self.src[2] = o.operation;
                        self.tab = Tab::Overview;
                        self.refresh()
                    }
                }
                Esc => self.ingest = None,
                _ => self.modal = Some(Modal::Review),
            },
        }
    }
    pub fn key(&mut self, key: KeyEvent) {
        if key.kind != crossterm::event::KeyEventKind::Press {
            return;
        }
        let k = key.code;
        if self.modal.is_none()
            && self.tab == Tab::Source
            && (self.editor.insert
                || k == Char('i')
                || key.modifiers.contains(Mod::CONTROL)
                    && matches!(k, Char('s' | 'z' | 'y' | 'f' | ' ')))
        {
            self.edit_key(key);
            return;
        }
        if self.modal.is_none() && k == Char('t') {
            self.theme = (self.theme + 1) % 5;
            self.message = ["Cyber", "Matrix", "Amber", "Ocean", "Mono"][self.theme].into();
            return;
        }
        if k == Char(':') && matches!(self.modal, Some(Modal::Presets(_)))
            || key.modifiers.contains(Mod::CONTROL) && matches!(k, Char('p' | 'P'))
        {
            self.action(':');
            return;
        }
        if (key.modifiers.contains(Mod::CONTROL) && k == Char('c'))
            || (k == Char('q')
                && !matches!(
                    self.modal,
                    Some(Modal::Input(_) | Modal::Tool(Tool::Palette(..)))
                ))
        {
            self.quit = true;
            return;
        }
        if let Some(m) = self.modal.take() {
            self.overlay(k, m);
            return;
        }
        match k {
            Char(c @ (':' | 'o' | 'S' | 'W')) => {
                self.action(c);
                return;
            }
            Char('x') if self.tab == Tab::Overview => {
                self.action('x');
                return;
            }
            Char(c @ '1'..='7') => {
                self.select(TABS[(c as u8 - b'1') as usize]);
                return;
            }
            Char('?') => {
                self.modal = Some(Modal::Help);
                return;
            }
            Char('p') => {
                self.modal = Some(Modal::Presets(
                    PRESETS.iter().position(|&p| p == self.name).unwrap_or(0),
                ));
                return;
            }
            Char('r') => {
                match self.tab {
                    Tab::Optimize => self.optimize(),
                    Tab::Blast => {
                        if k == Char('m') {
                            self.message=compile(&self.src,self.seed).and_then(|i|syssim_core::storm::Plan::new(&i,2.5,5,20)).map(|p|{let r=p.simulate();format!("0-5 steady > 5-10 spike > 20-30 {} | p99 {}us errors {}bps",if r.pass{"RECOVERED"}else{"METASTABLE FAIL"},r.recovery.p99_us,r.recovery.error_bps)}).unwrap_or_else(|e|e);
                            return;
                        }
                        self.curve = None;
                        self.clear_slot(6);
                        self.dispatch(Job::ComputeBlastRadius)
                    }
                    _ => self.refresh(),
                }
                return;
            }
            _ => (),
        }
        let delta = match k {
            Up | Char('k') => -1,
            Down | Char('j') => 1,
            PageUp => -10,
            PageDown => 10,
            _ => 0,
        };
        let horizontal = match k {
            Left | Char('h') => -1,
            Right | Char('l') => 1,
            _ => 0,
        };
        let bracket = match k {
            Char('[') => -1,
            Char(']') => 1,
            _ => 0,
        };
        match self.tab {
            Tab::Map => match k {
                Char('v') => self.map_view = (self.map_view + 1) % 3,
                Char(' ') => self.playing = !self.playing,
                Char('[' | ']') => self.step(bracket),
                _ => {
                    if let Some(sim) = &self.sim {
                        self.node = rotate(self.node, sim.ir.nodes.len().max(1), delta + horizontal)
                    }
                }
            },
            Tab::Overview => match k {
                Char(' ') => {
                    if self.time == self.last() {
                        self.time = 0
                    }
                    self.playing = !self.playing
                }
                Char('0') => {
                    self.time = 0;
                    self.playing = false
                }
                _ if horizontal != 0 => {
                    self.playing = false;
                    self.step(
                        horizontal
                            * if key.modifiers.contains(Mod::SHIFT) {
                                5
                            } else {
                                1
                            },
                    )
                }
                _ => self.offset = self.offset.saturating_add_signed(delta).min(500),
            },
            Tab::Blast => {
                if k == Char('m') {
                    self.message = compile(&self.src, self.seed)
                        .and_then(|i| syssim_core::storm::Plan::new(&i, 2.5, 5, 20))
                        .map(|p| {
                            let r = p.simulate();
                            format!(
                                "0-5 steady > 5-10 spike > 20-30 {} | p99 {}us errors {}bps",
                                if r.pass {
                                    "RECOVERED"
                                } else {
                                    "METASTABLE FAIL"
                                },
                                r.recovery.p99_us,
                                r.recovery.error_bps
                            )
                        })
                        .unwrap_or_else(|e| e);
                    return;
                }
                if k == Char('b') {
                    if self.curve.take().is_none() && self.running[6].is_none() {
                        self.dispatch(Job::Capacity)
                    }
                    return;
                }
                if let Some(c) = &self.curve {
                    if k == Esc {
                        self.curve = None
                    } else {
                        self.offset = self
                            .offset
                            .saturating_add_signed(delta)
                            .min(c.rows.len().saturating_sub(1))
                    }
                    return;
                }
                if k == Char('c') {
                    self.dispatch(Job::HuntCompound);
                    return;
                }
                if let Some(m) = &self.matrix {
                    match k {
                        Enter => {
                            if let Some(cell) = self.cell() {
                                self.src[2] = cell.replay_op.clone();
                                self.project.original_op = None;
                                self.tab = Tab::Overview;
                                self.refresh();
                                self.jump = true
                            }
                        }
                        Char('s') if m.synergy.is_some() => self.pair = !self.pair,
                        _ if horizontal != 0 || delta != 0 => {
                            self.pair = false;
                            self.x = rotate(self.x, m.faults.len(), horizontal);
                            self.y = rotate(self.y, m.nodes.len(), delta)
                        }
                        _ => (),
                    }
                }
            }
            Tab::Optimize => match k {
                Char('h') | Char('m') => {
                    if k == Char('h') {
                        self.ha = !self.ha
                    } else {
                        self.floor = self.floor % 3 + 1
                    }
                    self.frontier = None;
                    self.clear_slot(2)
                }
                _ => {
                    if let Some(f) = &self.frontier {
                        self.pick = rotate(self.pick, f.recommendations.len(), delta);
                        if let Some(p) = f.recommendations.get(self.pick) {
                            match k {
                                Char('a') => {
                                    self.apply(p.infra.clone());
                                    self.select(Tab::Overview)
                                }
                                Char('w') if self.running[5].is_none() => {
                                    self.modal = Some(Modal::Confirm(vec![(
                                        PathBuf::from(format!("{}.optimized.infra", self.name)),
                                        p.infra.clone(),
                                    )]))
                                }
                                _ => (),
                            }
                        }
                    }
                }
            },
            Tab::Policy => self.offset = self.offset.saturating_add_signed(delta).min(20),
            Tab::Source => {
                if bracket != 0 {
                    self.buffer = rotate(self.buffer, 3, bracket);
                    self.scroll = 0
                }
                self.scroll = self
                    .scroll
                    .saturating_add_signed(delta)
                    .min(self.src[self.buffer].lines().count().saturating_sub(1));
                match k {
                    Char('+') | Enter => self.tune(1),
                    Char('-') => self.tune(-1),
                    Char('u') => {
                        if let Some(prev) = self.undo.pop() {
                            self.src[0] = prev;
                            self.refresh()
                        }
                    }
                    Char('R') => {
                        self.project.original_op = None;
                        self.src = self.original.clone();
                        self.undo.clear();
                        self.scroll = 0;
                        self.refresh()
                    }
                    _ => {
                        if let Some(sim) = &self.sim {
                            if horizontal != 0 {
                                self.node = rotate(self.node, sim.ir.nodes.len(), horizontal);
                                self.knob = 0
                            }
                            if let Some(n) = sim.ir.nodes.get(self.node) {
                                match k {
                                    K::Tab | Down => {
                                        self.knob = rotate(self.knob, knobs(n).len(), 1)
                                    }
                                    BackTab | Up => {
                                        self.knob = rotate(self.knob, knobs(n).len(), -1)
                                    }
                                    _ => (),
                                }
                            }
                        }
                    }
                }
            }
            Tab::Export => {
                if bracket != 0 {
                    self.target = rotate(self.target, 4, bracket);
                    self.preview.clear();
                    self.offset = 0;
                    self.dispatch(Job::ExportIac(self.target))
                }
                self.offset = self.offset.saturating_add_signed(delta).min(
                    self.preview
                        .values()
                        .map(|v| v.lines().count() + 1)
                        .sum::<usize>()
                        .saturating_sub(1),
                );
                match k {
                    Char('e') if !self.preview.is_empty() && self.running[5].is_none() => {
                        let dir = Path::new("syssim-export").join(TARGETS[self.target]);
                        self.modal = Some(Modal::Confirm(
                            self.preview
                                .iter()
                                .map(|(name, data)| (dir.join(name), data.clone()))
                                .collect(),
                        ))
                    }
                    Char('i') => self.modal = Some(Modal::Input(String::new())),
                    _ => (),
                }
            }
        }
    }
}
