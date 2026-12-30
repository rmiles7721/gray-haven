//! Draws a moment of the game in four grays.
use crate::art::*;
use crate::game::*;
use crate::levels::*;
use crate::screen::*;


/// Scenery: flat dark shapes at night, detailed where light falls.
pub fn prop(cv: &mut Canvas, s: &Sprite, x: i32, foot: i32, flip: bool, flash: u8, lit: impl Fn(i32, i32) -> bool) {
    let (w, h) = (s.w(), s.h());
    for (j, row) in s.rows.iter().enumerate() {
        for (i, c) in row.bytes().enumerate() {
            let px = x + if flip { w - 1 - i as i32 } else { i as i32 };
            let py = foot - h + j as i32;
            if px < 0 || px >= PW { continue; }
            let v = match (c, flash) {
                (b'.', _) => continue,
                (b'e', 2) => 3,
                (_, 2) => match c { b's' => 3, b'w' => 2, _ => 0 },
                (b'e', _) => 3,
                (b'w', _) => 2,
                (b's', 1) => 1,
                (b's', _) | (b'0', _) => 0,
                (b'1', 1) => 1,
                (c, 1) => c - b'0',
                (c, _) if lit(px, py) => c - b'0',
                _ => 1,
            };
            cv.dot(px, py, v);
        }
    }
}

/// A living thing: outlined in black so it reads against the dark scenery.
fn actor(cv: &mut Canvas, s: &Sprite, x: i32, foot: i32, dir: i32, cut: i32, shade: impl Fn(u8, i32, i32) -> Option<u8>) {
    let (w, h) = (s.w(), s.h());
    let x0 = if dir > 0 { x - s.anchor } else { x - (w - 1 - s.anchor) };
    let solid = |i: i32, j: i32| i >= 0 && j >= 0 && i < w && j < h && s.rows[j as usize].as_bytes()[i as usize] != b'.';
    for j in -1..h {
        for i in -1..=w {
            let (px, py) = (x0 + if dir > 0 { i } else { w - 1 - i }, foot - h + j + cut);
            if py >= foot { continue; }
            if solid(i, j) {
                if let Some(v) = shade(s.rows[j as usize].as_bytes()[i as usize], px, py) { cv.dot(px, py, v); }
            } else if (solid(i - 1, j) || solid(i + 1, j) || solid(i, j + 1)) && shade(b'1', px, py).is_some() {
                if cv.at(px, py) == 1 { cv.dot(px, py, 0); }
            }
        }
    }
}

fn noise(x: i32, k: u32) -> u32 {
    let mut v = (x as u32).wrapping_mul(0x9E37_79B1) ^ k.wrapping_mul(0x85EB_CA6B);
    v ^= v >> 15; v = v.wrapping_mul(0x2C1B_3C6D); v ^= v >> 12;
    v
}

/// Height in text rows of the far skyline at column x.
fn skyline(t: Theme, x: i32) -> i32 {
    match t {
        Theme::Graves | Theme::Shore => { let f = x as f32; (3.0 + 1.6 * (f * 0.06).sin() + 1.2 * (f * 0.13 + 1.0).sin()) as i32 }
        Theme::Woods => { let c = x.rem_euclid(7); let top = 6 + (noise(x.div_euclid(7), 3) % 5) as i32; (top - (c - 3).abs() * 2).max(4) }
        Theme::Town => { let b = x.div_euclid(9); if x.rem_euclid(9) == 8 { 3 } else { 4 + (noise(b, 9) % 6) as i32 } }
        _ => 0,
    }
}

pub fn sky(cv: &mut Canvas, theme: Theme, cam: f32, time: f32, flash: u8, bolt: &[(i32, i32)], ground: i32, moon: (i32, i32)) {
    let back = if flash == 2 { 2 } else { 0 };
    let rows = PH / 2;
    for r in 0..rows { for x in 0..PW { cv.cells[(r * PW + x) as usize] = Cell::new(b' ', 2, back); } }
    let base = (ground + 1) / 2;
    if theme.indoors() {
        // A wall: seams, a rail, a low ceiling.
        let off = cam as i32;
        for x in 0..PW {
            let wx = x + off;
            for r in 0..base {
                let c = match theme {
                    Theme::Ward => if r == 0 { Some(BLOCK) } else if r == 1 { Some(UPP) } else if r == base - 4 { Some(196) } else if wx.rem_euclid(20) == 0 { Some(179) } else { None },
                    _ => if r == 0 { Some(BLOCK) } else if r == 1 && noise(wx.div_euclid(3), 5) % 3 != 0 { Some(UPP) } else if (r + (wx.div_euclid(8)) % 2 * 2) % 4 == 3 && noise(wx, 17) % 3 == 0 { Some(196) } else { None },
                };
                if let (Some(ch), Some(cell)) = (c, cv.cell(x, r)) { *cell = Cell::new(ch, 1, 0); }
            }
        }
        return;
    }
    // Moon
    let (mx, my) = moon;
    if flash < 2 {
        for y in -5..=5i32 { for x in -5..=5i32 {
            if x * x + y * y <= 27 {
                let crater = matches!((x, y), (-2, -1) | (-1, -1) | (1, 2) | (2, 2) | (2, -3) | (-3, 2));
                cv.dot(mx + x, my + y, if crater { 1 } else if x + y > 4 { 1 } else { 2 });
            }
        } }
    }
    // Clouds slide past it.
    let drift = (time * 1.5) as i32;
    for r in 0..5 {
        for x in 0..PW {
            let wx = x + drift * (1 + r % 2) + r * 37;
            let v = (wx as f32 * 0.09).sin() + (wx as f32 * 0.043 + r as f32).sin();
            if v > 0.75 {
                let ch = if v > 1.35 { S2 } else { S1 };
                if flash == 2 { *cv.cell(x, r).unwrap() = Cell::new(ch, 3, 2); }
                else {
                    let heavy = v > 1.1;
                    if heavy { for k in 0..2 { cv.dot(x, r * 2 + k, CLEAR); } }
                    if cv.open(x, r) { *cv.cell(x, r).unwrap() = Cell::new(ch, 1, 0); }
                }
            }
        }
    }
    // Far skyline
    let off = (cam * 0.3) as i32;
    for x in 0..PW {
        let h = skyline(theme, x + off);
        for r in (base - h).max(0)..base {
            *cv.cell(x, r).unwrap() = match flash { 2 => Cell::new(S2, 1, 2), 1 => Cell::new(S2, 1, 0), _ => Cell::new(S1, 1, 0) };
        }
    }
    if flash == 2 { for &(x, y) in bolt { cv.dot(x, y, 3); cv.dot(x + 1, y, 3); } }
    else if flash == 1 { for &(x, y) in bolt { if (x + y) % 3 == 0 { cv.dot(x, y, 1); } } }
}

/// Rain falls in screen space; `flash` turns it black against the sky.
pub fn rain(cv: &mut Canvas, n: usize, time: f32, flash: u8, beam: impl Fn(i32, i32) -> bool) {
    let f = (time * 15.0) as i32;
    for i in 0..n as i32 {
        let speed = 2 + (noise(i, 1) % 2) as i32;
        let len = 26;
        let k = f * speed + (noise(i, 2) % 400) as i32;
        let r = k.rem_euclid(len);
        let x = ((noise(i, 3).wrapping_add(noise(k.div_euclid(len), i as u32))) % 96) as i32 - r / 2;
        if r >= PH / 2 || x < 0 || x >= PW || !cv.open(x, r) { continue; }
        let fg = if flash == 2 { 0 } else if beam(x, r * 2) { 2 } else { 1 };
        let bg = cv.cells[(r * PW + x) as usize].bg;
        *cv.cell(x, r).unwrap() = Cell::new(b'/', fg, bg);
    }
}

pub fn hero_sprite(h: &Hero) -> &'static Sprite {
    if h.dead > 0.0 { &PL_DEAD } else if !h.ground { &PL_JUMP } else if h.duck { &PL_DUCK } else if h.moving {
        match (h.walk as i32) % 4 { 0 => &PL_WALK1, 2 => &PL_STAND, _ => &PL_WALK2 }
    } else { &PL_STAND }
}

pub fn world(g: &Game, out: &mut Screen, soft: bool) {
    let mut flash = g.flash();
    if soft && flash == 2 { flash = 1; }
    let shake = if g.storm.shake > 0.0 && !soft { [0, 1, 0, -1][(g.storm.shake * 15.0) as usize % 4] } else { 0 };
    let cam = g.cam as i32 + shake;
    let h = &g.hero;
    let (hx, gy) = (h.x as i32 - cam, g.gun_y() as i32);
    let mut cv = Canvas::new(BLANK);
    let near_ground = g.level.ground.iter().skip(cam.max(0) as usize).take(80).copied().filter(|&y| y != PIT).max().unwrap_or(FLOOR);
    sky(&mut cv, g.level.theme, g.cam, g.time, flash, &g.storm.bolt, near_ground, (64, 7));

    // Where light falls: the torch under the barrel, street lamps, muzzle flash.
    let alive = h.dead <= 0.0;
    let beam = |x: i32, y: i32| {
        let d = (x - hx) * h.dir;
        alive && d > 2 && d < 38 && (y - gy).abs() as f32 <= 1.5 + d as f32 * 0.19
    };
    let lamps: Vec<(i32, i32, i32)> = g.level.lamps.iter().map(|l| (l.0 - cam, l.1, l.2)).filter(|l| l.0 > -20 && l.0 < 100).collect();
    let lit = |x: i32, y: i32| {
        beam(x, y) || lamps.iter().any(|l| (x - l.0).pow(2) + (y - l.1).pow(2) < l.2 * l.2)
            || (h.muzzle > 0.0 && (x - hx - h.dir * 5).pow(2) + (y - gy).pow(2) < 15 * 15)
    };
    // The beam itself, hanging in the wet air.
    if flash == 0 {
        for r in 0..PH / 2 { for x in 0..PW {
            let d = (x - hx) * h.dir;
            if d > 5 && beam(x, r * 2) && beam(x, r * 2 + 1) && r * 2 + 1 < g.level.ground.get((x + cam).max(0) as usize).copied().unwrap_or(0) {
                let c = cv.cells[(r * PW + x) as usize];
                if c.ch == b' ' { if d < 28 || (x + r) % 2 == 0 { *cv.cell(x, r).unwrap() = Cell::new(S1, 1, 0); } }
                else if c.ch == S1 { *cv.cell(x, r).unwrap() = Cell::new(S2, 1, 0); }
            }
        } }
    }
    for &(x, y, s, flip) in &g.level.props {
        let sx = x - cam;
        if sx > -s.w() && sx < PW { prop(&mut cv, s, sx, y, flip, flash, lit); }
    }
    let sx = g.level.safe_x - cam;
    if sx > -12 && sx < 92 { prop(&mut cv, &SAFE, sx - 7, g.level.ground[g.level.safe_x as usize], false, flash, lit); }

    // Ground
    for x in 0..PW {
        let wx = x + cam;
        let top = if wx < 0 || wx >= g.level.width { FLOOR } else { g.level.ground[wx as usize] };
        for y in top.max(0)..PH {
            let d = y - top;
            let v = if flash == 2 { if d == 0 { 3 } else { 0 } }
                else if d == 0 { if lit(x, y - 1) || flash == 1 { 3 } else { 2 } }
                else if d == 1 { 1 }
                else if noise(wx, y as u32) % 13 == 0 { 1 } else { 0 };
            cv.dot(x, y, v);
        }
        if top == PIT { for y in 40..PH { if noise(wx, y as u32 + (g.time * 3.0) as u32) % 23 == 0 && flash < 2 { cv.dot(x, y, 1); } } }
    }
    for &(a, b, t) in &g.level.crates {
        for x in a.max(cam)..b.min(cam + PW) {
            let below = if a > 0 { g.level.ground[a as usize - 1].min(FLOOR + 4) } else { FLOOR };
            let foot = if below < t { t + 5 } else { below };
            for y in t..foot {
                let edge = x == a || x == b - 1 || y == t || y == foot - 1;
                let brace = (x - a) * (foot - t) / (b - a).max(1) == y - t;
                let v = if flash == 2 { if y == t { 3 } else { 0 } } else if lit(x - cam, y) || flash == 1 { if edge { 2 } else if brace { 2 } else { 1 } } else if edge || brace { 1 } else { 0 };
                cv.dot(x - cam, y, v);
            }
        }
    }
    for &(a, b, t) in &g.level.ledges {
        for x in a.max(cam)..b.min(cam + PW) {
            let s = x - cam;
            cv.dot(s, t, if flash == 2 { 0 } else if lit(s, t) || flash == 1 { 3 } else { 2 });
            cv.dot(s, t + 1, if flash == 2 { 0 } else { 1 });
            if x == a + 2 || x == b - 3 { for y in t + 2..g.level.ground[x as usize].min(PH) { cv.dot(s, y, if flash == 2 { 0 } else { 1 }); } }
        }
    }
    for &(x, y, item, gone) in &g.items {
        let s = match item { Item::Medkit => &MEDKIT, Item::Shells => &SHELLS, Item::Silver => &SILVER, Item::Shotgun => &SHOTGUN, Item::Rifle => &RIFLE };
        if gone || x - cam < -14 || x - cam > 94 { continue; }
        let bob = ((g.time * 2.0) as i32 + x) % 2;
        actor(&mut cv, s, x - cam, y - 1 - bob, 1, 0, |c, _, _| Some(if flash == 2 { 0 } else { c - b'0' }));
    }
    for e in &g.foes { foe(&mut cv, e, cam, flash, lit, g.time); }

    // The hero is always lit: you are holding the torch.
    let blink = h.hurt > 0.0 && alive && (h.hurt * 15.0) as i32 % 2 == 0;
    if !blink {
        actor(&mut cv, hero_sprite(h), hx, h.y as i32, h.dir, 0, |c, _, _| Some(if flash == 2 { 0 } else { c - b'0' }));
        if alive {
            for i in 0..[4, 5, 6][h.gun] { cv.dot(hx + h.dir * (3 + i), gy, if flash == 2 { 0 } else { 3 }); }
            if h.gun > 0 { cv.dot(hx + h.dir * 3, gy + 1, if flash == 2 { 0 } else { 2 }); }
            if h.muzzle > 0.0 { let m = hx + h.dir * [8, 9, 10][h.gun]; for (dx, dy) in [(0, 0), (1, 0), (0, -1), (0, 1), (2, 0), (2, -1), (2, 1)] { cv.dot(m + h.dir * dx, gy + dy, if flash == 2 { 0 } else { 3 }); } }
        }
    }
    for b in &g.shots {
        let x = b.x as i32 - cam;
        for i in 0..4 { cv.dot(x - b.dir * i, b.y as i32, if flash == 2 { 0 } else { 3 }); }
        if b.gun == 1 { for i in 0..3 { let s = ((GUNS[1].range - b.left) * 0.12) as i32 + 1; cv.dot(x - b.dir * i, b.y as i32 - s, 3); cv.dot(x - b.dir * i, b.y as i32 + s, 3); } }
    }
    for b in &g.bits { cv.dot(b.x as i32 - cam, b.y as i32, if flash == 2 { 0 } else { b.shade }); }
    rain(&mut cv, g.level.rain, g.time, flash, beam);
    cv.compose(out);
    if sx > 2 && sx < 78 {
        let row = (g.level.ground[g.level.safe_x as usize] - 21) / 2;
        out.bytes(sx - 3, row, b" SAFE ", 0, 2);
    }
    if g.msg_t > 0.0 {
        let s = format!(" {} ", g.msg);
        out.center(3, &s, 3);
    }
    if let Some(b) = g.boss() {
        if b.st != St::Sleep {
            let n = (b.hp.max(0) * 40 + b.max - 1) / b.max;
            out.text(14, 21, " ALPHA ", 3);
            for i in 0..40 { out.put(21 + i, 21, if i < n { BLOCK } else { S1 }, if i < n { 3 } else { 1 }, 0); }
        }
    }
    hud(g, out);
}

fn foe(cv: &mut Canvas, e: &Enemy, cam: i32, flash: u8, lit: impl Fn(i32, i32) -> bool, time: f32) {
    let x = e.x as i32 - cam;
    if !(-20..100).contains(&x) || (e.kind == Foe::Buried && e.st == St::Sleep) { return; }
    let step = |hz: f32| (e.anim * hz) as i32 % 2 == 0;
    let mut foot = e.y as i32;
    let mut cut = 0;
    let s = match e.kind {
        Foe::Zombie | Foe::Buried => {
            if e.st == St::Rise { cut = (e.t * 12.0) as i32; }
            if e.st == St::Wind || e.st == St::Rise { &ZOMBIE3 } else if step(2.5) { &ZOMBIE1 } else { &ZOMBIE2 }
        }
        Foe::Ghoul => if step(5.0) { &GHOUL1 } else { &GHOUL2 },
        Foe::Wolf => match e.st { St::Leap => &WOLF3, St::Wind => { cut = 2; &WOLF1 } St::Walk => if step(6.0) { &WOLF1 } else { &WOLF2 }, _ => &WOLF1 },
        Foe::Bat => if step(7.0) { &BAT1 } else { &BAT2 },
        Foe::Wraith => if step(2.0) { &WRAITH1 } else { &WRAITH2 },
        Foe::Alpha => { if e.st == St::Wind { cut = 3; } if e.st == St::Leap || step(3.5) { &ALPHA2 } else { &ALPHA1 } }
    };
    if e.kind == Foe::Wraith { foot = foot.min(PH); }
    let gone = if e.dead >= 0.0 { (e.dead / 0.6 * 100.0) as u32 } else { 0 };
    let fade = e.kind == Foe::Wraith && matches!(e.st, St::Fade | St::Sleep);
    let bright = e.kind == Foe::Wraith && e.st == St::Rest;
    let frame = (time * 8.0) as u32;
    actor(cv, s, x, foot, e.dir, cut, |c, px, py| {
        if gone > 0 && noise(px + cam, py as u32) % 100 < gone { return None; }
        if fade && c != b'e' && noise(px + cam, py as u32 + frame) % 3 != 0 { return None; }
        if flash == 2 { return Some(if c == b'e' || bright { 3 } else { 0 }); }
        if e.hurt > 0.0 || bright { return Some(3); }
        if c == b'e' { return Some(if fade { 2 } else { 3 }); }
        let v = c - b'0';
        Some(if fade { 1 } else if lit(px, py) || flash == 1 { v } else { v.min(1) })
    });
}

pub fn hud(g: &Game, out: &mut Screen) {
    let h = &g.hero;
    for x in 0..W as i32 { out.put(x, 0, b' ', 2, 0); out.put(x, 23, b' ', 2, 0); }
    out.text(1, 0, &format!("{}", g.n + 1), 3);
    out.text(3, 0, g.level.name, 2);
    let s = format!("SCORE {:06}", g.score);
    out.text(79 - s.len() as i32, 0, &s[..6], 1);
    out.text(79 - s.len() as i32 + 6, 0, &s[6..], 3);
    // How far to the safe room.
    let (a, w) = (31, 24);
    out.text(a - 2, 0, "[", 1);
    let p = ((h.x - 10.0) / (g.level.safe_x as f32 - 10.0) * (w - 1) as f32).clamp(0.0, (w - 1) as f32) as i32;
    for i in 0..w { out.put(a - 1 + i, 0, if i == p { 254 } else { 196 }, if i == p { 3 } else if i < p { 2 } else { 1 }, 0); }
    out.text(a - 1 + w, 0, "]SAFE", 1);
    // Health
    out.text(1, 23, "HEALTH", 1);
    let n = (h.hp + 9) / 10;
    for i in 0..10 { out.put(8 + i, 23, if i < n { BLOCK } else { S1 }, if i >= n { 1 } else if h.hp <= 30 { 3 } else { 2 }, 0); }
    out.text(19, 23, &format!("{:3}", h.hp), 3);
    // Weapon
    let gun = &GUNS[h.gun];
    out.text(25, 23, gun.name, 2);
    let x = 26 + gun.name.len() as i32;
    if h.reload > 0.0 { out.text(x, 23, "RELOADING", if (g.time * 5.0) as i32 % 2 == 0 { 3 } else { 1 }); }
    else { for i in 0..gun.mag { out.put(x + i, 23, if i < h.mag[h.gun] { 254 } else { 250 }, if i < h.mag[h.gun] { 3 } else { 1 }, 0); } }
    if h.gun == 0 { out.put(49, 23, 236, 2, 0); } else { out.text(49, 23, &format!("+{}", h.ammo[h.gun]), 2); }
    for i in 0..3 { if h.have[i] { out.put(55 + i as i32 * 2, 23, b'1' + i as u8, if i == h.gun { 3 } else { 1 }, 0); } }
    out.text(69, 23, "LIVES", 1);
    out.text(75, 23, &format!("{}", g.lives), 3);
}
