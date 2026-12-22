use super::*;
#[derive(Default)]
pub struct Editor {
    pub insert: bool,
    pub pos: [usize; 3],
    pub menu: Option<usize>,
    pub pending: Option<Instant>,
    undo: [Vec<(String, usize)>; 3],
    redo: [Vec<(String, usize)>; 3],
}
pub fn snippets(s: &AppState) -> Vec<String> {
    let host = s.src[0]
        .split_whitespace()
        .skip_while(|t| *t != "host")
        .nth(1)
        .unwrap_or("app");
    let mut v = vec![
        "node api service on HOST { replicas: 2 autoscale { min: 1 max: 6 target_load: 60% } }",
        "node cache redis on HOST { hit_rate: 90% }",
        "node db postgres on HOST { pool_max: 100 }",
        "node edge_cdn cdn on HOST { hit_rate: 85% }",
        "node media object_store on HOST { storage_gb: 40 }",
        "node stripe external_api on HOST { rate_limit: 500rps }",
        "canary 10% edge -> orders_v2",
        "chaos at 1s kill api for 1s",
        "assert p99 < 100ms",
    ];
    if s.buffer == 2 {
        v.rotate_right(2)
    }
    v.into_iter()
        .map(|x| x.replace("HOST", host))
        .chain(
            syssim_catalog::all()
                .iter()
                .map(|x| x.snippet().replace("on app ", &format!("on {host} "))),
        )
        .collect()
}
pub fn start(text: &str, n: usize) -> usize {
    text.split_inclusive('\n').take(n).map(str::len).sum()
}
impl AppState {
    pub fn place(&mut self, row: usize, col: usize) {
        let b = self.buffer;
        let text = &self.src[b];
        let j = start(text, row);
        let line = text[j..].split('\n').next().unwrap_or("");
        self.editor.pos[b] = j + line.char_indices().nth(col).map_or(line.len(), |x| x.0);
        self.editor.insert = true;
    }
    fn save_buffer(&mut self) -> Result<(), String> {
        let b = self.buffer;
        let p = self.project.paths[b]
            .as_ref()
            .ok_or("Preset in memory. Use init, then open a file to save.")?;
        let disk = fs::read_to_string(p).map_err(|e| e.to_string())?;
        if disk != self.original[b] {
            return Err(
                "File changed or imports expanded. Save blocked to preserve source.".into(),
            );
        }
        let tmp = p.with_extension("syssim.tmp");
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        f.write_all(self.src[b].as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        drop(f);
        fs::rename(tmp, p).map_err(|e| e.to_string())?;
        self.original[b] = self.src[b].clone();
        self.editor.pending = None;
        self.refresh();
        Ok(())
    }
    pub fn edit_key(&mut self, key: KeyEvent) {
        use K::*;
        let k = key.code;
        let ctrl = key.modifiers.contains(Mod::CONTROL);
        let b = self.buffer;
        if matches!(k, Char('[' | ']')) {
            self.buffer = (b + if k == Char(']') { 1 } else { 2 }) % 3;
            self.scroll = 0;
            self.editor.menu = None;
            return;
        }
        if ctrl && k == Char('s') {
            self.message = self.save_buffer().err().unwrap_or_else(|| "Saved".into());
            return;
        }
        let mut add = String::new();
        if let Some(j) = self.editor.menu {
            let v = snippets(self);
            match k {
                Esc => self.editor.menu = None,
                Up => self.editor.menu = Some(j.saturating_sub(1)),
                Down => self.editor.menu = Some((j + 1).min(v.len() - 1)),
                Enter => {
                    add = v[j].clone();
                    self.editor.menu = None
                }
                _ => (),
            }
            if add.is_empty() {
                return;
            }
        } else if ctrl && matches!(k, Char(' ' | '\0')) {
            self.editor.menu = Some(0);
            return;
        } else if k == Esc {
            self.editor.insert = false;
            return;
        } else if !self.editor.insert && !ctrl && k == Char('i') {
            self.editor.insert = true;
            return;
        }
        let text = &mut self.src[b];
        let mut p = self.editor.pos[b].min(text.len());
        while !text.is_char_boundary(p) {
            p -= 1
        }
        let prev = text[..p].char_indices().next_back().map_or(0, |x| x.0);
        let next = p + text[p..].chars().next().map_or(0, char::len_utf8);
        let row = text[..p].matches('\n').count();
        let col = text[..p].rsplit('\n').next().unwrap().chars().count();
        let mut changed = false;
        let u = &mut self.editor.undo[b];
        let r = &mut self.editor.redo[b];
        if ctrl && matches!(k, Char('z' | 'y')) {
            let (a, d) = if k == Char('z') { (u, r) } else { (r, u) };
            if let Some((old, j)) = a.pop() {
                d.push((std::mem::replace(text, old), p));
                p = j;
                changed = true
            }
        } else {
            match k {
                Left => p = prev,
                Right => p = next,
                Home => p = start(text, row),
                End => p += text[p..].split('\n').next().unwrap().len(),
                Up | Down | PageUp | PageDown => {
                    let delta = match k {
                        Up => -1,
                        Down => 1,
                        PageUp => -10,
                        _ => 10,
                    };
                    let dest = row
                        .saturating_add_signed(delta)
                        .min(text.matches('\n').count());
                    self.place(dest, col);
                    self.scroll = dest.saturating_sub(7);
                    return;
                }
                _ => {
                    let mut range = p..p;
                    if add.is_empty() {
                        match k {
                            Char('f') if ctrl => match syssim_lang::format_source(text) {
                                Ok(v) => {
                                    add = v;
                                    range = 0..text.len()
                                }
                                Err(e) => {
                                    self.message = e;
                                    return;
                                }
                            },
                            Char(c) if !ctrl && c.is_ascii() && !c.is_control() => add.push(c),
                            Enter => {
                                add = format!(
                                    "\n{}",
                                    " ".repeat(
                                        text[..p]
                                            .rsplit('\n')
                                            .next()
                                            .unwrap()
                                            .chars()
                                            .take_while(|c| *c == ' ')
                                            .count()
                                    )
                                )
                            }
                            Tab => add = "  ".into(),
                            Backspace => range = prev..p,
                            Delete => range = p..next,
                            _ => return,
                        }
                    }
                    if u.len() >= 100 {
                        u.remove(0);
                    }
                    u.push((text.clone(), p));
                    r.clear();
                    p = range.start + add.len();
                    text.replace_range(range, &add);
                    changed = true;
                }
            }
        }
        self.editor.pos[b] = p;
        let line = text[..p].matches('\n').count();
        if line < self.scroll || line >= self.scroll + 8 {
            self.scroll = line.saturating_sub(6)
        }
        if changed {
            self.editor.pending = Some(Instant::now());
            self.clear_slot(0)
        }
    }
}
