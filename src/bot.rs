//! A robot player. It proves every road can be walked, and drives the self-test.
use crate::game::*;
use crate::levels::*;

pub fn think(g: &Game) -> Pad {
    let h = &g.hero;
    let mut p = Pad::default();
    let foe = g.foes.iter().filter(|e| e.dead < 0.0 && e.st != St::Sleep && e.st != St::Rise && !(e.kind == Foe::Wraith && e.st == St::Fade && (e.x - h.x).abs() > 12.0))
        .min_by(|a, b| (a.x - h.x).abs().total_cmp(&(b.x - h.x).abs()));
    let mut walk = 1;
    if let Some(e) = foe {
        let dx = e.x - h.x;
        let near = dx.abs();
        if near < 46.0 {
            let side = if dx >= 0.0 { 1 } else { -1 };
            walk = 0;
            if h.dir != side { walk = side; }
            let (hw, hh) = size(e.kind);
            let hits = |gy: f32| gy <= e.y + 0.4 && gy >= e.y - hh - 0.4;
            p.weapon = Some(if matches!(e.kind, Foe::Wolf | Foe::Alpha) && h.have[2] && h.mag[2] + h.ammo[2] > 0 { 2 } else if near < 20.0 && h.have[1] && h.mag[1] + h.ammo[1] > 0 && e.kind != Foe::Bat { 1 } else { 0 });
            if p.weapon == Some(h.gun) { p.weapon = None; }
            let danger = matches!(e.kind, Foe::Wolf | Foe::Alpha) && matches!(e.st, St::Leap) && near < 24.0 && e.vx * dx < 0.0;
            if danger && h.ground && e.kind == Foe::Wolf { p.jump = true; }
            if danger && e.kind == Foe::Alpha { walk = side; }
            if hits(h.y - 8.0) { p.fire = true; } else if hits(h.y - 4.0) { p.down = true; p.fire = h.duck; } else if e.y - hh < h.y - 9.0 && near < 30.0 && h.ground { p.jump = e.kind == Foe::Bat; }
            if e.kind == Foe::Zombie && near < 9.0 && h.dir == side && g.ground_at(h.x - side as f32 * 5.0) == h.y { walk = -side; }
            if e.kind == Foe::Wraith && e.st == St::Fade { walk = 1; }
            if near > 34.0 && !hits(h.y - 8.0) { walk = 1; }
            if walk == 0 && g.level.crates.iter().any(|c| (c.0 as f32 - h.x) * side as f32 > 0.0 && (c.0 as f32 - h.x).abs() < near) { walk = 1; }
            let _ = hw;
            // Something below that can neither reach us nor be shot: walk on.
            if e.y > h.y + 3.0 && !hits(h.y - 4.0) && !hits(h.y - 8.0) { walk = 1; p.down = false; }
        }
    }
    if walk > 0 { p.right = true; }
    if walk < 0 { p.left = true; }
    if walk != 0 && h.ground {
        let d = walk as f32;
        if (3..6).any(|i| { let y = g.ground_at(h.x + d * i as f32); y >= PIT as f32 || y < h.y - 2.0 }) { p.jump = true; p.down = false; }
    }
    // In the air over a pit: never turn back.
    if !h.ground && g.ground_at(h.x) >= PIT as f32 { p.left = false; p.right = true; }
    if foe.map_or(true, |e| (e.x - h.x).abs() > 50.0) && h.mag[h.gun] < GUNS[h.gun].mag / 2 { p.reload = true; }
    p
}
