//! Deterministic game captures. Render normal gameplay with no HUD substitutions.
use crate::{Game, Graphics, Screen};
use gizlet_device_input::Button::*;
use raylib_sys as rl;
use std::{ffi::CString, path::PathBuf};

fn save(graphics: &Graphics, g: &Game, dir: &std::path::Path, name: &str) {
    for (w, h) in [(640, 480), (1024, 768), (1280, 720)] {
        let file = dir.join(format!("{name}-{w}.png"));
        let out = CString::new(file.to_str().unwrap()).unwrap();
        unsafe {
            let target = rl::LoadRenderTexture(w, h);
            rl::BeginTextureMode(target);
            graphics.draw(g, w, h);
            rl::EndTextureMode();
            let mut image = rl::LoadImageFromTexture(target.texture);
            rl::ImageFlipVertical(&mut image);
            assert!(rl::ExportImage(image, out.as_ptr()));
            rl::UnloadImage(image);
            rl::UnloadRenderTexture(target);
        }
    }
}
fn until(g: &mut Game, t: u32) {
    while g.screen == Screen::Play && g.round.tick < t {
        g.advance(1. / 60.);
        g.cues.clear();
    }
}
pub fn run(graphics: Graphics, dir: PathBuf) {
    std::fs::create_dir_all(&dir).unwrap();
    let cn = std::env::var("GIZLET_LANG").is_ok_and(|v| v.starts_with("zh"));
    let capture = |g: &Game, name: &str| save(&graphics, g, &dir, name);
    let mut g = Game::new(20261214, cn, true);
    g.advance(0.45);
    capture(&g, "title");
    g.press(Up);
    g.press(A);
    capture(&g, "help");
    g.press(B);
    g.press(Down);
    g.press(A);
    until(&mut g, 815);
    g.press(Y);
    g.press(A);
    until(&mut g, 948);
    capture(&g, "solo");
    g.press(Start);
    capture(&g, "pause");
    g.press(Up);
    g.press(A);
    g.press(Down);
    g.press(A);
    for _ in 0..3 {
        g.press(R1);
    }
    g.press(Down);
    g.press(Right);
    capture(&g, "table");
    g.press(Start);
    for i in 0..=6 {
        until(&mut g, 620 + 185 * i);
        capture(&g, &format!("rush{i}"));
    }
    until(&mut g, 120 * 120);
    assert_eq!(g.screen, Screen::Results);
    g.advance(1.);
    capture(&g, "result");
    g.press(B);
    g.press(B);
    g.press(Down);
    g.press(A);
    until(&mut g, 1440);
    capture(&g, "duel");
    until(&mut g, 1904);
    capture(&g, "chase");
    until(&mut g, 1968);
    capture(&g, "swallow");
}
