use super::*;
use crossterm::event::{MouseButton, MouseEvent, MouseEventKind as Kind};
use ratatui::layout::{Position, Rect};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Node(usize),
    Map(usize),
    Preset(usize),
    Edit(usize, usize),
    Buffer(usize),
    Ctrl(char),
    Key(K),
    Choice(usize),
    Pane(usize, usize),
    Scrub,
    Cell(usize, usize),
    Pick(usize),
    Knob(usize),
}
#[derive(Default)]
pub struct LayoutHitMap(pub Vec<(Rect, Action)>);
impl LayoutHitMap {
    pub fn add(&mut self, x: usize, y: usize, w: usize, h: usize, a: Action) {
        self.0
            .push((Rect::new(x as u16, y as u16, w as u16, h as u16), a))
    }
}
impl AppState {
    pub fn mouse(&mut self, m: MouseEvent) {
        let pos = Position::new(m.column, m.row);
        let hit = self
            .hits
            .borrow()
            .0
            .iter()
            .rev()
            .find(|(r, _)| r.contains(pos))
            .copied();
        match m.kind {
            Kind::ScrollUp | Kind::ScrollDown => {
                let down = m.kind == Kind::ScrollDown;
                if matches!(hit, Some((_, Action::Edit(..)))) {
                    self.scroll = self
                        .scroll
                        .saturating_add_signed(if down { 1 } else { -1 })
                        .min(self.src[self.buffer].lines().count().saturating_sub(1));
                    return;
                }
                if matches!(self.modal, Some(Modal::Tool(_))) {
                    self.key(KeyEvent::new(if down { K::Down } else { K::Up }, Mod::NONE));
                    return;
                }
                if let Some((_, Action::Pane(n, limit))) = hit {
                    let d = if down { 1 } else { -1 };
                    let offset = match n {
                        0..=3 => &mut self.project.panels[n],
                        5 => &mut self.scroll,
                        _ => &mut self.offset,
                    };
                    *offset = offset.saturating_add_signed(d).min(limit);
                    return;
                }
                if self.tab == Tab::Source
                    && !self.hits.borrow().0.is_empty()
                    && self.modal.is_none()
                {
                    self.key(KeyEvent::new(
                        if down { K::Tab } else { K::BackTab },
                        Mod::NONE,
                    ));
                    return;
                }
                if !matches!(self.modal, Some(Modal::Input(_))) {
                    self.key(KeyEvent::new(
                        K::Char(if down { 'j' } else { 'k' }),
                        Mod::NONE,
                    ))
                }
            }
            Kind::Down(MouseButton::Left) | Kind::Drag(MouseButton::Left) => {
                let Some((rect, action)) = hit else { return };
                if matches!(m.kind, Kind::Drag(_)) && action != Action::Scrub {
                    return;
                }
                let prev = self.last_click.take();
                match action {
                    Action::Node(j) => self.node = j,
                    Action::Map(j) => self.map_view = j,
                    Action::Preset(j) => {
                        self.modal = Some(Modal::Presets(j));
                        self.key(KeyEvent::new(K::Enter, Mod::NONE))
                    }
                    Action::Edit(y, x) => {
                        self.place(y, x + (m.column - rect.x).saturating_sub(5) as usize)
                    }
                    Action::Buffer(n) => {
                        self.buffer = n;
                        self.scroll = 0
                    }
                    Action::Ctrl(c) => {
                        self.editor.insert = true;
                        self.edit_key(KeyEvent::new(K::Char(c), Mod::CONTROL))
                    }
                    Action::Pane(..) => (),
                    Action::Choice(n) => self.choose(n),
                    Action::Key(k) => self.key(KeyEvent::new(k, Mod::NONE)),
                    Action::Scrub => {
                        self.playing = false;
                        self.time = (m.column - rect.x) as usize * self.last()
                            / (rect.width - 1).max(1) as usize
                    }
                    Action::Pick(n) => {
                        self.pick = n;
                        self.offset = 0
                    }
                    Action::Knob(n) => self.knob = n,
                    Action::Cell(x, y) => {
                        self.project.panels[3] = 0;
                        self.x = x;
                        self.y = y;
                        self.pair = false;
                        if prev.is_some_and(|(a, t)| {
                            a == action && t.elapsed() <= Duration::from_millis(400)
                        }) {
                            self.key(KeyEvent::new(K::Enter, Mod::NONE))
                        } else {
                            self.last_click = Some((action, Instant::now()))
                        }
                    }
                }
            }
            _ => (),
        }
    }
}
