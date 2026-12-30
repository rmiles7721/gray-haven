//! The practice window: the same 80x24 screen the caller sees, on this computer.
use crate::app::*;
use crate::game::{Pad, Sfx, TICK};
use crate::screen::*;
use crate::terminal::WAVS;
use macroquad::audio::*;
use macroquad::prelude::*;

pub struct Shot { pub file: String, pub level: Option<usize>, pub at: f32, pub frames: usize, pub state: Option<State>, pub flash: bool }

pub fn run(app: App, shot: Option<Shot>) {
    if shot.is_some() { std::env::set_var("GRAYHAVEN_BACKGROUND", "1"); }
    let conf = Conf { window_title: "Gray Haven".into(), window_width: 1280, window_height: 768, high_dpi: false, ..Default::default() };
    macroquad::Window::from_config(conf, main_loop(app, shot));
}

async fn main_loop(mut app: App, shot: Option<Shot>) {
    app.sound_note = "Five recorded sounds: thunder, shot, howl, groan, door.";
    app.real_keys = true;
    let mut sounds = vec![];
    if shot.is_none() { for (_, w) in WAVS { sounds.push(load_sound_from_bytes(w).await.ok()); } }
    let mut buf = vec![0u8; RW * RH * 4];
    raster(&app.screen, &mut buf);
    let tex = Texture2D::from_rgba8(RW as u16, RH as u16, &buf);
    tex.set_filter(FilterMode::Nearest);
    if let Some(s) = &shot { stage(&mut app, s); }
    let (mut owed, mut frames, mut edge) = (0.0f32, 0usize, (false, false));
    loop {
        clear_background(BLACK);
        let mut keys = vec![];
        for (k, v) in [(KeyCode::Up, Key::Up), (KeyCode::Down, Key::Down), (KeyCode::Left, Key::Left), (KeyCode::Right, Key::Right), (KeyCode::Enter, Key::Enter), (KeyCode::KpEnter, Key::Enter), (KeyCode::Escape, Key::Esc), (KeyCode::Tab, Key::Char(9))] {
            if is_key_pressed(k) { keys.push(v); }
        }
        while let Some(c) = get_char_pressed() { if (c as u32) >= 32 && (c as u32) < 127 { keys.push(Key::Char(c as u8)); } }
        // A quick tap between two game ticks still counts.
        edge.0 |= is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W);
        edge.1 |= is_key_pressed(KeyCode::Space);
        let menu = !app.playing();
        let num = |k: KeyCode| is_key_pressed(k);
        let mut pad = Pad {
            left: is_key_down(KeyCode::Left) || is_key_down(KeyCode::A), right: is_key_down(KeyCode::Right) || is_key_down(KeyCode::D),
            down: is_key_down(KeyCode::Down) || is_key_down(KeyCode::S), jump: edge.0, fire: edge.1 || is_key_down(KeyCode::Space), reload: is_key_down(KeyCode::R),
            weapon: if num(KeyCode::Key1) { Some(0) } else if num(KeyCode::Key2) { Some(1) } else if num(KeyCode::Key3) { Some(2) } else { None }, next: num(KeyCode::Tab),
        };
        owed = if shot.is_some() { TICK } else { (owed + get_frame_time()).min(0.2) };
        // Keys wait for the next tick when this frame has none of its own.
        if owed < TICK && (!keys.is_empty() || pad.weapon.is_some() || pad.next) { owed = TICK; }
        while owed >= TICK {
            owed -= TICK;
            app.tick(&pad, &keys);
            if menu && app.playing() { pad.fire = false; }
            keys.clear();
            pad.weapon = None; pad.next = false; pad.jump = false;
            edge = (false, false);
        }
        let heard: Vec<Sfx> = app.sfx.drain(..).collect();
        if app.opts.sound { for s in heard { if let Some(Some(snd)) = sounds.get(s as usize) { play_sound(snd, PlaySoundParams { looped: false, volume: if s == Sfx::Shot { 0.5 } else { 0.8 } }); } } }
        if let Some(s) = &shot { if s.flash { if let Some(g) = &mut app.game { g.storm.since = 0.05; if g.storm.bolt.is_empty() { g.strike(); g.storm.since = 0.05; } } } }
        app.draw();
        raster(&app.screen, &mut buf);
        tex.update_from_bytes(RW as u32, RH as u32, &buf);
        // Whole-number scaling keeps every character crisp.
        let fit = (screen_width() / RW as f32).min(screen_height() / RH as f32);
        let k = if fit >= 1.0 { fit.floor() } else { fit };
        let (w, h) = (RW as f32 * k, RH as f32 * k);
        draw_texture_ex(&tex, ((screen_width() - w) / 2.0).floor(), ((screen_height() - h) / 2.0).floor(), WHITE, DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() });
        if app.quit { return; }
        frames += 1;
        if let Some(s) = &shot {
            if frames >= s.frames { get_screen_data().export_png(&s.file); return; }
        }
        next_frame().await;
    }
}

/// Puts the game at a chosen spot for a picture.
fn stage(app: &mut App, s: &Shot) {
    if let Some(n) = s.level {
        let mut k = crate::game::Kit::fresh();
        k.level = n; k.score = 4200; k.have = [true, n >= 1, n >= 3]; k.mag = [8, 5, 4]; k.ammo = [0, 15, 8]; k.gun = if n >= 3 { 2 } else { n.min(1) };
        app.begin(k.clone());
        app.state = State::Play;
        if let Some(g) = &mut app.game {
            g.hero.x = s.at.max(10.0);
            g.hero.y = g.ground_at(g.hero.x).min(37.0);
            g.cam = (g.hero.x - 28.0).clamp(0.0, (g.level.width - 80) as f32);
            g.foes.retain(|e| e.x > s.at + 6.0);
        }
        app.kit = k;
    }
    if let Some(st) = s.state { app.state = st; }
}
