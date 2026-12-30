use crate::game::*;
use crate::levels::*;
use crate::screen::*;
use crate::terminal::*;

fn kit(n: usize) -> Kit { Kit { level: n, score: 0, lives: 3, have: [true, n >= 1, n >= 3], mag: [8, 5, 4], ammo: [0, 15, 10], gun: 0 } }

/// The robot takes every road several times. Prints how hard each one is.
#[test]
fn every_road_leads_to_its_safe_room() {
    let runs = 12;
    let results: Vec<(usize, i32, f32, i32, Vec<String>)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..COUNT).map(|n| s.spawn(move || {
            let (mut won, mut time, mut hp, mut why) = (0, 0.0, 0, vec![]);
            for r in 0..runs {
                let mut g = Game::new(&kit(n), 100 + r * 37);
                while g.outcome == Outcome::Playing && g.time < 400.0 { let p = crate::bot::think(&g); g.tick(&p); }
                if g.outcome == Outcome::Safe { won += 1; time += g.time; hp += g.hero.hp; } else { why.push(format!("{:?} x={:.0}/{} {} t={:.0}", g.outcome, g.hero.x, g.level.safe_x, g.killer, g.time)); }
            }
            (n, won, time / won.max(1) as f32, hp / won.max(1), why)
        })).collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (n, won, t, hp, why) in &results { println!("road {}: {won}/{runs} reached, {t:.0}s, {hp} health left {why:?}", n + 1); }
    assert!(results.iter().all(|r| r.1 >= 3), "a road is too hard for the robot");
}

#[test]
fn levels_are_sound() {
    for n in 0..COUNT {
        let l = level(n);
        for &(x, f) in &l.foes { assert!(f == Foe::Bat || l.ground[x as usize] != PIT, "level {n}: {f:?} over a pit at {x}"); }
        for &(x, y, i) in &l.items { assert!(y == l.ground[x as usize] || l.ledges.iter().any(|d| x >= d.0 && x < d.1 && y == d.2), "level {n}: {i:?} floats at {x}"); }
        let mut run = 0;
        for &g in &l.ground { if g == PIT { run += 1; assert!(run <= 12, "level {n}: pit too wide") } else { run = 0 } }
        for w in l.ground.windows(2) { if w[0] != PIT && w[1] != PIT { assert!(w[0] - w[1] <= 11, "level {n}: wall too high") } }
        for t in l.intro.iter().chain(l.journal.iter()) { assert!(t.len() <= 62 && t.is_ascii(), "level {n}: {t}"); }
    }
}

/// Whatever is drawn, the caller's terminal shows the same thing.
#[test]
fn ansi_round_trip() {
    let mut r = Rng(99);
    let (mut e, mut g, mut s) = (Encoder::new(), Grid::new(), Screen::new());
    for _ in 0..200 {
        for _ in 0..r.range(1, 300) { let (x, y) = (r.range(0, 80), r.range(0, 24)); let ch = [b' ', b'A', BLOCK, UPP, LOW, S1][r.range(0, 6) as usize]; s.put(x, y, ch, r.range(0, 4) as u8, r.range(0, 3) as u8); }
        g.feed(&e.frame(&s));
        assert!(g.screen.c == s.c);
        assert!(g.other_colors.is_empty());
    }
}

/// A pretend SyncTERM with an empty cache, then a full one.
#[test]
fn syncterm_gets_the_wavs_once_and_held_keys() {
    use crate::{app::*, store::Store};
    let mut cache: Vec<(String, String)> = vec![];
    for round in 0..2 {
        let mut s = Session::new(App::new("T", Store { dir: None }, 3), true, None);
        let mut g = Grid::new();
        let mut uploads = 0;
        let send = |s: &mut Session, b: &str| for c in b.bytes() { s.byte(c) };
        send(&mut s, "\x1b[1;4R\x1b[=67;84;101;114;109;1;332c");
        for _ in 0..400 {
            s.tick();
            let out = std::mem::take(&mut s.control);
            if out.windows(4).any(|w| w == b"\x1b[<c") { send(&mut s, "\x1b[<0;1;2;3;4;5;6;7;8c"); }
            g.feed(&out);
            for a in std::mem::take(&mut g.apcs) {
                let a = a.strip_prefix("SyncTERM:").unwrap().to_string();
                if a == "Q;libsndfile" { send(&mut s, "\x1b[=7;100;1n"); }
                else if let Some(f) = a.strip_prefix("C;S;") {
                    let (n, d) = f.split_once(';').unwrap();
                    let i = WAVS.iter().position(|w| format!("gh_{}.wav", w.0) == n).unwrap();
                    assert!(d.as_bytes() == base64(WAVS[i].1));
                    cache.push((n.into(), format!("{:x}", md5::compute(WAVS[i].1))));
                    uploads += 1;
                } else if a.starts_with("C;L") {
                    let l: String = cache.iter().map(|(n, m)| format!("{n}\t{m}\n")).collect();
                    send(&mut s, &format!("\x1b_SyncTERM:C;L\n{l}\x1b\\"));
                }
            }
            s.picture.clear();
            if s.after_picture().len() > 0 { send(&mut s, "\x1b[1;4R"); }
        }
        assert_eq!(uploads, if round == 0 { 5 } else { 0 });
        assert!(s.voice == Voice::Wav && s.hands.real && !s.busy());
        send(&mut s, "\x1b[=49K\x1b[=49k");
        for _ in 0..20 { s.tick(); }
        send(&mut s, "\x1b[=57K\x1b[=57k");
        for _ in 0..4 { s.tick(); }
        assert!(s.app.playing());
        let x = s.app.game.as_ref().unwrap().hero.x;
        send(&mut s, "\x1b[=106K");
        for _ in 0..60 { s.tick(); }
        let y = s.app.game.as_ref().unwrap().hero.x;
        send(&mut s, "\x1b[=106k");
        for _ in 0..30 { s.tick(); }
        let z = s.app.game.as_ref().unwrap().hero.x;
        assert!(y - x > 30.0 && z - y < 1.0, "{x} {y} {z}");
        s.control.clear();
        send(&mut s, "\x1b[=57K");
        s.tick();
        assert!(String::from_utf8_lossy(&s.control).contains("SyncTERM:A;Queue;C=2;S=20"));
    }
}

#[test]
fn saves_and_scores_survive() {
    use crate::store::*;
    let d = std::env::temp_dir().join(format!("gh-test-{}", std::process::id()));
    let s = Store { dir: Some(d.clone()) };
    let k = Kit { level: 3, score: 1234, lives: 2, have: [true, true, false], mag: [8, 4, 0], ammo: [0, 12, 0], gun: 1 };
    s.save("Some|One/..\\x", Some(&k));
    assert_eq!(s.load("some|one/..\\X"), Some(k));
    std::thread::scope(|t| for i in 0..12 { let s = &s; t.spawn(move || s.add(Score { name: format!("P{i}"), score: 100 + i, level: 1, won: false })); });
    let v = s.scores();
    assert_eq!((v.len(), v[0].score), (12, 111));
    let _ = std::fs::remove_dir_all(d);
}

/// How much is sent to a caller while the robot plays.
#[test]
fn bandwidth_is_modest() {
    let mut g = Game::new(&kit(2), 5);
    let (mut e, mut s) = (Encoder::new(), Screen::new());
    let (mut n, mut most, mut frames) = (0, 0, 0);
    while g.time < 40.0 && g.outcome == Outcome::Playing {
        for _ in 0..2 { let p = crate::bot::think(&g); g.tick(&p); }
        s.clear();
        crate::render::world(&g, &mut s, false);
        let b = e.frame(&s).len();
        n += b; most = most.max(b); frames += 1;
    }
    println!("average {} bytes a frame ({} KB/s), largest {most}", n / frames, n * 15 / frames / 1024);
    assert!(n / frames < 5000);
}

#[test]
#[ignore]
fn debug_stuck() {
    for n in [0, 1, 2] {
        let mut g = Game::new(&kit(n), 100);
        while g.outcome == Outcome::Playing && g.time < 150.0 { let p = crate::bot::think(&g); g.tick(&p); }
        let p = crate::bot::think(&g);
        println!("road {} hero {:.1},{:.1} dir {} ground {} pad {p:?} mag {:?} ammo {:?} reload {}", n + 1, g.hero.x, g.hero.y, g.hero.dir, g.hero.ground, g.hero.mag, g.hero.ammo, g.hero.reload);
        println!("  terrain {:?}", &g.level.ground[g.hero.x as usize - 12..g.hero.x as usize + 30]);
        for e in g.foes.iter().filter(|e| (e.x - g.hero.x).abs() < 60.0) { println!("  {:?} {:?} at {:.1},{:.1} v {:.1},{:.1} hp {} ground {}", e.kind, e.st, e.x, e.y, e.vx, e.vy, e.hp, e.ground); }
    }
}

/// A caller on a real socket. Answers "where is your cursor" like any ANSI terminal.
struct Caller { c: std::net::TcpStream, g: Grid, all: Vec<u8>, open: bool }
impl Caller {
    fn dial(port: u16) -> Caller {
        for _ in 0..100 {
            if let Ok(c) = std::net::TcpStream::connect(("127.0.0.1", port)) { let _ = c.set_read_timeout(Some(std::time::Duration::from_millis(20))); return Caller { c, g: Grid::new(), all: vec![], open: true }; }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("nobody answered on {port}");
    }
    fn wait(&mut self, secs: f32, mut done: impl FnMut(&Grid) -> bool) -> bool {
        use std::io::{Read, Write};
        let t = std::time::Instant::now();
        let mut b = [0u8; 8192];
        while t.elapsed().as_secs_f32() < secs {
            match self.c.read(&mut b) {
                Ok(0) => { self.open = false; return done(&self.g); }
                Ok(n) => { self.all.extend(&b[..n]); self.g.feed(&b[..n]); for _ in 0..std::mem::take(&mut self.g.asked) { let _ = self.c.write_all(b"\x1b[1;4R"); } }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
                Err(_) => { self.open = false; return done(&self.g); }
            }
            if done(&self.g) { return true; }
        }
        false
    }
    fn key(&mut self, k: &str) { use std::io::Write; let _ = self.c.write_all(k.as_bytes()); }
    fn text(&self) -> String { (0..H).map(|y| self.g.screen.row_text(y) + "\n").collect() }
    fn see(&mut self, what: &str) { let ok = self.wait(8.0, |g| (0..H).any(|y| g.screen.row_text(y).contains(what))); assert!(ok, "never saw {what:?}:\n{}", self.text()); }
}
/// SyncTERM's side of the talk, over the real socket, with the sysop window open.
#[test]
#[ignore]
fn real_call_like_syncterm() {
    use std::io::{Read, Write};
    let port = PORT + 10;
    let dir = std::env::temp_dir().join(format!("gh-sync-{port}"));
    let _ = std::fs::create_dir_all(&dir);
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(if cfg!(target_pointer_width = "32") { "target/i686-pc-windows-msvc/release/grayhaven.exe" } else { "target/debug/grayhaven.exe" });
    let exe = dir.join("gh-sync.exe");
    std::fs::copy(from, &exe).unwrap();
    let mut host = std::process::Command::new(&exe).args(["--host", &port.to_string(), "--quiet", "-WINDOW"]).env("GRAYHAVEN_BACKGROUND", "1").spawn().unwrap();
    let r = std::panic::catch_unwind(|| {
        let mut c = Caller::dial(port);
        let (mut cache, mut played, mut asked_da) = (vec![], 0, false);
        let t0 = std::time::Instant::now();
        let mut b = [0u8; 65536];
        let (mut phase, mut phase_t, mut x0) = (0, 0.0f32, String::new());
        while t0.elapsed().as_secs() < 25 && phase < 5 {
            if let Ok(n) = c.c.read(&mut b) { c.all.extend(&b[..n]); c.g.feed(&b[..n]); }
            for _ in 0..std::mem::take(&mut c.g.asked) { let _ = c.c.write_all(b"\x1b[1;4R"); }
            if !asked_da && c.all.windows(3).any(|w| w == b"\x1b[c") { asked_da = true; let _ = c.c.write_all(b"\x1b[=67;84;101;114;109;1;332c"); }
            for a in std::mem::take(&mut c.g.apcs) {
                let a = a.trim_start_matches("SyncTERM:").to_string();
                if a == "Q;libsndfile" { let _ = c.c.write_all(b"\x1b[<0;1;2;3;4;5;6;7;8c\x1b[=7;100;1n"); }
                else if let Some(f) = a.strip_prefix("C;S;") { let (n, d) = f.split_once(';').unwrap(); let i = WAVS.iter().position(|w| format!("gh_{}.wav", w.0) == n).unwrap(); assert!(d.as_bytes() == base64(WAVS[i].1), "{n} arrived damaged"); cache.push(format!("{n}\t{:x}\n", md5::compute(WAVS[i].1))); }
                else if a.starts_with("C;L") { let _ = c.c.write_all(format!("\x1b_SyncTERM:C;L\n{}\x1b\\", cache.concat()).as_bytes()); }
                else if a.starts_with("A;Queue") { played += 1; }
            }
            let now = t0.elapsed().as_secs_f32();
            let row = |g: &Grid, y: usize| g.screen.row_text(y);
            match phase {
                0 => if (0..H).any(|y| row(&c.g, y).contains("NEW GAME")) { println!("title with sounds after {now:.1} s, {} files", cache.len()); assert_eq!(cache.len(), 5); c.key("\x1b[=49K\x1b[=49k"); phase = 1; phase_t = now; },
                1 => if now > phase_t + 1.0 { c.key("\x1b[=57K\x1b[=57k"); phase = 2; phase_t = now; },
                2 => if now > phase_t + 0.6 { x0 = row(&c.g, 0); c.key("\x1b[=106K"); phase = 3; phase_t = now; },
                3 => if now > phase_t + 6.0 { c.key("\x1b[=106k\x1b[=57K\x1b[=57k"); phase = 4; phase_t = now; },
                _ => if now > phase_t + 1.0 { phase = 5; },
            }
        }
        println!("before {x0}\nafter  {}\nsounds started: {played}", c.g.screen.row_text(0));
        assert!(phase == 5 && played >= 1 && x0 != c.g.screen.row_text(0));
        assert!(c.g.other_colors.is_empty());
    });
    let _ = host.kill(); let _ = host.wait();
    std::thread::sleep(std::time::Duration::from_millis(1200));
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = r { std::panic::resume_unwind(e); }
}

const PORT: u16 = if cfg!(target_pointer_width = "32") { 23231 } else { 23232 };
const NAME: &str = if cfg!(target_pointer_width = "32") { "gh-call32.exe" } else { "gh-call64.exe" };
fn doors() -> usize {
    let o = std::process::Command::new("tasklist").args(["/FI", &format!("IMAGENAME eq {NAME}"), "/NH"]).output().unwrap();
    String::from_utf8_lossy(&o.stdout).matches(NAME).count()
}

/// The whole path a BBS uses: DOOR32.SYS, an inherited socket, OpenDoors. Needs `cargo build` first.
#[test]
#[ignore]
fn real_calls_through_opendoors() {
    let exe = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(if cfg!(target_pointer_width = "32") { "target/i686-pc-windows-msvc/release/grayhaven.exe" } else { "target/debug/grayhaven.exe" });
    // A copy with its own name and folder, so nothing else is counted or saved over.
    let dir = std::env::temp_dir().join(NAME.replace(".exe", ""));
    let _ = std::fs::create_dir_all(&dir);
    let exe = { std::fs::copy(&exe, dir.join(NAME)).unwrap(); dir.join(NAME) };
    let before = doors();
    let mut host = std::process::Command::new(&exe).args(["--host", &PORT.to_string(), "--quiet", "--name", "Dana Vale"]).spawn().unwrap();
    let result = std::panic::catch_unwind(|| {
        // First call: play, pause, leave, quit.
        let mut c = Caller::dial(PORT);
        c.see("NEW GAME");
        c.see("Good evening, Dana Vale.");
        c.see("60 minutes left");
        println!("title after the call:\n{}", c.text());
        c.key("n"); c.see("CEMETERY ROAD"); c.wait(0.8, |_| false);
        c.key(" "); c.see("HEALTH");
        let n = c.all.len();
        for _ in 0..40 { c.key("\x1b[C"); c.wait(0.05, |_| false); }
        c.key(" "); c.wait(0.4, |_| false);
        println!("in play ({} bytes in 2.4 s):\n{}", c.all.len() - n, c.text());
        c.key("p"); c.see("PAUSED");
        c.key("\x1b[A"); c.key("\r"); c.see("CONTINUE");
        c.key("q");
        let t = std::time::Instant::now();
        c.wait(6.0, |_| false);
        let tail = String::from_utf8_lossy(&c.all[c.all.len().saturating_sub(300)..]).into_owned();
        assert!(!c.open, "the call never ended");
        assert!(tail.contains("\x1b[?25h") && tail.contains("Back at the BBS"), "{tail:?}");
        println!("quit and back at the BBS in {:.1} s", t.elapsed().as_secs_f32());
        // Second call: the line drops in the middle of the game.
        let mut c = Caller::dial(PORT);
        c.see("NEW GAME"); c.key("n"); c.see("CEMETERY ROAD"); c.wait(0.8, |_| false); c.key(" "); c.see("HEALTH");
        assert_eq!(doors(), before + 2);
        drop(c);
        let t = std::time::Instant::now();
        while doors() > before + 1 && t.elapsed().as_secs() < 10 { std::thread::sleep(std::time::Duration::from_millis(200)); }
        assert_eq!(doors(), before + 1, "the door kept running after a hangup");
        println!("hangup noticed in {:.1} s", t.elapsed().as_secs_f32());
    });
    let _ = host.kill();
    let _ = host.wait();
    std::thread::sleep(std::time::Duration::from_millis(300));
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = result { std::panic::resume_unwind(e); }
}

/// The same robot with a person's reaction time. Only a measure of difficulty.
#[test]
fn how_hard_is_it_with_slow_hands() {
    for n in 0..COUNT {
        let (mut won, mut hp, mut t, mut hurt, mut low, mut by) = (0, 0, 0.0, 0, 100, std::collections::BTreeMap::new());
        for r in 0..20 {
            let mut g = Game::new(&kit(n), 900 + r * 31);
            let mut q: std::collections::VecDeque<Pad> = vec![Pad::default(); 8].into();
            while g.outcome == Outcome::Playing && g.time < 300.0 { let p = crate::bot::think(&g); q.push_back(p); let p = q.pop_front().unwrap(); let h = g.hero.hp; g.tick(&p); hurt += (h - g.hero.hp).max(0); low = low.min(g.hero.hp); }
            if g.outcome == Outcome::Safe { won += 1; hp += g.hero.hp; t += g.time; } else { *by.entry(g.killer).or_insert(0) += 1; }
        }
        println!("slow hands, road {}: {won}/20, {} health left, {:.0} s, lost to {by:?}, {} damage taken, lowest health {low}", n + 1, hp / won.max(1), t / won.max(1) as f32, hurt / 20);
    }
}

/// One minute on the clock and a drop file with speed 0. Takes over a minute.
#[test]
#[ignore]
fn time_runs_out() {
    let dir = std::env::temp_dir().join("gh-time");
    let _ = std::fs::create_dir_all(&dir);
    let exe = dir.join("gh-time.exe");
    std::fs::copy(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/i686-pc-windows-msvc/release/grayhaven.exe"), &exe).unwrap();
    let mut host = std::process::Command::new(&exe).args(["--host", "23260", "--quiet", "--minutes", "1", "--speed", "0"]).spawn().unwrap();
    let r = std::panic::catch_unwind(|| {
        let t = std::time::Instant::now();
        let mut c = Caller::dial(23260);
        c.see("NEW GAME");
        println!("speed 0 is still a caller; title shown");
        let mut said = String::new();
        c.wait(150.0, |g| { let r = g.screen.row_text(22); if g.screen.get(0, 22).bg == 2 && said != r { said = r; println!("notice: {}", said.trim()); } false });
        println!("closed after {:.0} s, line open: {}", t.elapsed().as_secs_f32(), c.open);
        assert!(!c.open);
        assert!(String::from_utf8_lossy(&c.all[c.all.len() - 200..]).contains("\x1b[?25h"));
    });
    let _ = host.kill(); let _ = host.wait();
    std::thread::sleep(std::time::Duration::from_millis(400));
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = r { std::panic::resume_unwind(e); }
}
#[test]
fn drop_files_with_no_speed() {
    assert!(crate::door::with_speed("2\r\n512\r\n38400\r\nx\r\n").is_none());
    assert!(crate::door::with_speed("0\r\n0\r\n0\r\nx\r\n").is_none());
    assert_eq!(crate::door::with_speed("2\r\n512\r\n0\r\nx\r\n").unwrap(), "2\r\n512\r\n38400\r\nx\r\n");
}

#[test]
fn interbbs_signature_and_best_list() {
    use crate::store::*;
    // The same answer Python's hmac gives, which is what the hub checks with.
    assert_eq!(crate::ibbs::sign("key", "1700000000", b"{\"a\": 1}"), "02279dc906178a8f0987ac2c527992d43a9c67a71c8505384a1d659757e1c765");
    let d = std::env::temp_dir().join(format!("gh-best-{}", std::process::id()));
    let s = Store { dir: Some(d.clone()) };
    let sc = |n: &str, p| Score { name: n.into(), score: p, level: 2, won: false };
    for (n, p) in [("Stranger", 9000), ("Old Hand", 500), ("Old Hand", 800)] { s.add(sc(n, p)); }
    s.best(&sc("Nia", 300));
    assert_eq!(s.bests(false), vec![sc("Old Hand", 800), sc("Nia", 300)]);
    s.sent(&[sc("Nia", 300)]);
    s.best(&sc("nia", 200));
    assert_eq!(s.bests(false), vec![sc("Old Hand", 800)]);
    s.best(&sc("NIA", 400));
    assert_eq!((s.bests(false).len(), s.bests(true).len()), (2, 2));
    let _ = std::fs::remove_dir_all(d);
}

/// The real door against a real hub on this computer, never the live one. Needs Python, and a
/// copy of the hub at hub/ibbshub.py, which is not part of this source.
#[test]
#[ignore]
fn real_interbbs() {
    use std::process::{Child, Command};
    let w32 = cfg!(target_pointer_width = "32");
    let (hub_port, port) = if w32 { (45991, 23271) } else { (45992, 23272) };
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = std::env::temp_dir().join(format!("gh-ibbs-{port}"));
    let _ = std::fs::remove_dir_all(&dir);
    let (hub, home) = (dir.join("hub"), dir.join("door"));
    std::fs::create_dir_all(&hub).unwrap();
    std::fs::create_dir_all(home.join("data")).unwrap();
    std::fs::copy(root.join("hub/ibbshub.py"), hub.join("ibbshub.py")).unwrap();
    std::fs::write(hub.join("hub.ini"), "[hub]\nname = Test\ngames = ssxword, grayhaven\nenroll = open\n").unwrap();
    let exe = home.join("gh-ibbs.exe");
    std::fs::copy(root.join(if w32 { "target/i686-pc-windows-msvc/release/grayhaven.exe" } else { "target/debug/grayhaven.exe" }), &exe).unwrap();
    let python = std::env::var("PYTHON").unwrap_or("python".into());
    let serve = || -> Child {
        let c = Command::new(&python).args(["-B", "-c", &format!("import sys; sys.path.insert(0, '.'); import ibbshub as h; h.db().close(); h.Server(('127.0.0.1', {hub_port}), h.Handler).serve_forever()")]).current_dir(&hub).env("IBBSHUB_DATA", hub.join("data")).spawn().unwrap();
        for _ in 0..100 { if std::net::TcpStream::connect(("127.0.0.1", hub_port)).is_ok() { break; } std::thread::sleep(std::time::Duration::from_millis(50)); }
        c
    };
    let door = |a: &[&str]| Command::new(&exe).args(a).status().unwrap().success();
    let cli = |a: &[&str]| assert!(Command::new(&python).args(["-B", "ibbshub.py"]).args(a).current_dir(&hub).env("IBBSHUB_DATA", hub.join("data")).status().unwrap().success());
    let ini = |on: &str| std::fs::write(home.join("grayhaven.ini"), format!("[interbbs]\nenabled = {on}\nhub = http://127.0.0.1:{hub_port}\n")).unwrap();
    let best = || std::fs::read_to_string(home.join("data/best.txt")).unwrap_or_default();
    let quit = |c: &mut Caller| { c.key(" "); c.see("NEW GAME"); c.key("q"); c.wait(8.0, |_| false); assert!(!c.open); };
    let kids: std::sync::Mutex<Vec<Child>> = Default::default();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        kids.lock().unwrap().push(serve());
        ini("no");
        assert!(!door(&["--ibbs-send"]), "sent while switched off");
        assert!(door(&["--ibbs-join", "Test Haven", "Tess", "--quiet"]));
        assert!(!door(&["--ibbs-join", "Test Haven", "Tess", "--quiet"]), "joined twice");
        let secret = serde_json::from_slice::<serde_json::Value>(&std::fs::read(home.join("ibbs.json")).unwrap()).unwrap()["secret"].as_str().unwrap().to_string();
        ini("yes");
        std::fs::write(home.join("data/scores.txt"), "7000|6|1|Nia Okoro\n6500|2|0|Stranger\n").unwrap();
        let save = format!("save-{}.txt", &format!("{:x}", md5::compute("dana vale"))[..12]);
        let one_life = || std::fs::write(home.join("data").join(&save), "1 5000 1 1 0 0 8 0 0 0 0 0 0\nDana Vale\n").unwrap();
        one_life();
        kids.lock().unwrap().push(Command::new(&exe).args(["--host", &port.to_string(), "--quiet", "--ibbs", "--name", "Dana Vale"]).spawn().unwrap());

        // A finished game reaches the hub, with the old board's names; the board waits for approval.
        let lose = |c: &mut Caller| {
            c.see("CONTINUE"); c.key("c"); c.wait(1.0, |_| false); c.key(" "); c.see("HEALTH");
            let t = std::time::Instant::now();
            while !(0..H).any(|y| c.g.screen.row_text(y).contains("SURVIVORS")) && t.elapsed().as_secs() < 90 {
                if (0..H).any(|y| c.g.screen.row_text(y).contains("HEALTH")) { c.key("\x1b[C"); } else { c.key(" "); }
                c.wait(0.3, |_| false);
            }
            c.see("THIS BBS");
        };
        let mut c = Caller::dial(port);
        lose(&mut c);
        println!("this board:\n{}", c.text());
        c.wait(2.0, |_| false);
        println!("best.txt:\n{}", best());
        assert_eq!(best().lines().count(), 2);
        assert!(best().lines().all(|l| { let f: Vec<&str> = l.split('|').collect(); f[0] == f[3] }), "not all sent");
        c.key("\t"); c.see("No names from any board yet.");
        cli(&["approve", "Test Haven"]);
        c.key("r"); c.see("Nia Okoro"); c.see("Test Haven");
        println!("InterBBS board:\n{}", c.text());
        assert!(!c.text().contains("Stranger"));
        quit(&mut c);

        // Hub down: the saved copy shows, the new score waits, the caller isn't held up.
        { let mut k = kids.lock().unwrap().remove(0); let _ = k.kill(); let _ = k.wait(); }
        std::fs::write(home.join("data").join(&save), "1 8000 1 1 0 0 8 0 0 0 0 0 0\nDana Vale\n").unwrap();
        let mut c = Caller::dial(port);
        lose(&mut c);
        c.key("i"); c.see("showing the last copy saved here");
        println!("hub down:\n{}", c.text());
        quit(&mut c);
        assert!(best().lines().any(|l| { let f: Vec<&str> = l.split('|').collect(); f[0] != f[3] }), "marked sent with the hub down");

        // Hub back: the next call delivers it without playing.
        kids.lock().unwrap().insert(0, serve());
        let mut c = Caller::dial(port);
        c.see("NEW GAME"); c.wait(2.0, |_| false);
        assert!(best().lines().all(|l| { let f: Vec<&str> = l.split('|').collect(); f[0] == f[3] }), "not sent later");
        c.key("s"); c.see("THIS BBS"); c.key("\t"); c.see("EVERY HAVEN"); c.see("1. Dana Vale");
        println!("after the hub came back:\n{}", c.text());
        assert!(c.text().lines().any(|l| l.contains("1. Dana Vale")));
        quit(&mut c);
        assert!(door(&["--ibbs-send"]));

        // A wrong key is refused, and the key never shows up in a log.
        std::fs::write(home.join("ibbs.json"), "{\"bbs_id\":1,\"secret\":\"wrong\",\"bbs\":\"Test Haven\"}").unwrap();
        assert!(!door(&["--ibbs-send"]));
        let log = std::fs::read_to_string(home.join("data/ibbs.log")).unwrap();
        println!("log:\n{log}");
        assert!(log.contains("401 bad signature") && !log.contains(&secret));
    }));
    for mut k in kids.into_inner().unwrap() { let _ = k.kill(); let _ = k.wait(); }
    std::thread::sleep(std::time::Duration::from_millis(500));
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = r { std::panic::resume_unwind(e); }
}

/// Secure web pages work and a bad certificate doesn't. Uses public test pages, not the hub.
#[test]
#[ignore]
fn https_is_checked() {
    let get = |u: &str| crate::ibbs::web::request("GET", u, "Mozilla/5.0", "", b"", 8000);
    let (code, body) = get("https://example.com/").unwrap();
    assert!(code == 200 && !body.is_empty());
    let e = get("https://expired.badssl.com/").unwrap_err();
    println!("expired certificate: {e}");
    assert!(e.contains("12175"));
}
