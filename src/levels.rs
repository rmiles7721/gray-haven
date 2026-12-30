//! The six stretches of road between safe rooms, written as a walk from left to right.
use crate::art::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Foe { Zombie, Buried, Ghoul, Wolf, Bat, Wraith, Alpha }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item { Medkit, Shells, Silver, Shotgun, Rifle }

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme { Graves, Woods, Town, Ward, Tunnels, Shore }
impl Theme {
    pub fn indoors(self) -> bool { matches!(self, Theme::Ward | Theme::Tunnels) }
}

use Foe::*;
use Item::*;
use Op::*;

/// One step of the walk. Lengths and heights are in pixels (a text column is one pixel wide).
#[derive(Clone, Copy)]
enum Op {
    F(i32),              // flat ground
    P(i32),              // pit
    R(i32),              // ground rises (or falls, when negative)
    C(i32, i32),         // crate: width, height
    L(i32, i32, i32),    // ledge you can jump up through: ahead by, width, height
    E(Foe),              // a monster here
    I(Item),             // something to pick up here
    H(Item, i32, i32),   // something on a ledge: ahead by, height
}

pub const FLOOR: i32 = 37;
pub const PIT: i32 = 99;

pub struct Level {
    pub name: &'static str,
    pub theme: Theme,
    pub width: i32,
    /// Top of the ground at each column (PIT where there is none).
    pub ground: Vec<i32>,
    pub crates: Vec<(i32, i32, i32)>,
    pub ledges: Vec<(i32, i32, i32)>,
    pub props: Vec<(i32, i32, &'static Sprite, bool)>,
    pub lamps: Vec<(i32, i32, i32)>,
    pub foes: Vec<(i32, Foe)>,
    pub items: Vec<(i32, i32, Item)>,
    pub safe_x: i32,
    /// Raindrops on screen.
    pub rain: usize,
    /// Seconds between lightning strikes (shortest, longest).
    pub storm: (f32, f32),
    pub intro: [&'static str; 3],
    pub journal: [&'static str; 4],
}

pub const COUNT: usize = 6;

pub fn level(n: usize) -> Level {
    let (name, theme, rain, storm, ops, intro, journal): (_, _, _, _, &[Op], _, _) = match n {
        0 => ("CEMETERY ROAD", Theme::Graves, 26, (7.0, 13.0), &[
            F(58), E(Zombie), F(44), E(Zombie), F(26), C(9, 5), F(34), E(Zombie), F(10), E(Buried), F(26), P(8), F(30),
            E(Buried), F(14), I(Medkit), F(16), R(3), F(22), E(Zombie), F(34), R(-3), F(24), C(8, 5), C(8, 9), F(16), E(Ghoul), F(40),
            P(9), F(30), E(Buried), F(12), E(Zombie), F(30), E(Ghoul), F(34), L(4, 16, 11), H(Medkit, 11, 11), F(34), E(Buried), F(10), E(Buried), F(44),
            P(9), F(24), E(Zombie), F(10), E(Zombie), F(26), R(4), F(18), E(Ghoul), F(12), E(Buried), F(34), R(-4), F(16), C(9, 6), F(22), E(Bat), F(30), E(Buried), F(6), E(Zombie), F(6), E(Buried), F(40), I(Medkit), F(12), P(10), F(28), E(Ghoul), F(9), E(Ghoul), F(30), E(Wolf), F(56),
        ], ["The bus stopped a mile short of town. The driver ran.",
            "Your radio repeats one line: SAFE ROOMS. FOLLOW THE LAMPS.",
            "Behind the cemetery wall, the ground is moving."],
           ["The sexton's hut. Someone left a stove burning.",
            "A note on the cot: 'They only stay down for a while.",
            "If you are heading for the lighthouse, go through the",
            "pines. Take the shotgun. Do not trust the howling.'"]),
        1 => ("BLACK PINE WOODS", Theme::Woods, 18, (8.0, 14.0), &[
            F(46), I(Shotgun), F(30), E(Zombie), F(12), E(Zombie), F(36), E(Bat), F(26), R(4), F(20), E(Wolf), F(50), R(-4), F(18), P(10), F(26),
            I(Shells), F(16), E(Ghoul), F(14), E(Zombie), F(28), C(11, 6), F(30), E(Wolf), F(44), I(Medkit), F(14), E(Bat), F(10), E(Bat), F(26),
            P(9), F(13), P(9), F(28), E(Buried), F(10), E(Wolf), F(48), L(2, 15, 11), H(Shells, 9, 11), F(30), E(Ghoul), F(12), E(Ghoul), F(26), E(Wolf), F(50),
            R(4), F(20), E(Zombie), F(7), E(Zombie), F(7), E(Zombie), F(30), P(10), F(26), E(Wolf), F(16), E(Bat), F(34), R(-4), F(14), I(Shells), F(14), C(10, 6), F(20), E(Wolf), F(10), E(Ghoul), F(40), I(Medkit), F(14), P(9), F(13), P(9), F(26), E(Buried), F(8), E(Buried), F(8), E(Bat), F(24), E(Wolf), F(14), E(Wolf), F(54),
        ], ["The trail is a black hallway with no ceiling.",
            "Something large is keeping pace with you in the trees.",
            "When a wolf crouches, it is about to jump. Jump first."],
           ["A ranger's lookout, windows boarded from inside.",
            "Claw marks on the door. Old ones. New ones.",
            "The ranger's log: 'Main Street went dark at nine.",
            "The bats came down off the church all at once.'"]),
        2 => ("MAIN STREET", Theme::Town, 30, (6.0, 11.0), &[
            F(40), E(Zombie), F(9), E(Zombie), F(9), E(Zombie), F(36), C(12, 6), F(18), E(Bat), F(14), E(Bat), F(22), I(Shells), F(16), E(Ghoul), F(22), E(Wolf), F(40),
            L(0, 18, 11), H(Medkit, 9, 11), F(30), P(10), F(24), E(Buried), F(8), E(Zombie), F(8), E(Buried), F(36), C(9, 5), C(9, 10), F(20), E(Wolf), F(40),
            I(Medkit), F(20), E(Bat), F(6), E(Zombie), F(12), E(Zombie), F(12), E(Ghoul), F(30), P(9), F(13), P(9), F(24), I(Shells), F(14), E(Wolf), F(12), E(Bat), F(46),
            C(12, 6), F(16), E(Zombie), F(7), E(Zombie), F(7), E(Zombie), F(7), E(Zombie), F(34), L(0, 16, 11), H(Shells, 8, 11), F(26), E(Wolf), F(14), E(Ghoul), F(34), P(10), F(26), E(Bat), F(8), E(Bat), F(8), E(Bat), F(28), I(Medkit), F(12), C(9, 5), C(9, 10), F(22), E(Wolf), F(12), E(Buried), F(8), E(Buried), F(30), P(9), F(26), E(Ghoul), F(8), E(Ghoul), F(14), E(Wolf), F(54),
        ], ["Gray Haven, population 2,140. Tonight, fewer.",
            "The street lamps still burn. Whatever feeds the power",
            "station is not in the mood to stop."],
           ["The back room of the pharmacy. Steel shutter. Quiet.",
            "A child's drawing: a pale lady who walks through walls.",
            "Under it, in red pencil: 'YOU CAN ONLY HURT HER WHEN",
            "SHE IS REALLY THERE. LIGHTNING MAKES HER REAL.'"]),
        3 => ("ST. ALDER'S INFIRMARY", Theme::Ward, 0, (5.0, 9.0), &[
            F(44), I(Rifle), F(24), E(Zombie), F(40), E(Wraith), F(46), C(10, 5), F(20), E(Zombie), F(8), E(Ghoul), F(48), E(Wraith), F(40),
            P(9), F(28), E(Zombie), F(8), E(Zombie), F(8), E(Zombie), F(34), I(Silver), F(10), E(Wraith), F(34), C(9, 6), F(10), C(9, 6), F(18), E(Ghoul), F(10), E(Ghoul), F(30),
            I(Medkit), F(20), E(Wraith), F(14), E(Zombie), F(26), P(10), F(26), E(Wolf), F(20), I(Shells), F(16), E(Wraith), F(46),
            E(Zombie), F(7), E(Zombie), F(7), E(Ghoul), F(30), C(10, 6), F(20), E(Wraith), F(12), E(Wraith), F(40), P(10), F(26), E(Wolf), F(12), E(Zombie), F(34), I(Silver), F(12), P(9), F(13), P(9), F(26), E(Ghoul), F(8), E(Ghoul), F(8), E(Wraith), F(34), I(Medkit), F(14), C(9, 6), F(18), E(Wolf), F(10), E(Wolf), F(36), E(Wraith), F(10), E(Zombie), F(52),
        ], ["The power is out and the beds are all made.",
            "A rifle in the guard's office, loaded with silver.",
            "At the far end of the ward somebody is humming."],
           ["The matron's office. The bolt is thick as your wrist.",
            "Her last entry: 'It began at the lighthouse. The old",
            "keeper went out in the storm and a wolf came back.",
            "The drains under this building run to the shore.'"]),
        4 => ("THE DRAINS", Theme::Tunnels, 0, (6.0, 10.0), &[
            F(40), E(Ghoul), F(10), E(Ghoul), F(26), P(9), F(20), E(Bat), F(10), E(Bat), F(22), R(4), F(16), E(Ghoul), F(26), P(10), F(18), R(-4), F(10), I(Shells), F(14), E(Wolf), F(40),
            C(9, 6), F(14), E(Zombie), F(10), E(Buried), F(26), I(Medkit), F(10), E(Wraith), F(34), P(8), F(13), P(8), F(13), P(8), F(28), E(Ghoul), F(8), E(Ghoul), F(8), E(Ghoul), F(30),
            I(Silver), F(16), E(Wolf), F(12), E(Bat), F(40), L(2, 16, 11), H(Medkit, 10, 11), F(34), E(Wraith), F(18), E(Wolf), F(12), E(Wolf), F(50),
            P(10), F(24), E(Bat), F(6), E(Bat), F(6), E(Bat), F(6), E(Ghoul), F(34), R(5), F(20), E(Wolf), F(14), E(Ghoul), F(30), R(-5), F(14), I(Shells), F(12), E(Buried), F(6), E(Buried), F(6), E(Buried), F(6), E(Buried), F(34), P(9), F(13), P(9), F(26), E(Wraith), F(10), E(Wolf), F(36), I(Medkit), F(12), C(9, 6), F(20), E(Ghoul), F(7), E(Ghoul), F(7), E(Ghoul), F(24), E(Wolf), F(8), E(Wraith), F(12), E(Wolf), F(56),
        ], ["The water is cold and it is going somewhere.",
            "Low things live here. Kneel to shoot low things.",
            "The thunder comes down the pipes a second late."],
           ["A pump room. Warm pipes, dry floor, one good chair.",
            "Chalk on the wall, in a keeper's neat hand:",
            "'If I come back wrong, use the silver. The last safe",
            "room is mine. The light must stay on.'"]),
        _ => ("THE LIGHTHOUSE", Theme::Shore, 34, (4.0, 8.0), &[
            F(40), I(Silver), F(20), E(Zombie), F(9), E(Zombie), F(30), E(Wolf), F(30), P(10), F(24), E(Wraith), F(20), E(Bat), F(20), R(4), F(16), E(Wolf), F(36), I(Medkit), F(10), R(4), F(16), E(Ghoul), F(10), E(Zombie), F(30),
            P(9), F(26), I(Shells), F(14), E(Wolf), F(10), E(Wolf), F(44), C(10, 6), F(20), E(Zombie), F(7), E(Zombie), F(7), E(Zombie), F(20), E(Wraith), F(34), P(10), F(26), E(Wolf), F(10), E(Bat), F(8), E(Bat), F(30), I(Silver), F(12), E(Ghoul), F(8), E(Ghoul), F(12), E(Wolf), F(40), R(-4), F(12), E(Buried), F(8), E(Buried), F(8), E(Buried), F(34), I(Medkit), F(12), I(Silver), F(30), I(Shells), F(30), E(Alpha), F(66),
        ], ["The lamp is still turning. The keeper is not.",
            "Every wolf in Gray Haven answers to the one up there.",
            "One more door. Get to it."],
           ["The lamp room. The door is shut. The light stays on.",
            "Out at sea, one by one, other lights answer it.",
            "By morning the storm has walked away over the water,",
            "and Gray Haven is only gray."]),
    };

    let mut g: Vec<i32> = Vec::new();
    let mut l = Level { name, theme, width: 0, ground: vec![], crates: vec![], ledges: vec![], props: vec![], lamps: vec![], foes: vec![], items: vec![], safe_x: 0, rain, storm, intro, journal };
    let mut h = FLOOR;
    for op in ops {
        let x = g.len() as i32;
        match *op {
            F(n) => g.extend(std::iter::repeat(h).take(n as usize)),
            P(n) => g.extend(std::iter::repeat(PIT).take(n as usize)),
            R(d) => h -= d,
            C(w, t) => {
                g.extend(std::iter::repeat(h - t).take(w as usize));
                l.crates.push((x, x + w, h - t));
            }
            L(dx, w, t) => l.ledges.push((x + dx, x + dx + w, h - t)),
            E(f) => l.foes.push((x, f)),
            I(i) => l.items.push((x, h, i)),
            H(i, dx, t) => l.items.push((x + dx, h - t, i)),
        }
    }
    l.safe_x = g.len() as i32 + 6;
    g.extend(std::iter::repeat(h).take(34));
    l.width = g.len() as i32;
    l.ground = g;
    dress(&mut l, n as u32);
    l
}

/// Puts scenery on every stretch of flat ground wide enough for it.
fn dress(l: &mut Level, seed: u32) {
    let mut r = crate::game::Rng(seed * 7919 + 77);
    let set: &[(&'static Sprite, i32)] = match l.theme {
        Theme::Graves => &[(&GRAVE, 4), (&CROSS, 3), (&GRAVE2, 4), (&TREE, 2), (&FENCE, 2), (&LAMP, 1)],
        Theme::Woods => &[(&PINE, 5), (&TRUNK, 4), (&TREE, 2), (&LAMP, 1)],
        Theme::Town => &[(&HOUSE, 3), (&SHOP, 3), (&LAMP, 3), (&CAR, 1), (&BENCH, 2), (&BARREL, 1)],
        Theme::Ward => &[(&WINDOW, 5), (&WARD_DOOR, 3), (&GURNEY, 3), (&CANDLES, 1)],
        Theme::Tunnels => &[(&ARCH, 4), (&DRIP, 3), (&BARREL, 2), (&CANDLES, 1)],
        Theme::Shore => &[(&FENCE, 3), (&TREE, 2), (&BARREL, 2), (&LAMP, 1), (&CROSS, 1)],
    };
    let total: i32 = set.iter().map(|s| s.1).sum();
    let mut x = 4;
    let mut last = usize::MAX;
    let mut since_lamp = 0;
    while x < l.safe_x - 24 {
        let mut k = r.range(0, total);
        let mut i = 0;
        while k >= set[i].1 { k -= set[i].1; i += 1; }
        if i == last && set.len() > 1 { i = (i + 1) % set.len(); }
        // Never walk too long without a light.
        if since_lamp > 75 { if let Some(j) = set.iter().position(|s| std::ptr::eq(s.0, &LAMP) || std::ptr::eq(s.0, &CANDLES)) { i = j; } }
        let s = set[i].0;
        let w = s.w();
        let y = l.ground[x as usize];
        if y == PIT || (x..x + w).any(|c| l.ground[c as usize] != y) { x += 3; since_lamp += 3; continue; }
        let flip = !std::ptr::eq(s, &LAMP) && r.range(0, 2) == 0;
        if std::ptr::eq(s, &LAMP) { l.lamps.push((x + 1, y - 13, 15)); since_lamp = 0; }
        if std::ptr::eq(s, &CANDLES) { l.lamps.push((x + 3, y - 8, 11)); since_lamp = 0; }
        l.props.push((x, y, s, flip));
        last = i;
        let gap = r.range(3, if l.theme == Theme::Woods { 9 } else { 14 });
        x += w + gap;
        since_lamp += w + gap;
    }
    let y = l.ground[l.safe_x as usize];
    if l.theme == Theme::Shore { l.props.push((l.safe_x + 12, y, &LIGHTHOUSE, false)); }
    l.lamps.push((l.safe_x, y - 14, 17));
}
