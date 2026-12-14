//! Resolution-independent drawing. Coordinates are in the 480-unit high safe area.
use crate::{
    game::{Game, Mode, Screen, SPEEDS},
    sim::{Round, BITE_TICKS, TPS},
};
use raylib_sys::{self as rl, Color, Rectangle as Rect, Texture2D as Tex, Vector2 as V};
use std::{f32::consts::TAU, ffi::CString};
const fn rgb(v: u32) -> Color {
    Color {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
        a: 255,
    }
}
fn alpha(c: Color, a: f32) -> Color {
    Color {
        a: (a * 255.) as u8,
        ..c
    }
}
const INK: Color = rgb(0x191d31);
const SLATE: Color = rgb(0x353b55);
const PALE: Color = rgb(0xc8cde0);
const PAPER: Color = rgb(0xfff8e7);
const WHITE: Color = rgb(0xffffff);
const RED: Color = rgb(0xff7666);
const BLUE: Color = rgb(0x75bfff);
const GOLD: Color = rgb(0xffda55);
const MINT: Color = rgb(0x61dfb8);
const COLORS: [Color; 5] = [RED, BLUE, GOLD, MINT, rgb(0xc6a2ff)];
const FIELD: [Color; 2] = [rgb(0xfff0cc), rgb(0x373e71)];
fn v(x: f32, y: f32) -> V {
    V { x, y }
}
fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}
fn palette(g: &Round, i: usize) -> Color {
    if g.lab {
        FIELD[i]
    } else {
        COLORS[i]
    }
}
fn face(g: &Round, i: usize) -> Color {
    if g.lab && i == 1 {
        GOLD
    } else {
        INK
    }
}

pub struct Graphics {
    font: rl::Font,
    title: rl::Font,
    disk: Tex,
    red: Tex,
    blue: Tex,
}
impl Graphics {
    pub fn new() -> Self {
        let codes: Vec<i32> = include_str!("../assets/fonts/glyphs.txt")
            .chars()
            .map(|c| c as i32)
            .collect();
        let fallback = include_bytes!("../assets/fonts/GizletSans-Bold.ttf");
        let runtime = std::env::var_os("GIZLET_FONT_DIR").and_then(|dir| {
            std::fs::read(std::path::PathBuf::from(dir).join("GizletSans-Bold.ttf")).ok()
        });
        let bytes = runtime.as_deref().unwrap_or(fallback);
        unsafe {
            let load = |size, points: &[i32]| {
                let font = rl::LoadFontFromMemory(
                    c".ttf".as_ptr(),
                    bytes.as_ptr(),
                    bytes.len() as i32,
                    size,
                    points.as_ptr(),
                    points.len() as i32,
                );
                assert!(rl::IsFontValid(font));
                rl::SetTextureFilter(font.texture, 1);
                font
            };
            let font = load(56, &codes);
            let heading: Vec<_> = " ?MARBLEFIP弹珠翻盘".chars().map(|c| c as i32).collect();
            let title = load(124, &heading);
            // One antialiased quad per circle, including each of the 15 possible trails.
            let mut img = rl::GenImageColor(128, 128, alpha(WHITE, 0.));
            for y in 0..128 {
                for x in 0..128 {
                    let d = (x as f32 - 63.5).hypot(y as f32 - 63.5);
                    rl::ImageDrawPixel(&mut img, x, y, alpha(WHITE, (64. - d).clamp(0., 1.)));
                }
            }
            let disk = texture(img);
            let sprite = |data: &[u8]| {
                texture(rl::LoadImageFromMemory(
                    c".png".as_ptr(),
                    data.as_ptr(),
                    data.len() as i32,
                ))
            };
            Self {
                font,
                title,
                disk,
                red: sprite(include_bytes!("../assets/red.png")),
                blue: sprite(include_bytes!("../assets/blue.png")),
            }
        }
    }
    pub fn draw(&self, g: &Game, w: i32, h: i32) {
        let s = (w as f32 / 640.).min(h as f32 / 480.);
        let width = (w as f32 / s).min(840.);
        let c = Canvas {
            gfx: self,
            s,
            w: width,
            ox: (w as f32 - width * s) / 2.,
            oy: (h as f32 - 480. * s) / 2.,
        };
        unsafe { rl::ClearBackground(INK) }
        match g.screen {
            Screen::Home | Screen::Exit => c.home(g),
            Screen::Help => c.help(g),
            Screen::Lobby => c.lobby(g),
            _ => {
                if g.mode == Mode::Lab {
                    c.lab(g)
                } else {
                    c.play(g)
                }
            }
        }
        if matches!(g.screen, Screen::Pause | Screen::Results | Screen::Exit) {
            c.overlay(g)
        }
    }
}
unsafe fn texture(img: rl::Image) -> Tex {
    let mut t = rl::LoadTextureFromImage(img);
    rl::UnloadImage(img);
    assert!(rl::IsTextureValid(t));
    rl::GenTextureMipmaps(&mut t);
    rl::SetTextureFilter(t, 2);
    t
}
impl Drop for Graphics {
    fn drop(&mut self) {
        unsafe {
            rl::UnloadFont(self.font);
            rl::UnloadFont(self.title);
            for tex in [self.disk, self.red, self.blue] {
                rl::UnloadTexture(tex)
            }
        }
    }
}
struct Canvas<'a> {
    gfx: &'a Graphics,
    s: f32,
    w: f32,
    ox: f32,
    oy: f32,
}
impl Canvas<'_> {
    fn at(&self, x: f32, y: f32) -> V {
        v(self.ox + x * self.s, self.oy + y * self.s)
    }
    fn box_at(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        let p = self.at(x, y);
        let q = self.at(x + w, y + h);
        rect(
            p.x.round(),
            p.y.round(),
            q.x.round() - p.x.round(),
            q.y.round() - p.y.round(),
        )
    }
    fn fill(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        if w > 0. && h > 0. {
            unsafe { rl::DrawRectangleRec(self.box_at(x, y, w, h), c) }
        }
    }
    fn boxy(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        unsafe {
            rl::DrawRectangleRounded(self.box_at(x, y, w, h), (2. * r / w.min(h)).min(1.), 5, c)
        }
    }
    fn card(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.boxy(x, y + 3., w, h, 12., INK);
        self.boxy(x, y, w, h, 12., INK);
        self.boxy(x + 2., y + 2., w - 4., h - 4., 10., c);
    }
    fn sprite(&self, t: Tex, x: f32, y: f32, d: f32, angle: f32, c: Color) {
        let p = self.at(x, y);
        let s = d * self.s;
        unsafe {
            rl::DrawTexturePro(
                t,
                rect(0., 0., t.width as f32, t.height as f32),
                rect(p.x, p.y, s, s),
                v(s / 2., s / 2.),
                angle,
                c,
            )
        }
    }
    fn dot(&self, x: f32, y: f32, r: f32, c: Color) {
        if r > 0. {
            self.sprite(self.gfx.disk, x, y, r * 2., 0., c)
        }
    }
    fn line(&self, x: f32, y: f32, u: f32, k: f32, d: f32, c: Color) {
        unsafe { rl::DrawLineEx(self.at(x, y), self.at(u, k), d * self.s, c) }
    }
    fn tri(&self, p: V, q: V, r: V, c: Color) {
        let (q, r) = if (q.x - p.x) * (r.y - p.y) > (q.y - p.y) * (r.x - p.x) {
            (r, q)
        } else {
            (q, r)
        };
        unsafe { rl::DrawTriangle(self.at(p.x, p.y), self.at(q.x, q.y), self.at(r.x, r.y), c) }
    }
    fn star(&self, x: f32, y: f32, r: f32, c: Color) {
        for (a, b) in [(1., 1.), (1., -1.), (-1., 1.), (-1., -1.)] {
            self.tri(
                v(x, y),
                v(x + a * r * 0.9, y),
                v(x + a * r * 0.23, y + b * r * 0.23),
                c,
            );
            self.tri(
                v(x, y),
                v(x, y + b * r),
                v(x + a * r * 0.23, y + b * r * 0.23),
                c,
            );
        }
    }
    fn label(&self, text: &str, p: V, size: f32, max: f32, c: Color, align: f32) {
        if text.is_empty() {
            return;
        }
        let value = CString::new(text).unwrap();
        unsafe {
            let font = if matches!(text, "弹珠翻盘" | "MARBLE FLIP") {
                self.gfx.title
            } else {
                self.gfx.font
            };
            let sz = (size * self.s).max(1.);
            let spacing = sz * 0.016;
            let measured = rl::MeasureTextEx(font, value.as_ptr(), sz, spacing);
            let fit = (max * self.s / measured.x).min(1.);
            let pos = v(
                (p.x - align * measured.x * fit).round(),
                (p.y - measured.y * fit / 2.).round(),
            );
            rl::DrawTextEx(font, value.as_ptr(), pos, sz * fit, spacing * fit, c)
        }
    }
    fn txt(&self, t: &str, x: f32, y: f32, size: f32, max: f32, c: Color) {
        self.label(t, self.at(x, y), size, max, c, 0.)
    }
    fn mid(&self, t: &str, x: f32, y: f32, size: f32, max: f32, c: Color) {
        self.label(t, self.at(x, y), size, max, c, 0.5)
    }
    fn end(&self, t: &str, x: f32, y: f32, size: f32, max: f32, c: Color) {
        self.label(t, self.at(x, y), size, max, c, 1.)
    }
    fn flag(&self, x: f32, y: f32, d: f32, c: Color) {
        for j in 0..3 {
            for i in 0..5 {
                if (i + j) % 2 == 0 {
                    self.fill(
                        x + (i as f32 - 0.22 * j as f32) * d,
                        y + j as f32 * d,
                        d + 0.1,
                        d + 0.1,
                        c,
                    )
                }
            }
        }
    }
    fn coin(&self, x: f32, y: f32, r: f32) {
        self.dot(x, y + 1., r + 1., INK);
        self.dot(x, y, r, GOLD);
        self.dot(x, y, r * 0.72, rgb(0xf19427));
        self.dot(x, y, r * 0.54, rgb(0xffc632));
        self.line(
            x + r * 0.1,
            y - r * 0.36,
            x - r * 0.1,
            y + r * 0.36,
            r * 0.29,
            PAPER,
        );
    }
    fn item(&self, i: usize, x: f32, y: f32, r: f32) {
        let c = [GOLD, RED, MINT][i];
        self.boxy(x - r, y - r, 2. * r, 2. * r, r * 0.3, INK);
        self.boxy(x - r * 0.86, y - r * 0.86, 1.72 * r, 1.72 * r, r * 0.22, c);
        match i {
            0 => {
                self.tri(
                    v(x + r * 0.17, y - r * 0.74),
                    v(x - r * 0.55, y + r * 0.11),
                    v(x + r * 0.14, y + r * 0.04),
                    INK,
                );
                self.tri(
                    v(x - r * 0.17, y + r * 0.74),
                    v(x + r * 0.55, y - r * 0.11),
                    v(x - r * 0.14, y - r * 0.04),
                    INK,
                );
                self.dot(x, y, 0.14 * r, INK);
            }
            1 => {
                self.dot(x, y, r * 0.55, INK);
                self.dot(x - 0.16 * r, y - 0.19 * r, 0.14 * r, WHITE)
            }
            _ => {
                for (dx, dy) in [(0., -0.31), (-0.34, 0.28), (0.34, 0.28)] {
                    self.dot(x + r * dx, y + r * dy, r * 0.27, INK)
                }
            }
        }
    }
    fn footer(&self, txt: &str) {
        self.fill(0., 442., self.w, 38., INK);
        self.mid(txt, self.w / 2., 461., 17., self.w - 18., PAPER)
    }
    fn home(&self, g: &Game) {
        let w = self.w;
        self.fill(0., 0., w, 445., PAPER);
        let split = w * 0.51;
        for i in 0..24 {
            let step = [0., 20., 40., 20., 0., 20., 20., 40.][i % 8];
            self.fill(0., i as f32 * 20., split + step, 20., GOLD);
        }
        for j in 0..20 {
            for i in 0..12 {
                self.dot(i as f32 * 10., j as f32 * 10., 1.4, alpha(INK, 0.1));
            }
        }
        let cx = split / 2. + 9.;
        let wobble = (g.time * 3.).sin();
        self.sprite(
            self.gfx.red,
            cx - 43.,
            251. + 6. * wobble,
            178.,
            -7. + 4. * wobble,
            WHITE,
        );
        self.sprite(
            self.gfx.blue,
            cx + 77.,
            192. - 9. * wobble,
            97.,
            10. - 6. * wobble,
            WHITE,
        );
        for (dx, y, r) in [
            (-136., 187., 9.),
            (80., 292., 16.),
            (111., 254., 7.),
            (-108., 130., 10.),
            (-91., 358., 8.),
            (38., 146., 6.),
        ] {
            self.star(cx + dx, y + wobble * 2., r, INK);
            self.star(cx + dx, y + wobble * 2., r * 0.68, PAPER);
        }
        let title = g.tr("弹珠翻盘", "MARBLE FLIP");
        self.mid(
            title,
            cx + 2.,
            76.,
            if g.cn { 63. } else { 54. },
            split - 26.,
            PAPER,
        );
        self.mid(
            title,
            cx,
            72.,
            if g.cn { 63. } else { 54. },
            split - 26.,
            INK,
        );
        self.mid(
            g.tr("抢地蓄力，最后一球获胜", "One board. One survivor."),
            cx,
            394.,
            21.,
            split - 20.,
            INK,
        );
        let x = split + 53.;
        let bw = w - x - 21.;
        self.flag(x + 4., 33., 6., INK);
        self.txt(g.tr("选择玩法", "PLAY"), x + 45., 42., 22., bw - 124., INK);
        self.end(g.tr("1–5 人", "1–5P"), w - 24., 42., 18., 70., SLATE);
        for (i, (name, note)) in [
            (
                g.tr("单人挑战", "Solo"),
                g.tr("你与电脑，各有三招", "Time your three powers"),
            ),
            (
                g.tr("多人开桌", "Party"),
                g.tr("2 到 5 人，共用一台", "2–5 players · one device"),
            ),
            (
                g.tr("双球试验台", "Duel Lab"),
                g.tr("随心加道具，回看反杀", "Stack items and rewind"),
            ),
            (
                g.tr("怎么玩", "How to play"),
                g.tr("吞噬规则与按键", "Rules and controls"),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 79. + i as f32 * 87.;
            let focus = g.home == i;
            self.card(x, y, bw, 74., if focus { INK } else { WHITE });
            let color = if focus { PAPER } else { INK };
            self.dot(x + 26., y + 36., 16., if focus { GOLD } else { COLORS[i] });
            self.mid(&(i + 1).to_string(), x + 26., y + 36., 20., 22., INK);
            self.txt(name, x + 53., y + 23., 25., bw - 75., color);
            self.txt(
                note,
                x + 53.,
                y + 51.,
                16.,
                bw - 63.,
                if focus { GOLD } else { SLATE },
            );
            if focus {
                self.end(">", x + bw - 11., y + 23., 21., 16., GOLD)
            }
        }
        self.footer(&format!(
            "{}    Y  {}    SELECT  {}{}",
            g.tr("方向选择   A  确认", "D-pad   A  Choose"),
            if g.sound {
                g.tr("音效开", "Sound on")
            } else {
                g.tr("音效关", "Muted")
            },
            g.tr("English", "中文"),
            if cfg!(target_os = "emscripten") {
                ""
            } else {
                g.tr("    B  退出", "    B  Exit")
            }
        ));
    }
    fn help(&self, g: &Game) {
        self.fill(0., 0., self.w, 440., PAPER);
        self.fill(0., 0., self.w, 66., GOLD);
        self.flag(29., 22., 7., INK);
        self.txt(
            g.tr("最后一颗主球获胜", "Last main ball standing"),
            82.,
            32.,
            31.,
            self.w - 100.,
            INK,
        );
        for (i, t) in [
            g.tr(
                "撞墙蓄 1 点，撞边界抢地蓄 2 点。分身也能一起蓄力。",
                "Add 1 charge per wall bounce or 2 per tile hit. Clones help too.",
            ),
            g.tr(
                "满 100 点，自动追击最近的主球，一口吞掉对方。",
                "At 100, your main ball hunts and eats the nearest rival.",
            ),
            g.tr(
                "吞掉主球或抢走最后一格，就能接收对方的全部地盘。",
                "Eat a main ball or take its last tile to claim all its territory.",
            ),
        ]
        .iter()
        .enumerate()
        {
            self.txt(t, 25., 92. + i as f32 * 32., 21., self.w - 50., INK)
        }
        for i in 0..3 {
            let y = 203. + i as f32 * 49.;
            self.item(i, 44., y, 18.);
            self.txt(
                &format!("{}  {}", ["A", "X", "Y"][i], g.item(i)),
                80.,
                y,
                21.,
                102.,
                INK,
            );
            self.txt(
                [
                    g.tr(
                        "加速 4 秒，抢先吃道具。",
                        "Move at 1.8x speed for 4 seconds.",
                    ),
                    g.tr(
                        "放大 3 秒，碰到普通主球就吃掉它。",
                        "Grow for 3 seconds. Eat a normal main ball on contact.",
                    ),
                    g.tr(
                        "多两颗球，5 秒内一起抢地。",
                        "Two extra marbles fight for 5 seconds.",
                    ),
                ][i],
                191.,
                y,
                19.,
                self.w - 211.,
                SLATE,
            );
        }
        self.fill(25., 334., self.w - 50., 2., INK);
        self.txt(
            g.tr(
                "单人可各用一次道具。多人开桌后自动争夺金币。",
                "Solo grants one of each power. Party rounds play automatically.",
            ),
            25.,
            362.,
            20.,
            self.w - 50.,
            INK,
        );
        self.txt(
            g.tr(
                "每席 10 金币。赢家拿走奖池，中止退回，离桌清零。",
                "Each seat starts at 10. Win the pot, refund on cancel, reset on exit.",
            ),
            25.,
            393.,
            19.,
            self.w - 50.,
            SLATE,
        );
        self.footer(g.tr(
            "L / R  调速      START  暂停      B  返回",
            "L / R  Speed      START  Pause      B  Back",
        ))
    }
    fn board(&self, round: &Round, left: f32, top: f32, u: f32) {
        let g = round;
        let bw = g.w as f32 * u;
        let bh = g.h as f32 * u;
        let area = self.box_at(left, top, bw, bh);
        unsafe {
            rl::BeginScissorMode(
                area.x as i32,
                area.y as i32,
                area.width as i32,
                area.height as i32,
            )
        }
        let xy = |x: f64, y: f64| (left + x as f32 * u, top + y as f32 * u);
        for (y, cells) in g.cells.chunks(g.w).enumerate() {
            let mut start = 0;
            for x in 1..=g.w {
                if x == g.w || cells[x] != cells[start] {
                    self.fill(
                        left + start as f32 * u,
                        top + y as f32 * u,
                        (x - start) as f32 * u,
                        u,
                        palette(g, cells[start]),
                    );
                    start = x
                }
            }
        }
        for (i, f) in g.flash.iter().enumerate() {
            let age = g.tick as i32 - *f;
            if age < 19 {
                self.fill(
                    left + (i % g.w) as f32 * u,
                    top + (i / g.w) as f32 * u,
                    u,
                    u,
                    alpha(WHITE, 0.58 * (1. - age as f32 / 19.)),
                );
            }
        }
        for m in &g.meals {
            let dt = (g.tick - m.tick) as f32 / BITE_TICKS as f32;
            let wave = (dt - 0.36).max(0.) / 0.64 * bw.hypot(bh);
            for i in &m.tiles {
                let (x, y) = ((i % g.w) as f32, (i / g.w) as f32);
                if (x - m.vx as f32).hypot(y - m.vy as f32) * u > wave {
                    self.fill(left + x * u, top + y * u, u, u, palette(g, m.to))
                }
            }
        }
        if let Some(h) = g.hunt {
            let a = &g.teams[h.from].balls[0];
            let b = &g.teams[h.to].balls[0];
            let (x, y) = xy(a.x, a.y);
            let (xx, yy) = xy(b.x, b.y);
            let l = (xx - x).hypot(yy - y).max(1.);
            let mut d = (g.tick % 12) as f32 / 12. * u;
            while d < l {
                let (ax, ay) = (x + (xx - x) * d / l, y + (yy - y) * d / l);
                self.dot(ax, ay, 0.19 * u, INK);
                self.dot(ax, ay, 0.115 * u, GOLD);
                d += 0.85 * u;
            }
            self.dot(xx, yy, (b.r as f32 + 0.36) * u, INK);
            self.dot(xx, yy, (b.r as f32 + 0.24) * u, GOLD);
        }
        for d in &g.drops {
            let (x, y) = xy(d.x, d.y);
            self.item(d.kind, x, y, if g.lab { u * 0.71 } else { u * 0.89 });
        }
        for team in &g.teams {
            for b in &team.balls {
                let len = if team.until[0] > g.tick { 14 } else { 4 };
                for (index, p) in b.trail.iter().rev().take(len).enumerate() {
                    let (x, y) = xy(p.x, p.y);
                    let a = 1. - index as f32 / len as f32;
                    self.dot(
                        x,
                        y,
                        u * p.r as f32 * (0.48 + 0.5 * a),
                        alpha(face(g, team.id), a * if len == 14 { 0.48 } else { 0.17 }),
                    );
                }
            }
        }
        for team in &g.teams {
            for (idx, b) in team.balls.iter().enumerate().rev() {
                let (x, y) = xy(b.x, b.y);
                let r = u * b.r as f32;
                if idx == 0 && g.meals.iter().any(|m| m.from == team.id) {
                    continue;
                }
                if idx == 0 && (team.until[1] > g.tick || g.hunt.is_some_and(|h| h.from == team.id))
                {
                    self.dot(x, y, r + 0.23 * u, INK);
                    self.dot(x, y, r + 0.135 * u, GOLD)
                }
                self.dot(x, y, r, if g.lab { palette(g, team.id) } else { WHITE });
                self.dot(x, y, r - u * g.rim as f32, face(g, team.id));
                if g.lab {
                    self.dot(x - r * 0.23, y - r * 0.31, r * 0.17, alpha(WHITE, 0.68));
                    if r > 14. {
                        self.dot(x + r * 0.45, y + r * 0.31, r * 0.09, alpha(WHITE, 0.5))
                    }
                } else {
                    self.mid(
                        &(team.id + 1).to_string(),
                        x,
                        y,
                        r * 1.52,
                        1.4 * r,
                        COLORS[team.id],
                    );
                }
            }
        }
        for m in &g.meals {
            let q = (g.tick - m.tick) as f32 / BITE_TICKS as f32;
            let (x, y) = xy(m.x, m.y);
            let (vx, vy) = xy(m.vx, m.vy);
            let angle = (vy - y).atan2(vx - x);
            let (s, c) = angle.sin_cos();
            let open = (q.min(0.64) / 0.64 * TAU * 0.5).sin();
            let r = (m.r as f32 * u).max(u) * (1. + 0.35 * open);
            let color = if g.lab {
                face(g, m.from)
            } else {
                palette(g, m.from)
            };
            self.dot(x, y, r + 2., if g.lab && m.from == 0 { WHITE } else { INK });
            self.dot(x, y, r, color);
            for side in [-1., 1.] {
                let (ex, ey) = (
                    x - r * (0.34 * c + side * 0.34 * s),
                    y - r * (0.34 * s - side * 0.34 * c),
                );
                self.dot(ex, ey, r * 0.255, WHITE);
                self.dot(ex + 0.075 * r * c, ey + 0.075 * r * s, r * 0.139, INK);
            }
            let (mx, my) = (x + 0.4 * r * c, y + 0.4 * r * s);
            self.dot(mx, my, r * (0.12 + 0.42 * open), rgb(0x480f31));
            if q < 0.6 {
                let k = 1. - (q / 0.6).powi(2);
                self.dot(
                    mx + k * (vx - mx),
                    my + k * (vy - my),
                    m.vr as f32 * u * k,
                    if g.lab {
                        face(g, m.to)
                    } else {
                        palette(g, m.to)
                    },
                );
            }
            if q > 0.43 {
                for i in 0..8 {
                    let (s, c) = (TAU * i as f32 / 8.).sin_cos();
                    let d = r + (q - 0.43) * u * 5.;
                    self.star(
                        x + c * d,
                        y + s * d,
                        u * (1. - q) * 0.69,
                        if i % 2 == 0 { GOLD } else { WHITE },
                    );
                }
            }
        }
        unsafe { rl::EndScissorMode() }
    }
    fn lobby(&self, g: &Game) {
        let w = self.w;
        let t = &g.table;
        self.fill(0., 0., w, 441., PAPER);
        self.fill(0., 0., w, 59., GOLD);
        self.flag(23., 19., 6., INK);
        self.txt(
            g.tr("多人开桌", "Party table"),
            66.,
            29.,
            28.,
            w - 260.,
            INK,
        );
        self.end(
            &format!("{}   {}", g.tr("奖池", "POT"), t.coins * t.count as u16),
            w - 50.,
            29.,
            23.,
            172.,
            INK,
        );
        self.coin(w - 29., 28., 12.);
        let bw = (w * 0.55).min(384.);
        let rx = bw + 39.;
        let rw = w - rx - 17.;
        self.boxy(14., 83., bw + 8., bw / 1.8 + 8., 6., INK);
        self.board(&g.round, 18., 87., bw / 36.);
        let y = 94. + bw / 1.8;
        let step = (428. - y) / 3.;
        for i in 0..3 {
            let yy = y + i as f32 * step;
            let focus = g.focus == i;
            self.card(15., yy, bw + 6., step - 7., if focus { INK } else { WHITE });
            let c = if focus { GOLD } else { INK };
            self.txt(
                [
                    g.tr("人数", "Players"),
                    g.tr("每人投入金币", "Coins each"),
                    g.tr("开球", "Launch"),
                ][i],
                31.,
                yy + step / 2. - 4.,
                21.,
                bw * 0.45,
                c,
            );
            let text = match i {
                0 => format!("<  {}  >", t.count),
                1 => format!(
                    "<  {}  >",
                    if t.coins == 0 {
                        g.tr("免费", "Free").to_string()
                    } else {
                        t.coins.to_string()
                    }
                ),
                _ => "START  >".into(),
            };
            self.end(&text, bw + 4., yy + step / 2. - 4., 20., bw * 0.46, c);
        }
        self.txt(g.tr("本桌玩家", "Seats"), rx, 97., 21., rw - 72., INK);
        self.end(&format!("{} / 5", t.count), w - 21., 97., 19., 64., INK);
        let names = if g.cn {
            ["珊瑚", "晴空", "蛋黄", "薄荷", "香芋"]
        } else {
            ["Coral", "Sky", "Yolk", "Mint", "Lilac"]
        };
        for (i, name) in names.iter().enumerate() {
            let y = 144. + 49. * i as f32;
            let active = i < t.count;
            self.dot(rx + 18., y, 17., if active { INK } else { PALE });
            self.dot(rx + 18., y, 15., if active { COLORS[i] } else { PAPER });
            self.mid(
                if active {
                    ["1", "2", "3", "4", "5"][i]
                } else {
                    "+"
                },
                rx + 18.,
                y,
                20.,
                20.,
                INK,
            );
            self.txt(
                if active { name } else { g.tr("空位", "Open") },
                rx + 45.,
                y,
                20.,
                rw - 111.,
                if active { INK } else { SLATE },
            );
            if active {
                self.end(&t.wallets[i].to_string(), w - 50., y, 20., 41., INK);
                self.coin(w - 30., y, 9.);
            }
            self.fill(rx, y + 23., rw, 1., rgb(0xd8d3c6));
        }
        self.mid(
            g.tr("最后存活者赢走奖池", "Last survivor takes the pot"),
            rx + rw / 2.,
            391.,
            17.,
            rw,
            INK,
        );
        self.mid(
            g.tr("离桌清零，金币不能兑换", "Table only · No cash value"),
            rx + rw / 2.,
            415.,
            15.,
            rw,
            SLATE,
        );
        self.footer(g.tr(
            "L / R  增减玩家     左右  调整     START  开球     B  离桌",
            "L / R  Seats    D-pad  Adjust    START  Launch    B  Leave",
        ))
    }
    fn status(&self, g: &Game) {
        let r = &g.round;
        let mode = match g.mode {
            Mode::Solo => g.tr("单人挑战", "SOLO"),
            Mode::Lab => g.tr("试验台", "LAB"),
            Mode::Party => g.tr("多人开桌", "PARTY"),
        };
        self.flag(15., 13., 5., GOLD);
        self.txt(mode, 50., 20., 18., 105., PAPER);
        let (msg, c) = if let Some(h) = r.history.last().filter(|a| r.tick - a.tick < 190) {
            (
                format!(
                    "{} {} {}",
                    g.label(h.from),
                    g.tr("吞掉", "ate"),
                    g.label(h.to)
                ),
                GOLD,
            )
        } else if let Some(h) = r.hunt {
            (
                format!(
                    "{} {} {}",
                    g.label(h.from),
                    g.tr("追击", "hunts"),
                    g.label(h.to)
                ),
                GOLD,
            )
        } else if let Some(p) = r.latest.filter(|p| r.tick - p.tick < 132) {
            (format!("{} + {}", g.label(p.id), g.item(p.kind)), MINT)
        } else {
            (
                g.tr("蓄力 100  自动追击", "Charge 100 to hunt").to_string(),
                PALE,
            )
        };
        self.mid(&msg, self.w * 0.5, 20., 18., self.w - 345., c);
        let stat = if g.mode == Mode::Lab {
            format!("{:02}:{:02}", r.tick / TPS / 60, r.tick / TPS % 60)
        } else {
            format!("{} {}/{}", g.tr("存活", "Alive"), r.living, r.teams.len())
        };
        self.end(&stat, self.w - 82., 20., 17., 110., PAPER);
        self.boxy(self.w - 67., 7., 54., 26., 6., SLATE);
        self.mid(
            &format!("{}x", SPEEDS[g.speed]),
            self.w - 40.,
            20.,
            16.,
            48.,
            GOLD,
        );
    }
    fn play(&self, g: &Game) {
        let r = &g.round;
        let u = ((self.w - 20.) / 36.).min(17.6);
        let bw = u * 36.;
        let x = (self.w - bw) / 2.;
        self.status(g);
        self.board(r, x, 41., u);
        let step = bw / r.teams.len() as f32;
        let y = 44. + 20. * u;
        for t in &r.teams {
            let px = x + step * t.id as f32;
            let c = if t.alive { COLORS[t.id] } else { PALE };
            self.txt(g.label(t.id), px + 3., y + 16., 18., step * 0.4, c);
            let stat = if !t.alive {
                g.tr("出局", "OUT").to_owned()
            } else if r.hunt.is_some_and(|a| a.from == t.id) {
                g.tr("追击", "HUNT").to_string()
            } else if r.winner == Some(t.id) {
                g.tr("赢家", "WIN").to_string()
            } else {
                format!("{}/100", t.power)
            };
            self.end(&stat, px + step - 6., y + 16., 16., step * 0.57, c);
            self.fill(px + 3., y + 31., step - 10., 6., SLATE);
            self.fill(
                px + 3.,
                y + 31.,
                (step - 10.) * t.power as f32 / 100.,
                6.,
                c,
            );
            if g.mode == Mode::Solo {
                let pitch = (step - 8.) / 3.;
                for i in 0..3 {
                    let on = t.until[i] > r.tick;
                    let used = g.used[t.id][i];
                    let dx = px + 3. + pitch * i as f32;
                    self.boxy(
                        dx,
                        y + 44.,
                        pitch - 4.,
                        28.,
                        6.,
                        if on { GOLD } else { SLATE },
                    );
                    let label = if on {
                        format!("{} {}s", g.item(i), (t.until[i] - r.tick).div_ceil(TPS))
                    } else if used {
                        format!("{} -", g.item(i))
                    } else if t.id == 0 {
                        format!("{} {}", ["A", "X", "Y"][i], g.item(i))
                    } else {
                        g.item(i).into()
                    };
                    self.mid(
                        &label,
                        dx + (pitch - 4.) / 2.,
                        y + 58.,
                        16.,
                        pitch - 10.,
                        if on {
                            INK
                        } else if used {
                            alpha(WHITE, 0.5)
                        } else {
                            WHITE
                        },
                    );
                }
            }
        }
        if g.mode == Mode::Party {
            self.coin(x + 13., y + 59., 9.);
            self.txt(
                &format!("{} {}", g.tr("奖池", "Pot"), g.table.pool),
                x + 30.,
                y + 59.,
                18.,
                105.,
                GOLD,
            );
            self.end(
                g.tr(
                    "撞墙 +1    翻色 +2      L/R  调速      START  暂停",
                    "Wall +1    Tile +2      L/R  Speed      START  Pause",
                ),
                x + bw - 4.,
                y + 59.,
                17.,
                bw - 132.,
                PALE,
            );
        } else if y < 394. {
            self.mid(
                g.tr("L/R  调速      START  暂停", "L/R  Speed      START  Pause"),
                self.w / 2.,
                472.,
                14.,
                self.w - 30.,
                PALE,
            );
        }
    }
    fn lab(&self, g: &Game) {
        let r = &g.round;
        self.status(g);
        let u = 16.25;
        let x = (self.w - 18. * u) / 2.;
        self.board(r, x, 42., u);
        for t in &r.teams {
            let cx = if t.id == 0 { x / 2. } else { self.w - x / 2. };
            let c = if t.id == 0 { FIELD[0] } else { GOLD };
            let focus = g.side == t.id;
            self.boxy(cx - 65., 58., 130., 39., 11., if focus { c } else { SLATE });
            self.mid(
                &format!("{}{}", if focus { "> " } else { "" }, g.label(t.id)),
                cx,
                78.,
                21.,
                116.,
                if focus { INK } else { c },
            );
            self.dot(cx, 149., 32., FIELD[t.id]);
            self.dot(cx, 149., 16., face(r, t.id));
            self.dot(cx - 4., 144., 3., WHITE);
            self.mid(&format!("{} / 100", t.power), cx, 211., 24., x - 20., c);
            self.fill(cx - 54., 233., 108., 7., SLATE);
            self.fill(cx - 54., 233., 1.08 * t.power as f32, 7., c);
            self.mid(
                &format!("{} {}", r.scores[t.id], g.tr("格", "tiles")),
                cx,
                263.,
                17.,
                x - 20.,
                PALE,
            );
            for i in 0..3 {
                let y = 306. + 43. * i as f32;
                self.item(i, cx - 47., y, 15.);
                let secs = t.until[i].saturating_sub(r.tick).div_ceil(TPS);
                let prompt = if secs > 0 {
                    format!("{} {}s", g.item(i), secs)
                } else {
                    format!(
                        "{}  {}",
                        if focus { ["A", "X", "Y"][i] } else { "" },
                        g.item(i)
                    )
                };
                self.txt(
                    &prompt,
                    cx - 23.,
                    y,
                    17.,
                    95.,
                    if secs > 0 {
                        GOLD
                    } else if focus {
                        PAPER
                    } else {
                        PALE
                    },
                );
            }
        }
        self.fill(x, 437., 18. * u, 4., SLATE);
        self.fill(
            x,
            437.,
            18. * u * r.tick as f32 / g.lab_len.max(1) as f32,
            4.,
            GOLD,
        );
        self.footer(g.tr(
            "上下  选队      左右  回看      L/R  调速      START  菜单",
            "Up/down  Team    Left/right  Seek    L/R  Speed    START  Menu",
        ))
    }
    fn overlay(&self, g: &Game) {
        self.fill(0., 0., self.w, 480., alpha(INK, 0.67));
        let cx = self.w / 2.;
        match g.screen {
            Screen::Exit => {
                self.card(cx - 180., 160., 360., 148., PAPER);
                self.mid(
                    g.tr("退出弹珠翻盘？", "Exit Marble Flip?"),
                    cx,
                    210.,
                    28.,
                    330.,
                    INK,
                );
                self.mid(
                    g.tr("A  退出     B  取消", "A  Exit     B  Cancel"),
                    cx,
                    264.,
                    20.,
                    330.,
                    INK,
                );
            }
            Screen::Pause => {
                let items = g.pause_items();
                let h = 107. + items.len() as f32 * 46.;
                let y = (480. - h) / 2.;
                self.card(cx - 171., y, 342., h, PAPER);
                self.mid(g.tr("暂停", "PAUSED"), cx, y + 31., 28., 300., INK);
                for (i, name) in items.iter().enumerate() {
                    let focus = g.focus == i;
                    let yy = y + 60. + i as f32 * 46.;
                    if focus {
                        self.boxy(cx - 151., yy, 302., 41., 10., INK)
                    }
                    self.mid(
                        name,
                        cx,
                        yy + 20.,
                        21.,
                        286.,
                        if focus { GOLD } else { INK },
                    );
                }
                self.mid(
                    g.tr("A  确认     B  继续", "A  Select     B  Resume"),
                    cx,
                    y + h - 24.,
                    16.,
                    300.,
                    SLATE,
                )
            }
            Screen::Results => {
                let winner = g.round.winner.unwrap();
                let c = palette(&g.round, winner);
                for i in 0..30 {
                    let ox = (i as f32 * 91.3 + g.age.sin() * 11.) % self.w;
                    let oy = (i as f32 * 57. + g.age * 59.) % 480.;
                    if i % 5 == 0 {
                        self.star(ox, oy, 10., GOLD)
                    } else {
                        self.fill(ox, oy, 5., 10., COLORS[i % 5])
                    }
                }
                let y = 114. + (g.age * 14.).cos() * 13. * (-g.age * 8.).exp();
                self.card(cx - 201., y, 402., 256., PAPER);
                self.dot(cx, y, 40., INK);
                self.dot(cx, y, 36., GOLD);
                self.star(cx, y, 29., INK);
                self.star(cx, y, 23., PAPER);
                let who = if g.mode == Mode::Solo {
                    if winner == 0 {
                        g.tr("你赢了！", "YOU WIN!").to_owned()
                    } else {
                        g.tr("电脑获胜", "CPU WINS").to_owned()
                    }
                } else {
                    format!("{} {}", g.label(winner), g.tr("获胜！", "WINS!"))
                };
                self.mid(&who, cx, y + 75., 42., 368., INK);
                self.boxy(cx - 126., y + 108., 252., 34., 8., INK);
                self.dot(cx - 105., y + 125., 9., c);
                let detail = if g.mode == Mode::Party {
                    if g.cn {
                        format!(
                            "吞掉 {} 人    净赢 {} 金币",
                            g.round.teams[winner].eaten, g.table.delta[winner]
                        )
                    } else {
                        format!(
                            "{} eaten   +{} coins",
                            g.round.teams[winner].eaten, g.table.delta[winner]
                        )
                    }
                } else {
                    format!(
                        "{}    {:.1}s",
                        g.tr("吞掉对方主球", "Rival eaten"),
                        g.round.tick as f32 / TPS as f32
                    )
                };
                self.mid(&detail, cx + 11., y + 125., 19., 206., PAPER);
                self.boxy(cx - 157., y + 160., 314., 43., 9., GOLD);
                self.mid(
                    if g.mode == Mode::Lab {
                        g.tr("A  重播本局", "A  Replay")
                    } else {
                        g.tr("A  再来一局", "A  Play again")
                    },
                    cx,
                    y + 181.,
                    23.,
                    277.,
                    INK,
                );
                let extra = match g.mode {
                    Mode::Lab => g.tr(
                        "X  换一局    Y  看反杀    B  返回",
                        "X  New   Y  Comeback   B  Menu",
                    ),
                    Mode::Party => g.tr("B  调整玩家和金币", "B  Edit table and coins"),
                    Mode::Solo => g.tr("B  返回主菜单", "B  Main menu"),
                };
                self.mid(extra, cx, y + 230., 18., 366., INK);
            }
            _ => {}
        }
    }
}
