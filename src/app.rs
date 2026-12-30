//! The door from title screen to goodbye: menus, story cards, safe rooms, scores.
//! Knows nothing about sockets or windows; it takes keys in and leaves a text screen.
use crate::art::*;
use crate::game::*;
use crate::levels::{self, Theme, COUNT};
use crate::render::{self, prop};
use crate::screen::*;
use crate::store::*;
use crate::ibbs::{Board, Net};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key { Up, Down, Left, Right, Enter, Esc, Char(u8) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State { Title, Help(usize), Options(bool), Scores(Option<usize>), Intro, Play, Pause, Safe, Lost, Over(Option<usize>), Won(Option<usize>), Restart }

pub struct Options { pub sound: bool, pub soft: bool, pub tap: bool }

pub struct App {
    pub screen: Screen, pub state: State, pub store: Store, pub name: String, pub saved: Option<Kit>, pub kit: Kit, pub game: Option<Game>,
    pub opts: Options, pub sfx: Vec<Sfx>, pub quit: bool, pub time: f32, t: f32, sel: usize, stage: Game, notice: String, notice_t: f32,
    pub minutes: Option<i32>, /// what the caller can hear, shown in Options
    pub sound_note: &'static str, pub real_keys: bool, seed: u32, bonus: (i32, i32, i32),
    /// The InterBBS hub, when the sysop has joined one.
    pub net: Option<Net>,
    /// A real BBS caller, not a tryout.
    pub caller: bool, shared: bool, top: usize,
}

impl App {
    /// Puts a finished game on this board's list and, for a real caller, on its way to the hub.
    fn post(&mut self, s: Score) -> Option<usize> {
        if self.caller {
            self.store.best(&s);
            if let Some(n) = &mut self.net { n.send_later(&self.store); }
        }
        self.store.add(s)
    }
    pub fn new(name: &str, store: Store, seed: u32) -> App {
        let name = clean(name);
        let saved = store.load(&name);
        let mut stage = Game::new(&Kit::fresh(), seed);
        stage.storm.range = (5.0, 9.0);
        App { screen: Screen::new(), state: State::Title, store, sel: if saved.is_some() { 1 } else { 0 }, name, saved, kit: Kit::fresh(), game: None, opts: Options { sound: true, soft: false, tap: false }, sfx: vec![], quit: false, time: 0.0, t: 0.0, stage, notice: String::new(), notice_t: 0.0, minutes: None, sound_note: "", real_keys: false, seed: seed | 1, bonus: (0, 0, 0), net: None, caller: false, shared: false, top: 0 }
    }
    pub fn notice(&mut self, s: &str) {
        self.notice = s.chars().filter(|c| c.is_ascii() && !c.is_ascii_control()).take(74).collect();
        self.notice_t = 6.0;
    }
    fn go(&mut self, s: State) { self.state = s; self.t = 0.0; self.sel = 0; self.shared = false; self.top = 0; }
    pub fn begin(&mut self, kit: Kit) {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.game = Some(Game::new(&kit, self.seed));
        self.kit = kit;
        self.go(State::Intro);
    }
    pub fn playing(&self) -> bool { self.state == State::Play }
    fn title_menu(&self) -> Vec<(&'static str, u8)> {
        let mut m = vec![("NEW GAME", b'N')];
        if self.saved.is_some() { m.push(("CONTINUE", b'C')); }
        m.extend([("HOW TO PLAY", b'H'), ("SURVIVORS", b'S'), ("OPTIONS", b'O'), ("QUIT TO BBS", b'Q')]);
        m
    }
    fn to_title(&mut self) {
        self.game = None;
        self.go(State::Title);
        self.sel = if self.saved.is_some() { 1 } else { 0 };
    }

    pub fn tick(&mut self, pad: &Pad, keys: &[Key]) {
        self.time += TICK;
        self.t += TICK;
        self.notice_t -= TICK;
        if matches!(self.state, State::Title | State::Over(_) | State::Won(_) | State::Safe) {
            self.stage.time += TICK;
            self.stage.weather(TICK);
            self.sfx.append(&mut self.stage.sfx);
        }
        let any = |ks: &[Key]| ks.iter().any(|k| matches!(k, Key::Enter | Key::Esc | Key::Char(b' ')));
        match self.state {
            State::Title => {
                let menu = self.title_menu();
                for k in keys {
                    match k {
                        Key::Up | Key::Left => self.sel = (self.sel + menu.len() - 1) % menu.len(),
                        Key::Down | Key::Right => self.sel = (self.sel + 1) % menu.len(),
                        _ => {
                            let c = match k { Key::Enter | Key::Char(b' ') => menu[self.sel].1, Key::Char(c) => c.to_ascii_uppercase(), _ => 0 };
                            match c {
                                b'N' => { self.begin(Kit::fresh()); return; }
                                b'C' => if let Some(k) = self.saved.clone() { self.begin(k); return; },
                                b'H' => { self.go(State::Help(0)); return; }
                                b'S' => { self.go(State::Scores(None)); return; }
                                b'O' => { self.go(State::Options(false)); return; }
                                b'Q' => { self.quit = true; return; }
                                _ => {}
                            }
                        }
                    }
                }
            }
            State::Help(p) => if any(keys) || keys.contains(&Key::Right) { if p == 0 { self.go(State::Help(1)) } else if self.game.is_some() { self.go(State::Pause) } else { self.to_title() } },
            State::Scores(_) => for k in keys {
                match (k, &mut self.net) {
                    (Key::Char(9 | b'i' | b'I'), Some(n)) => { self.shared = !self.shared; self.top = 0; if self.shared { n.refresh(); } }
                    (Key::Char(b'r' | b'R'), Some(n)) if self.shared => n.refresh(),
                    (Key::Up, _) if self.shared => self.top = self.top.saturating_sub(1),
                    (Key::Down, _) if self.shared => self.top += 1,
                    _ => { self.to_title(); return; }
                }
            },
            State::Options(paused) => for k in keys {
                match k {
                    Key::Up => self.sel = (self.sel + 3) % 4,
                    Key::Down => self.sel = (self.sel + 1) % 4,
                    Key::Esc => { if paused { self.go(State::Pause) } else { self.to_title() } return; }
                    Key::Enter | Key::Char(b' ') | Key::Left | Key::Right => match self.sel {
                        0 => { self.opts.sound = !self.opts.sound; if self.opts.sound { self.sfx.push(Sfx::Shot); } }
                        1 => self.opts.soft = !self.opts.soft,
                        2 => self.opts.tap = !self.opts.tap,
                        _ => { if paused { self.go(State::Pause) } else { self.to_title() } return; }
                    },
                    _ => {}
                }
            },
            State::Intro | State::Restart => if self.t > 0.4 && any(keys) { self.go(State::Play) },
            State::Play => {
                for k in keys {
                    match k {
                        Key::Esc | Key::Char(b'p' | b'P') => { self.go(State::Pause); return; }
                        Key::Char(b'm' | b'M') => { self.opts.sound = !self.opts.sound; let on = self.opts.sound; if let Some(g) = &mut self.game { g.say(if on { "Sound on" } else { "Sound off" }); } }
                        _ => {}
                    }
                }
                let Some(g) = &mut self.game else { return };
                g.tick(pad);
                self.sfx.append(&mut g.sfx);
                match g.outcome {
                    Outcome::Playing => {}
                    Outcome::Safe => self.reach_safe_room(),
                    Outcome::Dead => self.die(),
                }
            }
            State::Pause => for k in keys {
                match k {
                    Key::Up => self.sel = (self.sel + 3) % 4,
                    Key::Down => self.sel = (self.sel + 1) % 4,
                    Key::Esc | Key::Char(b'p' | b'P') => { self.go(State::Play); return; }
                    Key::Enter | Key::Char(b' ') => match self.sel {
                        0 => { self.go(State::Play); return; }
                        1 => { self.go(State::Help(0)); return; }
                        2 => { self.go(State::Options(true)); return; }
                        _ => {
                            // Leaving keeps your place at the last safe room.
                            self.keep(self.kit.clone());
                            self.to_title();
                            return;
                        }
                    },
                    _ => {}
                }
            },
            State::Safe => if self.t > 1.0 && any(keys) {
                if self.t < 5.0 { self.t = 5.0; } else { let k = self.kit.clone(); self.begin(k); }
            },
            State::Lost => if self.t > 0.8 && any(keys) {
                let k = self.kit.clone();
                self.begin(k);
                self.state = State::Restart;
            },
            State::Over(p) | State::Won(p) => if self.t > 1.5 && any(keys) { self.game = None; self.go(State::Scores(p)); },
        }
    }
    fn keep(&mut self, k: Kit) { self.store.save(&self.name, Some(&k)); self.saved = Some(k); }
    fn reach_safe_room(&mut self) {
        let g = self.game.as_ref().unwrap();
        let par = g.level.width as f32 / WALK * 2.6;
        let quick = ((par - g.time).max(0.0) * 10.0) as i32;
        self.bonus = (1000, g.hero.hp * 5, quick);
        let mut k = g.kit();
        k.score += 1000 + g.hero.hp * 5 + quick;
        if g.n + 1 >= COUNT {
            self.kit = k;
            let place = self.post(Score { name: self.name.clone(), score: self.kit.score, level: COUNT, won: true });
            self.store.save(&self.name, None);
            self.saved = None;
            self.go(State::Won(place));
            return;
        }
        // Rest, reload, pack what the room has to offer.
        k.level += 1;
        k.mag[0] = GUNS[0].mag;
        for (i, n) in [(1, 6), (2, 4)] { if k.have[i] { k.ammo[i] = (k.ammo[i] + n).min(GUNS[i].reserve); } }
        self.kit = k.clone();
        self.keep(k);
        self.go(State::Safe);
    }
    fn die(&mut self) {
        let g = self.game.as_ref().unwrap();
        let mut k = g.entry.clone();
        k.lives = g.lives - 1;
        if k.lives <= 0 {
            let (score, level) = (g.score, g.n);
            let place = self.post(Score { name: self.name.clone(), score, level, won: false });
            k.lives = LIVES;
            k.score = 0;
            self.keep(k);
            self.go(State::Over(place));
        } else {
            self.kit = k.clone();
            self.keep(k);
            self.go(State::Lost);
        }
    }

    pub fn draw(&mut self) {
        let mut s = std::mem::replace(&mut self.screen, Screen { c: vec![] });
        s.clear();
        match self.state {
            State::Title => self.draw_title(&mut s),
            State::Help(p) => self.draw_help(&mut s, p),
            State::Options(_) => self.draw_options(&mut s),
            State::Scores(p) => if self.shared { self.draw_shared(&mut s) } else { self.draw_scores(&mut s, p) },
            State::Intro | State::Restart => self.draw_intro(&mut s),
            State::Play => if let Some(g) = &self.game { render::world(g, &mut s, self.opts.soft) },
            State::Pause => {
                if let Some(g) = &self.game { render::world(g, &mut s, true) }
                s.frame(25, 6, 30, 10, 2);
                s.center(7, "PAUSED", 3);
                for (i, t) in ["Keep going", "How to play", "Options", "Leave (your place is kept)"].iter().enumerate() { menu_line(&mut s, 28, 9 + i as i32, t, self.sel == i, 25); }
            }
            State::Safe => self.draw_safe(&mut s),
            State::Lost => {
                s.center(9, "THE GRAY TAKES YOU", 3);
                let by = self.game.as_ref().map_or("", |g| g.killer);
                s.center(11, &format!("It was {by}."), 2);
                s.center(13, &format!("LIVES LEFT  {}", self.kit.lives), 2);
                s.center(16, "You wake at the last safe room. SPACE to try again", 1);
            }
            State::Over(p) => self.draw_over(&mut s, p),
            State::Won(p) => self.draw_won(&mut s, p),
        }
        if self.notice_t > 0.0 {
            for x in 0..W as i32 { s.put(x, 22, b' ', 2, 2); }
            let n = self.notice.clone();
            s.bytes((80 - n.len() as i32) / 2, 22, n.as_bytes(), 0, 2);
        }
        self.screen = s;
    }

    fn storm_sky(&self, theme: Theme, cam: f32, moon: (i32, i32)) -> (Canvas, u8) {
        let mut f = self.stage.flash();
        if self.opts.soft && f == 2 { f = 1; }
        let mut cv = Canvas::new(BLANK);
        render::sky(&mut cv, theme, cam, self.time, f, &self.stage.storm.bolt, 40, moon);
        (cv, f)
    }

    fn draw_title(&self, s: &mut Screen) {
        let (mut cv, f) = self.storm_sky(Theme::Graves, 30.0, (55, 23));
        let dark = |_: i32, _: i32| false;
        prop(&mut cv, &LIGHTHOUSE, 66, 40, false, f, dark);
        for (p, x) in [(&TREE, 1), (&GRAVE, 20), (&CROSS, 27), (&FENCE, 49), (&GRAVE2, 13)] { prop(&mut cv, p, x, 40, false, f, dark); }
        // The lighthouse lamp turns: a short, thin beam that sweeps left, then right.
        if f == 0 {
            let a = (self.time * 0.9).sin();
            let len = (a.abs() * 9.0) as i32;
            for d in 2..len { let x = 72 + if a < 0.0 { -d - 2 } else { d + 1 }; for k in 0..=(d / 5) { if let Some(c) = cv.cell(x, 11 - k) { if c.ch == b' ' { *c = Cell::new(S1, 2, 0); } } } }
        }
        for x in 0..PW { cv.dot(x, 40, if f == 2 { 3 } else { 2 }); for y in 41..PH { cv.dot(x, y, 0); } }
        render::rain(&mut cv, 24, self.time, f, |_, _| false);
        // The name, worn away towards the bottom.
        for (i, c) in "GRAY HAVEN".chars().enumerate() {
            for (j, row) in letter(c).iter().enumerate() {
                for (k, b) in row.bytes().enumerate() {
                    let (x, y) = (5 + i as i32 * 7 + k as i32, 5 + j as i32);
                    if b == b'#' {
                        for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] { if f < 2 && b == b'#' && cv.at(x + dx, y + dy) != 3 && cv.at(x + dx, y + dy) != 2 { cv.dot(x + dx, y + dy, 0); } }
                    }
                }
            }
            for (j, row) in letter(c).iter().enumerate() {
                for (k, b) in row.bytes().enumerate() {
                    let (x, y) = (5 + i as i32 * 7 + k as i32, 5 + j as i32);
                    if b == b'#' { cv.dot(x, y, if f == 2 { 0 } else if j < 5 { 3 } else { 2 }); }
                    else { cv.dot(x, y, if f == 2 { 2 } else { 0 }); }
                    if j == 7 && b == b'#' {
                        let drip = (x * 7 + i as i32 * 3) % 5;
                        for d in 1..=drip { if x % 2 == 0 { cv.dot(x, y + d, if f == 2 { 0 } else if d < 2 { 2 } else { 1 }); } }
                    }
                }
            }
        }
        cv.compose(s);
        for (i, (t, k)) in self.title_menu().iter().enumerate() {
            let y = 12 + i as i32;
            menu_line(s, 31, y, &format!("{}  {t}", *k as char), self.sel == i, 18);
        }
        s.text(1, 22, &format!("Good evening, {}.", self.name), 2);
        if let Some(m) = self.minutes { let t = format!("{m} minutes left"); s.text(79 - t.len() as i32, 22, &t, 1); }
        s.center(23, "Six roads. Six safe rooms. Four shades of gray.", 1);
    }

    fn draw_help(&self, s: &mut Screen, page: usize) {
        if page == 0 {
            s.center(1, "HOW TO STAY ALIVE", 3);
            s.center(3, "Follow the road to the right. Reach the lit door marked SAFE.", 2);
            let rows = [("LEFT / RIGHT  or  A / D", "walk"), ("UP  or  W", "jump"), ("DOWN  or  S", "kneel (stops you, too)"), ("SPACE", "fire"), ("1  2  3   or  TAB", "choose a weapon"), ("R", "reload"), ("P  or  ESC", "pause"), ("M", "sound on or off")];
            for (i, (a, b)) in rows.iter().enumerate() { s.text(16, 5 + i as i32, a, 3); s.text(43, 5 + i as i32, b, 2); }
            let note = if self.real_keys { "Hold a direction to walk, let go to stop." }
                else if self.opts.tap { "TAP walking is on: press a direction to walk, DOWN to stop." }
                else { "Hold a direction to walk. Firing or jumping keeps you moving; DOWN stops." };
            s.center(14, note, 2);
            s.center(16, "A zombie leans back before it swings. A wolf crouches before it jumps.", 1);
            s.center(17, "Ghouls crawl under standing shots: kneel. Pits cost 25 health, not a life.", 1);
            s.center(18, "Each safe room heals you, tops up your weapons and keeps your place.", 1);
            s.center(19, "An extra life comes with every 10,000 points.", 1);
            s.center(22, "SPACE for the bestiary", 2);
        } else {
            s.center(1, "WHAT WALKS IN GRAY HAVEN", 3);
            let mut cv = Canvas::new(BLANK);
            let on = |_: i32, _: i32| true;
            let step = (self.time * 3.0) as i32 % 2 == 0;
            let set: [(&Sprite, i32, i32); 6] = [(if step { &ZOMBIE1 } else { &ZOMBIE2 }, 6, 17), (if step { &GHOUL1 } else { &GHOUL2 }, 32, 17), (if step { &WOLF1 } else { &WOLF2 }, 58, 17), (if step { &BAT1 } else { &BAT2 }, 6, 36), (if step { &WRAITH1 } else { &WRAITH2 }, 34, 38), (&ALPHA1, 57, 38)];
            for (p, x, y) in set { prop(&mut cv, p, x, y, false, 0, on); }
            cv.compose(s);
            s.center(1, "WHAT WALKS IN GRAY HAVEN", 3);
            for (x, y, a, b) in [(4, 10, "ZOMBIE  30", "slow, never alone"), (30, 10, "GHOUL  20", "low: kneel to hit it"), (56, 10, "WEREWOLF  60", "silver does double"), (4, 21, "BAT  10", "jump and shoot"), (30, 21, "PALE LADY  40", "only when she is solid"), (56, 21, "THE ALPHA", "guards the last door")] {
                s.text(x, y, a, 3);
                s.text(x, y + 1, b, 1);
            }
            s.center(23, "SPACE to go back", 2);
        }
    }

    fn draw_options(&self, s: &mut Screen) {
        s.center(4, "OPTIONS", 3);
        let rows = [
            ("Sound", if self.opts.sound { "ON" } else { "OFF" }, self.sound_note),
            ("Lightning", if self.opts.soft { "SOFT" } else { "FULL" }, "SOFT removes the bright full-screen flashes and the shaking."),
            ("Walking", if self.real_keys { "HELD KEYS" } else if self.opts.tap { "TAP" } else { "HOLD" }, if self.real_keys { "Held keys are read directly here, so this is automatic." } else { "TAP: press once to walk, DOWN to stop. Good on slow lines." }),
        ];
        for (i, (a, b, c)) in rows.iter().enumerate() {
            let y = 7 + i as i32 * 3;
            menu_line(s, 12, y, &format!("{a:<14}{b}"), self.sel == i, 30);
            s.text(14, y + 1, c, 1);
        }
        menu_line(s, 12, 17, "Back", self.sel == 3, 30);
        s.center(21, "UP and DOWN to choose, SPACE to change", 1);
    }

    fn draw_scores(&self, s: &mut Screen, mine: Option<usize>) {
        s.center(1, "THE SURVIVORS OF GRAY HAVEN", 3);
        self.score_tabs(s);
        let v = self.store.scores();
        if v.is_empty() { s.center(9, "No names here yet.", 2); s.center(11, "The board is waiting for one.", 1); }
        for (i, e) in v.iter().enumerate() {
            let y = 4 + i as i32;
            let c = if Some(i) == mine { 3 } else if i < 3 { 2 } else { 1 };
            s.text(14, y, &format!("{:2}. {:<25}{:>7}", i + 1, e.name, e.score), c);
            s.text(52, y, if e.won { "saw the morning" } else { ROADS[e.level.min(5)] }, c);
            if Some(i) == mine { s.put(12, y, 175, 3, 0); }
        }
        s.center(22, if self.net.is_some() { "TAB for InterBBS    SPACE to go back" } else { "SPACE to go back" }, 1);
    }
    fn score_tabs(&self, s: &mut Screen) {
        for x in 4..76 { s.put(x, 2, 196, 1, 0); }
        if self.net.is_none() { return; }
        for (x, t, on) in [(28, " THIS BBS ", !self.shared), (41, " INTERBBS ", self.shared)] { s.bytes(x, 2, t.as_bytes(), if on { 0 } else { 1 }, if on { 2 } else { 0 }); }
    }
    /// The board all the hub's BBSes share.
    fn draw_shared(&mut self, s: &mut Screen) {
        let Some(net) = &self.net else { return };
        s.center(1, "THE SURVIVORS OF EVERY HAVEN", 3);
        self.score_tabs(s);
        let (how, rows) = net.seen();
        const PER: usize = 15;
        self.top = self.top.min(rows.len().saturating_sub(PER));
        for (x, t) in [(4, "  #"), (9, "Player"), (33, "BBS"), (54, "Score"), (61, "Reached")] { s.text(x, 3, t, 1); }
        for (i, r) in rows.iter().enumerate().skip(self.top).take(PER) {
            let (y, me) = (4 + (i - self.top) as i32, net.mine(r, &self.name));
            let c = if me { 3 } else if i < 3 { 2 } else { 1 };
            let bbs: String = r.bbs.chars().take(17).collect();
            s.text(4, y, &format!("{:3}. {:<23} {bbs:<17} {:>8}", i + 1, r.player, r.score), c);
            s.text(61, y, if r.won { "the morning" } else { ROADS[r.level.clamp(1, 6) - 1] }, c);
            if me { s.put(2, y, 175, 3, 0); }
        }
        match how {
            Board::Asking if rows.is_empty() => s.center(9, "Asking the InterBBS hub...", 2),
            Board::Asking => s.center(20, "Asking the InterBBS hub...", 1),
            Board::Live if rows.is_empty() => s.center(9, "No names from any board yet.", 2),
            Board::Missing => s.center(9, "The InterBBS hub can't be reached right now.", 2),
            Board::Saved => s.center(20, "Hub not answering - showing the last copy saved here.", 2),
            _ => if rows.len() > PER { s.center(20, &format!("{} to {} of {}    UP and DOWN to scroll", self.top + 1, (self.top + PER).min(rows.len()), rows.len()), 1) },
        }
        s.center(22, "TAB for this BBS    R to ask again    SPACE to go back", 1);
    }

    fn draw_intro(&self, s: &mut Screen) {
        let Some(g) = &self.game else { return };
        let l = &g.level;
        s.center(6, &format!("{} OF {}", g.n + 1, COUNT), 1);
        s.center(8, l.name, 3);
        let w = l.name.len() as i32 + 6;
        for i in 0..w { s.put((80 - w) / 2 + i, 9, 196, 1, 0); }
        for (i, t) in l.intro.iter().enumerate() { if self.t > i as f32 * 0.6 || self.state == State::Restart { s.center(11 + i as i32, t, 2); } }
        s.center(16, &format!("LIVES {}", g.lives), 2);
        if self.t > 0.4 { s.center(19, "SPACE to step outside", 1); }
    }

    fn draw_safe(&self, s: &mut Screen) {
        let mut cv = Canvas::new(BLANK);
        let floor = 25;
        let flick = ((self.time * 9.0) as i32 * 7919 % 5) as i32;
        let f = self.stage.flash();
        // One warm corner in a dark room: light falls off from the stove and the lantern.
        let light = |x: i32, y: i32| {
            let a = (x - 21).pow(2) + ((y - 20) * 2).pow(2) < (17 + flick) * (17 + flick);
            let b = (x - 48).pow(2) + ((y - 9) * 2).pow(2) < 24 * 24;
            a || b
        };
        for y in 0..floor { for x in 6..74 {
            let edge = y < 2 || x < 8 || x > 71;
            if edge { cv.dot(x, y, 1); }
            else if y % 6 == 1 && (x + y) % 3 != 0 && light(x, y) { cv.dot(x, y, 1); }
        } }
        for x in 6..74 { cv.dot(x, floor, if light(x, floor) { 3 } else { 2 }); cv.dot(x, floor + 1, 1); }
        prop(&mut cv, &WINDOW, 31, 23, false, if f == 2 && !self.opts.soft { 1 } else { 0 }, light);
        if f == 2 { for y in 6..13 { for x in 32..43 { if x != 37 && y != 10 { cv.dot(x, y, 2); } } } }
        prop(&mut cv, &STOVE, 16, floor, false, 0, light);
        prop(&mut cv, &LANTERN, 46, 10, false, 0, light);
        prop(&mut cv, &SITTING, 31, floor, true, 0, |_, _| true);
        prop(&mut cv, &COT, 41, floor, false, 0, light);
        prop(&mut cv, &RADIO, 61, floor, false, 0, light);
        cv.compose(s);
        let done = self.kit.level;
        s.center(0, &format!("SAFE ROOM {} OF {}", done, COUNT), 3);
        let l = levels::level(done.max(1) - 1);
        let shown = (self.t * 42.0) as usize;
        let mut used = 0;
        for (i, t) in l.journal.iter().enumerate() {
            let n = shown.saturating_sub(used).min(t.len());
            s.text(4, 15 + i as i32, &t[..n], 2);
            used += t.len();
        }
        let (a, b, c) = self.bonus;
        for (i, (t, n)) in [("Reached door", a), ("Health", b), ("Quick feet", c)].iter().enumerate() { s.text(60, 15 + i as i32, &format!("{t:<13}{n:>5}"), 1); }
        s.text(60, 18, &format!("{:<10}{:>8}", "SCORE", self.kit.score), 3);
        s.center(21, "Health restored. Weapons topped up. Your place is kept.", 1);
        if self.t > 1.0 { s.center(22, if self.t < 5.0 { "SPACE" } else { "SPACE to open the door" }, 2); }
    }

    fn draw_over(&self, s: &mut Screen, place: Option<usize>) {
        let (mut cv, f) = self.storm_sky(Theme::Graves, 80.0, (66, 8));
        for (p, x) in [(&TREE, 58), (&CROSS, 22), (&GRAVE, 48), (&FENCE, 3)] { prop(&mut cv, p, x, 40, false, f, |_, _| false); }
        prop(&mut cv, &GRAVE2, 36, 40, false, f, |_, _| true);
        for x in 0..PW { cv.dot(x, 40, 2); for y in 41..PH { cv.dot(x, y, 0); } }
        render::rain(&mut cv, 26, self.time, f, |_, _| false);
        cv.compose(s);
        let g = self.game.as_ref();
        s.center(6, "  YOU STAY IN GRAY HAVEN  ", 3);
        s.center(8, &format!("  FINAL SCORE {}  ", g.map_or(0, |g| g.score)), 2);
        if let Some(p) = place { s.center(10, &format!("  Number {} on the survivors' board  ", p + 1), 2); }
        s.center(12, "  Your last safe room will still open for you.  ", 1);
        if self.t > 1.5 { s.center(22, " SPACE ", 1); }
    }

    fn draw_won(&self, s: &mut Screen, place: Option<usize>) {
        let mut cv = Canvas::new(BLANK);
        // Morning comes up slowly behind the lighthouse.
        let dawn = ((self.t * 2.2) as i32).min(20);
        for r in 0..15 { for x in 0..PW {
            let d = r - (15 - dawn);
            let ch = if d < 0 { b' ' } else if d < 4 { S1 } else if d < 8 { S2 } else { S3 };
            *cv.cell(x, r).unwrap() = Cell::new(ch, if d < 6 { 1 } else { 2 }, 0);
        } }
        for x in 0..PW { cv.dot(x, 29, if (x + (self.time * 4.0) as i32) % 7 < 4 { 2 } else { 1 }); for y in 30..PH { cv.dot(x, y, 0); } }
        prop(&mut cv, &LIGHTHOUSE, 60, 29, false, 0, |_, _| true);
        prop(&mut cv, &PL_STAND, 50, 29, false, 0, |_, _| true);
        cv.compose(s);
        s.center(1, " THE LAST SAFE ROOM ", 3);
        for (i, t) in levels::level(COUNT - 1).journal.iter().enumerate() { if self.t > 1.0 + i as f32 { s.center(16 + i as i32, t, 2); } }
        let place = place.map_or(String::new(), |p| format!("   NUMBER {} ON THE BOARD", p + 1));
        s.center(21, &format!("FINAL SCORE {}{place}", self.kit.score), 3);
        if self.t > 1.5 { s.center(23, "SPACE", 1); }
    }
}

const ROADS: [&str; 6] = ["Cemetery Road", "Black Pine Woods", "Main Street", "St. Alder's", "The Drains", "The Lighthouse"];

fn menu_line(s: &mut Screen, x: i32, y: i32, t: &str, on: bool, w: i32) {
    for i in -1..w - 1 { s.put(x + i, y, b' ', 2, if on { 2 } else { 0 }); }
    s.bytes(x, y, t.as_bytes(), if on { 0 } else { 2 }, if on { 2 } else { 0 });
}
