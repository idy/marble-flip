//! Controller-driven game flow, table accounting and replay. No wall-clock win conditions.
use crate::{
    audio::Cue,
    sim::{Round, TPS},
};
use gizlet_device_input::Button;
use Button::*;

pub const SAMPLE: u32 = 994279;
pub const SPEEDS: [f32; 4] = [0.5, 1., 2., 4.];

#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum Screen {
    Home,
    Lobby,
    Play,
    Pause,
    Results,
    Help,
    Exit,
}
#[derive(PartialEq, Eq, Debug, Clone, Copy)]
pub enum Mode {
    Solo,
    Party,
    Lab,
}

#[derive(Debug, Clone, Copy)]
struct Action {
    tick: u32,
    id: usize,
    kind: usize,
}

#[derive(Debug)]
pub struct Table {
    pub count: usize,
    pub coins: u16,
    pub wallets: [u16; 5],
    pub pool: u16,
    pub delta: [i16; 5],
    locked: bool,
}
impl Default for Table {
    fn default() -> Self {
        Self {
            count: 2,
            coins: 1,
            wallets: [10; 5],
            pool: 0,
            delta: [0; 5],
            locked: false,
        }
    }
}
impl Table {
    pub fn limit(&self) -> u16 {
        self.wallets[..self.count]
            .iter()
            .copied()
            .min()
            .unwrap_or(0)
            .min(2)
    }
    fn deal(&mut self) -> bool {
        if self.locked || self.coins > self.limit() {
            return false;
        }
        self.delta.fill(0);
        self.locked = true;
        self.pool = self.coins * self.count as u16;
        for w in &mut self.wallets[..self.count] {
            *w -= self.coins;
        }
        true
    }
    fn finish(&mut self, winner: Option<usize>) {
        if !self.locked {
            return;
        }
        for i in 0..self.count {
            let payout = match winner {
                Some(w) if w == i => self.pool,
                Some(_) => 0,
                None => self.coins,
            };
            self.wallets[i] += payout;
            self.delta[i] = payout as i16 - self.coins as i16;
        }
        self.pool = 0;
        self.locked = false;
        debug_assert_eq!(self.wallets.iter().sum::<u16>(), 50);
    }
}

pub struct Game {
    pub screen: Screen,
    pub mode: Mode,
    pub focus: usize,
    pub home: usize,
    pub cn: bool,
    pub sound: bool,
    pub quit: bool,
    pub dirty: bool,
    pub table: Table,
    pub round: Round,
    pub used: [[bool; 3]; 2],
    pub side: usize,
    pub speed: usize,
    pub time: f32,
    pub age: f32,
    pub cues: Vec<Cue>,
    pub seed: u32,
    pub lab_len: u32,
    tape: Vec<Action>,
    rng: u32,
    credit: f64,
}
impl Game {
    pub fn new(seed: u32, cn: bool, sound: bool) -> Self {
        Self {
            screen: Screen::Home,
            mode: Mode::Solo,
            focus: 0,
            home: 0,
            cn,
            sound,
            quit: false,
            dirty: false,
            table: Table::default(),
            round: Round::new(2, SAMPLE, true),
            used: [[false; 3]; 2],
            side: 0,
            speed: 1,
            time: 0.,
            age: 0.,
            cues: Vec::new(),
            seed: SAMPLE,
            lab_len: 0,
            tape: Vec::new(),
            rng: seed.max(1),
            credit: 0.,
        }
    }
    pub fn tr<'a>(&self, zh: &'a str, en: &'a str) -> &'a str {
        if self.cn {
            zh
        } else {
            en
        }
    }
    #[cfg(target_os = "emscripten")]
    pub fn state(&self) -> &'static str {
        match self.screen {
            Screen::Home => "home",
            Screen::Lobby => "lobby",
            Screen::Help => "help",
            Screen::Exit => "exit",
            Screen::Play => match self.mode {
                Mode::Solo => "solo",
                Mode::Party => "party",
                Mode::Lab => "lab",
            },
            Screen::Pause => "pause",
            Screen::Results => "results",
        }
    }
    pub fn label(&self, id: usize) -> &'static str {
        match self.mode {
            Mode::Party => ["1P", "2P", "3P", "4P", "5P"][id],
            Mode::Solo => [self.tr("你", "YOU"), self.tr("电脑", "CPU")][id],
            Mode::Lab => [self.tr("奶油", "Cream"), self.tr("午夜", "Midnight")][id],
        }
    }
    pub fn item(&self, i: usize) -> &'static str {
        [
            self.tr("闪电", "Bolt"),
            self.tr("巨化", "Giant"),
            self.tr("分身", "Split"),
        ][i]
    }
    fn random(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }
    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.age = 0.;
        self.focus = 0;
        self.credit = 0.;
    }
    fn return_home(&mut self) {
        self.table = Table::default();
        self.go(Screen::Home);
        self.cues.push(Cue::Back);
    }
    fn fresh_board(&mut self) {
        self.seed = self.random();
        self.round = Round::new(
            if self.mode == Mode::Solo {
                2
            } else {
                self.table.count
            },
            self.seed,
            false,
        );
    }
    fn lobby(&mut self) {
        self.mode = Mode::Party;
        if self.table.coins > self.table.limit() {
            self.table.coins = 0;
        }
        self.fresh_board();
        self.go(Screen::Lobby);
    }
    fn start(&mut self) {
        if self.mode == Mode::Party {
            if !self.table.deal() {
                return;
            }
        } else {
            self.mode = Mode::Solo;
            self.used = [[false; 3]; 2];
            self.fresh_board();
        }
        self.go(Screen::Play);
        self.cues.push(Cue::Start);
    }
    fn new_lab(&mut self, seed: u32, at: u32) {
        self.mode = Mode::Lab;
        self.seed = seed;
        self.tape.clear();
        self.side = 0;
        self.lab_len = self.replay(u32::MAX).tick;
        self.seek(at);
    }
    fn replay(&self, to: u32) -> Round {
        let mut g = Round::new(2, self.seed, true);
        let mut actions = self.tape.iter().peekable();
        loop {
            while let Some(cmd) = actions.next_if(|cmd| cmd.tick == g.tick) {
                g.grant(cmd.id, cmd.kind);
            }
            if g.done || g.tick >= to {
                break;
            }
            g.step();
        }
        g
    }
    fn seek(&mut self, to: u32) {
        self.round = self.replay(to);
        self.go(if self.round.done {
            Screen::Results
        } else {
            Screen::Play
        });
    }
    fn card(&mut self, id: usize, kind: usize) {
        let lab = self.mode == Mode::Lab;
        if self.mode == Mode::Party || (!lab && self.used[id][kind]) {
            return;
        }
        if !self.round.grant(id, kind) {
            return;
        }
        if let Some(event) = self.round.events.last() {
            self.cues.push(Cue::Game(*event))
        }
        if lab {
            let tick = self.round.tick;
            self.tape.retain(|a| a.tick <= tick);
            self.tape.push(Action { tick, id, kind });
            self.lab_len = self.replay(u32::MAX).tick;
        } else {
            self.used[id][kind] = true;
        }
    }
    fn cpu(&mut self) {
        let behind = self.round.scores[1] < self.round.scores[0];
        let thresholds = if behind { [5, 14, 10] } else { [8, 20, 16] };
        for i in [0, 2, 1] {
            if !self.used[1][i]
                && self.round.tick >= thresholds[i] * TPS
                && self.round.teams[1].until[i] <= self.round.tick
            {
                self.card(1, i);
                break;
            }
        }
    }
    pub fn tick(&mut self) {
        if self.screen != Screen::Play {
            return;
        }
        if self.mode == Mode::Solo && self.round.meals.is_empty() {
            self.cpu();
        }
        self.round.step();
        if self.mode == Mode::Lab {
            for a in &self.tape {
                if a.tick == self.round.tick {
                    self.round.grant(a.id, a.kind);
                }
            }
        }
        self.cues
            .extend(self.round.events.iter().copied().map(Cue::Game));
        if self.round.done {
            let winner = self.round.winner.expect("a survivor ends the round");
            if self.mode == Mode::Party {
                self.table.finish(Some(winner));
            }
            self.go(Screen::Results);
            self.cues.push(if self.mode == Mode::Solo && winner != 0 {
                Cue::Lose
            } else {
                Cue::Win
            });
        }
    }
    pub fn advance(&mut self, dt: f32) {
        self.time += dt;
        self.age += dt;
        if self.screen != Screen::Play {
            return;
        }
        self.credit += f64::from(dt) * f64::from(SPEEDS[self.speed]) * f64::from(TPS);
        while self.credit >= 1. && self.screen == Screen::Play {
            self.credit -= 1.;
            self.tick();
        }
    }
    pub fn suspend(&mut self) {
        if self.screen == Screen::Play {
            self.go(Screen::Pause);
        }
    }
    fn adjust_players(&mut self, step: isize) {
        let n = self.table.count.saturating_add_signed(step).clamp(2, 5);
        if n != self.table.count {
            self.table.count = n;
            if self.table.coins > self.table.limit() {
                self.table.coins = 0;
            }
            self.fresh_board();
            self.cues.push(Cue::Move);
        }
    }
    fn toggle_sound(&mut self) {
        self.sound = !self.sound;
        self.dirty = true;
        if self.sound {
            self.cues.push(Cue::Confirm)
        }
    }
    pub fn pause_items(&self) -> Vec<&'static str> {
        let mut list = vec![
            self.tr("继续", "Resume"),
            if self.sound {
                self.tr("音效：开", "Sound on")
            } else {
                self.tr("音效：关", "Sound off")
            },
        ];
        if self.mode == Mode::Lab {
            list.extend([
                self.tr("重播本局", "Replay"),
                self.tr("换一局", "New duel"),
                self.tr("看反杀示范", "Comeback demo"),
            ]);
        } else if self.mode == Mode::Party && self.round.winner.is_none() {
            list.push(self.tr("退还金币，返回本桌", "Refund & edit table"));
        } else if self.mode == Mode::Solo {
            list.push(self.tr("重新挑战", "Restart"));
        }
        list.push(self.tr("返回主菜单", "Main menu"));
        list
    }
    fn pause_select(&mut self) {
        match self.focus {
            0 => self.go(Screen::Play),
            1 => self.toggle_sound(),
            2 if self.mode == Mode::Lab => self.seek(0),
            3 if self.mode == Mode::Lab => {
                let seed = self.random();
                self.new_lab(seed, 0)
            }
            4 if self.mode == Mode::Lab => self.new_lab(SAMPLE, 12 * TPS),
            2 if self.mode == Mode::Party && self.round.winner.is_none() => {
                self.table.finish(None);
                self.lobby();
            }
            2 if self.mode == Mode::Solo => self.start(),
            _ => self.return_home(),
        }
    }
    pub fn press(&mut self, b: Button) {
        if b == Select {
            self.cn = !self.cn;
            self.dirty = true;
            self.cues.push(Cue::Move);
            return;
        }
        let step = if matches!(b, Left | Up | L1) { -1 } else { 1 };
        let next = |n: usize, len: usize| (n as isize + step).rem_euclid(len as isize) as usize;
        match self.screen {
            Screen::Home => match b {
                Up | Down | Left | Right => {
                    self.home = next(self.home, 4);
                    self.cues.push(Cue::Move)
                }
                A | Start => {
                    self.speed = 1;
                    match self.home {
                        0 => {
                            self.mode = Mode::Solo;
                            self.start()
                        }
                        1 => {
                            self.lobby();
                            self.cues.push(Cue::Confirm)
                        }
                        2 => {
                            self.new_lab(SAMPLE, 0);
                            self.cues.push(Cue::Confirm)
                        }
                        _ => {
                            self.go(Screen::Help);
                            self.cues.push(Cue::Confirm)
                        }
                    }
                }
                Y => self.toggle_sound(),
                B if !cfg!(target_os = "emscripten") => self.go(Screen::Exit),
                _ => (),
            },
            Screen::Help => {
                if matches!(b, A | B | Start) {
                    self.return_home()
                }
            }
            Screen::Exit => match b {
                B => self.return_home(),
                A => self.quit = true,
                _ => (),
            },
            Screen::Lobby => match b {
                B => self.return_home(),
                Up | Down => {
                    self.focus = next(self.focus, 3);
                    self.cues.push(Cue::Move)
                }
                L1 | R1 => self.adjust_players(step),
                Left | Right if self.focus == 0 => self.adjust_players(step),
                Left | Right if self.focus == 1 => {
                    self.table.coins =
                        next(self.table.coins as usize, self.table.limit() as usize + 1) as u16;
                    self.cues.push(Cue::Move)
                }
                A if self.focus < 2 => {
                    self.focus += 1;
                    self.cues.push(Cue::Confirm)
                }
                A | Start => self.start(),
                _ => (),
            },
            Screen::Play => match b {
                Start | B => self.suspend(),
                L1 | R1 => {
                    self.speed = self.speed.saturating_add_signed(step).min(3);
                    self.cues.push(Cue::Move)
                }
                Up | Down if self.mode == Mode::Lab => {
                    self.side ^= 1;
                    self.cues.push(Cue::Move)
                }
                Left | Right if self.mode == Mode::Lab => self.seek(
                    self.round
                        .tick
                        .saturating_add_signed(step as i32 * TPS as i32),
                ),
                A | X | Y if self.mode != Mode::Party => self.card(
                    if self.mode == Mode::Lab { self.side } else { 0 },
                    if b == A {
                        0
                    } else if b == X {
                        1
                    } else {
                        2
                    },
                ),
                _ => (),
            },
            Screen::Pause => match b {
                B | Start => self.go(Screen::Play),
                Up | Down => {
                    self.focus = next(self.focus, self.pause_items().len());
                    self.cues.push(Cue::Move)
                }
                A => self.pause_select(),
                _ => (),
            },
            Screen::Results => match b {
                Left if self.mode == Mode::Lab => {
                    self.seek(self.round.tick.saturating_sub(2 * TPS))
                }
                X if self.mode == Mode::Lab => {
                    let seed = self.random();
                    self.new_lab(seed, 0)
                }
                Y if self.mode == Mode::Lab => self.new_lab(SAMPLE, 12 * TPS),
                B if self.mode == Mode::Party => self.lobby(),
                B => self.return_home(),
                A | Start if self.age > 0.26 => match self.mode {
                    Mode::Solo => self.start(),
                    Mode::Party => {
                        self.lobby();
                        self.start()
                    }
                    Mode::Lab => self.seek(0),
                },
                _ => (),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn finish(g: &mut Game) {
        for _ in 0..120 * TPS {
            g.tick();
            if g.screen == Screen::Results {
                return;
            }
        }
        panic!("no survivor");
    }
    #[test]
    fn coins_follow_seats_and_settle_once() {
        let mut g = Game::new(42, true, false);
        for b in [Down, A, Right, Right, Right, Down, Right, Start] {
            g.press(b)
        }
        assert_eq!((g.table.pool, g.table.wallets), (10, [8; 5]));
        while g.round.living == 5 {
            g.tick()
        }
        for b in [B, Down, Down, A] {
            g.press(b)
        }
        assert_eq!(g.screen, Screen::Lobby);
        assert_eq!(g.table.wallets, [10; 5]);
        for _ in 0..12 {
            g.press(Start);
            assert_eq!(g.screen, Screen::Play);
            g.press(Start);
            let t = g.round.tick;
            g.advance(1.0);
            assert_eq!(t, g.round.tick);
            g.press(Start);
            finish(&mut g);
            let before = g.table.wallets;
            assert_eq!(before.iter().sum::<u16>(), 50);
            assert_eq!(
                g.table.delta[g.round.winner.unwrap()],
                g.table.coins as i16 * 4
            );
            g.press(A);
            g.table.finish(None);
            assert_eq!(g.table.wallets, before);
            g.press(B);
        }
        assert_eq!(g.table.coins, 0);
    }
    #[test]
    fn lab_records_manual_items_and_branches() {
        let mut g = Game::new(9, false, false);
        for b in [Down, Down, A, Down, Y, Y, A, X] {
            g.press(b)
        }
        assert_eq!(g.round.teams[1].balls.len(), 5);
        finish(&mut g);
        let first = g.round.clone();
        g.seek(0);
        finish(&mut g);
        assert_eq!(g.round, first);
        g.press(Y);
        assert_eq!((g.seed, g.round.tick), (SAMPLE, 1440));
        finish(&mut g);
        assert_eq!(g.round.winner, Some(1));
    }
    #[test]
    fn solo_cards_used_once_and_replenished() {
        let mut g = Game::new(1, true, true);
        g.press(A);
        for b in [A, X, Y] {
            g.press(b)
        }
        assert_eq!(g.used[0], [true; 3]);
        g.advance(0.5);
        g.press(A);
        assert_eq!(g.round.teams[0].until[0], 4 * TPS);
        finish(&mut g);
        g.advance(0.4);
        g.press(A);
        assert_eq!(g.used[0], [false; 3]);
    }
}
