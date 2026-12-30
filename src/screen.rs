//! The 80x24 text screen everything is drawn on, and the pixel canvas behind it.
//! Shades: 0 black, 1 dark gray, 2 light gray, 3 white. Nothing else exists.

pub const W: usize = 80;
pub const H: usize = 24;
/// Playfield: rows 1..=22, two square pixels per row.
pub const PW: i32 = 80;
pub const PH: i32 = 44;
pub const CLEAR: u8 = 255;

pub const BLOCK: u8 = 219;
pub const LOW: u8 = 220;
pub const UPP: u8 = 223;
pub const S1: u8 = 176;
pub const S2: u8 = 177;
pub const S3: u8 = 178;

/// CP437 characters 128..=255.
pub const CP437: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

pub fn uni(ch: u8) -> char {
    if ch < 128 { ch as char } else { CP437.chars().nth(ch as usize - 128).unwrap_or(' ') }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cell {
    pub ch: u8,
    pub fg: u8,
    pub bg: u8,
}
pub const BLANK: Cell = Cell { ch: b' ', fg: 2, bg: 0 };

impl Cell {
    /// ANSI backgrounds are only black or light gray; equal-looking cells get one form.
    pub fn new(ch: u8, fg: u8, bg: u8) -> Cell {
        let bg = if bg >= 2 { 2 } else { 0 };
        match ch {
            b' ' => Cell { ch, fg: 2, bg },
            BLOCK if fg == 0 || fg == 2 => Cell { ch: b' ', fg: 2, bg: fg },
            BLOCK => Cell { ch, fg, bg: 0 },
            _ => Cell { ch, fg, bg },
        }
    }
    fn half(&self, top: bool) -> u8 {
        match self.ch {
            BLOCK | S3 => self.fg,
            UPP => if top { self.fg } else { self.bg },
            LOW => if top { self.bg } else { self.fg },
            _ => self.bg,
        }
    }
}

#[derive(Clone)]
pub struct Screen {
    pub c: Vec<Cell>,
}

impl Screen {
    pub fn new() -> Self {
        Screen { c: vec![BLANK; W * H] }
    }
    pub fn clear(&mut self) {
        self.c.fill(BLANK);
    }
    pub fn get(&self, x: usize, y: usize) -> Cell {
        self.c[y * W + x]
    }
    pub fn put(&mut self, x: i32, y: i32, ch: u8, fg: u8, bg: u8) {
        // The bottom-right cell stays empty: writing it scrolls 24-line terminals.
        if x < 0 || y < 0 || x >= W as i32 || y >= H as i32 || (x == W as i32 - 1 && y == H as i32 - 1) {
            return;
        }
        self.c[y as usize * W + x as usize] = Cell::new(ch, fg, bg);
    }
    pub fn bytes(&mut self, x: i32, y: i32, s: &[u8], fg: u8, bg: u8) {
        for (i, &b) in s.iter().enumerate() {
            self.put(x + i as i32, y, b, fg, bg);
        }
    }
    pub fn text(&mut self, x: i32, y: i32, s: &str, fg: u8) {
        self.bytes(x, y, s.as_bytes(), fg, 0);
    }
    pub fn center(&mut self, y: i32, s: &str, fg: u8) {
        self.text((W as i32 - s.len() as i32) / 2, y, s, fg);
    }
    pub fn row_text(&self, y: usize) -> String {
        (0..W).map(|x| uni(self.get(x, y).ch)).collect()
    }
    /// A framed, cleared box.
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, fg: u8) {
        for j in 0..h {
            for i in 0..w {
                let (l, r, t, b) = (i == 0, i == w - 1, j == 0, j == h - 1);
                let ch = match (l, r, t, b) {
                    (true, _, true, _) => 218,
                    (_, true, true, _) => 191,
                    (true, _, _, true) => 192,
                    (_, true, _, true) => 217,
                    (true, ..) | (_, true, ..) => 179,
                    (_, _, true, _) | (_, _, _, true) => 196,
                    _ => b' ',
                };
                self.put(x + i, y + j, ch, fg, 0);
            }
        }
    }
}

/// Pixels (two per text row) over a layer of background characters.
pub struct Canvas {
    pub cells: Vec<Cell>,
    pub px: Vec<u8>,
}

impl Canvas {
    pub fn new(fill: Cell) -> Self {
        Canvas { cells: vec![fill; (PW * PH / 2) as usize], px: vec![CLEAR; (PW * PH) as usize] }
    }
    pub fn dot(&mut self, x: i32, y: i32, s: u8) {
        if x >= 0 && y >= 0 && x < PW && y < PH {
            self.px[(y * PW + x) as usize] = s;
        }
    }
    pub fn at(&self, x: i32, y: i32) -> u8 {
        if x >= 0 && y >= 0 && x < PW && y < PH { self.px[(y * PW + x) as usize] } else { 0 }
    }
    pub fn cell(&mut self, x: i32, row: i32) -> Option<&mut Cell> {
        if x >= 0 && row >= 0 && x < PW && row < PH / 2 { self.cells.get_mut((row * PW + x) as usize) } else { None }
    }
    /// True when no pixel covers this text cell.
    pub fn open(&self, x: i32, row: i32) -> bool {
        self.at(x, row * 2) == CLEAR && self.at(x, row * 2 + 1) == CLEAR
    }
    pub fn compose(&self, out: &mut Screen) {
        for r in 0..PH / 2 {
            for x in 0..PW {
                let c = self.cells[(r * PW + x) as usize];
                let (mut a, mut b) = (self.at(x, r * 2), self.at(x, r * 2 + 1));
                if a == CLEAR && b == CLEAR {
                    out.put(x, r + 1, c.ch, c.fg, c.bg);
                    continue;
                }
                if a == CLEAR { a = c.half(true) }
                if b == CLEAR { b = c.half(false) }
                let even = |v: u8| v == 0 || v == 2;
                if a != b && !even(a) && !even(b) {
                    // Dark gray next to white can't share a cell: the dark one drops to black.
                    if a == 1 { a = 0 } else { b = 0 }
                }
                if a == b {
                    out.put(x, r + 1, BLOCK, a, 0);
                } else if even(b) {
                    out.put(x, r + 1, UPP, a, b);
                } else {
                    out.put(x, r + 1, LOW, b, a);
                }
            }
        }
    }
}

pub const GRAYS: [[u8; 3]; 4] = [[0, 0, 0], [85, 85, 85], [170, 170, 170], [255, 255, 255]];
pub const RW: usize = W * 8;
pub const RH: usize = H * 16;

fn glyph(ch: u8) -> [u8; 16] {
    use font8x8::UnicodeFonts;
    let mut g = [0u8; 16];
    match ch {
        BLOCK => return [255; 16],
        UPP => { g[..8].fill(255); return g; }
        LOW => { g[8..].fill(255); return g; }
        S1 => { for (i, r) in g.iter_mut().enumerate() { *r = if i % 2 == 0 { 0x11 } else { 0x44 } } return g; }
        S2 => { for (i, r) in g.iter_mut().enumerate() { *r = if i % 2 == 0 { 0x55 } else { 0xAA } } return g; }
        S3 => { for (i, r) in g.iter_mut().enumerate() { *r = if i % 2 == 0 { 0xEE } else { 0xBB } } return g; }
        254 => { g[4..12].fill(0x3C); return g; }
        236 => { g[5..11].copy_from_slice(&[0x66, 0x99, 0x99, 0x99, 0x99, 0x66]); return g; }
        249 | 250 => { g[7..9].fill(0x18); return g; }
        _ => {}
    }
    let u = uni(ch);
    let f = font8x8::BASIC_FONTS.get(u).or_else(|| font8x8::BOX_FONTS.get(u)).or_else(|| font8x8::LATIN_FONTS.get(u)).unwrap_or([0; 8]);
    for i in 0..16 { g[i] = f[i / 2]; }
    g
}

/// Draws the text screen as a 640x384 picture (RGBA) for the practice window.
pub fn raster(s: &Screen, out: &mut [u8]) {
    let glyphs: Vec<[u8; 16]> = (0..=255u8).map(glyph).collect();
    for y in 0..H {
        for x in 0..W {
            let c = s.get(x, y);
            let g = &glyphs[c.ch as usize];
            for (j, row) in g.iter().enumerate() {
                for i in 0..8 {
                    let v = GRAYS[if row >> i & 1 == 1 { c.fg } else { c.bg } as usize];
                    let o = ((y * 16 + j) * RW + x * 8 + i) * 4;
                    out[o..o + 3].copy_from_slice(&v);
                    out[o + 3] = 255;
                }
            }
        }
    }
}
