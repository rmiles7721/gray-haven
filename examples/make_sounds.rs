//! Synthesises the five WAV files in sounds/ (11025 Hz, 16-bit, mono).
//! Run from the project folder: cargo run --example make_sounds
use std::f32::consts::TAU;
const SR: f32 = 11025.0;

struct Rng(u32);
impl Rng {
    fn n(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

fn save(name: &str, mut s: Vec<f32>, peak: f32) {
    let max = s.iter().fold(0.001f32, |m, v| m.max(v.abs()));
    let n = s.len();
    let fade = 200.min(n / 4);
    for i in 0..fade {
        s[n - 1 - i] *= i as f32 / fade as f32;
    }
    let mut d: Vec<u8> = Vec::new();
    let len = (n * 2) as u32;
    d.extend(b"RIFF");
    d.extend((36 + len).to_le_bytes());
    d.extend(b"WAVEfmt ");
    d.extend(16u32.to_le_bytes());
    d.extend(1u16.to_le_bytes());
    d.extend(1u16.to_le_bytes());
    d.extend((SR as u32).to_le_bytes());
    d.extend((SR as u32 * 2).to_le_bytes());
    d.extend(2u16.to_le_bytes());
    d.extend(16u16.to_le_bytes());
    d.extend(b"data");
    d.extend(len.to_le_bytes());
    for v in s {
        d.extend(((v / max * peak * 32000.0) as i16).to_le_bytes());
    }
    std::fs::write(format!("sounds/{name}.wav"), &d).unwrap();
    println!("{name}.wav {} bytes", d.len());
}

fn main() {
    let mut r = Rng(0x1234_5678);
    let count = |sec: f32| (sec * SR) as usize;

    // Thunder: a sharp crack, then slow rolling low noise.
    let (mut lp, mut lp2) = (0.0f32, 0.0f32);
    let v = (0..count(2.4)).map(|i| {
        let t = i as f32 / SR;
        let w = r.n();
        lp += (w - lp) * 0.055;
        lp2 += (lp - lp2) * 0.09;
        let roll = 0.55 + 0.45 * (TAU * 2.3 * t + 1.7 * (TAU * 0.7 * t).sin()).sin();
        let crack = w * (-t * 22.0).exp() * 0.5;
        crack + (lp2 * 9.0) * roll * (-t * 1.35).exp() * (t * 30.0).min(1.0)
    }).collect();
    save("thunder", v, 1.0);

    // Shot: noise burst with a falling thump.
    let mut lp = 0.0f32;
    let mut ph = 0.0f32;
    let v = (0..count(0.35)).map(|i| {
        let t = i as f32 / SR;
        let w = r.n();
        lp += (w - lp) * (0.75 * (-t * 14.0).exp() + 0.08);
        ph += TAU * (50.0 + 160.0 * (-t * 30.0).exp()) / SR;
        lp * (-t * 16.0).exp() * 1.4 + ph.sin() * (-t * 20.0).exp() * 0.9
    }).collect();
    save("shot", v, 0.9);

    // Howl: gliding voice with vibrato and a few harmonics.
    let mut ph = 0.0f32;
    let v = (0..count(1.6)).map(|i| {
        let t = i as f32 / SR;
        let k = t / 1.6;
        let glide = if k < 0.25 { 230.0 + 250.0 * (k / 0.25) } else { 480.0 - 170.0 * ((k - 0.25) / 0.75).powf(1.8) };
        ph += TAU * (glide + 9.0 * (TAU * 5.5 * t).sin() * k) / SR;
        let env = (k * 6.0).min(1.0) * (1.0 - k).powf(0.6);
        (ph.sin() + 0.35 * (2.0 * ph).sin() + 0.18 * (3.0 * ph).sin() + r.n() * 0.05) * env
    }).collect();
    save("howl", v, 0.7);

    // Groan: a low rough throat.
    let mut ph = 0.0f32;
    let mut lp = 0.0f32;
    let v = (0..count(0.95)).map(|i| {
        let t = i as f32 / SR;
        let k = t / 0.95;
        ph += (74.0 + 16.0 * (k * 3.1).sin() + 5.0 * r.n()) / SR;
        let saw = (ph.fract() * 2.0 - 1.0) * (0.75 + 0.25 * (TAU * 23.0 * t).sin());
        lp += (saw + r.n() * 0.2 - lp) * (0.12 + 0.16 * (k * 3.1).sin());
        lp * (k * 8.0).min(1.0) * (1.0 - k).powf(0.7)
    }).collect();
    save("groan", v, 0.8);

    // Safe room door: heavy clunk, bolt, then a soft low chord.
    let v = (0..count(1.1)).map(|i| {
        let t = i as f32 / SR;
        let hit = |at: f32, f: f32, d: f32| if t < at { 0.0 } else { let u = t - at; (TAU * f * u).sin() * (-u * d).exp() };
        let mut s = hit(0.0, 68.0, 14.0) * 1.2 + hit(0.24, 410.0, 40.0) * 0.5 + hit(0.24, 95.0, 18.0);
        if t < 0.03 { s += r.n() * 0.5; }
        for f in [146.8, 174.6, 220.0] { s += hit(0.36, f, 3.6) * 0.3; }
        s
    }).collect();
    save("door", v, 0.85);
}
