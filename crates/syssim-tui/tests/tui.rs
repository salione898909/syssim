use crossterm::event::{KeyCode as K, KeyEvent, KeyModifiers as M};
use ratatui::{backend::TestBackend, style::Color, Terminal};
use syssim_tui::{check_tty, preset, render, worker::Job, AppState, Modal, Tab};
fn app() -> AppState {
    let mut src = preset(3);
    src[2]="scenario lab {seed:42 duration:10s workload /order constant 50rps assert error_rate < 5% assert p99 < 100ms}".into();
    let mut s = AppState::new(src, "test".into());
    s.refresh();
    s.run_blocking();
    s
}
fn key(s: &mut AppState, k: K) {
    s.key(KeyEvent::new(k, M::NONE))
}
fn press(s: &mut AppState, c: char) {
    key(s, K::Char(c))
}
fn snap(s: &AppState) -> String {
    s.snapshot(120, 36).unwrap()
}
#[test]
fn exact_frames_and_monochrome() {
    let mut s = app();
    s.mono = true;
    s.ascii = true;
    s.name = "H\u{e0} N\u{1ed9}i\t".into();
    for (n, title) in [
        "TOPOLOGY",
        "BLAST RADIUS",
        "COST OPTIMIZER",
        "P008",
        "QUICK-TUNE",
        "Docker Compose",
    ]
    .iter()
    .enumerate()
    {
        press(&mut s, (b'1' + n as u8) as char);
        s.run_blocking();
        let text = snap(&s);
        assert!(text.contains(title), "{text}");
        assert_eq!(text, snap(&s));
        assert_eq!(text.lines().count(), 36);
        assert!(text
            .lines()
            .all(|l| l.len() == 120 && l.bytes().all(|b| (32..=126).contains(&b))));
        let mut term = Terminal::new(TestBackend::new(60, 18)).unwrap();
        term.draw(|f| render(f, &s)).unwrap();
        assert!(term
            .backend()
            .buffer()
            .content
            .iter()
            .all(|c| c.fg == Color::Reset && c.bg == Color::Reset));
    }
}
#[test]
fn small_sizes_and_pipes() {
    let s = app();
    let small = s.snapshot(40, 12).unwrap();
    for t in ["Terminal too small", "60x18", "40x12"] {
        assert!(small.contains(t))
    }
    for w in 1..61 {
        for h in [1, 2, 8, 17, 18] {
            assert_eq!(s.snapshot(w, h).unwrap().lines().count(), h as usize)
        }
    }
    assert!(check_tty(false, true, false).is_err());
    assert!(check_tty(false, false, true).is_err());
    assert!(check_tty(true, false, false).is_ok())
}
#[test]
fn controls_while_busy_and_stale_results() {
    let mut s = app();
    s.dispatch(Job::RunSim);
    let old = s.pending.pop_front().unwrap();
    s.seed = Some(77);
    s.dispatch(Job::RunSim);
    assert!(snap(&s).contains("Running simulation"));
    press(&mut s, '5');
    press(&mut s, '?');
    assert!(snap(&s).contains("KEYBOARD GUIDE"));
    key(&mut s, K::Esc);
    s.run_blocking();
    s.receive(old.run_blocking());
    assert_eq!(s.sim.as_ref().unwrap().report.seed, 77);
    press(&mut s, 'p');
    assert!(snap(&s).contains("OPEN PRESET"));
    key(&mut s, K::Down);
    key(&mut s, K::Enter);
    assert_eq!(s.name, "oom_stress");
    s.run_blocking();
    assert!(!s.sim.as_ref().unwrap().report.pass);
    press(&mut s, 'p');
    press(&mut s, '3');
    assert_eq!(s.name, "production");
    press(&mut s, 'q');
    assert!(s.quit);
    let mut ctrl = app();
    ctrl.key(KeyEvent::new(K::Char('c'), M::CONTROL));
    assert!(ctrl.quit)
}
#[test]
fn replay_and_scrubber() {
    let mut s = app();
    press(&mut s, ' ');
    s.tick();
    assert_eq!(s.time, 1);
    press(&mut s, ' ');
    s.key(KeyEvent::new(K::Right, M::SHIFT));
    assert_eq!(s.time, 6);
    press(&mut s, 'h');
    assert_eq!(s.time, 5);
    press(&mut s, '0');
    assert_eq!(s.time, 0);
    press(&mut s, '2');
    s.run_blocking();
    press(&mut s, 'j');
    press(&mut s, 'l');
    assert_eq!(s.cell().unwrap().fault, "Delay");
    let op = s.cell().unwrap().replay_op.clone();
    key(&mut s, K::Enter);
    s.run_blocking();
    assert_eq!(s.time, 2);
    assert_eq!(s.src[2], op);
    assert_eq!(s.tab, Tab::Overview);
    assert!(snap(&s).contains("CHAOS"))
}
#[test]
fn synergistic_replay() {
    let mut s = AppState::new(preset(3), "fault_lab".into());
    press(&mut s, '2');
    s.pending.clear();
    press(&mut s, 'c');
    s.run_blocking();
    assert!(s.pair);
    assert!(snap(&s).contains("Synergy"));
    press(&mut s, 's');
    assert!(!s.pair);
    press(&mut s, 's');
    key(&mut s, K::Enter);
    s.run_blocking();
    assert_eq!(s.src[2].matches("chaos at").count(), 2);
    assert!(!s.sim.unwrap().report.pass)
}
#[test]
fn ha_optimization_confirmation_apply_and_policy() {
    let mut s = app();
    press(&mut s, '3');
    assert!(s.ha);
    press(&mut s, 'h');
    assert!(!s.ha);
    press(&mut s, 'h');
    press(&mut s, 'm');
    assert_eq!(s.floor, 2);
    press(&mut s, 'r');
    s.run_blocking();
    assert!(s.frontier.as_ref().unwrap().ha_n_minus_1_verified);
    assert!(snap(&s).contains("UNIFIED DIFF"));
    press(&mut s, 'j');
    assert_eq!(s.pick, 1);
    press(&mut s, 'k');
    let path = std::env::temp_dir().join(format!("syssim-{}-test.infra", std::process::id()));
    s.name = path.display().to_string();
    let dest = format!("{}.optimized.infra", s.name);
    press(&mut s, 'w');
    assert!(matches!(s.modal, Some(Modal::Confirm(_))));
    press(&mut s, 'n');
    assert!(!std::path::Path::new(&dest).exists());
    press(&mut s, 'w');
    press(&mut s, 'y');
    s.run_blocking();
    let expected = std::fs::read_to_string(&dest).unwrap();
    std::fs::remove_file(dest).unwrap();
    press(&mut s, 'a');
    s.run_blocking();
    assert_eq!(s.src[0], expected);
    assert!(s.src[0].contains("replicas: 2"));
    press(&mut s, '4');
    let view = snap(&s);
    assert!(view.contains("P004   FAIL") && view.contains("SPOF count") && view.contains("-51.29"))
}
#[test]
fn tuning_diagnostics_and_rollback() {
    let mut s = app();
    let original = s.src.clone();
    press(&mut s, '5');
    press(&mut s, ']');
    assert_eq!(s.buffer, 1);
    press(&mut s, '[');
    key(&mut s, K::PageDown);
    assert_eq!(s.scroll, 10);
    key(&mut s, K::PageUp);
    assert_eq!(s.scroll, 0);
    press(&mut s, 'l');
    press(&mut s, '-');
    s.run_blocking();
    assert!(s.src[0].contains("replicas: 3"));
    press(&mut s, 'u');
    s.run_blocking();
    assert_eq!(s.src, original);
    key(&mut s, K::Tab);
    for _ in 0..3 {
        press(&mut s, '+');
        s.run_blocking()
    }
    assert!(s.src[0].contains("min_replicas: 4"));
    key(&mut s, K::BackTab);
    let valid = s.src.clone();
    press(&mut s, '-');
    assert_eq!(s.src, valid);
    assert!(snap(&s).contains("E011"));
    press(&mut s, 'R');
    s.run_blocking();
    assert_eq!(s.src, original);
    for (node, count) in [(0, 3), (1, 5), (2, 2), (3, 3)] {
        s.node = node;
        for index in 0..count {
            s.knob = index;
            key(&mut s, K::Enter);
            s.run_blocking();
            assert_ne!(s.src, original);
            press(&mut s, 'u');
            s.run_blocking();
            assert_eq!(s.src, original)
        }
    }
}
#[test]
fn export_targets_and_ingest() {
    let mut s = app();
    press(&mut s, '6');
    for expected in [
        "docker-compose.yml",
        "kubernetes.yaml",
        "envoy.yaml",
        "main.tf",
    ] {
        s.run_blocking();
        assert!(s.preview.contains_key(expected));
        press(&mut s, 'e');
        assert!(snap(&s).contains("CONFIRM WRITE"));
        press(&mut s, 'n');
        press(&mut s, ']')
    }
    press(&mut s, 'i');
    key(&mut s, K::Enter);
    s.run_blocking();
    let view = snap(&s);
    assert!(view.contains("108 spans") && view.contains("Spike") && view.contains("alpha:"));
    key(&mut s, K::Enter);
    s.run_blocking();
    assert_eq!(s.tab, Tab::Overview);
    assert!(s.src[1].contains("usl orders"));
    assert_eq!(s.sim.unwrap().report.requests, 43200)
}

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind as Kind};
use syssim_tui::mouse::Action;
fn click(s: &mut AppState, a: Action) {
    let _ = snap(s);
    let (r, _) = *s
        .hits
        .borrow()
        .0
        .iter()
        .find(|(_, act)| *act == a)
        .expect("missing hit");
    s.mouse(MouseEvent {
        kind: Kind::Down(MouseButton::Left),
        column: r.x + r.width / 2,
        row: r.y,
        modifiers: M::NONE,
    })
}
#[test]
fn mouse_actions_and_drag() {
    let mut s = app();
    let button = |c| Action::Key(K::Char(c));
    assert!(s.ha && snap(&s).contains("FAIL P004"));
    click(&mut s, button(' '));
    assert!(s.playing);
    click(&mut s, button(' '));
    assert!(!s.playing);
    click(&mut s, Action::Scrub);
    assert_eq!(s.time, 4);
    s.mouse(MouseEvent {
        kind: Kind::Drag(MouseButton::Left),
        column: 117,
        row: 32,
        modifiers: M::NONE,
    });
    assert_eq!(s.time, 9);
    click(&mut s, button('3'));
    assert!(snap(&s).contains("[ HA: ON ]"));
    click(&mut s, button('h'));
    assert!(!s.ha);
    click(&mut s, button('2'));
    s.run_blocking();
    click(&mut s, Action::Cell(1, 1));
    assert_eq!(s.cell().unwrap().fault, "Delay");
    click(&mut s, Action::Key(K::Enter));
    s.run_blocking();
    assert_eq!(s.tab, Tab::Overview);
    assert_eq!(s.time, 2);
    click(&mut s, button('5'));
    s.mouse(MouseEvent {
        kind: Kind::ScrollDown,
        column: 4,
        row: 7,
        modifiers: M::NONE,
    });
    assert_eq!(s.scroll, 1)
}
#[test]
fn default_frames_safe_at_console_sizes() {
    let mut s = app();
    for tab in '1'..='6' {
        press(&mut s, tab);
        s.run_blocking();
        for (w, h) in [(60, 18), (80, 24), (120, 36), (160, 48)] {
            let frame = s.snapshot(w, h).unwrap();
            assert!(frame.is_ascii());
            let rows: Vec<_> = frame.lines().collect();
            assert!(rows[0].starts_with(" SYSSIM"));
            assert!(rows.last().unwrap().contains("q Quit"));
            assert!(rows.iter().all(|r| r.len() == w as usize));
        }
    }
}
#[test]
fn regional_playback_and_capacity_button() {
    let mut s = app();
    press(&mut s, 'p');
    click(&mut s, Action::Key(K::Char('5')));
    assert_eq!(s.name, "global_shop");
    s.run_blocking();
    s.time = 26;
    let frame = snap(&s);
    for label in [
        "us-east-1",
        "eu-west-1",
        "Active Replicas",
        "Failover ACTIVE",
    ] {
        assert!(frame.contains(label), "{frame}")
    }
    s.time = 46;
    assert!(snap(&s).contains("Failover standby"));
    let mut s = app();
    press(&mut s, '2');
    s.run_blocking();
    click(&mut s, Action::Key(K::Char('b')));
    assert!(s.curve.is_none());
    s.run_blocking();
    assert!(snap(&s).contains("Max sustainable RPS"));
    press(&mut s, 'b');
    assert!(snap(&s).contains("BLAST RADIUS"));
}

fn record(s: &AppState, name: &str) {
    let frame = snap(s);
    assert!(frame.bytes().all(|b| b == 10 || (32..127).contains(&b)));
    if let Some(dir) = std::env::var_os("SYSSIM_SNAPSHOT_DIR") {
        std::fs::write(
            std::path::PathBuf::from(dir).join(format!("tui_v08_{name}.txt")),
            frame,
        )
        .unwrap()
    }
}
#[test]
fn press_only_and_palette() {
    use crossterm::event::KeyEventKind;
    let mut s = app();
    for k in [
        K::Char(' '),
        K::Right,
        K::Char('2'),
        K::Char('h'),
        K::Char('+'),
        K::Char('q'),
    ] {
        for kind in [KeyEventKind::Release, KeyEventKind::Repeat] {
            s.key(KeyEvent::new_with_kind(k, M::NONE, kind))
        }
    }
    assert!(s.ha && !s.quit && !s.playing && s.time == 0 && s.tab == Tab::Overview);
    for (w, h) in [(60, 18), (80, 24), (120, 36), (160, 48)] {
        let f = s.snapshot(w, h).unwrap();
        assert!(!f.contains("++") && !f.contains("||"));
        assert!(f.contains("Summary:"));
        for l in f.lines().filter(|l| l.starts_with(" |")) {
            assert!(l.starts_with(" | ") && l.ends_with(" | "))
        }
    }
    assert!(snap(&s).contains("| SLA: PASS"));
    record(&s, "overview");
    s.key(KeyEvent::new(K::Char('p'), M::CONTROL));
    record(&s, "palette");
    for c in "cap".chars() {
        press(&mut s, c)
    }
    assert!(snap(&s).contains("Capacity curve"));
    click(&mut s, Action::Choice(0));
    s.run_blocking();
    assert!(s.curve.is_some());
    record(&s, "capacity");
    for c in ":ha".chars() {
        press(&mut s, c)
    }
    key(&mut s, K::Enter);
    assert!(!s.ha && s.tab == Tab::Optimize);
}
#[test]
fn inject_clear_and_report() {
    let mut s = app();
    let base = s.src[2].clone();
    press(&mut s, 'x');
    record(&s, "chaos");
    click(&mut s, Action::Choice(4));
    s.run_blocking();
    assert!(s.src[2].contains("chaos at 9s kill"));
    assert!(s.sim.is_some());
    s.time = 9;
    press(&mut s, 'S');
    let dir = std::env::temp_dir().join(format!("syssim-report-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    while let Some(mut req) = s.pending.pop_front() {
        if let Job::Write(files) = &mut req.job {
            for (path, _) in files {
                *path = dir.join(&*path)
            }
        }
        s.receive(req.run_blocking())
    }
    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("syssim_report.json")).unwrap())
            .unwrap();
    assert!(!json["blast_radius"].as_array().unwrap().is_empty());
    assert_eq!(json["active_faults"][0]["name"], "edge");
    assert!(std::fs::read_to_string(dir.join("syssim_report.md"))
        .unwrap()
        .contains("Blast radius"));
    std::fs::remove_dir_all(dir).unwrap();
    press(&mut s, 'x');
    click(&mut s, Action::Choice(5));
    s.run_blocking();
    assert_eq!(s.src[2], base);
}
#[test]
fn live_import_edit_recovers() {
    use std::fs;
    let mut s = app();
    let dir = std::env::temp_dir().join(format!("syssim-watch-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for child in fs::read_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../examples/modular"
    ))
    .unwrap()
    {
        let child = child.unwrap();
        fs::copy(child.path(), dir.join(child.file_name())).unwrap();
    }
    s.open_file(dir.join("cluster.infra")).unwrap();
    s.run_blocking();
    press(&mut s, 'x');
    key(&mut s, K::Enter);
    s.run_blocking();
    assert_eq!(s.time, 4);
    assert_eq!(s.sim.as_ref().unwrap().report.errors, 1000);
    press(&mut s, 'x');
    click(&mut s, Action::Choice(5));
    s.run_blocking();
    press(&mut s, 'W');
    press(&mut s, 'o');
    assert!(snap(&s).contains("services.infra"));
    key(&mut s, K::Esc);
    let p = dir.join("services.infra");
    let original = fs::read_to_string(&p).unwrap();
    let save = |src: &str| {
        std::thread::sleep(std::time::Duration::from_millis(25));
        fs::write(&p, src).unwrap()
    };
    save(&original.replace("replicas: 3", "replicas: 1"));
    s.watch_tick();
    s.run_blocking();
    assert!(snap(&s).contains("E011"));
    save(&original);
    s.watch_tick();
    s.run_blocking();
    assert!(s.sim.is_some());
    assert!(snap(&s).contains("Reloaded at"));
    fs::remove_dir_all(dir).unwrap();
}
#[test]
fn scroll_one_pane_at_a_time() {
    let mut s = app();
    let _ = s.snapshot(60, 18).unwrap();
    for (x, y) in [(3, 6), (3, 9), (44, 8)] {
        s.mouse(MouseEvent {
            kind: Kind::ScrollDown,
            column: x,
            row: y,
            modifiers: M::NONE,
        })
    }
    assert_eq!(s.project.panels, [1, 1, 1, 0]);
    assert_eq!(s.offset, 0)
}
#[test]
fn editor_and_packets() {
    let mut s = app();
    let before = snap(&s);
    assert!(before.contains("STEADY"));
    s.tick();
    assert_ne!(before, snap(&s));
    s.no_fx = true;
    let frozen = snap(&s);
    s.tick();
    assert_eq!(frozen, snap(&s));
    for i in 1..=5 {
        press(&mut s, 't');
        assert_eq!(s.theme, i % 5)
    }
    press(&mut s, '5');
    press(&mut s, 'i');
    let ctrl = |s: &mut AppState, c| s.key(KeyEvent::new(K::Char(c), M::CONTROL));
    let src = s.src[0].clone();
    press(&mut s, 'a');
    key(&mut s, K::Backspace);
    assert_eq!(src, s.src[0]);
    key(&mut s, K::Enter);
    ctrl(&mut s, 'z');
    assert_eq!(src, s.src[0]);
    ctrl(&mut s, ' ');
    key(&mut s, K::Enter);
    assert!(s.src[0].starts_with("node api"));
    s.refresh();
    s.run_blocking();
    assert!(snap(&s).contains("^^^"));
    ctrl(&mut s, 'z');
    let p = std::env::temp_dir().join(format!("editor-{}.infra", std::process::id()));
    std::fs::write(&p, src).unwrap();
    s.project.paths[0] = Some(p.clone());
    ctrl(&mut s, 'f');
    ctrl(&mut s, 's');
    assert_eq!(std::fs::read_to_string(&p).unwrap(), s.src[0]);
    std::fs::remove_file(p).unwrap();
    let mut s = AppState::new(preset(5), "chaos".into());
    s.refresh();
    s.run_blocking();
    s.time = 3;
    assert!(snap(&s).contains("CHAOS"));
}
#[test]
fn architecture_views() {
    let mut s = AppState::new(preset(8), "shop".into());
    s.refresh();
    s.run_blocking();
    press(&mut s, '7');
    assert_eq!(s.tab, Tab::Map);
    let text = snap(&s);
    assert!(text.contains("L4 DATA") && text.contains("HOP INSPECTOR") && text.is_ascii());
    click(&mut s, Action::Node(3));
    assert_eq!(s.node, 3);
    assert!(snap(&s).contains("go_fiber"));
    press(&mut s, 'v');
    assert!(snap(&s).contains("+ HOST compute"));
    click(&mut s, Action::Map(2));
    assert!(snap(&s).contains("kafka"));
}
#[test]
fn recovery_button_and_budget_knob() {
    let mut s = app();
    press(&mut s, '2');
    s.run_blocking();
    click(&mut s, Action::Key(K::Char('m')));
    assert!(snap(&s).contains("RECOVERED"));
    press(&mut s, '5');
    s.node = 1;
    s.knob = 5;
    press(&mut s, '-');
    s.run_blocking();
    assert!(s.src[0].contains("retry_budget: 95%"));
}
