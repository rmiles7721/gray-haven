//! Running under a BBS. OpenDoors owns the connection: it reads DOOR32.SYS, inherits the
//! socket, watches the caller's time and the line, and gives the sysop a window.
use crate::app::{App, Key};
use crate::game::TICK;
use crate::ibbs::Net;
use crate::store::Store;
use crate::terminal::*;
use std::ffi::{c_char, c_int, CString};
use std::path::Path;
use std::time::{Duration, Instant};

extern "C" {
    fn gh_od_start(file: *const c_char, local: c_int, window: c_int, bye: *const c_char);
    fn gh_od_is_local() -> c_int;
    fn gh_od_carrier() -> c_int;
    fn gh_od_minutes() -> c_int;
    fn gh_od_name(out: *mut c_char, size: c_int);
    fn gh_od_send(bytes: *const u8, n: c_int);
    fn gh_od_mirror(text: *const c_char);
    fn gh_od_key(wait_ms: c_int, key: *mut u8) -> c_int;
    fn gh_od_message(out: *mut c_char, size: c_int) -> c_int;
    fn gh_od_exit(code: c_int);
}

fn text(f: impl Fn(*mut c_char, c_int)) -> String {
    let mut b = [0u8; 160];
    f(b.as_mut_ptr() as *mut c_char, 160);
    let n = b.iter().position(|&c| c == 0).unwrap_or(160);
    b[..n].iter().map(|&c| if c < 128 { c as char } else { ' ' }).collect()
}

/// Some BBSes write a speed of 0 for telnet callers, which OpenDoors reads as "no caller".
pub fn with_speed(text: &str) -> Option<String> {
    let mut l: Vec<&str> = text.lines().map(|l| l.trim_end()).collect();
    if l.len() < 3 || l[0].trim() != "2" || l[2].trim().parse::<i64>().unwrap_or(0) > 0 { return None; }
    l[2] = "38400";
    Some(l.join("\r\n") + "\r\n")
}

/// `drop`: the DOOR32.SYS to use, or None for OpenDoors' own window on this machine.
pub fn run(drop: Option<&Path>, window: bool, home: &Path, seed: u32, tryout: bool) {
    let fixed = drop.and_then(|d| std::fs::read(d).ok()).and_then(|b| with_speed(&String::from_utf8_lossy(&b))).and_then(|t| {
        let dir = std::env::temp_dir().join(format!("grayhaven-{}", std::process::id()));
        let f = dir.join("DOOR32.SYS");
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&f, t)).ok().map(|_| f)
    });
    let drop = fixed.as_deref().or(drop);
    if let Some(d) = drop.and_then(|d| d.parent()).filter(|d| !d.as_os_str().is_empty()) { let _ = std::env::set_current_dir(d); }
    let file = CString::new(drop.and_then(|d| d.file_name()).map_or(String::new(), |f| f.to_string_lossy().into_owned())).unwrap_or_default();
    let bye = CString::new(GOODBYE).unwrap();
    unsafe { gh_od_start(file.as_ptr(), drop.is_none() as c_int, window as c_int, bye.as_ptr()) };
    let local = unsafe { gh_od_is_local() } != 0;
    let name = text(|p, n| unsafe { gh_od_name(p, n) });
    let mut app = App::new(if name.trim().is_empty() && local { "Sysop" } else { &name }, Store { dir: Some(home.join("data")) }, seed);
    app.net = Net::open(home);
    app.caller = !tryout;
    // Anything that couldn't be sent last time goes now.
    if let (true, Some(n)) = (app.caller, &mut app.net) { n.send_later(&app.store); }
    let mut s = Session::new(app, !local, Some(&home.join("sounds")));
    if let Some(f) = &fixed { let _ = std::fs::remove_file(f); }
    let mirror = window || local;
    let step = Duration::from_secs_f32(TICK);
    let mut next = Instant::now() + step;
    let mut n = 0u32;
    while !s.app.quit {
        loop {
            let left = next.saturating_duration_since(Instant::now()).as_millis() as c_int;
            let mut k = 0u8;
            match unsafe { gh_od_key(left, &mut k) } {
                0 => if Instant::now() >= next { break; },
                1 => s.byte(k),
                _ => if let Some(k) = match k { 0x48 => Some(Key::Up), 0x50 => Some(Key::Down), 0x4b => Some(Key::Left), 0x4d => Some(Key::Right), _ => None } { s.local_key(k); },
            }
            if Instant::now() > next + step { break; }
        }
        next += step;
        // A slow line held us up: carry on from now, don't rush to catch up.
        if Instant::now() > next + step * 4 { next = Instant::now() + step; }
        if n % 30 == 0 { s.app.minutes = Some(unsafe { gh_od_minutes() }).filter(|m| *m > 0); }
        if n % 15 == 7 && unsafe { gh_od_carrier() } == 0 { break; }
        n += 1;
        let m = text(|p, n| unsafe { if gh_od_message(p, n) == 0 { *p = 0; } });
        if !m.is_empty() { s.app.notice(m.trim()); }
        s.tick();
        let control = std::mem::take(&mut s.control);
        let mut out = std::mem::take(&mut s.picture);
        if mirror && !out.is_empty() { if let Ok(t) = CString::new(out.clone()) { unsafe { gh_od_mirror(t.as_ptr()) }; } }
        out.extend(s.after_picture());
        let all = [control, out].concat();
        if !all.is_empty() { unsafe { gh_od_send(all.as_ptr(), all.len() as c_int) }; }
    }
    if let Some(n) = &mut s.app.net { n.finish(Duration::from_secs(4)); }
    leave(0);
}

pub fn leave(code: i32) -> ! {
    unsafe { gh_od_exit(code) };
    std::process::exit(code)
}
