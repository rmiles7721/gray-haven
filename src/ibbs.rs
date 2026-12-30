//! InterBBS scores, the way Shadowscope's SS Crosswords does it: each board joins a hub once
//! and gets a private key (ibbs.json); scores go to the hub over the web, signed with that key;
//! the shared board is read back and a copy kept for when the hub is down.
//! Everything here runs in the background. A caller never waits on the network.
use crate::store::Store;
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const GAME: &str = "grayhaven";
const HUB: &str = "https://games.shadowscope.org";
/// The hub sits behind Cloudflare, which turns away programs that don't look like a browser.
const AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Shadowscope-BBS-GrayHaven/1.1";
const WAIT_MS: i32 = 8000;

pub const INI: &str = include_str!("../grayhaven.ini");

struct Key { id: i64, secret: String, bbs: String }

#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub player: String, pub bbs: String, pub score: i64, pub level: usize, pub won: bool }

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Board { Asking, Live, Saved, Missing }

pub struct Net {
    hub: String, home: PathBuf, key: Arc<Key>, seen: Arc<Mutex<(Board, Vec<Row>)>>,
    sender: Option<std::thread::JoinHandle<()>>, again: Arc<AtomicBool>, asking: Arc<AtomicBool>,
}

/// `[interbbs]` from grayhaven.ini: is it on, and which hub.
fn settings(home: &Path) -> (bool, String) {
    let text = std::fs::read(home.join("grayhaven.ini")).map_or(INI.to_string(), |b| String::from_utf8_lossy(&b).into_owned());
    let (mut on, mut hub, mut here) = (false, HUB.to_string(), false);
    for l in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if l.starts_with([';', '#']) { continue; }
        if l.starts_with('[') { here = l.eq_ignore_ascii_case("[interbbs]"); continue; }
        if let (true, Some((k, v))) = (here, l.split_once('=')) {
            let v = v.trim();
            match k.trim().to_ascii_lowercase().as_str() {
                "enabled" => on = matches!(v.to_ascii_lowercase().as_str(), "yes" | "true" | "on" | "1"),
                "hub" if !v.is_empty() => hub = v.trim_end_matches('/').to_string(),
                _ => {}
            }
        }
    }
    (on, hub)
}

fn key(home: &Path) -> Option<Key> {
    let v: Value = serde_json::from_slice(&std::fs::read(home.join("ibbs.json")).ok()?).ok()?;
    Some(Key { id: v["bbs_id"].as_i64()?, secret: v["secret"].as_str()?.to_string(), bbs: tidy(v["bbs"].as_str().unwrap_or(""), 40) })
}

/// Text from the hub came from other boards: plain printable characters only, never terminal codes.
fn tidy(s: &str, n: usize) -> String {
    let s: String = s.chars().filter(|c| (' '..='~').contains(c) && *c != '|').collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect()
}

pub fn log(home: &Path, s: &str) {
    use std::io::Write;
    let f = home.join("data").join("ibbs.log");
    let _ = std::fs::create_dir_all(home.join("data"));
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 200_000) { let _ = std::fs::rename(&f, f.with_extension("old")); }
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) { let _ = writeln!(f, "{} {s}", stamp(t)); }
}
/// Seconds since 1970 as a UTC date and time.
fn stamp(t: u64) -> String {
    let (z, s) = ((t / 86400) as i64 + 719_468, t % 86400);
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let y = yoe + z / 146_097 * 400 + (m <= 2) as i64;
    format!("{y}-{m:02}-{d:02} {:02}:{:02}:{:02}Z", s / 3600, s / 60 % 60, s % 60)
}

/// Hex HMAC-SHA256 of the board's secret over the time, a newline and the exact body.
pub fn sign(secret: &str, time: &str, body: &[u8]) -> String {
    let mut m = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).expect("any length works");
    m.update(time.as_bytes());
    m.update(b"\n");
    m.update(body);
    m.finalize().into_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

fn ask(hub: &str, method: &str, path: &str, body: &[u8], extra: &str) -> Result<Value, String> {
    let (code, b) = web::request(method, &format!("{hub}{path}"), AGENT, &format!("Content-Type: application/json\r\n{extra}"), body, WAIT_MS)?;
    let v: Value = serde_json::from_slice(&b).unwrap_or(Value::Null);
    if code != 200 { return Err(format!("hub said {code} {}", tidy(v["error"].as_str().unwrap_or(""), 100))); }
    if v.is_null() { return Err("the hub's answer made no sense".into()); }
    Ok(v)
}

/// Sends every best score the hub doesn't have yet (or all of them). Returns how many.
fn send(hub: &str, key: &Key, store: &Store, all: bool) -> Result<usize, String> {
    let rows = store.bests(all);
    let mut n = 0;
    for part in rows.chunks(250) {
        let list: Vec<Value> = part.iter().map(|s| json!({"player": s.name, "score": s.score, "level": if s.won { s.level } else { s.level + 1 }, "won": s.won})).collect();
        let body = json!({"game": GAME, "scores": list}).to_string();
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()).to_string();
        let sig = sign(&key.secret, &time, body.as_bytes());
        let r = ask(hub, "POST", "/v1/scores", body.as_bytes(), &format!("X-BBS-Id: {}\r\nX-Time: {time}\r\nX-Sig: {sig}\r\n", key.id))?;
        let kept = r["stored"].as_u64().unwrap_or(0) as usize;
        if kept < part.len() { return Err(format!("the hub kept {kept} of {} scores; is it set up for Gray Haven?", part.len())); }
        store.sent(part);
        n += kept;
    }
    Ok(n)
}

fn rows(v: &Value) -> Option<Vec<Row>> {
    Some(v["rows"].as_array()?.iter().take(200).filter_map(|r| Some(Row {
        player: tidy(r["player"].as_str()?, 24), bbs: tidy(r["bbs"].as_str()?, 40), score: r["score"].as_i64()?.clamp(0, 99_999_999),
        level: r["level"].as_u64().unwrap_or(0) as usize, won: r["won"].as_bool().unwrap_or_else(|| r["won"].as_i64() == Some(1)),
    })).collect())
}

impl Net {
    /// None unless the sysop has joined a hub and switched it on.
    pub fn open(home: &Path) -> Option<Net> {
        let (on, hub) = settings(home);
        if !on { return None; }
        let key = Arc::new(key(home)?);
        Some(Net { hub, home: home.into(), key, seen: Arc::new(Mutex::new((Board::Asking, vec![]))), sender: None, again: Default::default(), asking: Default::default() })
    }
    /// Sends in the background whatever the hub hasn't got, including scores from when it was down.
    pub fn send_later(&mut self, store: &Store) {
        self.again.store(true, Ordering::SeqCst);
        if self.sender.as_ref().is_some_and(|t| !t.is_finished()) { return; }
        let (hub, key, store, home, again) = (self.hub.clone(), self.key.clone(), store.clone(), self.home.clone(), self.again.clone());
        self.sender = Some(std::thread::spawn(move || while again.swap(false, Ordering::SeqCst) {
            match send(&hub, &key, &store, false) {
                Ok(0) => {}
                Ok(n) => log(&home, &format!("{n} scores sent to {hub}")),
                Err(e) => log(&home, &format!("Not sent, will try again: {e}")),
            }
        }));
    }
    /// On the way out: a moment for a send that is still going.
    pub fn finish(&mut self, most: Duration) {
        let t = Instant::now();
        while self.sender.as_ref().is_some_and(|t| !t.is_finished()) && t.elapsed() < most { std::thread::sleep(Duration::from_millis(20)); }
    }
    /// Asks for the shared board in the background; `seen` tells how it went.
    pub fn refresh(&mut self) {
        if self.asking.swap(true, Ordering::SeqCst) { return; }
        self.seen.lock().unwrap().0 = Board::Asking;
        let (hub, seen, home, asking) = (self.hub.clone(), self.seen.clone(), self.home.clone(), self.asking.clone());
        std::thread::spawn(move || {
            let copy = home.join("data").join("ibbs-board.json");
            let new = match ask(&hub, "GET", &format!("/v1/board?game={GAME}"), b"", "").and_then(|v| rows(&v).map(|r| (r, v)).ok_or("no rows in the hub's answer".into())) {
                Ok((r, v)) => {
                    let tmp = copy.with_extension(format!("tmp{}", std::process::id()));
                    let _ = std::fs::create_dir_all(home.join("data"));
                    if std::fs::write(&tmp, v.to_string()).is_ok() && std::fs::rename(&tmp, &copy).is_err() { let _ = std::fs::remove_file(&tmp); }
                    (Board::Live, r)
                }
                Err(e) => {
                    log(&home, &format!("Board not read: {e}"));
                    match std::fs::read(&copy).ok().and_then(|b| serde_json::from_slice(&b).ok()).and_then(|v| rows(&v)) { Some(r) => (Board::Saved, r), None => (Board::Missing, vec![]) }
                }
            };
            *seen.lock().unwrap() = new;
            asking.store(false, Ordering::SeqCst);
        });
    }
    pub fn seen(&self) -> (Board, Vec<Row>) { self.seen.lock().unwrap().clone() }
    pub fn mine(&self, r: &Row, player: &str) -> bool { r.bbs.eq_ignore_ascii_case(&self.key.bbs) && r.player.eq_ignore_ascii_case(&tidy(player, 24)) }
}

/// `--ibbs-join "BBS" "Sysop"`: once per board. Says what happened, never shows the key.
pub fn join(home: &Path, bbs: &str, sysop: &str) -> Result<String, String> {
    let file = home.join("ibbs.json");
    if file.exists() { return Err("ibbs.json is already here, so this board has joined.\nDelete it only if you mean to join again.".into()); }
    if bbs.trim().len() < 3 { return Err("Use: GRAYHAVEN.EXE --ibbs-join \"Your BBS Name\" \"Your Handle\"".into()); }
    let ini = home.join("grayhaven.ini");
    if !ini.exists() { let _ = std::fs::write(&ini, INI); }
    let (on, hub) = settings(home);
    let r = ask(&hub, "POST", "/v1/enroll", json!({"bbs": bbs, "sysop": sysop}).to_string().as_bytes(), "").map_err(|e| {
        let more = if e.contains(" 409 ") { "\n\nIf this board already sends SS Crosswords scores, don't join again:\ncopy ibbs.json from the ssxword folder to this one. It is the same key." } else { "" };
        log(home, &format!("Join failed: {e}"));
        format!("{hub}\n{e}{more}")
    })?;
    let (Some(id), Some(secret)) = (r["bbs_id"].as_i64(), r["secret"].as_str()) else { return Err("the hub's answer had no key in it".into()) };
    std::fs::write(&file, json!({"bbs_id": id, "secret": secret, "bbs": bbs}).to_string()).map_err(|e| format!("The hub said yes, but ibbs.json could not be written: {e}"))?;
    let status = tidy(r["status"].as_str().unwrap_or(""), 20);
    log(home, &format!("Joined {hub} as board {id} ({status})"));
    Ok(format!("Joined {hub} as board {id} ({status}).\n{}\n\nibbs.json is this board's private key: never share it.{}", tidy(r["note"].as_str().unwrap_or(""), 200), if on { "" } else { "\nNow set  enabled = yes  under [interbbs] in grayhaven.ini." }))
}

/// `--ibbs-send`: sends every caller's best again. For a nightly event, or after a hub was rebuilt.
pub fn send_all(home: &Path, store: &Store) -> bool {
    let (on, hub) = settings(home);
    let r = if !on { Err("InterBBS is off in grayhaven.ini".into()) } else { key(home).ok_or("no usable ibbs.json: join first".to_string()).and_then(|k| send(&hub, &k, store, true)) };
    match r { Ok(n) => { log(home, &format!("{n} scores sent to {hub}")); true } Err(e) => { log(home, &format!("Send failed: {e}")); false } }
}

/// Windows' own web client: https with the system's certificates and proxy settings.
pub mod web {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    type H = *mut c_void;
    #[link(name = "winhttp")]
    extern "system" {
        fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> H;
        fn WinHttpSetTimeouts(h: H, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
        fn WinHttpConnect(h: H, host: *const u16, port: u16, reserved: u32) -> H;
        fn WinHttpOpenRequest(h: H, verb: *const u16, path: *const u16, version: *const u16, referrer: *const u16, accept: *const *const u16, flags: u32) -> H;
        fn WinHttpSetOption(h: H, option: u32, value: *const c_void, len: u32) -> i32;
        fn WinHttpSendRequest(h: H, headers: *const u16, hlen: u32, body: *const c_void, blen: u32, total: u32, context: usize) -> i32;
        fn WinHttpReceiveResponse(h: H, reserved: *mut c_void) -> i32;
        fn WinHttpQueryHeaders(h: H, what: u32, name: *const u16, out: *mut c_void, len: *mut u32, index: *mut u32) -> i32;
        fn WinHttpReadData(h: H, buf: *mut c_void, len: u32, read: *mut u32) -> i32;
        fn WinHttpCloseHandle(h: H) -> i32;
    }
    struct Handle(H);
    impl Drop for Handle { fn drop(&mut self) { if !self.0.is_null() { unsafe { WinHttpCloseHandle(self.0) }; } } }
    fn ok(what: &str, good: bool) -> Result<(), String> {
        if good { return Ok(()); }
        let e = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        let why = match e { 12002 => "it took too long", 12007 => "no such address", 12029 | 12030 => "can't connect", 12175 => "its security certificate was refused", _ => "" };
        Err(format!("{what} failed ({e}) {why}").trim_end().to_string())
    }
    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

    pub fn request(method: &str, url: &str, agent: &str, headers: &str, body: &[u8], wait: i32) -> Result<(u32, Vec<u8>), String> {
        let (secure, rest) = if let Some(r) = url.strip_prefix("https://") { (true, r) } else if let Some(r) = url.strip_prefix("http://") { (false, r) } else { return Err("the hub address must start with https://".into()) };
        let (host, path) = rest.find('/').map_or((rest, "/"), |i| (&rest[..i], &rest[i..]));
        let (host, port) = match host.rsplit_once(':') { Some((h, p)) => (h, p.parse::<u16>().map_err(|_| "bad port in the hub address")?), None => (host, if secure { 443 } else { 80 }) };
        unsafe {
            let mut s = Handle(WinHttpOpen(wide(agent).as_ptr(), 4, null(), null(), 0));
            if s.0.is_null() { s = Handle(WinHttpOpen(wide(agent).as_ptr(), 0, null(), null(), 0)); }
            ok("Starting", !s.0.is_null())?;
            WinHttpSetTimeouts(s.0, wait, wait, wait, wait);
            let c = Handle(WinHttpConnect(s.0, wide(host).as_ptr(), port, 0));
            ok("Connecting", !c.0.is_null())?;
            let r = Handle(WinHttpOpenRequest(c.0, wide(method).as_ptr(), wide(path).as_ptr(), null(), null(), null(), if secure { 0x0080_0000 } else { 0 }));
            ok("Asking", !r.0.is_null())?;
            // A signed upload goes to this hub and nowhere it might point to.
            let never = 0u32;
            WinHttpSetOption(r.0, 88, &never as *const u32 as *const c_void, 4);
            let h = wide(headers);
            ok("Sending", WinHttpSendRequest(r.0, h.as_ptr(), h.len() as u32 - 1, if body.is_empty() { null() } else { body.as_ptr() as *const c_void }, body.len() as u32, body.len() as u32, 0) != 0)?;
            ok("Waiting", WinHttpReceiveResponse(r.0, null_mut()) != 0)?;
            let (mut code, mut len) = (0u32, 4u32);
            ok("Reading", WinHttpQueryHeaders(r.0, 19 | 0x2000_0000, null(), &mut code as *mut u32 as *mut c_void, &mut len, null_mut()) != 0)?;
            let mut out = vec![];
            let mut b = [0u8; 8192];
            loop {
                let mut n = 0;
                ok("Reading", WinHttpReadData(r.0, b.as_mut_ptr() as *mut c_void, b.len() as u32, &mut n) != 0)?;
                if n == 0 { break; }
                out.extend(&b[..n as usize]);
                if out.len() > 1_000_000 { return Err("the hub's answer was far too long".into()); }
            }
            Ok((code, out))
        }
    }
}
