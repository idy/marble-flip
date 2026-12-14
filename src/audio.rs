//! Original short effects synthesized once per device session. Frequencies glide
//! exponentially and the tail falls away before the next busy burst of rebounds.
use crate::sim::Event;
use raylib_sys as rl;

#[derive(Debug, Clone, Copy)]
pub enum Cue {
    Move,
    Confirm,
    Start,
    Back,
    Game(Event),
    Win,
    Lose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clip {
    Move,
    Confirm,
    Start,
    Back,
    Wall,
    Tile,
    Bolt,
    Giant,
    Split,
    Eat,
    Win,
    Lose,
}

const CLIPS: [Clip; 12] = [
    Clip::Move,
    Clip::Confirm,
    Clip::Start,
    Clip::Back,
    Clip::Wall,
    Clip::Tile,
    Clip::Bolt,
    Clip::Giant,
    Clip::Split,
    Clip::Eat,
    Clip::Win,
    Clip::Lose,
];
const RATE: u32 = 24_000;

fn synthesize(clip: Clip) -> Vec<f32> {
    use std::f32::consts::TAU;
    let mut pcm = Vec::new();
    let mut tone = |start_hz: f32, end_hz: f32, ms: usize, peak: f32, delay: usize| {
        let count = ms * RATE as usize / 1000;
        let start = delay * RATE as usize / 1000;
        let attack = 6 * RATE as usize / 1000;
        let bend = count * 29 / 100;
        let glide = (end_hz / start_hz).powf(1.0 / bend as f32);
        let tail = 0.91_f32.powf(1.0 / (count - bend) as f32);
        let fall = (0.0001 / peak).powf(1.0 / (count - attack) as f32);
        let mut freq = start_hz;
        let mut gain = peak;
        let mut phase = 0.0_f32;
        pcm.resize(pcm.len().max(start + count), 0.0);
        for (i, out) in pcm[start..start + count].iter_mut().enumerate() {
            let amp = if i < attack {
                peak * i as f32 / attack as f32
            } else {
                gain *= fall;
                gain
            };
            *out += phase.sin() * amp;
            phase += TAU * freq / RATE as f32;
            if phase > TAU {
                phase -= TAU;
            }
            freq *= if i < bend { glide } else { tail };
        }
    };
    match clip {
        Clip::Move => tone(420., 490., 61, 0.085, 0),
        Clip::Confirm => tone(340., 610., 105, 0.125, 0),
        Clip::Back => tone(480., 270., 108, 0.11, 0),
        Clip::Start => {
            tone(294., 392., 110, 0.11, 0);
            tone(392., 660., 150, 0.12, 75);
        }
        Clip::Wall => tone(295., 154., 83, 0.105, 0),
        Clip::Tile => tone(265., 570., 95, 0.16, 0),
        Clip::Bolt => {
            tone(340., 890., 140, 0.12, 0);
            tone(660., 1190., 120, 0.085, 64);
        }
        Clip::Giant => {
            tone(520., 138., 240, 0.17, 0);
            tone(258., 94., 230, 0.10, 55);
        }
        Clip::Split => {
            for (i, f) in [392., 494., 659.].into_iter().enumerate() {
                tone(f * 0.64, f * 1.18, 120, 0.13, i * 57);
            }
        }
        Clip::Eat => {
            tone(610., 160., 220, 0.15, 0);
            tone(290., 95., 260, 0.17, 105);
            tone(320., 740., 140, 0.11, 290);
        }
        Clip::Win => {
            for (i, f) in [392., 494., 587., 784.].into_iter().enumerate() {
                tone(f * 0.95, f, if i == 3 { 470 } else { 190 }, 0.135, i * 92);
            }
        }
        Clip::Lose => {
            tone(490., 392., 185, 0.11, 0);
            tone(330., 262., 220, 0.12, 115);
            tone(240., 164., 370, 0.105, 270);
        }
    }
    pcm
}

#[derive(Default)]
struct Gate {
    next_hit: f64,
    next_wall: f64,
    next_item: f64,
    variation: usize,
}

struct Voice {
    clip: Clip,
    pan: f32,
    pitch: f32,
    priority: bool,
}

impl Gate {
    fn route(&mut self, cue: Cue, now: f64) -> Option<Voice> {
        let mut pitch = 1.;
        let mut priority = false;
        let (clip, x) = match cue {
            Cue::Game(Event::Tile(id, x) | Event::Wall(id, x)) => {
                let wall = matches!(cue, Cue::Game(Event::Wall(..)));
                if now < self.next_hit || (wall && now < self.next_wall) {
                    return None;
                }
                self.next_hit = now + if wall { 0.023 } else { 0.042 };
                self.next_wall = now + 0.074;
                pitch = [1., 1.25, 1.5, 1.125, 1.375][id % 5]
                    * [1., 1.06, 0.93, 1.12, 0.97][self.variation];
                self.variation = (self.variation + 1) % 5;
                (if wall { Clip::Wall } else { Clip::Tile }, x)
            }
            Cue::Game(Event::Item(kind, x)) => {
                if now < self.next_item {
                    return None;
                }
                self.next_item = now + 0.085;
                self.next_hit = now + 0.115;
                self.next_wall = self.next_hit;
                (*[Clip::Bolt, Clip::Giant, Clip::Split].get(kind)?, x)
            }
            other => {
                priority = true;
                self.next_hit = now + 0.14;
                self.next_wall = self.next_hit;
                self.next_item = now;
                match other {
                    Cue::Game(Event::Eat(x)) => (Clip::Eat, x),
                    Cue::Move => (Clip::Move, 0.5),
                    Cue::Confirm => (Clip::Confirm, 0.5),
                    Cue::Start => (Clip::Start, 0.5),
                    Cue::Back => (Clip::Back, 0.5),
                    Cue::Win => (Clip::Win, 0.5),
                    Cue::Lose => (Clip::Lose, 0.5),
                    Cue::Game(_) => unreachable!(),
                }
            }
        };
        Some(Voice {
            clip,
            pan: (x - 0.5) * 0.85,
            pitch,
            priority,
        })
    }
}

// Each pool owns all its independent Sound handles. No allocation or PCM
// synthesis takes place on a bounce.
struct Pool {
    voices: Vec<rl::Sound>,
    index: usize,
}

impl Pool {
    fn new(clip: Clip) -> Self {
        let mut pcm = synthesize(clip);
        let wave = rl::Wave {
            frameCount: pcm.len() as u32,
            sampleRate: RATE,
            sampleSize: 32,
            channels: 1,
            data: pcm.as_mut_ptr().cast(),
        };
        let count = if matches!(clip, Clip::Tile | Clip::Wall) {
            3
        } else {
            1
        };
        let mut voices = Vec::with_capacity(count);
        for _ in 0..count {
            // SAFETY: LoadSoundFromWave synchronously copies our live mono f32
            // slice into its own buffer. The borrowed Wave is never unloaded.
            unsafe {
                let sound = rl::LoadSoundFromWave(wave);
                if rl::IsSoundValid(sound) {
                    voices.push(sound);
                } else if !sound.stream.buffer.is_null() {
                    rl::UnloadSound(sound);
                }
            }
        }
        Self { voices, index: 0 }
    }
    fn play(&mut self, v: Voice) {
        if self.voices.is_empty() {
            return;
        }
        let sound = self.voices[self.index];
        self.index = (self.index + 1) % self.voices.len();
        // SAFETY: these handles live until the bank closes on this thread.
        unsafe {
            rl::SetSoundPan(sound, v.pan);
            rl::SetSoundPitch(sound, v.pitch);
            rl::PlaySound(sound);
        }
    }
}

struct Bank {
    owns_device: bool,
    pools: Vec<Pool>,
}

impl Bank {
    fn open() -> Self {
        // SAFETY: only the audio owner ever initializes or shuts down raudio.
        let owns_device = unsafe {
            if rl::IsAudioDeviceReady() {
                false
            } else {
                rl::InitAudioDevice();
                if !rl::IsAudioDeviceReady() {
                    return Self {
                        owns_device: false,
                        pools: Vec::new(),
                    };
                }
                true
            }
        };
        Self {
            owns_device,
            pools: CLIPS.into_iter().map(Pool::new).collect(),
        }
    }
    fn stop(&self) {
        for pool in &self.pools {
            for sound in &pool.voices {
                unsafe {
                    rl::StopSound(*sound);
                }
            }
        }
    }
    fn play(&mut self, v: Voice) {
        if v.priority {
            self.stop();
        }
        if let Some(pool) = self.pools.get_mut(v.clip as usize) {
            pool.play(v);
        }
    }
}

impl Drop for Bank {
    fn drop(&mut self) {
        self.stop();
        for pool in &mut self.pools {
            for sound in pool.voices.drain(..) {
                unsafe {
                    rl::UnloadSound(sound);
                }
            }
        }
        if self.owns_device {
            unsafe {
                rl::CloseAudioDevice();
            }
        }
    }
}

#[cfg(not(target_os = "emscripten"))]
mod output {
    use super::{Bank, Voice};
    use std::{sync::mpsc, thread, time::Duration};

    pub struct Output {
        tx: Option<mpsc::Sender<Option<Voice>>>,
        worker: Option<thread::JoinHandle<()>>,
    }

    impl Output {
        pub fn new() -> Self {
            let (tx, rx) = mpsc::channel();
            // Opening ALSA can take multiple frames on-device. Keep all raylib
            // audio handles local to this worker, including the idle shutdown.
            let worker = thread::Builder::new()
                .name("marble-audio".into())
                .spawn(move || {
                    let mut bank: Option<Bank> = None;
                    loop {
                        match rx.recv_timeout(Duration::from_secs(8)) {
                            Ok(Some(v)) => bank.get_or_insert_with(Bank::open).play(v),
                            Ok(None) => {
                                if let Some(b) = &bank {
                                    b.stop()
                                }
                            }
                            Err(mpsc::RecvTimeoutError::Timeout) => bank = None,
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    }
                })
                .ok();
            Self {
                tx: Some(tx),
                worker,
            }
        }
        pub fn send(&mut self, voice: Option<Voice>) {
            if let Some(tx) = &self.tx {
                let _ = tx.send(voice);
            }
        }
    }

    impl Drop for Output {
        fn drop(&mut self) {
            self.tx.take();
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }
}

#[cfg(target_os = "emscripten")]
mod output {
    use super::{Bank, Voice};

    pub struct Output(Bank);
    impl Output {
        pub fn new() -> Self {
            Self(Bank::open())
        }
        pub fn send(&mut self, voice: Option<Voice>) {
            if let Some(v) = voice {
                self.0.play(v);
            } else {
                self.0.stop();
            }
        }
    }
}

pub struct Audio {
    gate: Gate,
    output: output::Output,
}

impl Audio {
    pub fn new() -> Self {
        Self {
            gate: Gate::default(),
            output: output::Output::new(),
        }
    }
    pub fn play(&mut self, cue: Cue) {
        // The application owns a live raylib window throughout this call.
        let now = unsafe { rl::GetTime() };
        if let Some(v) = self.gate.route(cue, now) {
            self.output.send(Some(v));
        }
    }
    pub fn stop(&mut self) {
        self.gate = Gate::default();
        self.output.send(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_shots_have_heads_tails_and_headroom() {
        for (i, clip) in CLIPS.iter().copied().enumerate() {
            assert_eq!(i, clip as usize);
            let pcm = synthesize(clip);
            assert_eq!(pcm[0], 0.);
            assert!(pcm.last().unwrap().abs() < 0.001);
            assert!(pcm.iter().all(|v| v.is_finite() && v.abs() < 0.32));
            assert!(pcm.iter().any(|v| v.abs() > 0.05));
        }
    }

    #[test]
    fn dense_hits_yield_to_pickups_and_bites() {
        let mut gate = Gate::default();
        let wall = Cue::Game(Event::Wall(4, 0.));
        let tile = Cue::Game(Event::Tile(2, 1.));
        let split = Cue::Game(Event::Item(2, 0.5));
        assert!(gate.route(wall, 0.).unwrap().pan < 0.);
        assert!(gate.route(wall, 0.03).is_none());
        assert!(gate.route(tile, 0.03).unwrap().pan > 0.);
        assert_eq!(gate.route(split, 0.03).unwrap().clip, Clip::Split);
        assert!(gate.route(split, 0.04).is_none());
        assert!(gate.route(tile, 0.13).is_none());
        assert!(
            gate.route(Cue::Game(Event::Eat(0.5)), 0.13)
                .unwrap()
                .priority
        );
        assert!(gate.route(wall, 0.2).is_none());
        assert!(gate.route(tile, 0.3).is_some());
    }
}
