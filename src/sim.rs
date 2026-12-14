//! Fixed-step simulation shared by the handheld, browser and replay viewer.
//! Tile coordinates use the top-left origin. Time is always counted in 120 Hz ticks.
use std::f64::consts::PI;

pub const TPS: u32 = 120;
pub const POWER: usize = 100;
pub const DURATION: [u32; 3] = [4 * TPS, 3 * TPS, 5 * TPS];
pub const BITE_TICKS: u32 = 96;
const SPEED: f64 = 13.5;
const BOLT: usize = 0;
const GIANT: usize = 1;
const SPLIT: usize = 2;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
    pub r: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ball {
    pub x: f64,
    pub y: f64,
    pub dx: f64,
    pub dy: f64,
    /// Physical radius, including the rim.
    pub r: f64,
    /// Oldest first. Trail radii exclude the rim.
    pub trail: Vec<Point>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Team {
    pub id: usize,
    pub alive: bool,
    pub power: usize,
    pub eaten: usize,
    /// Exclusive expiry ticks for Bolt, Giant and Split.
    pub until: [u32; 3],
    /// The first ball is the main ball. Eliminated teams have no balls.
    pub balls: Vec<Ball>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drop {
    pub x: f64,
    pub y: f64,
    pub kind: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pickup {
    pub id: usize,
    pub kind: usize,
    pub tick: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attack {
    pub from: usize,
    pub to: usize,
    pub tick: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meal {
    pub from: usize,
    pub to: usize,
    pub tick: u32,
    pub x: f64,
    pub y: f64,
    pub r: f64,
    pub vx: f64,
    pub vy: f64,
    pub vr: f64,
    pub tiles: Vec<usize>,
}

/// Bounce events carry a seat index, Item carries the power-up kind.
/// The final value is a horizontal position in 0..=1 for stereo playback.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Wall(usize, f32),
    Tile(usize, f32),
    Item(usize, f32),
    Eat(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    pub w: usize,
    pub h: usize,
    pub lab: bool,
    pub rim: f64,
    pub tick: u32,
    pub living: usize,
    /// Set on the final knockout. Settle the round once the animation ends (done).
    pub winner: Option<usize>,
    pub done: bool,
    pub scores: Vec<usize>,
    pub cells: Vec<usize>,
    pub flash: Vec<i32>,
    pub teams: Vec<Team>,
    pub drops: Vec<Drop>,
    pub latest: Option<Pickup>,
    pub hunt: Option<Attack>,
    pub history: Vec<Attack>,
    pub meals: Vec<Meal>,
    pub events: Vec<Event>,
    rng: Rng,
}

#[derive(Clone, Debug, PartialEq)]
struct Rng(u32);

impl Rng {
    // The same 32-bit LCG as the original design. Cosmetic effects never sample it.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(self.0) / 4_294_967_296.0
    }
}

enum Contact {
    Wall,
    Border(usize, usize),
}

impl Ball {
    fn new(x: f64, y: f64, angle: f64, r: f64) -> Self {
        Self {
            x,
            y,
            dx: angle.cos(),
            dy: angle.sin(),
            r,
            trail: Vec::with_capacity(14),
        }
    }

    fn distance(&self, other: &Ball) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    fn resize(&mut self, size: [f64; 2], giant: bool, w: usize, h: usize) {
        let target = size[giant as usize];
        if self.r == target {
            return;
        }
        let delta = (size[1] - size[0]) / 12.0;
        self.r += (target - self.r).clamp(-delta, delta);
        // Growth against a wall displaces the physical center, so all subsequent
        // movement, pickup checks, and rendering use exactly the same position.
        for (pos, velocity, span) in [
            (&mut self.x, &mut self.dx, w as f64),
            (&mut self.y, &mut self.dy, h as f64),
        ] {
            if *pos < self.r {
                *pos = self.r;
                *velocity = velocity.abs();
            } else if *pos > span - self.r {
                *pos = span - self.r;
                *velocity = -velocity.abs();
            }
        }
    }

    /// Resolve one axis, including the remaining motion after a wall reflection.
    /// Resolve X first. A tile painted on that impact can affect the Y response.
    fn sweep(
        &mut self,
        horizontal: bool,
        dist: f64,
        id: usize,
        w: usize,
        h: usize,
        cells: &[usize],
    ) -> Option<Contact> {
        let (pos, velocity, cross, size) = if horizontal {
            (&mut self.x, &mut self.dx, self.y as usize, w)
        } else {
            (&mut self.y, &mut self.dy, self.x as usize, h)
        };
        let next = *pos + *velocity * dist;
        let edge = size as f64 - self.r;
        let wall = next < self.r || next > edge;
        // The rim of a giant can hit a tile its center cannot reach.
        let at = if next < self.r {
            0
        } else if next > edge {
            size - 1
        } else {
            next as usize
        };
        let (x, y) = if horizontal { (at, cross) } else { (cross, at) };
        let enemy = cells[y * w + x] != id;
        if wall {
            *pos = 2.0 * next.clamp(self.r, edge) - next;
        } else if !enemy {
            *pos = next;
            return None;
        }
        if *velocity == 0.0 {
            return None;
        }
        *velocity = -*velocity;
        Some(if enemy {
            Contact::Border(x, y)
        } else {
            Contact::Wall
        })
    }
}

impl Round {
    pub fn new(n: usize, seed: u32, lab: bool) -> Self {
        assert!((2..=5).contains(&n) && (!lab || n == 2));
        let (w, h) = if lab { (18, 24) } else { (36, 20) };
        let mut game = Self {
            w,
            h,
            lab,
            rim: if lab { 0.025 } else { 0.09 },
            tick: 0,
            living: n,
            winner: None,
            done: false,
            cells: vec![0; w * h],
            flash: vec![-100; w * h],
            scores: Vec::with_capacity(n),
            teams: Vec::with_capacity(n),
            drops: Vec::with_capacity(n),
            latest: None,
            hunt: None,
            history: Vec::with_capacity(n - 1),
            meals: Vec::with_capacity(n - 1),
            events: Vec::with_capacity(4 * n),
            rng: Rng(seed),
        };
        let mut areas = match n {
            2 => vec![(0, 0, w / 2, h), (w / 2, 0, w / 2, h)],
            3 => vec![(0, 0, 12, 20), (12, 0, 24, 10), (12, 10, 24, 10)],
            4 => vec![
                (0, 0, 18, 10),
                (18, 0, 18, 10),
                (0, 10, 18, 10),
                (18, 10, 18, 10),
            ],
            _ => vec![
                (0, 0, 18, 8),
                (18, 0, 18, 8),
                (0, 8, 12, 12),
                (12, 8, 12, 12),
                (24, 8, 12, 12),
            ],
        };
        // Equal area, shuffled positions for asymmetric tables.
        if n == 3 || n == 5 {
            for i in (1..n).rev() {
                let j = (game.rng.next() * (i + 1) as f64) as usize;
                areas.swap(i, j);
            }
        }
        for (id, (x, y, width, height)) in areas.into_iter().enumerate() {
            for row in y..y + height {
                let start = row * w + x;
                game.cells[start..start + width].fill(id);
            }
            game.scores.push(width * height);
            let angle = (game.rng.next() * 4.0).floor() * PI / 2.0 + 0.32 + game.rng.next() * 0.93;
            let main = Ball::new(
                x as f64 + width as f64 / 2.0,
                y as f64 + height as f64 / 2.0,
                angle,
                game.radii(false)[0],
            );
            game.teams.push(Team {
                id,
                alive: true,
                power: 0,
                eaten: 0,
                until: [0; 3],
                balls: vec![main],
            });
        }
        game
    }

    fn radii(&self, clone: bool) -> [f64; 2] {
        let sizes = if self.lab {
            [0.435, 1.98]
        } else {
            [0.79, 1.43]
        };
        let scale = if clone { 0.78 } else { 1.0 };
        sizes.map(|s| s * scale + self.rim)
    }

    fn swallow(&mut self, from: usize, to: usize) {
        if from == to || !self.teams[from].alive || !self.teams[to].alive {
            return;
        }
        let b = &self.teams[from].balls[0];
        let v = &self.teams[to].balls[0];
        let mut tiles = Vec::with_capacity(self.scores[to]);
        for (i, owner) in self.cells.iter_mut().enumerate() {
            if *owner == to {
                tiles.push(i);
                *owner = from;
            }
        }
        self.scores[from] += self.scores[to];
        self.scores[to] = 0;
        let tick = self.tick;
        self.meals.push(Meal {
            from,
            to,
            tick,
            x: b.x,
            y: b.y,
            r: b.r,
            vx: v.x,
            vy: v.y,
            vr: v.r,
            tiles,
        });
        self.history.push(Attack { from, to, tick });
        let victim = &mut self.teams[to];
        victim.alive = false;
        victim.balls.clear();
        victim.until = [0; 3];
        victim.power = 0;
        self.teams[from].power = 0;
        self.teams[from].eaten += 1;
        if self
            .hunt
            .is_some_and(|a| a.from == to || a.to == to || a.from == from)
        {
            self.hunt = None;
        }
        self.living -= 1;
        if self.living == 1 {
            self.winner = Some(from);
            self.drops.clear();
        }
    }

    fn engage(&mut self, from: usize) {
        let main = &self.teams[from].balls[0];
        let mut near = f64::INFINITY;
        for target in &self.teams {
            if target.alive && target.id != from {
                let d = main.distance(&target.balls[0]);
                if d < near {
                    near = d;
                    self.hunt = Some(Attack {
                        from,
                        to: target.id,
                        tick: self.tick,
                    });
                }
            }
        }
    }

    fn pursue(&mut self, attack: Attack) {
        let target = &self.teams[attack.to].balls[0];
        let (x, y, r) = (target.x, target.y, target.r);
        let b = &mut self.teams[attack.from].balls[0];
        let d = (x - b.x).hypot(y - b.y);
        if d > 0.0 {
            b.dx = (x - b.x) / d;
            b.dy = (y - b.y) / d;
        }
        if self.tick - attack.tick < 40 {
            return;
        }
        let dist = d.min(SPEED * 2.55 / f64::from(TPS));
        b.x = (b.x + b.dx * dist).clamp(b.r, self.w as f64 - b.r);
        b.y = (b.y + b.dy * dist).clamp(b.r, self.h as f64 - b.r);
        if (x - b.x).hypot(y - b.y) <= b.r + r {
            self.swallow(attack.from, attack.to);
        }
    }

    fn paint(&mut self, i: usize, id: usize) {
        let owner = self.cells[i];
        if owner == id {
            return;
        }
        self.scores[owner] -= 1;
        self.scores[id] += 1;
        self.cells[i] = id;
        self.flash[i] = self.tick as i32;
        if self.scores[owner] == 0 {
            self.swallow(id, owner);
        }
    }

    fn claim(&mut self, x: usize, y: usize, id: usize) {
        let r = if self.teams[id].until[GIANT] <= self.tick {
            0
        } else if self.lab {
            2
        } else {
            1
        };
        for j in y.saturating_sub(r)..=(y + r).min(self.h - 1) {
            for i in x.saturating_sub(r)..=(x + r).min(self.w - 1) {
                self.paint(j * self.w + i, id);
            }
        }
    }

    fn advance(&mut self, id: usize, k: usize, dist: f64) {
        let mut points = 0;
        for horizontal in [true, false] {
            let ball = &mut self.teams[id].balls[k];
            match ball.sweep(horizontal, dist, id, self.w, self.h, &self.cells) {
                Some(Contact::Border(x, y)) => {
                    self.claim(x, y, id);
                    points = 2;
                }
                Some(Contact::Wall) => points = points.max(1),
                None => {}
            }
        }
        if points > 0 {
            let team = &mut self.teams[id];
            if self.meals.is_empty() {
                team.power = (team.power + points).min(POWER);
            }
            let pan = (team.balls[k].x / self.w as f64) as f32;
            self.events.push(if points == 2 {
                Event::Tile(id, pan)
            } else {
                Event::Wall(id, pan)
            });
        }
    }

    fn scatter(&mut self) {
        self.drops.clear();
        for t in &self.teams {
            if !t.alive {
                continue;
            }
            // Predict a reachable pickup point on the current board without
            // mutating territory, charging a ball, or triggering sound.
            let mut target = Ball {
                trail: Vec::new(),
                ..t.balls[0]
            };
            let steps = (f64::from(TPS) * (0.72 + self.rng.next() * 0.89)) as u32;
            for i in 0..steps {
                target.resize(
                    self.radii(false),
                    t.until[GIANT] > self.tick + i,
                    self.w,
                    self.h,
                );
                for horizontal in [true, false] {
                    target.sweep(
                        horizontal,
                        SPEED / f64::from(TPS),
                        t.id,
                        self.w,
                        self.h,
                        &self.cells,
                    );
                }
            }
            self.drops.push(Drop {
                x: target.x.clamp(0.92, self.w as f64 - 0.92),
                y: target.y.clamp(0.92, self.h as f64 - 0.92),
                kind: (self.rng.next() * 3.0) as usize,
            });
        }
    }

    fn collect(&mut self, id: usize, k: usize, kind: usize) {
        let r = self.radii(true)[0];
        let t = &mut self.teams[id];
        let b = &t.balls[k];
        let (x, y) = (b.x, b.y);
        if kind == SPLIT {
            let a = b.dy.atan2(b.dx);
            if t.until[SPLIT] <= self.tick {
                t.balls.truncate(1);
            }
            if t.balls.len() < if self.lab { 5 } else { 3 } {
                t.balls.push(Ball::new(x, y, a + 2.09, r));
                t.balls.push(Ball::new(x, y, a - 2.09, r));
            }
        }
        t.until[kind] = self.tick + DURATION[kind];
        self.latest = Some(Pickup {
            id,
            kind,
            tick: self.tick,
        });
        self.events
            .push(Event::Item(kind, (x / self.w as f64) as f32));
    }

    fn move_team(&mut self, id: usize) {
        if self.hunt.is_none() && self.teams[id].power >= POWER {
            self.engage(id);
        }
        let team = &mut self.teams[id];
        if team.until[SPLIT] <= self.tick {
            team.balls.truncate(1);
        }
        let dist = SPEED / f64::from(TPS)
            * if team.until[BOLT] > self.tick {
                1.8
            } else {
                1.0
            };
        // Newly spawned balls start moving on the following tick.
        for k in 0..team.balls.len() {
            let hunt = self.hunt.filter(|a| k == 0 && a.from == id);
            let sizes = self.radii(k != 0);
            let t = &mut self.teams[id];
            let b = &mut t.balls[k];
            b.resize(
                sizes,
                hunt.is_some() || t.until[GIANT] > self.tick,
                self.w,
                self.h,
            );
            let cell = (b.y as usize) * self.w + b.x as usize;
            self.paint(cell, id);
            if !self.meals.is_empty() {
                break;
            }
            if self.tick.is_multiple_of(3) {
                let b = &mut self.teams[id].balls[k];
                if b.trail.len() >= 14 {
                    b.trail.remove(0);
                }
                b.trail.push(Point {
                    x: b.x,
                    y: b.y,
                    r: b.r - self.rim,
                });
            }
            if let Some(attack) = hunt {
                self.pursue(attack);
            } else {
                self.advance(id, k, dist);
            }
            if !self.meals.is_empty() {
                break;
            }
            for d in (0..self.drops.len()).rev() {
                let drop = self.drops[d];
                let b = &self.teams[id].balls[k];
                if (b.x - drop.x).powi(2) + (b.y - drop.y).powi(2) < (b.r + 0.55).max(1.12).powi(2)
                {
                    self.collect(id, k, drop.kind);
                    self.drops.remove(d);
                }
            }
            let t = &self.teams[id];
            if k == 0
                && self.hunt.is_none()
                && t.until[GIANT] > self.tick
                && t.balls[0].r >= self.radii(false)[1] * 0.95
            {
                let b = &t.balls[0];
                let victim = self.teams.iter().find(|v| {
                    v.id != id
                        && v.alive
                        && v.until[GIANT] <= self.tick
                        && b.distance(&v.balls[0]) <= b.r + v.balls[0].r
                });
                if let Some(v) = victim {
                    self.swallow(id, v.id);
                    break;
                }
            }
        }
    }

    /// Advance a single fixed tick. Consume events before the next step.
    pub fn step(&mut self) {
        self.events.clear();
        if self.done {
            return;
        }
        if let Some(bite) = self.meals.first() {
            self.tick += 1;
            if self.tick - bite.tick >= BITE_TICKS {
                self.meals.clear();
                self.done = self.living == 1;
            }
            return;
        }
        let interval = if self.lab { 3 * TPS } else { 5 * TPS };
        if self.tick >= 3 * TPS && (self.tick - 3 * TPS).is_multiple_of(interval) {
            self.scatter();
        }
        let n = self.teams.len();
        for j in 0..n {
            let id = (j + self.tick as usize) % n;
            if self.teams[id].alive {
                self.move_team(id);
            }
            if let Some(m) = self.meals.first() {
                self.events.push(Event::Eat((m.x / self.w as f64) as f32));
                break;
            }
        }
        self.tick += 1;
    }

    /// Apply a manual card or recorded lab input now. An accepted input
    /// appends its sound event without consuming any physics ticks.
    pub fn grant(&mut self, id: usize, kind: usize) -> bool {
        if self.done
            || !self.meals.is_empty()
            || kind >= DURATION.len()
            || !self.teams.get(id).is_some_and(|t| t.alive)
        {
            return false;
        }
        self.collect(id, 0, kind);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check_board(g: &Round) {
        let mut counts = vec![0; g.teams.len()];
        for &owner in &g.cells {
            assert!(g.teams[owner].alive);
            counts[owner] += 1;
        }
        assert_eq!(g.scores, counts);
        assert_eq!(g.living, g.teams.iter().filter(|t| t.alive).count());
        assert_eq!(g.history.len() + g.living, g.teams.len());
        for t in &g.teams {
            assert_eq!(t.alive, !t.balls.is_empty());
            assert_eq!(t.alive, g.scores[t.id] != 0);
            assert!(t.power <= POWER);
            assert!(t.balls.len() <= if g.lab { 5 } else { 3 });
            for b in &t.balls {
                assert!(b.x >= b.r && b.x <= g.w as f64 - b.r);
                assert!(b.y >= b.r && b.y <= g.h as f64 - b.r);
                assert!(b.trail.len() <= 14);
            }
        }
    }

    fn until(g: &mut Round, tick: u32) {
        while g.tick < tick && !g.done {
            g.step();
        }
    }

    #[test]
    fn matches_reference_lab_comeback() {
        let mut g = Round::new(2, 994279, true);
        assert_eq!(g.scores, [216, 216]);
        until(&mut g, 500);
        assert_eq!(
            g.latest,
            Some(Pickup {
                id: 0,
                kind: SPLIT,
                tick: 491
            })
        );
        until(&mut g, 12 * TPS);
        assert_eq!(g.scores, [330, 102]);
        assert_eq!(g.teams[0].power, 67);
        assert_eq!(g.teams[1].power, 64);
        until(&mut g, 1886);
        assert_eq!(
            g.hunt,
            Some(Attack {
                from: 1,
                to: 0,
                tick: 1885
            })
        );
        until(&mut g, 1937);
        assert_eq!(g.scores, [352, 80]);
        assert_eq!(g.winner, None);
        g.step();
        assert_eq!(
            g.history,
            [Attack {
                from: 1,
                to: 0,
                tick: 1937
            }]
        );
        assert!(matches!(g.events.last(), Some(Event::Eat(_))));
        assert_eq!(g.meals[0].tiles.len(), 352);
        assert!(g.drops.is_empty());
        assert_eq!(g.winner, Some(1));
        assert!(!g.done);
        until(&mut g, 2032);
        assert!(!g.done);
        g.step();
        assert!(g.done && g.meals.is_empty());
        assert_eq!(g.tick, 2033);
        assert_eq!(g.scores, [0, 432]);
        check_board(&g);
    }

    #[test]
    fn reference_party_results_match_at_all_table_sizes() {
        for (n, tick, winner) in [(2, 4627, 0), (3, 3232, 2), (4, 2684, 0), (5, 3039, 2)] {
            let mut g = Round::new(n, 994279, false);
            until(&mut g, 90 * TPS);
            assert_eq!((g.tick, g.winner), (tick, Some(winner)), "{n} players");
            assert!(g.done);
        }
    }

    #[test]
    fn seeded_tables_have_equal_starts_and_no_resurrections() {
        for n in 2..=5 {
            for seed in 0_u32..16 {
                let mut g = Round::new(n, seed.wrapping_mul(0x9e3779b9), false);
                check_board(&g);
                for t in &g.teams {
                    assert_eq!(g.scores[t.id], 720 / n);
                    let b = &t.balls[0];
                    assert_eq!(g.cells[b.y as usize * g.w + b.x as usize], t.id);
                }
                // The upper bound belongs to the test only. Matches have no timer.
                while !g.done && g.tick < 180 * TPS {
                    g.step();
                    if g.tick.is_multiple_of(TPS) || !g.meals.is_empty() {
                        check_board(&g);
                        for a in &g.history {
                            assert!(!g.teams[a.to].alive);
                        }
                    }
                }
                assert!(g.done);
                assert_eq!(g.living, 1);
                assert_eq!(g.scores[g.winner.unwrap()], 720);
                assert_eq!(g.history.len(), n - 1);
                assert!(!g.grant(g.winner.unwrap(), GIANT));
                let terminal = g.clone();
                g.step();
                assert_eq!(g, terminal);
            }
        }
    }

    #[test]
    fn replay_inputs_are_independent_of_frame_grouping() {
        fn play(ticks_per_frame: u32) -> Round {
            let mut g = Round::new(2, 994279, true);
            while !g.done && g.tick < TPS * 90 {
                for _ in 0..ticks_per_frame {
                    match g.tick {
                        22 => assert!(g.grant(0, BOLT)),
                        170 => assert!(g.grant(1, SPLIT)),
                        171 => assert!(g.grant(1, GIANT)),
                        _ => {}
                    }
                    g.step();
                }
            }
            g
        }
        let reference = play(1);
        assert!(reference.done);
        for ticks in [2, 4, 8, 17] {
            assert_eq!(play(ticks), reference);
        }
    }

    #[test]
    fn giant_growth_in_all_corners_reflects_the_actual_center() {
        for lab in [false, true] {
            for (left, top) in [(true, true), (true, false), (false, true), (false, false)] {
                let mut g = Round::new(2, 44, lab);
                let id = usize::from(!left);
                let b = &mut g.teams[id].balls[0];
                b.x = if left { b.r } else { g.w as f64 - b.r };
                b.y = if top { b.r } else { g.h as f64 - b.r };
                b.dx = if left { -0.6 } else { 0.6 };
                b.dy = if top { -0.8 } else { 0.8 };
                for kind in [BOLT, GIANT, SPLIT, SPLIT] {
                    assert!(g.grant(id, kind));
                }
                for _ in 0..12 {
                    let b = &g.teams[id].balls[0];
                    let before = (b.x, b.y);
                    g.step();
                    let b = &g.teams[id].balls[0];
                    assert_ne!(before, (b.x, b.y));
                    assert_eq!(b.dx > 0.0, left);
                    assert_eq!(b.dy > 0.0, top);
                    check_board(&g);
                }
                assert!((g.teams[id].balls[0].r - g.radii(false)[1]).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn giant_rim_claims_outer_tiles_and_preserves_overshoot() {
        let mut g = Round::new(2, 9, true);
        assert!(g.grant(0, GIANT));
        g.paint(4 * g.w, 1);
        let r = g.radii(false)[1];
        let b = &mut g.teams[0].balls[0];
        b.r = r;
        b.x = r + 0.05;
        b.y = 4.5;
        b.dx = -1.0;
        b.dy = 0.0;
        g.advance(0, 0, 0.2);
        let b = &g.teams[0].balls[0];
        assert!((b.x - (r + 0.15)).abs() < 1e-10);
        assert_eq!(g.cells[g.w * 4], 0);
        assert_eq!(b.dx, 1.0);
        assert_eq!(g.teams[0].power, 2);
        assert!(matches!(g.events.last(), Some(Event::Tile(0, _))));
    }

    #[test]
    fn stacking_effects_respects_fifteen_ball_limit_and_refreshes() {
        let mut g = Round::new(5, 1234, false);
        for id in 0..5 {
            for kind in [SPLIT, SPLIT, BOLT, GIANT] {
                assert!(g.grant(id, kind));
            }
        }
        assert_eq!(g.teams.iter().map(|t| t.balls.len()).sum::<usize>(), 15);
        g.step();
        assert!(g.grant(0, SPLIT));
        assert_eq!(g.teams[0].until, [480, 360, 601]);
        assert_eq!(g.teams[0].balls.len(), 3);
        for _ in 0..60 {
            g.step();
            check_board(&g);
        }
        let mut lab = Round::new(2, 1, true);
        for _ in 0..4 {
            assert!(lab.grant(0, SPLIT));
        }
        assert_eq!(lab.teams[0].balls.len(), 5);
        lab.teams[0].until[SPLIT] = lab.tick;
        assert!(lab.grant(0, SPLIT));
        assert_eq!(lab.teams[0].balls.len(), 3);
        lab.teams[0].until[SPLIT] = lab.tick;
        lab.step();
        assert_eq!(lab.teams[0].balls.len(), 1);
    }

    #[test]
    fn giant_contact_removes_main_ball_and_clones_together() {
        let mut g = Round::new(3, 0, false);
        // Seat assignment is shuffled. Put both main balls on the same boundary.
        let i = g.cells.iter().position(|&id| id == g.cells[12]).unwrap();
        assert_eq!(i, 12);
        let (attacker, victim) = (g.cells[11], g.cells[12]);
        let r = g.radii(false)[1];
        let b = &mut g.teams[attacker].balls[0];
        b.x = 11.5;
        b.y = 6.0;
        b.r = r;
        let v = &mut g.teams[victim].balls[0];
        v.x = 12.5;
        v.y = 6.0;
        assert!(g.grant(attacker, GIANT));
        assert!(g.grant(victim, SPLIT));
        g.step();
        assert_eq!(g.living, 2);
        assert_eq!(g.winner, None);
        assert_eq!(g.history[0].to, victim);
        assert_eq!(g.scores[attacker], 480);
        assert!(g.teams[victim].balls.is_empty());
        assert_eq!(g.teams[victim].until, [0; 3]);
        assert!(!g.grant(attacker, BOLT));
        until(&mut g, BITE_TICKS);
        assert!(!g.grant(victim, SPLIT));
        assert!(g.grant(attacker, SPLIT));
        check_board(&g);
    }

    #[test]
    fn clearing_final_tiles_can_eliminate_multiple_seats() {
        let mut g = Round::new(3, 9, false);
        g.cells.fill(0);
        g.cells[50] = 1;
        g.cells[51] = 2;
        g.scores = vec![718, 1, 1];
        assert!(g.grant(0, GIANT));
        g.claim(14, 1, 0);
        assert_eq!(g.scores, [720, 0, 0]);
        assert_eq!(g.meals.len(), 2);
        assert_eq!(g.winner, Some(0));
        assert_eq!(g.teams[0].eaten, 2);
        check_board(&g);
    }
}
