//! Survivors list and saved journeys: small text files in a `data` folder beside the door.
use crate::game::Kit;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct Score { pub name: String, pub score: i32, pub level: usize, pub won: bool }

#[derive(Clone)]
/// `dir: None` keeps nothing (picture checks and self-tests).
pub struct Store { pub dir: Option<PathBuf> }

const KEEP: usize = 15;
/// Names used by the practice window, the test host and the local window.
const TRYOUTS: [&str; 3] = ["Stranger", "Test Caller", "Sysop"];

pub fn clean(name: &str) -> String {
    let n: String = name.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').filter(|c| *c != '|').take(24).collect();
    let n = n.trim().to_string();
    if n.is_empty() { "Stranger".into() } else { n }
}

impl Store {
    fn path(&self, f: &str) -> Option<PathBuf> { self.dir.as_ref().map(|d| d.join(f)) }
    /// Two callers can finish at once: whoever makes the lock file first goes first.
    fn locked<T>(&self, f: impl FnOnce() -> T) -> T {
        let Some(lock) = self.path("scores.lock") else { return f() };
        let _ = std::fs::create_dir_all(lock.parent().unwrap());
        let mut mine = false;
        for _ in 0..60 {
            if std::fs::OpenOptions::new().write(true).create_new(true).open(&lock).is_ok() { mine = true; break; }
            // A lock older than ten seconds was left by a crash.
            if let Ok(age) = std::fs::metadata(&lock).and_then(|m| m.modified()).map(|t| t.elapsed().unwrap_or_default()) {
                if age.as_secs() > 10 { let _ = std::fs::remove_file(&lock); continue; }
            }
            std::thread::sleep(std::time::Duration::from_millis(30));
        }
        let r = f();
        if mine { let _ = std::fs::remove_file(&lock); }
        r
    }
    fn write(&self, file: &str, text: &str) {
        let Some(p) = self.path(file) else { return };
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let tmp = p.with_extension(format!("tmp{}", std::process::id()));
        if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &p).is_err() { let _ = std::fs::remove_file(&tmp); }
    }
    pub fn scores(&self) -> Vec<Score> {
        let text = self.path("scores.txt").and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
        let mut v: Vec<Score> = text.lines().filter_map(|l| {
            let f: Vec<&str> = l.split('|').collect();
            Some(Score { score: f.first()?.parse().ok()?, level: f.get(1)?.parse().ok()?, won: *f.get(2)? == "1", name: clean(f.get(3)?) })
        }).collect();
        v.sort_by(|a, b| b.score.cmp(&a.score));
        v.truncate(KEEP);
        v
    }
    /// Adds a result; returns its place (0 = first) if it made the list.
    pub fn add(&self, s: Score) -> Option<usize> {
        if self.dir.is_none() || s.score <= 0 { return None; }
        self.locked(|| {
            let mut v = self.scores();
            let at = v.iter().position(|o| o.score < s.score).unwrap_or(v.len());
            v.insert(at, s);
            v.truncate(KEEP);
            let text: String = v.iter().map(|s| format!("{}|{}|{}|{}\n", s.score, s.level, s.won as i32, s.name)).collect();
            self.write("scores.txt", &text);
            (at < KEEP).then_some(at)
        })
    }
    /// Each caller's best result, kept for the InterBBS hub: score|level|won|score the hub has|name
    fn best_rows(&self) -> Vec<(Score, i32)> {
        let Some(text) = self.path("best.txt").and_then(|p| std::fs::read_to_string(p).ok()) else {
            // First time: begin with the board as it stands, without tryouts.
            let mut v: Vec<(Score, i32)> = vec![];
            for s in self.scores() { if !TRYOUTS.contains(&s.name.as_str()) && !v.iter().any(|(o, _)| o.name.eq_ignore_ascii_case(&s.name)) { v.push((s, 0)); } }
            return v;
        };
        text.lines().filter_map(|l| {
            let f: Vec<&str> = l.splitn(5, '|').collect();
            Some((Score { score: f.first()?.parse().ok()?, level: f.get(1)?.parse().ok()?, won: *f.get(2)? == "1", name: clean(f.get(4)?) }, f.get(3)?.parse().ok()?))
        }).collect()
    }
    fn write_best(&self, v: &[(Score, i32)]) {
        self.write("best.txt", &v.iter().map(|(s, sent)| format!("{}|{}|{}|{sent}|{}\n", s.score, s.level, s.won as i32, s.name)).collect::<String>());
    }
    pub fn best(&self, s: &Score) {
        if self.dir.is_none() || s.score <= 0 { return; }
        self.locked(|| {
            let mut v = self.best_rows();
            match v.iter_mut().find(|(o, _)| o.name.eq_ignore_ascii_case(&s.name)) {
                Some((o, _)) => if s.score > o.score { *o = s.clone(); },
                None => v.push((s.clone(), 0)),
            }
            self.write_best(&v);
        });
    }
    /// Bests the hub hasn't been given yet, or all of them.
    pub fn bests(&self, all: bool) -> Vec<Score> {
        if self.dir.is_none() { return vec![]; }
        self.locked(|| self.best_rows()).into_iter().filter(|(s, sent)| all || s.score > *sent).map(|r| r.0).collect()
    }
    pub fn sent(&self, rows: &[Score]) {
        self.locked(|| {
            let mut v = self.best_rows();
            for (s, sent) in &mut v { if let Some(r) = rows.iter().find(|r| r.name == s.name) { *sent = r.score; } }
            self.write_best(&v);
        });
    }
    fn save_name(name: &str) -> String {
        // Names can hold characters files can't, so the file is named by fingerprint.
        format!("save-{}.txt", &format!("{:x}", md5::compute(name.to_lowercase()))[..12])
    }
    pub fn load(&self, name: &str) -> Option<Kit> {
        let text = std::fs::read_to_string(self.path(&Self::save_name(name))?).ok()?;
        let v: Vec<i32> = text.lines().next()?.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        if v.len() != 13 || v[0] < 0 || v[0] as usize >= crate::levels::COUNT { return None; }
        let g = |i: usize, w: usize| v[i].clamp(0, crate::game::GUNS[w].reserve.max(crate::game::GUNS[w].mag));
        Some(Kit { level: v[0] as usize, score: v[1].max(0), lives: v[2].clamp(1, crate::game::MAX_LIVES), have: [true, v[4] != 0, v[5] != 0], mag: [g(6, 0).min(8), g(7, 1).min(5), g(8, 2).min(4)], ammo: [0, g(10, 1), g(11, 2)], gun: if v[12] == 1 && v[4] != 0 { 1 } else if v[12] == 2 && v[5] != 0 { 2 } else { 0 } })
    }
    pub fn save(&self, name: &str, k: Option<&Kit>) {
        let f = Self::save_name(name);
        match k {
            Some(k) => self.write(&f, &format!("{} {} {} {} {} {} {} {} {} {} {} {} {}\n{}\n", k.level, k.score, k.lives, 1, k.have[1] as i32, k.have[2] as i32, k.mag[0], k.mag[1], k.mag[2], k.ammo[0], k.ammo[1], k.ammo[2], k.gun, name)),
            None => if let Some(p) = self.path(&f) { let _ = std::fs::remove_file(p); },
        }
    }
}
