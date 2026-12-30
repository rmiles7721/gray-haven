//! Everything about the caller's terminal: sending the screen as ANSI, reading keys,
//! finding out what it can do, and playing sounds on it.
use crate::app::{App, Key};
use crate::game::{Pad, Sfx, TICK};
use crate::screen::*;

/// In the order of `Sfx`. A sysop can replace them: see SYSOP.TXT.
pub static WAVS: [(&str, &[u8]); 5] = [
    ("shot", include_bytes!("../sounds/shot.wav")),
    ("thunder", include_bytes!("../sounds/thunder.wav")),
    ("howl", include_bytes!("../sounds/howl.wav")),
    ("groan", include_bytes!("../sounds/groan.wav")),
    ("door", include_bytes!("../sounds/door.wav")),
];
/// The same moments as "ANSI music", for SyncTERM versions that can't play WAV files.
const MUSIC: [&str; 5] = ["MBT255O2L64C<CG", "MBT220O0L16CC#CDC#CL8C", "MBT180O3L16EGAL4BL8AL4E", "MBT140O1L16DC#L8C", "MBT200O1L16CP16GO2L8DFA"];
/// Percent, per sound.
const VOLUME: [i32; 5] = [40, 75, 50, 55, 60];

// ---------------------------------------------------------------- sending the screen

pub struct Encoder { prev: Option<Vec<Cell>>, pub utf8: bool, at: Option<(usize, usize)>, fg: u8, bg: u8 }

impl Encoder {
    pub fn new() -> Self { Encoder { prev: None, utf8: false, at: None, fg: 9, bg: 9 } }
    pub fn shown(&self) -> Option<&Vec<Cell>> { self.prev.as_ref() }
    /// The next frame is sent whole.
    pub fn reset(&mut self) { self.prev = None; self.at = None; self.fg = 9; self.bg = 9; }
    fn color(&mut self, out: &mut Vec<u8>, c: Cell) {
        // A space shows only its background, a full block only its foreground.
        let fg = if c.ch == b' ' && self.fg < 4 { self.fg } else { c.fg };
        let bg = if c.ch == BLOCK && self.bg < 4 { self.bg } else { c.bg };
        if (fg, bg) == (self.fg, self.bg) { return; }
        let mut codes: Vec<&str> = vec![];
        if self.utf8 {
            if fg != self.fg { codes.push(["30", "90", "37", "97"][fg as usize]); }
            if bg != self.bg { codes.push(if bg == 2 { "47" } else { "40" }); }
        } else {
            let (bold, dark) = (fg % 2 == 1, fg < 2);
            let (mut was_bold, mut was_dark, mut was_bg) = (self.fg % 2 == 1, self.fg < 2, self.bg);
            if self.fg > 3 || (was_bold && !bold) { codes.push("0"); was_bold = false; was_dark = false; was_bg = 0; }
            if bold && !was_bold { codes.push("1"); }
            if dark != was_dark { codes.push(if dark { "30" } else { "37" }); }
            if bg != was_bg { codes.push(if bg == 2 { "47" } else { "40" }); }
        }
        out.extend(b"\x1b[");
        out.extend(codes.join(";").bytes());
        out.push(b'm');
        self.fg = fg;
        self.bg = bg;
    }
    fn glyph(&self, out: &mut Vec<u8>, ch: u8) {
        if self.utf8 && ch >= 128 { let mut b = [0; 4]; out.extend(uni(ch).encode_utf8(&mut b).bytes()); } else { out.push(ch); }
    }
    /// Only what changed since the last frame.
    pub fn frame(&mut self, s: &Screen) -> Vec<u8> {
        let mut out = vec![];
        if self.prev.is_none() {
            out.extend(b"\x1b[0m\x1b[2J");
            self.fg = 2; self.bg = 0;
            self.prev = Some(vec![BLANK; W * H]);
        }
        let prev = self.prev.take().unwrap();
        for y in 0..H {
            for x in 0..W {
                if x == W - 1 && y == H - 1 { continue; }
                let c = s.get(x, y);
                if c == prev[y * W + x] { continue; }
                match self.at {
                    Some((ax, ay)) if ay == y && ax == x => {}
                    // Repeating up to three unchanged characters is shorter than moving the cursor.
                    Some((ax, ay)) if ay == y && ax < x && x - ax <= 3 && (ax..x).all(|i| { let p = s.get(i, y); p.fg == self.fg && p.bg == self.bg }) => {
                        for i in ax..x { self.glyph(&mut out, s.get(i, y).ch); }
                    }
                    _ => out.extend(format!("\x1b[{};{}H", y + 1, x + 1).bytes()),
                }
                self.color(&mut out, c);
                self.glyph(&mut out, c.ch);
                // After the last column terminals disagree about where the cursor is.
                self.at = if x + 1 < W { Some((x + 1, y)) } else { None };
            }
        }
        self.prev = Some(s.c.clone());
        out
    }
}

// ---------------------------------------------------------------- reading keys and replies

#[derive(Clone, Debug, PartialEq)]
pub enum Event { Key(Key), Edge(u16, bool), Cursor(i32), Reply(u8, String), Apc(String) }

#[derive(PartialEq)]
enum Mode { Plain, Esc, Csi, Ss3, Apc, ApcEsc, Iac, IacOpt, IacSub, IacSubEnd }

pub struct Parser { mode: Mode, buf: Vec<u8>, cr: bool, waited: u8 }

impl Parser {
    pub fn new() -> Self { Parser { mode: Mode::Plain, buf: vec![], cr: false, waited: 0 } }
    /// Once per tick: an ESC with nothing after it is the ESC key.
    pub fn tick(&mut self, out: &mut Vec<Event>) {
        if self.mode == Mode::Esc {
            self.waited += 1;
            if self.waited > 3 { self.mode = Mode::Plain; out.push(Event::Key(Key::Esc)); }
        }
    }
    pub fn feed(&mut self, b: u8, out: &mut Vec<Event>) {
        let after_cr = std::mem::replace(&mut self.cr, false);
        match self.mode {
            Mode::Plain => match b {
                0x1b => { self.mode = Mode::Esc; self.waited = 0; }
                255 => self.mode = Mode::Iac,
                13 => { self.cr = true; out.push(Event::Key(Key::Enter)); }
                10 => if !after_cr { out.push(Event::Key(Key::Enter)); },
                9 | 32..=126 => out.push(Event::Key(Key::Char(b))),
                _ => {}
            },
            Mode::Esc => match b {
                b'[' => { self.mode = Mode::Csi; self.buf.clear(); }
                b'O' => self.mode = Mode::Ss3,
                b'_' => { self.mode = Mode::Apc; self.buf.clear(); }
                0x1b => out.push(Event::Key(Key::Esc)),
                _ => { self.mode = Mode::Plain; out.push(Event::Key(Key::Esc)); self.feed(b, out); }
            },
            Mode::Ss3 => { self.mode = Mode::Plain; self.arrow(b, out); }
            Mode::Csi => if (0x40..=0x7e).contains(&b) {
                self.mode = Mode::Plain;
                let p = String::from_utf8_lossy(&self.buf).into_owned();
                match b {
                    b'A'..=b'D' => self.arrow(b, out),
                    b'R' => out.push(Event::Cursor(p.split(';').nth(1).and_then(|c| c.parse().ok()).unwrap_or(0))),
                    b'K' | b'k' if p.starts_with('=') => for k in p[1..].split(';') { if let Ok(n) = k.parse() { out.push(Event::Edge(n, b == b'K')); } },
                    b'c' | b'n' => out.push(Event::Reply(b, p)),
                    _ => {}
                }
            } else if self.buf.len() < 200 { self.buf.push(b); },
            Mode::Apc => if b == 0x1b { self.mode = Mode::ApcEsc; } else if self.buf.len() < 8000 { self.buf.push(b); },
            Mode::ApcEsc => { self.mode = Mode::Plain; out.push(Event::Apc(String::from_utf8_lossy(&self.buf).into_owned())); }
            Mode::Iac => self.mode = match b { 250 => Mode::IacSub, 251..=254 => Mode::IacOpt, _ => Mode::Plain },
            Mode::IacOpt => self.mode = Mode::Plain,
            Mode::IacSub => if b == 255 { self.mode = Mode::IacSubEnd; },
            Mode::IacSubEnd => self.mode = if b == 240 { Mode::Plain } else { Mode::IacSub },
        }
    }
    fn arrow(&self, b: u8, out: &mut Vec<Event>) {
        match b { b'A' => out.push(Event::Key(Key::Up)), b'B' => out.push(Event::Key(Key::Down)), b'C' => out.push(Event::Key(Key::Right)), b'D' => out.push(Event::Key(Key::Left)), _ => {} }
    }
}

/// SyncTERM's physical key numbers (Linux evdev codes).
fn evdev(n: u16) -> Option<Key> {
    Some(match n {
        103 | 72 => Key::Up, 108 | 80 | 76 => Key::Down, 105 | 75 => Key::Left, 106 | 77 => Key::Right, 28 | 96 => Key::Enter, 1 => Key::Esc, 57 => Key::Char(b' '), 15 => Key::Char(9),
        2..=10 => Key::Char(b'1' + (n - 2) as u8),
        16..=25 => Key::Char(b"qwertyuiop"[n as usize - 16]),
        30..=38 => Key::Char(b"asdfghjkl"[n as usize - 30]),
        44..=50 => Key::Char(b"zxcvbnm"[n as usize - 44]),
        _ => return None,
    })
}

// ---------------------------------------------------------------- turning keys into walking

/// Most terminals only say "this key was typed", never "let go". So a walk lasts as long as
/// the key keeps repeating, with a longer first wait to bridge the repeat delay.
#[derive(Default)]
pub struct Hands { pub real: bool, pub tap: bool, now: f32, walk: i32, walk_until: f32, duck_until: f32, held: [bool; 5], pad: Pad }

const FIRST: f32 = 0.50;
const AGAIN: f32 = 0.22;
const CARRY: f32 = 0.45;

#[derive(Clone, Copy, PartialEq)]
enum Act { Left, Right, Down, Jump, Fire }

fn act(k: Key) -> Option<Act> {
    Some(match k {
        Key::Left | Key::Char(b'a' | b'A' | b'4') => Act::Left,
        Key::Right | Key::Char(b'd' | b'D' | b'6') => Act::Right,
        Key::Down | Key::Char(b's' | b'S' | b'5') => Act::Down,
        Key::Up | Key::Char(b'w' | b'W' | b'8') => Act::Jump,
        Key::Char(b' ') => Act::Fire,
        _ => return None,
    })
}

impl Hands {
    pub fn clear(&mut self) { *self = Hands { real: self.real, tap: self.tap, now: self.now, held: self.held, ..Default::default() }; self.held = [false; 5]; }
    pub fn key(&mut self, k: Key) {
        match k {
            Key::Char(c @ b'1'..=b'3') => self.pad.weapon = Some((c - b'1') as usize),
            Key::Char(9) => self.pad.next = true,
            Key::Char(b'r' | b'R') => self.pad.reload = true,
            _ => {}
        }
        if self.real { return; }
        let Some(a) = act(k) else { return };
        let walking = self.now < self.walk_until;
        match a {
            Act::Left | Act::Right => {
                let d = if a == Act::Left { -1 } else { 1 };
                let more = if self.tap { 1e9 } else if walking && self.walk == d { AGAIN } else { FIRST };
                self.walk_until = if walking && self.walk == d { self.walk_until.max(self.now + more) } else { self.now + more };
                self.walk = d;
                self.duck_until = 0.0;
            }
            Act::Down => {
                if self.tap && !walking && self.now < self.duck_until { self.duck_until = 0.0; }
                else { self.duck_until = self.now + if self.tap { 1e9 } else if self.now < self.duck_until { AGAIN } else { FIRST }; }
                self.walk_until = 0.0;
            }
            Act::Jump | Act::Fire => {
                if a == Act::Jump { self.pad.jump = true; self.duck_until = 0.0; } else { self.pad.fire = true; }
                // The other key stopped repeating the moment this one went down: keep doing what we were doing.
                if walking { self.walk_until = self.walk_until.max(self.now + CARRY); }
                if self.now < self.duck_until { self.duck_until = self.duck_until.max(self.now + CARRY); }
            }
        }
    }
    pub fn edge(&mut self, code: u16, down: bool) {
        let Some(k) = evdev(code) else { return };
        if let Some(a) = act(k) {
            self.held[a as usize] = down;
            if down && a == Act::Jump { self.pad.jump = true; }
            if down && a == Act::Fire { self.pad.fire = true; }
        }
    }
    pub fn take(&mut self) -> Pad {
        self.now += TICK;
        let mut p = std::mem::take(&mut self.pad);
        if self.real {
            p.left = self.held[0]; p.right = self.held[1]; p.down = self.held[2];
            p.fire |= self.held[4];
        } else {
            let w = self.now < self.walk_until;
            p.left = w && self.walk < 0;
            p.right = w && self.walk > 0;
            p.down = self.now < self.duck_until;
        }
        p
    }
}

// ---------------------------------------------------------------- one caller

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Voice { Silent, Wav, Music }
#[derive(PartialEq, Clone, Copy, Debug)]
enum Step { Ask, AskSync, List, Upload, Check, Ready }

pub struct Session {
    pub app: App, pub enc: Encoder, parser: Parser, pub hands: Hands, step: Step, wait: f32, sync: bool, pub voice: Voice,
    wavs: Vec<(String, Vec<u8>)>, have: [bool; 5], upload: Vec<u8>, sent: usize, total: usize, todo: Vec<usize>, last_music: f32,
    asked: i32, answers: bool, stall: f32, ticks: u32, idle: f32, warned: bool, pub remote: bool, keys: Vec<Key>, started: bool, held_wait: bool,
    /// For the caller only.
    pub control: Vec<u8>,
    /// Screen changes, also shown in the sysop's window.
    pub picture: Vec<u8>,
}

pub const IDLE_WARN: f32 = 270.0;
pub const IDLE_QUIT: f32 = 300.0;
pub const GOODBYE: &str = "\x1b[=2l\x1b[=1l\x1b[?7h\x1b[?25h\x1b[0m\x1b[2J\x1b[H";

fn apc(out: &mut Vec<u8>, s: &str) { out.extend(b"\x1b_SyncTERM:"); out.extend(s.bytes()); out.extend(b"\x1b\\"); }

pub fn base64(d: &[u8]) -> Vec<u8> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = Vec::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 { o.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] } else { b'=' }); }
    }
    o
}

impl Session {
    pub fn new(app: App, remote: bool, sounds: Option<&std::path::Path>) -> Session {
        // A sysop's own WAV beside the door replaces the built-in one.
        let wavs = WAVS.iter().map(|(n, w)| (format!("gh_{n}.wav"), sounds.and_then(|d| std::fs::read(d.join(format!("{n}.wav"))).ok()).filter(|w| w.len() < 400_000).unwrap_or_else(|| w.to_vec()))).collect();
        let mut s = Session { app, enc: Encoder::new(), parser: Parser::new(), hands: Hands::default(), step: if remote { Step::Ask } else { Step::Ready }, wait: 0.0, sync: false, voice: Voice::Silent, wavs, have: [false; 5], upload: vec![], sent: 0, total: 0, todo: vec![], last_music: -9.0, asked: 0, answers: false, stall: 0.0, ticks: 0, idle: 0.0, warned: false, remote, keys: vec![], started: false, held_wait: false, control: vec![], picture: vec![] };
        s.app.sound_note = if remote { "This terminal can't play sounds. SyncTERM can." } else { "Sounds play for callers and in the practice window." };
        if remote {
            // One UTF-8 character is one column wide on a modern terminal, three on a CP437 one.
            s.control.extend(b"\x1b[0m\x1b[2J\x1b[H\xe2\x96\x88\x1b[6n\r    \r\x1b[?25l\x1b[?7l\x1b[c");
            s.control.extend(b"\x1b[12;28H\x1b[1;30mThe road to Gray Haven...");
        }
        s
    }
    pub fn local_key(&mut self, k: Key) { self.on(Event::Key(k)); }
    pub fn byte(&mut self, b: u8) {
        let mut ev = vec![];
        self.parser.feed(b, &mut ev);
        for e in ev { self.on(e); }
    }
    fn on(&mut self, e: Event) {
        match e {
            Event::Key(k) => { self.awake(); if !self.hands.real { self.keys.push(k); self.hands.key(k); } }
            Event::Edge(n, down) => {
                self.awake();
                if !self.hands.real { return; }
                self.hands.edge(n, down);
                if down { if let Some(k) = evdev(n) { self.keys.push(k); self.hands.key(k); } }
            }
            Event::Cursor(col) => {
                if !self.started { self.started = true; self.enc.utf8 = col == 2; }
                else { self.asked = (self.asked - 1).max(0); self.answers = true; self.stall = 0.0; }
            }
            Event::Reply(b'c', p) => {
                if self.step == Step::Ask && p.starts_with("=67;84;101;114;109") {
                    self.sync = true;
                    self.step = Step::AskSync;
                    self.wait = 0.0;
                    self.control.extend(b"\x1b[<c");
                    apc(&mut self.control, "Q;libsndfile");
                } else if p.starts_with("<0") && p.split(';').any(|n| n == "8") {
                    // Held keys, and no doubled ordinary ones.
                    self.control.extend(b"\x1b[=1h\x1b[=2h");
                    self.hands.real = true;
                    self.app.real_keys = true;
                }
            }
            Event::Reply(_, p) => if p.starts_with("=7;100;") && self.step == Step::AskSync {
                if p.ends_with(";1") { self.list(Step::List); } else { self.music(); }
            },
            Event::Apc(s) => if let Some(files) = s.strip_prefix("SyncTERM:C;L") {
                for (i, (name, data)) in self.wavs.iter().enumerate() {
                    let sum = format!("{:x}", md5::compute(data));
                    self.have[i] = files.lines().any(|l| l.split_once('\t').is_some_and(|(n, m)| n.trim() == name && m.trim().eq_ignore_ascii_case(&sum)));
                }
                let missing: Vec<usize> = (0..5).filter(|&i| !self.have[i]).collect();
                if self.step == Step::List && !missing.is_empty() {
                    self.total = missing.iter().map(|&i| self.wavs[i].1.len() * 4 / 3).sum();
                    self.sent = 0;
                    self.todo = missing;
                    self.step = Step::Upload;
                } else if matches!(self.step, Step::List | Step::Check) { self.load(); }
            },
            _ => {}
        }
    }
    fn awake(&mut self) { self.idle = 0.0; self.warned = false; }
    fn list(&mut self, next: Step) { apc(&mut self.control, "C;L;gh_*"); self.step = next; self.wait = 0.0; }
    fn music(&mut self) { self.voice = Voice::Music; self.app.sound_note = "Simple tones. A newer SyncTERM plays the recorded sounds."; self.step = Step::Ready; }
    fn load(&mut self) {
        self.step = Step::Ready;
        if !self.have.contains(&true) { self.music(); return; }
        for i in 0..5 {
            if !self.have[i] { continue; }
            let name = self.wavs[i].0.clone();
            apc(&mut self.control, &format!("A;Load;S={};{name}", 10 + i));
            apc(&mut self.control, &format!("A;Volume;C={};V={}", 2 + i, VOLUME[i]));
        }
        self.voice = Voice::Wav;
        self.app.sound_note = "Recorded sounds are playing on your terminal.";
    }
    fn play(&mut self, s: Sfx) {
        let i = s as usize;
        match self.voice {
            Voice::Wav if self.have[i] => {
                // Queueing empties a slot, so a copy is queued and the original kept.
                apc(&mut self.control, &format!("A;Copy;S={};D={}", 10 + i, 20 + i));
                apc(&mut self.control, &format!("A;Flush;C={}", 2 + i));
                apc(&mut self.control, &format!("A;Queue;C={};S={}", 2 + i, 20 + i));
            }
            Voice::Music => {
                if s == Sfx::Shot && self.app.time - self.last_music < 0.5 { return; }
                self.last_music = self.app.time;
                self.control.extend(b"\x1b[|");
                self.control.extend(MUSIC[i].bytes());
                self.control.push(0x0e);
            }
            _ => {}
        }
    }
    #[cfg(test)]
    pub fn busy(&self) -> bool { self.step != Step::Ready }

    /// One thirtieth of a second. Afterwards `control` and `picture` hold what to send.
    pub fn tick(&mut self) {
        let mut ev = vec![];
        self.parser.tick(&mut ev);
        for e in ev { self.on(e); }
        self.ticks += 1;
        self.wait += TICK;
        self.idle += TICK;
        if self.idle > IDLE_WARN && !self.warned { self.warned = true; self.app.notice("Still there? The door closes in 30 seconds."); }
        if self.idle > IDLE_QUIT { self.app.quit = true; }
        match self.step {
            Step::Ask => if self.wait > 1.5 { self.step = Step::Ready; },
            Step::AskSync => if self.wait > 2.0 { self.music(); },
            Step::List | Step::Check => if self.wait > 3.0 { self.load(); },
            Step::Upload => self.uploading(),
            Step::Ready => {}
        }
        if self.step != Step::Ready { return; }
        self.started = true;
        let keys = std::mem::take(&mut self.keys);
        self.hands.tap = self.app.opts.tap;
        let was = self.app.playing();
        let mut pad = self.hands.take();
        if !was { pad = Pad::default(); }
        self.app.tick(&pad, &keys);
        if self.app.playing() != was { self.hands.clear(); }
        let heard: Vec<Sfx> = self.app.sfx.drain(..).collect();
        if self.app.opts.sound { for s in heard { self.play(s); } }
        if self.app.quit { return; }
        // Fifteen pictures a second, and never more than three on their way to a slow caller.
        if self.ticks % 2 == 0 { return; }
        if self.asked >= 3 {
            self.stall += TICK * 2.0;
            if self.stall < 2.5 { return; }
            // No answer: either it never answers, or something was lost on the way.
            self.asked = 0;
            self.stall = 0.0;
            if self.answers { self.enc.reset(); }
        }
        self.app.draw();
        let pic = self.enc.frame(&self.app.screen);
        if pic.is_empty() { return; }
        self.picture.extend(pic);
        if self.remote && (self.answers || self.app.time < 6.0) { self.asked += 1; self.held_wait = true; }
    }
    /// The "have you drawn it yet?" question that follows a picture.
    pub fn after_picture(&mut self) -> &'static [u8] { if std::mem::replace(&mut self.held_wait, false) { b"\x1b[6n" } else { b"" } }

    fn uploading(&mut self) {
        if self.upload.is_empty() {
            // Between two files the caller may say "enough".
            if self.keys.drain(..).any(|k| matches!(k, Key::Char(b' ') | Key::Esc | Key::Enter)) { self.todo.clear(); }
            let Some(i) = self.todo.first().copied() else { self.list(Step::Check); return };
            self.todo.remove(0);
            let pct = self.sent * 100 / self.total.max(1);
            self.control.extend(format!("\x1b[12;24H\x1b[1;30mCarrying the storm to you... {pct}%  \x1b[14;23H(once only. SPACE skips the sounds)").bytes());
            let mut d = format!("\x1b_SyncTERM:C;S;{};", self.wavs[i].0).into_bytes();
            d.extend(base64(&self.wavs[i].1));
            d.extend(b"\x1b\\");
            self.upload = d;
        }
        let n = self.upload.len().min(6000);
        self.control.extend(self.upload.drain(..n));
        self.sent += n;
    }
}

// ---------------------------------------------------------------- a tiny terminal, for tests

/// Reads back what we send, the way a caller's terminal would.
pub struct Grid { pub screen: Screen, x: usize, y: usize, fg: u8, bold: bool, bg: u8, st: u8, buf: Vec<u8>, pub asked: usize, pub apcs: Vec<String>, pub other_colors: Vec<String> }
impl Grid {
    pub fn new() -> Grid { Grid { screen: Screen::new(), x: 0, y: 0, fg: 7, bold: false, bg: 0, st: 0, buf: vec![], asked: 0, apcs: vec![], other_colors: vec![] } }
    pub fn feed(&mut self, d: &[u8]) {
        for &b in d {
            match self.st {
                0 => match b {
                    0x1b => self.st = 1,
                    b'\r' => self.x = 0,
                    b'\n' => self.y = (self.y + 1).min(H - 1),
                    _ => {
                        let fg = match (self.fg, self.bold) { (0, false) => 0, (0, true) => 1, (_, false) => 2, _ => 3 };
                        if self.x < W && self.y < H { self.screen.c[self.y * W + self.x] = Cell::new(b, fg, if self.bg == 7 { 2 } else { 0 }); }
                        self.x += 1;
                    }
                },
                1 => { self.buf.clear(); self.st = match b { b'[' => 2, b'_' => 3, _ => 0 }; }
                3 => if b == 0x1b { self.st = 4 } else { self.buf.push(b) },
                4 => { self.st = 0; self.apcs.push(String::from_utf8_lossy(&self.buf).into_owned()); }
                5 => if b == 0x0e { self.st = 0; },
                _ if b == b'|' => self.st = 5,
                _ if !(0x40..=0x7e).contains(&b) => self.buf.push(b),
                _ => {
                    self.st = 0;
                    let p = String::from_utf8_lossy(&self.buf).into_owned();
                    let n: Vec<usize> = p.split(';').map(|v| v.parse().unwrap_or(0)).collect();
                    match b {
                        b'H' => { self.y = n[0].max(1) - 1; self.x = n.get(1).copied().unwrap_or(1).max(1) - 1; }
                        b'J' => self.screen.clear(),
                        b'n' if p == "6" => self.asked += 1,
                        b'm' => for v in n { match v {
                            0 => { self.fg = 7; self.bold = false; self.bg = 0; }
                            1 => self.bold = true,
                            30 | 37 => self.fg = v as u8 - 30,
                            40 | 47 => self.bg = v as u8 - 40,
                            _ => self.other_colors.push(v.to_string()),
                        } },
                        _ => {}
                    }
                }
            }
        }
    }
}
