mod audio;
#[cfg(not(target_os = "emscripten"))]
mod gallery;
mod game;
mod sim;
mod ui;

use audio::Audio;
use game::{Game, Screen};
use gizlet_device_input::{Button, Input, InputConfig};
use raylib_sys as rl;
#[cfg(target_os = "emscripten")]
use std::ffi::CString;
use ui::Graphics;

const DEVICE: bool = cfg!(all(feature = "gizlet-os", target_os = "linux"));
const WEB: bool = cfg!(target_os = "emscripten");

#[cfg(target_os = "emscripten")]
extern "C" {
    fn emscripten_run_script_int(code: *const std::ffi::c_char) -> i32;
    fn emscripten_set_main_loop_arg(
        cb: extern "C" fn(*mut std::ffi::c_void),
        p: *mut std::ffi::c_void,
        fps: i32,
        simulate: i32,
    );
}
#[cfg(target_os = "emscripten")]
fn js(code: &str) -> i32 {
    unsafe { emscripten_run_script_int(CString::new(code).unwrap().as_ptr()) }
}
#[cfg(target_os = "emscripten")]
fn viewport() -> (i32, i32) {
    (
        js("gizletViewport.pixelWidth||640").max(1),
        js("gizletViewport.pixelHeight||480").max(1),
    )
}
#[cfg(not(target_os = "emscripten"))]
fn settings_file() -> std::path::PathBuf {
    std::env::var_os("GIZLET_SAVE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "target/save".into())
        .join("marble.v1")
}
fn settings() -> (bool, bool) {
    #[cfg(not(target_os = "emscripten"))]
    let (cn, saved) = (
        std::env::var("GIZLET_LANG")
            .or_else(|_| std::env::var("LANG"))
            .is_ok_and(|s| s.starts_with("zh")),
        std::fs::read_to_string(settings_file())
            .ok()
            .and_then(|s| s.trim().parse::<i32>().ok())
            .unwrap_or(-1),
    );
    #[cfg(target_os="emscripten")]
    let (cn,saved)=(js("navigator.language.startsWith('zh')?1:0")==1,
        js("(()=>{try{return Number(gizletInput.storage.getItem('marble.v1')??-1)}catch{return -1}})()"));
    if (0..=3).contains(&saved) {
        (saved & 1 != 0, saved & 2 != 0)
    } else {
        (cn, true)
    }
}
fn save(g: &Game) {
    let flags = g.cn as u8 + 2 * g.sound as u8;
    #[cfg(target_os="emscripten")]
    js(&format!("(()=>{{try{{gizletInput.storage.setItem('marble.v1','{flags}');return 1}}catch{{return 0}}}})()"));
    #[cfg(not(target_os = "emscripten"))]
    {
        let path = settings_file();
        let tmp = path.with_extension("tmp");
        if let Err(e) = std::fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| std::fs::write(&tmp, flags.to_string()))
            .and_then(|_| std::fs::rename(tmp, path))
        {
            eprintln!("Settings: {e}")
        }
    }
}
struct Engine {
    game: Game,
    input: Input,
    audio: Audio,
    graphics: Graphics,
    held: [bool; 16],
    repeat: [f64; 4],
    prev: f64,
    #[cfg(target_os = "emscripten")]
    published: &'static str,
}
impl Engine {
    fn new(graphics: Graphics) -> Self {
        let mut cfg = InputConfig::load_mapping();
        let swap = std::env::var("GIZLET_SWAP_AB").as_deref() == Ok("1") && !cfg.from_file;
        cfg.swap_ab(swap);
        let (cn, on) = settings();
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u32;
        Self {
            game: Game::new(seed, cn, on),
            input: Input::new(cfg),
            audio: Audio::new(),
            graphics,
            held: [false; 16],
            repeat: [0.; 4],
            prev: unsafe { rl::GetTime() },
            #[cfg(target_os = "emscripten")]
            published: "",
        }
    }
    fn frame(&mut self) {
        #[cfg(target_os = "emscripten")]
        let active = {
            let (w, h) = viewport();
            unsafe {
                if (w, h) != (rl::GetScreenWidth(), rl::GetScreenHeight()) {
                    rl::SetWindowSize(w, h);
                }
            }
            js("gizletInput.active()?1:0") == 1
        };
        #[cfg(not(target_os = "emscripten"))]
        let active = DEVICE || unsafe { rl::IsWindowFocused() };
        let now = unsafe { rl::GetTime() };
        let dt = (now - self.prev).clamp(0., 0.1) as f32;
        self.prev = now;
        let frame = self.input.read(now);
        let (x, y) = frame.mapped.sticks[0];
        let g = &mut self.game;
        let before = g.screen;
        let was_on = g.sound;
        for b in Button::ALL {
            let i = b as usize;
            let down = frame.active(b)
                || match b {
                    Button::Left => x < -0.55,
                    Button::Right => x > 0.55,
                    Button::Up => y < -0.55,
                    Button::Down => y > 0.55,
                    _ => false,
                };
            let mut hit = down && !self.held[i];
            self.held[i] = down;
            if i < 4 && down {
                if hit {
                    self.repeat[i] = now + 0.42
                } else if now >= self.repeat[i] {
                    hit = true;
                    self.repeat[i] = now + 0.15;
                }
            }
            if hit && active && before == g.screen {
                g.press(b);
            }
        }
        if active {
            g.advance(dt)
        } else {
            g.suspend()
        }
        if g.dirty {
            g.dirty = false;
            save(g)
        }
        if (was_on && !g.sound)
            || (matches!(g.screen, Screen::Pause | Screen::Home) && before != g.screen)
        {
            self.audio.stop();
        }
        for cue in g.cues.drain(..) {
            if active && g.sound {
                self.audio.play(cue)
            }
        }
        #[cfg(target_os = "emscripten")]
        if g.state() != self.published {
            self.published = g.state();
            js(&format!("globalThis.marbleState='{}';0", self.published));
        }
        unsafe {
            rl::BeginDrawing();
            self.graphics
                .draw(g, rl::GetScreenWidth().max(1), rl::GetScreenHeight().max(1));
            rl::EndDrawing();
        }
    }
}
#[cfg(target_os = "emscripten")]
extern "C" fn step(ptr: *mut std::ffi::c_void) {
    unsafe { (*ptr.cast::<Engine>()).frame() }
}

fn main() {
    use rl::ConfigFlags as F;
    let capture = std::env::var_os("MARBLE_CAPTURE");
    let flags = if WEB {
        0
    } else if DEVICE {
        F::FLAG_VSYNC_HINT as u32
    } else if capture.is_some() {
        F::FLAG_WINDOW_HIDDEN as u32
    } else {
        F::FLAG_WINDOW_RESIZABLE as u32 | F::FLAG_WINDOW_HIGHDPI as u32 | F::FLAG_VSYNC_HINT as u32
    };
    #[cfg(target_os = "emscripten")]
    let (w, h) = viewport();
    #[cfg(not(target_os = "emscripten"))]
    let (w, h) = if DEVICE { (0, 0) } else { (960, 720) };
    unsafe {
        rl::SetTraceLogLevel(rl::TraceLogLevel::LOG_WARNING as i32);
        rl::SetConfigFlags(flags);
        rl::InitWindow(w, h, c"Marble Flip".as_ptr());
        assert!(rl::IsWindowReady(), "Graphics initialization failed");
        rl::SetExitKey(0);
        if !WEB {
            rl::SetTargetFPS(60);
        }
    }
    let graphics = Graphics::new();
    #[cfg(target_os = "emscripten")]
    unsafe {
        let engine = Box::new(Engine::new(graphics));
        emscripten_set_main_loop_arg(step, Box::into_raw(engine).cast(), 0, 0);
    }
    #[cfg(not(target_os = "emscripten"))]
    {
        if let Some(dir) = capture {
            gallery::run(graphics, dir.into());
        } else {
            let mut engine = Engine::new(graphics);
            let mut frames = std::env::var("MARBLE_FRAMES")
                .ok()
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(u64::MAX);
            while !engine.game.quit && !unsafe { rl::WindowShouldClose() } && frames > 0 {
                engine.frame();
                frames -= 1;
            }
        }
        unsafe { rl::CloseWindow() }
    }
}
