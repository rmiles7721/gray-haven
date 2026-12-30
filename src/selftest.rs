//! `--self-test`: plays the way a caller does (typed keys in, ANSI out) and measures the result.
use crate::app::*;
use crate::game::*;
use crate::screen::*;
use crate::store::Store;
use crate::terminal::*;

pub struct Call { pub s: Session, pub grid: Grid }
impl Call {
    pub fn new() -> Call { Call { s: Session::new(App::new("Tester", Store { dir: None }, 7), true, None), grid: Grid::new() } }
    pub fn tick(&mut self) {
        self.s.tick();
        let c = std::mem::take(&mut self.s.control);
        let p = std::mem::take(&mut self.s.picture);
        self.grid.feed(&c);
        self.grid.feed(&p);
        let q = self.s.after_picture();
        self.grid.feed(q);
        // An ordinary ANSI terminal: it answers where its cursor is, and nothing else.
        for _ in 0..std::mem::take(&mut self.grid.asked) { self.send(b"\x1b[1;4R"); }
    }
    pub fn send(&mut self, b: &[u8]) { for &c in b { self.s.byte(c); } }
    pub fn run(&mut self, n: usize) { for _ in 0..n { self.tick(); } }
    pub fn game(&mut self) -> &mut Game { self.s.app.game.as_mut().expect("a game is running") }
}

pub fn run(file: &str) -> bool {
    let mut steps: Vec<(&str, bool, String)> = vec![];
    let mut c = Call::new();
    c.run(60);
    let title = c.grid.screen.row_text(12).contains("NEW GAME");
    steps.push(("title", title, if title { "the title menu reached the caller's screen".into() } else { "no title menu".into() }));
    c.send(b"n"); c.run(20); c.send(b" "); c.run(4);
    let started = c.s.app.playing();
    steps.push(("start", started, format!("state after N, SPACE: {:?}", c.s.app.state)));
    if started {
        // Hold the right arrow as a terminal does: one key, a pause, then repeats.
        let x0 = c.game().hero.x;
        c.send(b"\x1b[C"); c.run(14);
        for _ in 0..15 { c.send(b"\x1b[C"); c.run(2); }
        let d = c.game().hero.x - x0;
        steps.push(("move", d > 12.0, format!("walked {d:.1} pixels right with a held arrow key")));
        c.run(20);
        let y0 = c.game().hero.y;
        c.send(b"\x1b[A");
        let mut top = y0;
        for _ in 0..20 { c.tick(); top = top.min(c.game().hero.y); }
        c.run(20);
        let (up, back) = (y0 - top, c.game().hero.y == y0);
        steps.push(("jump", up > 9.0 && back, format!("jumped {up:.1} pixels and landed")));
        // A zombie in front, then five shots.
        let hx = c.game().hero.x;
        let g = c.game();
        if let Some(e) = g.foes.first_mut() { e.x = hx + 34.0; e.st = St::Walk; }
        let (f0, h0, s0) = (g.fired, g.hits, g.score);
        for _ in 0..5 { c.send(b" "); c.run(10); }
        let g = c.game();
        let (f, h, sc) = (g.fired - f0, g.hits - h0, g.score - s0);
        steps.push(("act", f >= 3 && h >= 3 && sc >= 100, format!("fired {f} shots, {h} hit, {sc} points scored")));
        c.run(4);
        let hp = format!("{:3}", c.game().hero.hp);
        let (top, bottom) = (c.grid.screen.row_text(0), c.grid.screen.row_text(23));
        let want = [(&top, "SCORE"), (&top, "SAFE"), (&top, "CEMETERY ROAD"), (&bottom, "HEALTH"), (&bottom, hp.as_str()), (&bottom, "PISTOL"), (&bottom, "LIVES")];
        let missing: Vec<&str> = want.iter().filter(|(r, w)| !r.contains(w)).map(|w| w.1).collect();
        steps.push(("hud", missing.is_empty(), if missing.is_empty() { "health, weapon, rounds, lives, score and the way to the safe room are drawn".into() } else { format!("missing: {missing:?}") }));
        // Lightning turns the sky pale, then the caller's screen must still match ours.
        c.game().strike();
        let mut pale = 0;
        for _ in 0..12 { c.tick(); pale = pale.max(c.grid.screen.c.iter().filter(|c| c.bg == 2).count()); }
        steps.push(("lightning", pale > 500, format!("{pale} of 1920 characters turned pale")));
        let mut same = true;
        for _ in 0..60 { c.tick(); if c.s.enc_matches(&c.grid.screen) == Some(false) { same = false; } }
        steps.push(("screen", same, if same { "the caller's screen matched the game's".into() } else { "the caller's screen drifted from the game's".into() }));
        let other = c.grid.other_colors.len();
        steps.push(("four grays", other == 0, format!("{other} colour codes outside black, dark gray, light gray and white")));
    }
    // The robot walks the first road to its safe room.
    let mut g = Game::new(&Kit::fresh(), 11);
    while g.outcome == Outcome::Playing && g.time < 240.0 { let p = crate::bot::think(&g); g.tick(&p); }
    steps.push(("safe room", g.outcome == Outcome::Safe, format!("{:?} after {:.0} seconds with {} health, {} kills", g.outcome, g.time, g.hero.hp, g.kills)));
    let ok = steps.iter().all(|s| s.1);
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let body: Vec<String> = steps.iter().map(|(n, p, d)| format!("  {{\"step\": \"{n}\", \"passed\": {p}, \"detail\": \"{}\"}}", esc(d))).collect();
    let _ = std::fs::write(file, format!("{{\"version\": 1, \"steps\": [\n{}\n]}}\n", body.join(",\n")));
    ok
}

impl Session {
    /// Compared only right after a frame has been sent.
    fn enc_matches(&self, seen: &Screen) -> Option<bool> { self.enc.last().map(|c| c[..W * H - 1] == seen.c[..W * H - 1]) }
}
impl Encoder { pub fn last(&self) -> Option<&Vec<Cell>> { self.shown() } }
