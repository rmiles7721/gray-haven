//! The rules: walking, shooting, monsters, the storm. No drawing and no input devices here.
//! Every number below is listed in MECHANICS.md.
use crate::levels::*;

pub const WALK: f32 = 17.0;
pub const JUMP: f32 = 48.0;
pub const GRAVITY: f32 = 90.0;
pub const FALL_MAX: f32 = 60.0;
pub const MAX_HP: i32 = 100;
pub const LIVES: i32 = 3;
pub const MAX_LIVES: i32 = 5;
pub const EXTRA_LIFE: i32 = 10_000;
pub const HURT_TIME: f32 = 1.0;
pub const PIT_DAMAGE: i32 = 25;
pub const WAKE: f32 = 56.0;
pub const TICK: f32 = 1.0 / 30.0;

pub struct Rng(pub u32);
impl Rng {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    pub fn range(&mut self, a: i32, b: i32) -> i32 { a + (self.next() % (b - a).max(1) as u32) as i32 }
    pub fn f(&mut self) -> f32 { (self.next() % 10_000) as f32 / 10_000.0 }
    pub fn span(&mut self, a: f32, b: f32) -> f32 { a + (b - a) * self.f() }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx { Shot, Thunder, Howl, Groan, Door }

/// What the player is asking for this tick.
#[derive(Clone, Copy, Default, Debug)]
pub struct Pad { pub left: bool, pub right: bool, pub down: bool, pub jump: bool, pub fire: bool, pub reload: bool, pub weapon: Option<usize>, pub next: bool }

pub struct Gun { pub name: &'static str, pub damage: i32, pub gap: f32, pub mag: i32, pub reload: f32, pub reserve: i32, pub range: f32 }
pub const GUNS: [Gun; 3] = [
    Gun { name: "PISTOL", damage: 10, gap: 0.28, mag: 8, reload: 1.0, reserve: 0, range: 60.0 },
    Gun { name: "SHOTGUN", damage: 45, gap: 0.8, mag: 5, reload: 1.5, reserve: 25, range: 30.0 },
    Gun { name: "SILVER RIFLE", damage: 40, gap: 0.9, mag: 4, reload: 1.7, reserve: 16, range: 78.0 },
];

pub struct Hero {
    pub x: f32, pub y: f32, pub vy: f32, pub dir: i32, pub ground: bool, pub duck: bool, pub moving: bool,
    pub hp: i32, pub hurt: f32, pub walk: f32, pub push: f32,
    pub gun: usize, pub have: [bool; 3], pub mag: [i32; 3], pub ammo: [i32; 3],
    pub cool: f32, pub reload: f32, pub want_fire: f32, pub want_jump: f32, pub muzzle: f32, pub safe: (f32, f32), pub dead: f32,
}

/// Carried from one safe room to the next.
#[derive(Clone, Debug, PartialEq)]
pub struct Kit { pub level: usize, pub score: i32, pub lives: i32, pub have: [bool; 3], pub mag: [i32; 3], pub ammo: [i32; 3], pub gun: usize }
impl Kit {
    pub fn fresh() -> Kit { Kit { level: 0, score: 0, lives: LIVES, have: [true, false, false], mag: [8, 0, 0], ammo: [0; 3], gun: 0 } }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum St { Sleep, Rise, Walk, Wind, Leap, Rest, Fade }

pub struct Enemy {
    pub kind: Foe, pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub hp: i32, pub max: i32, pub dir: i32,
    pub st: St, pub t: f32, pub anim: f32, pub hurt: f32, pub dead: f32, pub ground: bool, pub hit: bool, pub calls: i32,
}
pub fn size(k: Foe) -> (f32, f32) {
    match k { Foe::Zombie | Foe::Buried => (3.0, 12.0), Foe::Ghoul => (5.0, 5.0), Foe::Wolf => (6.0, 9.0), Foe::Bat => (4.0, 4.0), Foe::Wraith => (4.0, 12.0), Foe::Alpha => (6.0, 17.0) }
}
fn stats(k: Foe) -> (i32, i32) {
    // hit points, score
    match k { Foe::Zombie | Foe::Buried => (30, 100), Foe::Ghoul => (20, 150), Foe::Wolf => (60, 300), Foe::Bat => (10, 75), Foe::Wraith => (40, 250), Foe::Alpha => (600, 5000) }
}
pub fn bite(k: Foe) -> i32 {
    match k { Foe::Zombie | Foe::Buried => 10, Foe::Ghoul => 10, Foe::Wolf => 18, Foe::Bat => 6, Foe::Wraith => 15, Foe::Alpha => 22 }
}
pub fn title(k: Foe) -> &'static str {
    match k { Foe::Zombie | Foe::Buried => "a zombie", Foe::Ghoul => "a ghoul", Foe::Wolf => "a werewolf", Foe::Bat => "a bat", Foe::Wraith => "the pale lady", Foe::Alpha => "the Alpha" }
}

pub struct Bullet { pub x: f32, pub y: f32, pub dir: i32, pub left: f32, pub gun: usize, pub dead: bool, struck: Vec<usize> }
pub struct Bit { pub x: f32, pub y: f32, pub vx: f32, pub vy: f32, pub life: f32, pub shade: u8 }

pub struct Storm { pub next: f32, /// seconds since the last strike
    pub since: f32, pub thunder: Option<f32>, pub shake: f32, pub bolt: Vec<(i32, i32)>, pub range: (f32, f32) }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome { Playing, Safe, Dead }

pub struct Game {
    pub level: Level, pub n: usize, pub hero: Hero, pub foes: Vec<Enemy>, pub items: Vec<(i32, i32, Item, bool)>,
    pub shots: Vec<Bullet>, pub bits: Vec<Bit>, pub storm: Storm, pub cam: f32, pub time: f32, pub score: i32, pub lives: i32,
    pub rng: Rng, pub sfx: Vec<Sfx>, pub msg: String, pub msg_t: f32, pub kills: i32, pub outcome: Outcome, pub fired: i32, pub hits: i32,
    pub killer: &'static str, next_life: i32, pub entry: Kit,
}

impl Game {
    pub fn new(kit: &Kit, seed: u32) -> Game {
        let level = level(kit.level);
        let foes = level.foes.iter().map(|&(x, k)| spawn(k, x as f32, &level)).collect();
        let items = level.items.iter().map(|&(x, y, i)| (x, y, i, false)).collect();
        let y = level.ground[10] as f32;
        let mut rng = Rng(seed | 1);
        let storm = Storm { next: rng.span(1.5, 3.0), since: 99.0, thunder: None, shake: 0.0, bolt: vec![], range: level.storm };
        Game {
            hero: Hero { x: 10.0, y, vy: 0.0, dir: 1, ground: true, duck: false, moving: false, hp: MAX_HP, hurt: 0.0, walk: 0.0, push: 0.0, gun: kit.gun, have: kit.have, mag: kit.mag, ammo: kit.ammo, cool: 0.0, reload: 0.0, want_fire: 0.0, want_jump: 0.0, muzzle: 0.0, safe: (10.0, y), dead: 0.0 },
            level, n: kit.level, foes, items, shots: vec![], bits: vec![], storm, cam: 0.0, time: 0.0, score: kit.score, lives: kit.lives, rng, sfx: vec![], msg: String::new(), msg_t: 0.0, kills: 0, outcome: Outcome::Playing, fired: 0, hits: 0, killer: "", next_life: (kit.score / EXTRA_LIFE + 1) * EXTRA_LIFE, entry: kit.clone(),
        }
    }
    pub fn kit(&self) -> Kit {
        let h = &self.hero;
        Kit { level: self.n, score: self.score, lives: self.lives, have: h.have, mag: h.mag, ammo: h.ammo, gun: h.gun }
    }
    pub fn say(&mut self, s: impl Into<String>) { self.msg = s.into(); self.msg_t = 3.5; }
    pub fn ground_at(&self, x: f32) -> f32 {
        let i = x.floor() as i32;
        if i < 0 || i >= self.level.width { 0.0 } else { self.level.ground[i as usize] as f32 }
    }
    /// Highest ground under a body.
    fn floor(&self, x: f32, hw: f32) -> f32 {
        let (a, b) = ((x - hw).floor() as i32, (x + hw).floor() as i32);
        (a..=b).map(|i| self.ground_at(i as f32)).fold(PIT as f32, f32::min)
    }
    /// Highest thing to stand on at or below `y`.
    fn stand(&self, x: f32, hw: f32, y: f32) -> f32 {
        let mut f = self.floor(x, hw);
        for &(a, b, t) in &self.level.ledges {
            if x + hw >= a as f32 && x - hw < b as f32 && y <= t as f32 + 0.6 { f = f.min(t as f32); }
        }
        f
    }
    pub fn boss(&self) -> Option<&Enemy> { self.foes.iter().find(|e| e.kind == Foe::Alpha && e.dead < 0.0) }
    /// 2: the sky is white. 1: fading. 0: dark.
    pub fn flash(&self) -> u8 {
        let t = self.storm.since;
        if t < 0.10 || (0.24..0.36).contains(&t) { 2 } else if t < 0.62 { 1 } else { 0 }
    }
    pub fn gun_y(&self) -> f32 { self.hero.y - if self.hero.duck { 4.0 } else { 8.0 } }

    pub fn tick(&mut self, pad: &Pad) {
        let dt = TICK;
        self.time += dt;
        self.msg_t -= dt;
        self.storm_tick(dt);
        if self.hero.dead > 0.0 {
            self.hero.dead += dt;
            if self.hero.dead > 2.2 { self.outcome = Outcome::Dead; }
        } else {
            self.hero_tick(pad, dt);
        }
        self.shots_tick(dt);
        for i in 0..self.foes.len() { self.foe_tick(i, dt); }
        self.foes.retain(|e| e.dead < 0.7 && e.y < 70.0);
        self.bits.retain_mut(|b| { b.life -= dt; b.vy += 60.0 * dt; b.x += b.vx * dt; b.y += b.vy * dt; b.life > 0.0 });
        if self.score >= self.next_life {
            self.next_life += EXTRA_LIFE;
            if self.lives < MAX_LIVES { self.lives += 1; self.say("Another chance. +1 LIFE"); }
        }
        // The view keeps the hero in the left half when facing right, the right half when facing left.
        let want = self.hero.x - if self.hero.dir > 0 { 28.0 } else { 50.0 };
        let max = (self.level.width - 80) as f32;
        let d = (want - self.cam).clamp(-40.0 * dt, 40.0 * dt);
        if (want - self.cam).abs() > 0.5 { self.cam = (self.cam + d).clamp(0.0, max); }
    }

    /// Only the storm, for screens without a game on them.
    pub fn weather(&mut self, dt: f32) { self.storm_tick(dt); }
    fn storm_tick(&mut self, dt: f32) {
        let s = &mut self.storm;
        s.since += dt;
        s.next -= dt;
        s.shake -= dt;
        if s.next <= 0.0 { self.strike(); }
        if let Some(t) = &mut self.storm.thunder {
            *t -= dt;
            if *t <= 0.0 {
                self.storm.thunder = None;
                self.storm.shake = 0.5;
                self.sfx.push(Sfx::Thunder);
            }
        }
    }
    pub fn strike(&mut self) {
        let r = self.storm.range;
        self.storm.next = self.rng.span(r.0, r.1);
        self.storm.since = 0.0;
        self.storm.thunder = Some(self.rng.span(0.3, 1.2));
        let mut x = self.rng.range(12, 68);
        let mut b = vec![];
        for y in 0..32 {
            b.push((x, y));
            let d = self.rng.range(-2, 3);
            let s = d.signum();
            for _ in 0..d.abs() { x += s; b.push((x, y)); }
            if y > 6 && self.rng.range(0, 9) == 0 {
                let (mut bx, bd) = (x, if self.rng.range(0, 2) == 0 { -1 } else { 1 });
                for j in 1..self.rng.range(4, 9) { bx += bd * self.rng.range(0, 3); b.push((bx, y + j)); }
            }
        }
        self.storm.bolt = b;
        // Lightning pins the pale lady to the world.
        for e in &mut self.foes {
            if e.kind == Foe::Wraith && e.st != St::Sleep && e.dead < 0.0 { e.st = St::Rest; e.t = 2.2; }
        }
    }

    fn hero_tick(&mut self, pad: &Pad, dt: f32) {
        let hw = 2.0;
        if let Some(w) = pad.weapon { self.switch(w); }
        if pad.next { for i in 1..3 { let w = (self.hero.gun + i) % 3; if self.hero.have[w] { self.switch(w); break; } } }
        let h = &mut self.hero;
        h.hurt -= dt; h.cool -= dt; h.muzzle -= dt; h.want_fire -= dt; h.want_jump -= dt;
        if pad.fire { h.want_fire = 0.16; }
        if pad.jump { h.want_jump = 0.14; }
        h.duck = pad.down && h.ground;
        let dir = pad.right as i32 - pad.left as i32;
        if dir != 0 { h.dir = dir; }
        h.moving = dir != 0 && !h.duck;
        // Walking, with a short shove when bitten.
        let mut dx = if h.moving { dir as f32 * WALK * dt } else { 0.0 };
        if h.push.abs() > 0.1 { let p = h.push.clamp(-60.0 * dt, 60.0 * dt); dx += p; h.push -= p; }
        let (x, y) = (h.x, h.y);
        let nx = (x + dx).clamp(4.0, self.level.width as f32 - 5.0);
        let step = self.floor(nx, hw);
        if step >= y - 2.0 {
            self.hero.x = nx;
            if self.hero.ground && step < y && step >= y - 2.0 { self.hero.y = step; }
        }
        if self.hero.moving { self.hero.walk += dt * 7.0; }
        // Jumping and falling.
        if self.hero.want_jump > 0.0 && self.hero.ground {
            self.hero.want_jump = 0.0;
            self.hero.vy = -JUMP;
            self.hero.ground = false;
            self.hero.duck = false;
        }
        let y = self.hero.y;
        let below = self.stand(self.hero.x, hw, y);
        if self.hero.ground && below > y + 0.5 { self.hero.ground = false; self.hero.vy = 0.0; }
        if !self.hero.ground {
            let h = &mut self.hero;
            h.vy = (h.vy + GRAVITY * dt).min(FALL_MAX);
            let ny = h.y + h.vy * dt;
            if h.vy >= 0.0 && ny >= below { h.y = below; h.vy = 0.0; h.ground = true; } else { h.y = ny; }
        }
        // Remember firm ground, to climb back out of a pit.
        if self.hero.ground && self.floor(self.hero.x, 5.0) < PIT as f32 && (0..10).all(|i| self.ground_at(self.hero.x - 5.0 + i as f32) == self.hero.y) {
            self.hero.safe = (self.hero.x, self.hero.y);
        }
        if self.hero.y > 56.0 {
            let (sx, sy) = self.hero.safe;
            self.hero.x = sx; self.hero.y = sy; self.hero.vy = 0.0; self.hero.ground = true; self.hero.hurt = 0.0;
            self.harm(PIT_DAMAGE, 0.0, "the dark below");
            if self.hero.dead <= 0.0 { self.say("You drag yourself back over the edge."); }
        }
        self.shoot(pad, dt);
        // Things on the ground.
        for i in 0..self.items.len() {
            let (x, y, item, gone) = self.items[i];
            if gone || (self.hero.x - x as f32).abs() > 5.0 || (self.hero.y - y as f32).abs() > 7.0 { continue; }
            let h = &mut self.hero;
            let text = match item {
                Item::Medkit => { if h.hp >= MAX_HP { continue; } h.hp = (h.hp + 40).min(MAX_HP); "Bandages. +40 HEALTH" }
                Item::Shells => { if h.ammo[1] >= GUNS[1].reserve { continue; } h.ammo[1] = (h.ammo[1] + 8).min(GUNS[1].reserve); "Shotgun shells. +8" }
                Item::Silver => { if h.ammo[2] >= GUNS[2].reserve { continue; } h.ammo[2] = (h.ammo[2] + 6).min(GUNS[2].reserve); "Silver rounds. +6" }
                Item::Shotgun => { h.have[1] = true; h.mag[1] = 5; h.ammo[1] = (h.ammo[1] + 10).min(GUNS[1].reserve); h.gun = 1; h.reload = 0.0; "SHOTGUN. Best up close. [2]" }
                Item::Rifle => { h.have[2] = true; h.mag[2] = 4; h.ammo[2] = (h.ammo[2] + 8).min(GUNS[2].reserve); h.gun = 2; h.reload = 0.0; "SILVER RIFLE. Wolves hate it. [3]" }
            };
            self.items[i].3 = true;
            self.score += 50;
            self.say(text);
        }
        // The safe room.
        if (self.hero.x - self.level.safe_x as f32).abs() < 3.0 && self.hero.ground {
            if self.boss().is_some() {
                if self.msg_t <= 0.0 { self.say("Barred. Not while the Alpha lives."); }
            } else {
                self.outcome = Outcome::Safe;
                self.sfx.push(Sfx::Door);
            }
        }
    }
    fn switch(&mut self, w: usize) {
        let h = &mut self.hero;
        if w < 3 && h.have[w] && h.gun != w { h.gun = w; h.reload = 0.0; h.cool = h.cool.max(0.15); }
    }
    fn shoot(&mut self, pad: &Pad, dt: f32) {
        let gy = self.gun_y();
        let h = &mut self.hero;
        let g = &GUNS[h.gun];
        let endless = h.gun == 0;
        if h.reload > 0.0 {
            h.reload -= dt;
            if h.reload <= 0.0 {
                let n = (g.mag - h.mag[h.gun]).min(if endless { 99 } else { h.ammo[h.gun] });
                h.mag[h.gun] += n;
                if !endless { h.ammo[h.gun] -= n; }
            }
            return;
        }
        let can_reload = h.mag[h.gun] < g.mag && (endless || h.ammo[h.gun] > 0);
        if can_reload && (pad.reload || h.mag[h.gun] == 0) { h.reload = g.reload; return; }
        if h.mag[h.gun] == 0 {
            // Nothing left for this one: back to the pistol.
            if h.want_fire > 0.0 { let n = g.name; self.switch(0); self.say(format!("{n} is empty.")); }
            return;
        }
        if h.want_fire <= 0.0 || h.cool > 0.0 { return; }
        h.want_fire = 0.0;
        h.cool = g.gap;
        h.muzzle = 0.09;
        h.mag[h.gun] -= 1;
        let b = Bullet { x: h.x + h.dir as f32 * 3.0, y: gy, dir: h.dir, left: g.range, gun: h.gun, dead: false, struck: vec![] };
        self.shots.push(b);
        self.fired += 1;
        self.sfx.push(Sfx::Shot);
    }

    fn shots_tick(&mut self, dt: f32) {
        let mut shots = std::mem::take(&mut self.shots);
        for b in &mut shots {
            let mut go = (150.0 * dt) as i32;
            while go > 0 && !b.dead {
                go -= 1;
                b.x += b.dir as f32;
                b.left -= 1.0;
                if b.left <= 0.0 || self.ground_at(b.x) <= b.y { b.dead = true; if b.left > 0.0 { self.spray(b.x, b.y, 2, 1); } break; }
                for i in 0..self.foes.len() {
                    let e = &self.foes[i];
                    let (hw, hh) = size(e.kind);
                    let ghost = e.kind == Foe::Wraith && e.st == St::Fade;
                    if e.dead >= 0.0 || e.st == St::Rise || e.st == St::Sleep && e.kind == Foe::Buried || ghost || b.struck.contains(&i) { continue; }
                    // Bats are small: a near miss still counts.
                    let pad = if e.kind == Foe::Bat { 1.5 } else { 0.5 };
                    if (b.x - e.x).abs() > hw || b.y > e.y + pad || b.y < e.y - hh - pad { continue; }
                    let travelled = GUNS[b.gun].range - b.left;
                    let mut dmg = GUNS[b.gun].damage;
                    if b.gun == 1 && travelled > 12.0 { dmg = (dmg as f32 * (1.0 - (travelled - 12.0) / 26.0)).max(12.0) as i32; }
                    if b.gun == 2 && matches!(e.kind, Foe::Wolf | Foe::Alpha) { dmg *= 2; }
                    b.struck.push(i);
                    self.hits += 1;
                    self.wound(i, dmg, b.dir, b.x, b.y);
                    // Shot passes through one body, silver through any number.
                    if b.gun == 0 || (b.gun == 1 && b.struck.len() >= 2) { b.dead = true; break; }
                }
            }
        }
        shots.retain(|b| !b.dead);
        self.shots = shots;
    }
    fn spray(&mut self, x: f32, y: f32, n: i32, shade: u8) {
        for _ in 0..n {
            let (vx, vy, life) = (self.rng.span(-16.0, 16.0), self.rng.span(-22.0, 2.0), self.rng.span(0.2, 0.55));
            self.bits.push(Bit { x, y, vx, vy, life, shade });
        }
    }
    fn wound(&mut self, i: usize, dmg: i32, dir: i32, x: f32, y: f32) {
        self.spray(x, y, 4, 2);
        let e = &mut self.foes[i];
        e.hp -= dmg;
        e.hurt = 0.12;
        if e.st == St::Sleep { e.st = St::Walk; e.t = 0.0; }
        if e.kind != Foe::Alpha && e.ground { e.vx = dir as f32 * 9.0; }
        if e.hp <= 0 {
            e.dead = 0.0;
            let k = e.kind;
            self.kills += 1;
            self.score += stats(k).1;
            self.spray(x, y, 8, 1);
            if k == Foe::Alpha {
                self.say("The Alpha falls. The last door is open.");
                self.sfx.push(Sfx::Howl);
                self.strike();
                for o in &mut self.foes { if o.dead < 0.0 && o.kind != Foe::Alpha { o.dead = 0.0; } }
            }
        }
    }
    /// Teeth reach the hero.
    pub fn harm(&mut self, dmg: i32, from: f32, by: &'static str) {
        let h = &mut self.hero;
        if h.hurt > 0.0 || h.dead > 0.0 { return; }
        h.hp -= dmg;
        h.hurt = HURT_TIME;
        if from != 0.0 { h.push = if h.x < from { -5.0 } else { 5.0 }; }
        let (x, y) = (h.x, h.y - 7.0);
        if h.hp <= 0 {
            h.hp = 0;
            h.dead = 0.01;
            self.killer = by;
            self.sfx.push(Sfx::Groan);
        }
        self.spray(x, y, 6, 3);
    }

    fn foe_tick(&mut self, i: usize, dt: f32) {
        let (hx, hy, alive) = (self.hero.x, self.hero.y, self.hero.dead <= 0.0);
        let duck = self.hero.duck;
        let e = &self.foes[i];
        if e.dead >= 0.0 { self.foes[i].dead += dt; return; }
        let (k, st) = (e.kind, e.st);
        let (hw, hh) = size(k);
        let dx = hx - e.x;
        let near = dx.abs();
        let toward = if dx >= 0.0 { 1 } else { -1 };
        let roll = self.rng.f();
        {
            let e = &mut self.foes[i];
            e.t -= dt; e.hurt -= dt;
            e.anim += dt;
        }
        // Touching: bodies overlap (a kneeling hero is shorter).
        let tall = if duck { 8.0 } else { 12.0 };
        let touch = |e: &Enemy, extra: f32| near < hw + 2.0 + extra && e.y > hy - tall && e.y - hh < hy;
        match st {
            St::Sleep => {
                let wake = if k == Foe::Buried { 24.0 } else if k == Foe::Alpha { 50.0 } else { WAKE };
                if near < wake && alive {
                    let e = &mut self.foes[i];
                    e.dir = toward;
                    match k {
                        Foe::Buried => { e.st = St::Rise; e.t = 1.0; self.sfx.push(Sfx::Groan); }
                        Foe::Alpha => { e.st = St::Rest; e.t = 1.6; self.sfx.push(Sfx::Howl); self.say("THE ALPHA. It was waiting for you."); self.strike(); }
                        Foe::Wolf => { e.st = St::Walk; e.t = 0.5; if roll < 0.6 { self.sfx.push(Sfx::Howl); } }
                        Foe::Wraith => { e.st = St::Fade; e.t = 1.4; }
                        _ => { e.st = St::Walk; e.t = 1.0; if roll < 0.35 && k == Foe::Zombie { self.sfx.push(Sfx::Groan); } }
                    }
                }
                return;
            }
            St::Rise => { if self.foes[i].t <= 0.0 { let e = &mut self.foes[i]; e.st = St::Walk; e.kind = Foe::Zombie; } return; }
            _ => {}
        }
        match k {
            Foe::Zombie | Foe::Buried => {
                let e = &mut self.foes[i];
                match st {
                    St::Wind => if e.t <= 0.0 {
                        e.st = St::Rest; e.t = 0.8;
                        let (ex, hit) = (e.x, touch(e, 3.0));
                        if hit { self.harm(bite(k), ex, title(k)); }
                    },
                    St::Rest => { if e.t <= 0.0 { e.st = St::Walk; } }
                    _ => {
                        e.dir = toward;
                        if near < 6.5 && (e.y - hy).abs() < 10.0 && alive { e.st = St::Wind; e.t = 0.45; }
                        // A lurch, a pause, a lurch.
                        let pace = if (e.anim * 1.6).fract() < 0.7 { 6.5 } else { 1.5 };
                        self.walk(i, toward as f32 * pace, dt);
                    }
                }
            }
            Foe::Ghoul => {
                let e = &mut self.foes[i];
                match st {
                    St::Leap => { if e.ground { e.st = St::Rest; e.t = 0.6; } }
                    St::Rest => { if e.t <= 0.0 { e.st = St::Walk; } }
                    _ => {
                        e.dir = toward;
                        if near < 11.0 && near > 4.0 && e.ground && alive { e.st = St::Leap; e.vy = -20.0; e.vx = toward as f32 * 24.0; e.ground = false; e.hit = false; }
                        else { self.walk(i, toward as f32 * 12.0, dt); }
                    }
                }
                let e = &self.foes[i];
                if touch(e, 0.0) && alive && !e.hit { let x = e.x; self.foes[i].hit = true; self.harm(bite(k), x, title(k)); }
                if self.foes[i].st != St::Leap && self.foes[i].st != St::Rest { self.foes[i].hit = false; }
            }
            Foe::Wolf => {
                let e = &mut self.foes[i];
                match st {
                    St::Wind => if e.t <= 0.0 { e.st = St::Leap; e.vy = -29.0; e.vx = e.dir as f32 * 38.0; e.ground = false; e.hit = false; },
                    St::Leap => { if e.ground { e.st = St::Rest; e.t = 0.85; } }
                    St::Rest => { if e.t <= 0.0 { e.st = St::Walk; e.t = 0.4; } }
                    _ => {
                        e.dir = toward;
                        if near < 25.0 && e.ground && e.t <= 0.0 && alive { e.st = St::Wind; e.t = 0.5; }
                        else if near > 13.0 { self.walk(i, toward as f32 * 17.0, dt); }
                        else { self.walk(i, -toward as f32 * 14.0, dt); }
                    }
                }
                let e = &self.foes[i];
                if e.st == St::Leap && !e.hit && touch(e, 0.0) && alive { let x = e.x; self.foes[i].hit = true; self.harm(bite(k), x, title(k)); }
            }
            Foe::Bat => {
                let low = hy - 7.0;
                let high = self.floor(hx, 2.0).min(FLOOR as f32) - 19.0;
                let e = &mut self.foes[i];
                e.dir = toward;
                let (tx, ty, v) = match st {
                    St::Leap => { if e.t <= 0.0 { e.st = St::Walk; e.t = 1.6; } (hx, low, 22.0) }
                    _ => { if e.t <= 0.0 && near < 34.0 { e.st = St::Leap; e.t = 1.5; } (hx + (e.anim * 1.3).sin() * 18.0, high + (e.anim * 5.0).sin() * 2.0, 17.0) }
                };
                e.x += (tx - e.x).clamp(-v * dt, v * dt);
                e.y += (ty - e.y).clamp(-13.0 * dt, 13.0 * dt);
                if touch(e, -1.0) && alive && st == St::Leap { let x = e.x; e.st = St::Walk; e.t = 2.0; self.harm(bite(k), x, title(k)); }
            }
            Foe::Wraith => {
                let gy = self.floor(self.foes[i].x, 1.0).min(FLOOR as f32);
                let e = &mut self.foes[i];
                e.dir = toward;
                let v = match st {
                    St::Rest => { if e.t <= 0.0 { e.st = St::Walk; e.t = 1.2; } 0.0 }          // pinned by lightning
                    St::Fade => { if e.t <= 0.0 { e.st = St::Walk; e.t = 2.4; } 10.0 }         // not really there
                    _ => { if e.t <= 0.0 { e.st = St::Fade; e.t = 1.5; } 8.0 }
                };
                if near > 2.0 { e.x += toward as f32 * v * dt; }
                e.y = gy - 1.0 + (e.anim * 2.4).sin() * 1.2;
                e.ground = false;
                if e.st == St::Walk && touch(e, 0.0) && alive { let x = e.x; e.st = St::Fade; e.t = 2.0; self.harm(bite(k), x, title(k)); }
            }
            Foe::Alpha => {
                let third = self.foes[i].hp * 3 / self.foes[i].max;
                if third < 2 - self.foes[i].calls && self.foes[i].ground {
                    // At two thirds and one third it calls the pack.
                    let e = &mut self.foes[i];
                    e.calls += 1; e.st = St::Rest; e.t = 1.5;
                    self.sfx.push(Sfx::Howl);
                    self.say("It howls. Something answers.");
                    self.strike();
                    let side = if hx > 120.0 && self.hero.dir > 0 { -40.0 } else { 40.0 };
                    let x = (hx + side).clamp(10.0, self.level.width as f32 - 12.0);
                    let mut w = spawn(if self.foes[i].calls == 1 { Foe::Ghoul } else { Foe::Wolf }, x, &self.level);
                    w.st = St::Walk; w.t = 1.0;
                    self.foes.push(w);
                    return;
                }
                let rage = 1.0 + (2 - third.min(2)) as f32 * 0.15;
                let e = &mut self.foes[i];
                match st {
                    St::Wind => if e.t <= 0.0 { e.st = St::Leap; e.vy = -36.0; e.vx = (dx * 1.25).clamp(-40.0, 40.0); e.ground = false; e.hit = false; },
                    St::Leap => { if e.ground { e.st = St::Rest; e.t = 1.1 / rage; self.storm.shake = 0.3; } }
                    St::Rest => { if e.t <= 0.0 { e.st = St::Walk; e.t = 1.6 / rage; e.hit = false; } }
                    _ => {
                        e.dir = toward;
                        if e.t <= 0.0 && e.ground && alive { e.st = St::Wind; e.t = 0.6 / rage; }
                        else { self.walk(i, toward as f32 * 13.0 * rage, dt); }
                    }
                }
                let e = &self.foes[i];
                if matches!(e.st, St::Leap | St::Walk) && !e.hit && touch(e, -1.0) && alive { let x = e.x; self.foes[i].hit = true; self.harm(bite(k), x, title(k)); if self.foes[i].st == St::Walk { self.foes[i].st = St::Rest; self.foes[i].t = 0.9; } }
            }
        }
        if matches!(k, Foe::Bat | Foe::Wraith) { return; }
        // Weight: falling, landing, sliding after a hit.
        let (x, y) = (self.foes[i].x, self.foes[i].y);
        let vx = self.foes[i].vx;
        let below = self.floor(x, 1.5);
        if !self.foes[i].ground {
            let nx = x + vx * dt;
            let wall = self.floor(nx, 1.5);
            let e = &mut self.foes[i];
            if wall >= e.y - 2.0 && wall < PIT as f32 { e.x = nx; } else if wall < PIT as f32 { e.vx = 0.0; } else { e.x = nx; }
            e.vy += GRAVITY * dt;
            let ny = e.y + e.vy * dt;
            if e.vy >= 0.0 && ny >= below { e.y = below; e.vy = 0.0; e.vx = 0.0; e.ground = true; } else { e.y = ny; }
        } else {
            if vx.abs() > 0.5 { let keep = self.foes[i].vx * 0.8; self.walk(i, vx, dt); self.foes[i].vx = keep; }
            if below > y + 0.5 { self.foes[i].ground = false; self.foes[i].vx = 0.0; }
        }
    }
    /// Walks on the ground: steps up small rises, stops at crates and pit edges. Wolves clear both.
    fn walk(&mut self, i: usize, v: f32, dt: f32) {
        let (x, y, k) = (self.foes[i].x, self.foes[i].y, self.foes[i].kind);
        if !self.foes[i].ground { return; }
        let nx = x + v * dt;
        let f = self.floor(nx + v.signum() * 1.5, 1.0);
        let edge = self.ground_at(nx + v.signum() * 2.5);
        if f < y - 4.5 || edge >= PIT as f32 {
            if matches!(k, Foe::Wolf | Foe::Alpha | Foe::Ghoul) && (self.hero.x - x) * v > 0.0 {
                let e = &mut self.foes[i];
                e.st = St::Leap; e.vy = -46.0; e.vx = v.signum() * 26.0; e.ground = false; e.hit = false;
            }
            return;
        }
        self.foes[i].x = nx;
        if f < y { self.foes[i].y = f; }
    }
}

fn spawn(k: Foe, x: f32, l: &Level) -> Enemy {
    let y = match l.ground[(x as usize).min(l.width as usize - 1)] { PIT => FLOOR, y => y } as f32;
    let hp = stats(k).0;
    Enemy { kind: k, x, y: if k == Foe::Bat { y - 22.0 } else { y }, vx: 0.0, vy: 0.0, hp, max: hp, dir: -1, st: St::Sleep, t: 0.0, anim: (x * 0.37).fract() * 3.0, hurt: 0.0, dead: -1.0, ground: true, hit: false, calls: 0 }
}
