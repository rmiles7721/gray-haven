//! `--host`: stands in for a BBS on this computer, so the door can be tried with a real
//! terminal program. It takes a call, writes DOOR32.SYS and starts the door on that socket,
//! exactly as BBS software does.
use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::windows::io::AsRawSocket;
use std::time::Duration;

#[link(name = "kernel32")]
extern "system" { fn SetHandleInformation(h: *mut std::ffi::c_void, mask: u32, flags: u32) -> i32; }
#[link(name = "user32")]
extern "system" { fn MessageBoxW(w: *mut std::ffi::c_void, text: *const u16, title: *const u16, kind: u32) -> i32; }

pub fn say(t: &str) {
    let w = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    unsafe { MessageBoxW(std::ptr::null_mut(), w(t).as_ptr(), w("Gray Haven").as_ptr(), 0x40) };
}

pub fn run(port: u16, name: String, quiet: bool, extra: Vec<String>, minutes: u32, speed: u32) {
    let l = match TcpListener::bind(("127.0.0.1", port)) { Ok(l) => l, Err(e) => { if !quiet { say(&format!("Port {port} is in use on this computer.\n\n{e}")); } std::process::exit(1) } };
    let serve = move || for (n, c) in l.incoming().enumerate() {
        let Ok(mut c) = c else { continue };
        let (name, extra) = (name.clone(), extra.clone());
        std::thread::spawn(move || {
            let _ = c.write_all(&[255, 251, 1, 255, 251, 3, 255, 253, 3, 255, 251, 0, 255, 253, 0]);
            // Take the terminal's answers before the door listens, as a BBS would.
            let _ = c.set_read_timeout(Some(Duration::from_millis(400)));
            let mut b = [0u8; 256];
            while c.read(&mut b).is_ok_and(|n| n > 0) {}
            let _ = c.set_read_timeout(None);
            let dir = std::env::temp_dir().join(format!("grayhaven-node{}-{}", n + 1, std::process::id()));
            let _ = std::fs::create_dir_all(&dir);
            let s = c.as_raw_socket();
            let drop = dir.join("DOOR32.SYS");
            let _ = std::fs::write(&drop, format!("2\r\n{s}\r\n{speed}\r\nGray Haven test host\r\n1\r\n{name}\r\n{name}\r\n50\r\n{minutes}\r\n1\r\n{}\r\n", n + 1));
            unsafe { SetHandleInformation(s as *mut _, 1, 1) };
            if let Ok(mut k) = std::process::Command::new(std::env::current_exe().unwrap()).arg(&drop).args(&extra).spawn() { let _ = k.wait(); }
            let _ = std::fs::remove_dir_all(&dir);
            let _ = c.write_all(b"\r\nBack at the BBS. Goodbye.\r\n");
        });
    };
    if quiet { serve(); return; }
    std::thread::spawn(serve);
    say(&format!("Gray Haven is waiting for a call on this computer.\n\nIn SyncTERM (or any telnet program) connect to\n\n        localhost    port {port}\n\nPress OK here to stop."));
}
