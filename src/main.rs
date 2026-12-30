//! Gray Haven: a side-scrolling horror shooter door in four grays.
//!   grayhaven DOOR32.SYS        run for a caller (what the BBS does)
//!   grayhaven                   practice window on this computer
//!   grayhaven --host [port]     take a test call from a terminal program on this computer
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod app;
mod art;
mod bot;
mod door;
mod game;
mod host;
mod ibbs;
mod levels;
mod local;
mod render;
mod screen;
mod selftest;
mod store;
mod terminal;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |n: &str| args.iter().position(|a| a == n).and_then(|i| args.get(i + 1)).cloned();
    let has = |n: &str| args.iter().any(|a| a.eq_ignore_ascii_case(n));
    let home = std::env::current_exe().ok().and_then(|e| e.parent().map(PathBuf::from)).unwrap_or_default();
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u32);
    log_panics(home.clone());

    if let Some(f) = after("--self-test") { std::process::exit(if selftest::run(&f) { 0 } else { 1 }); }
    if let Some(file) = after("--screenshot") {
        let num = |n: &str| after(n).and_then(|v| v.parse::<f32>().ok());
        let level = num("--level").map(|l| (l as usize).clamp(1, levels::COUNT) - 1);
        let state = after("--state").map(|s| match s.as_str() { "safe" => app::State::Safe, "won" => app::State::Won(None), "over" => app::State::Over(None), "help" => app::State::Help(0), "beasts" => app::State::Help(1), "options" => app::State::Options(false), "intro" => app::State::Intro, "pause" => app::State::Pause, _ => app::State::Title });
        let shot = local::Shot { file, level, at: num("--at").unwrap_or(10.0), frames: num("--frames").unwrap_or(120.0) as usize, state, flash: has("--flash") };
        local::run(app::App::new("Stranger", store::Store { dir: None }, 5), Some(shot));
        return;
    }
    if has("--host") {
        let port = after("--host").and_then(|p| p.parse().ok()).unwrap_or(2323);
        let mut extra = if has("-WINDOW") { vec!["-WINDOW".to_string()] } else { vec![] };
        // Test calls stay off the InterBBS board unless asked for.
        if !has("--ibbs") { extra.push("-TRYOUT".into()); }
        host::run(port, after("--name").unwrap_or("Test Caller".into()), has("--quiet"), extra, after("--minutes").and_then(|m| m.parse().ok()).unwrap_or(60), after("--speed").and_then(|m| m.parse().ok()).unwrap_or(38400));
        return;
    }
    let store = store::Store { dir: Some(home.join("data")) };
    if has("--ibbs-send") { std::process::exit(!ibbs::send_all(&home, &store) as i32); }
    if let Some(i) = args.iter().position(|a| a == "--ibbs-join") {
        let word = |n: usize| args.get(i + n).filter(|a| !a.starts_with("--")).cloned().unwrap_or_default();
        let r = ibbs::join(&home, &word(1), &word(2));
        if !has("--quiet") { host::say(match &r { Ok(t) | Err(t) => t }); }
        std::process::exit(r.is_err() as i32);
    }
    let window = has("-WINDOW");
    if has("-LOCAL") { door::run(None, true, &home, seed, true); }
    // DOOR32.SYS, given as a file or as the folder it is in, with or without -D in front.
    let drop = args.iter().map(|a| a.trim_matches('"')).map(|a| a.strip_prefix("-D").or(a.strip_prefix("-d")).or(a.strip_prefix("/D")).unwrap_or(a)).filter(|a| !a.is_empty() && !a.starts_with('-')).map(PathBuf::from).next();
    if let Some(d) = drop {
        let f = if d.is_dir() { d.join("DOOR32.SYS") } else { d };
        if !f.is_file() { log(&home, &format!("No drop file at {}", f.display())); std::process::exit(1); }
        door::run(Some(&f), window, &home, seed, has("-TRYOUT"));
    }
    // The practice window can look at the shared board but never sends to it.
    let mut app = app::App::new("Stranger", store, seed);
    app.net = ibbs::Net::open(&home);
    local::run(app, None);
}

fn log(home: &std::path::Path, s: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(home.join("grayhaven.log")) { let _ = writeln!(f, "{s}"); }
}
fn log_panics(home: PathBuf) { std::panic::set_hook(Box::new(move |i| log(&home, &format!("Stopped: {i}")))); }
