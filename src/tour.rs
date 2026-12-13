use crate::audio::Cue;
use crate::mesh::V;
use crate::tennis::{Controls, Event, Game, Phase, Shot};
use gizlet_device_input::{Button, Frame};

pub const STEP: f32 = 1.0 / 120.0;
pub const CUT_TIME: f32 = 0.235;
pub const NAMES: [&str; 4] = ["RIN", "MIO", "KAI", "SORA"];
pub const CN_NAMES: [&str; 4] = ["凛", "美绪", "凯", "空"];
pub const COLORS: [u32; 4] = [0xff8732, 0xfb5791, 0x9e80ff, 0x9be450];
pub const GOALS: [u8; 3] = [3, 5, 7];

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Screen {
    Home,
    Pick,
    Rival,
    Draw,
    Guide,
    Settings,
    Match,
    Pause,
    Result,
    Exit,
}

#[derive(Default, Clone, Copy)]
pub struct Pad {
    pub held: u32,
    pub fresh: u32,
    pub stick: (f32, f32),
}

impl Pad {
    pub fn read(frame: &Frame, last: Self) -> Self {
        let stick = frame.mapped.sticks[0];
        let mut held = 0;
        for button in Button::ALL {
            if frame.active(button) {
                held |= 1 << button as u32;
            }
        }
        for (button, active) in [
            (Button::Right, stick.0 > 0.55),
            (Button::Left, stick.0 < -0.55),
            (Button::Down, stick.1 > 0.55),
            (Button::Up, stick.1 < -0.55),
        ] {
            if active {
                held |= 1 << button as u32;
            }
        }
        Self {
            held,
            fresh: held & !last.held,
            stick,
        }
    }

    fn now(&self, button: Button) -> bool {
        self.held & (1 << button as u32) != 0
    }
    fn press(&self, button: Button) -> bool {
        self.fresh & (1 << button as u32) != 0
    }
    fn steer(&self, positive: Button, negative: Button, axis: f32) -> f32 {
        if axis.abs() > 0.08 {
            axis
        } else {
            (self.now(positive) as i32 - self.now(negative) as i32) as f32
        }
    }

    fn controls(&self) -> Controls {
        use Button::*;
        Controls {
            x: self.steer(Right, Left, self.stick.0),
            z: self.steer(Down, Up, self.stick.1),
            drive: self.now(A),
            slice: self.now(B),
            lob: self.now(X),
            dash: self.now(R1),
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct Record {
    pub best: u32,
    pub crowns: u32,
    pub quiet: bool,
    pub mute: bool,
    pub calm: bool,
    pub cn: bool,
}

impl Record {
    pub fn decode(raw: Option<u32>, cn: bool) -> Self {
        let Some(value) = raw else {
            return Self {
                cn,
                ..Self::default()
            };
        };
        Self {
            best: value & 4095,
            crowns: (value >> 12) & 4095,
            quiet: value & (1 << 24) != 0,
            mute: value & (1 << 25) != 0,
            calm: value & (1 << 26) != 0,
            cn: value & (1 << 27) != 0,
        }
    }

    pub fn encode(self) -> u32 {
        self.best.min(4095)
            | (self.crowns.min(4095) << 12)
            | ((self.quiet as u32) << 24)
            | ((self.mute as u32) << 25)
            | ((self.calm as u32) << 26)
            | ((self.cn as u32) << 27)
    }
}

pub struct Fx {
    pub trail: [V; 10],
    pub contact: V,
    pub shot: Shot,
    pub last: usize,
    pub bright: bool,
    pub age: f32,
    pub flash: f32,
    pub bounce: V,
    pub hop: f32,
    pub hands: [f32; 2],
    pub swings: [f32; 2],
    pub point: f32,
    pub stop: f32,
    pub vibration: Option<(f32, f32, u32)>,
}

impl Fx {
    fn new() -> Self {
        Self {
            trail: [[0.; 3]; 10],
            contact: [0.; 3],
            shot: Shot::Serve,
            last: 0,
            bright: false,
            age: 10.,
            flash: 0.,
            bounce: [0.; 3],
            hop: 10.,
            hands: [1.; 2],
            swings: [0.; 2],
            point: 0.,
            stop: 0.,
            vibration: None,
        }
    }

    fn advance(&mut self, dt: f32) {
        self.age += dt;
        self.hop += dt;
        self.flash = (self.flash - dt * 3.8).max(0.);
        self.point += dt;
        for progress in &mut self.swings {
            if *progress > 0. {
                *progress += dt * 2.95;
                if *progress >= 1. {
                    *progress = 0.;
                }
            }
        }
    }
}

pub struct Tour {
    pub screen: Screen,
    pub row: usize,
    pub hero: usize,
    pub cpu: usize,
    pub level: usize,
    pub length: usize,
    pub cup: bool,
    pub round: usize,
    pub game: Game,
    pub record: Record,
    pub fx: Fx,
    pub cues: Vec<Cue>,
    pub time: f32,
    pub elapsed: f32,
    pub longest: u32,
    pub perfect: u32,
    pub smashes: u32,
    pub quit: bool,
    pub auto: bool,
    pub seed: u32,
    pub saved: bool,
    locked: bool,
    remainder: f32,
    pending: u32,
}

impl Tour {
    pub fn new(record: Record, seed: u32) -> Self {
        Self {
            screen: Screen::Home,
            row: 0,
            hero: 0,
            cpu: 1,
            level: 0,
            length: 1,
            cup: false,
            round: 0,
            game: Game::new(seed, [0, 1], 0, 5),
            record,
            fx: Fx::new(),
            cues: Vec::with_capacity(8),
            time: 0.,
            elapsed: 0.,
            longest: 0,
            perfect: 0,
            smashes: 0,
            quit: false,
            auto: false,
            seed,
            saved: false,
            locked: false,
            remainder: 0.,
            pending: 0,
        }
    }

    pub fn text<'a>(&self, en: &'a str, cn: &'a str) -> &'a str {
        if self.record.cn {
            cn
        } else {
            en
        }
    }
    pub fn name(&self, id: usize) -> &'static str {
        self.text(NAMES[id], CN_NAMES[id])
    }
    pub fn trophy(&self) -> bool {
        self.cup && self.round == 2 && matches!(self.game.phase, Phase::Won(0))
    }
    pub fn cut(&self) -> Option<f32> {
        (self.screen == Screen::Match
            && self.fx.shot == Shot::Super
            && self.fx.last == 0
            && self.fx.stop > 0.
            && !self.record.calm)
            .then(|| (1. - self.fx.stop / CUT_TIME).clamp(0., 1.))
    }
    pub fn rival(&self, stage: usize) -> usize {
        (self.hero + stage + 1) % 4
    }
    pub fn score_to(&self) -> u8 {
        if self.cup {
            5
        } else {
            GOALS[self.length]
        }
    }
    pub fn go(&mut self, screen: Screen, row: usize) {
        self.screen = screen;
        self.row = row;
        self.elapsed = 0.;
        self.pending = 0;
        self.locked = true;
        self.remainder = 0.;
    }

    pub fn start(&mut self) {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        if self.cup {
            self.cpu = self.rival(self.round);
        }
        let level = if self.cup { self.round } else { self.level };
        self.game = Game::new(self.seed, [self.hero, self.cpu], level, self.score_to());
        self.fx = Fx::new();
        self.longest = 0;
        self.perfect = 0;
        self.smashes = 0;
        self.go(Screen::Match, 0);
    }

    fn cycle(value: usize, delta: i32, count: usize) -> usize {
        (value as i32 + delta).rem_euclid(count as i32) as usize
    }

    fn menu(&mut self, pad: Pad) {
        use Screen::*;
        let back = pad.press(Button::B);
        let yes = pad.press(Button::A);
        let vert = pad.press(Button::Down) as i32 - pad.press(Button::Up) as i32;
        let horiz = pad.press(Button::Right) as i32 - pad.press(Button::Left) as i32;
        if self.screen == Pause && (back || pad.press(Button::Start)) {
            self.cues.push(Cue::Back);
            self.go(Match, 0);
            return;
        }
        if back {
            self.cues.push(Cue::Back);
            match self.screen {
                Home if !cfg!(target_os = "emscripten") => self.go(Exit, 0),
                Home => (),
                Pick | Result => self.go(Home, self.cup as usize),
                Guide => self.go(Home, 2),
                Settings => self.go(Home, 3),
                Rival | Draw => self.go(Pick, 0),
                _ => self.go(Home, 0),
            }
            return;
        }
        let count = match self.screen {
            Home => 4,
            Settings | Pause | Rival => 3,
            Exit => 2,
            _ => 1,
        };
        if vert != 0 && count > 1 {
            self.row = Self::cycle(self.row, vert, count);
            self.cues.push(Cue::Move);
        }
        let delta = if horiz != 0 { horiz } else { vert };
        if yes {
            self.cues.push(Cue::Accept);
        }
        match self.screen {
            Home if yes => match self.row {
                0 | 1 => {
                    self.cup = self.row == 1;
                    self.round = 0;
                    self.go(Pick, 0);
                }
                2 => self.go(Guide, 0),
                _ => self.go(Settings, 0),
            },
            Pick => {
                if delta != 0 {
                    self.hero = Self::cycle(self.hero, delta, 4);
                    if self.cpu == self.hero {
                        self.cpu = self.rival(0);
                    }
                    self.cues.push(Cue::Voice(self.hero));
                }
                if yes {
                    self.cues.push(Cue::Voice(self.hero));
                    self.go(if self.cup { Draw } else { Rival }, 0);
                }
            }
            Rival => {
                if horiz != 0 {
                    match self.row {
                        0 => {
                            self.cpu = Self::cycle(self.cpu, horiz, 4);
                            if self.cpu == self.hero {
                                self.cpu = Self::cycle(self.cpu, horiz, 4);
                            }
                        }
                        1 => self.level = Self::cycle(self.level, horiz, 3),
                        _ => self.length = Self::cycle(self.length, horiz, 3),
                    }
                    self.cues.push(Cue::Move);
                }
                if yes {
                    self.start();
                }
            }
            Draw if yes => self.start(),
            Guide if yes => self.go(Home, 2),
            Settings if yes || horiz != 0 => {
                match self.row {
                    0 => self.record.quiet ^= true,
                    1 => self.record.mute ^= true,
                    _ => self.record.calm ^= true,
                }
                self.saved = true;
            }
            Exit if yes => {
                if self.row == 1 {
                    self.quit = true;
                } else {
                    self.go(Home, 0);
                }
            }
            Pause if yes => match self.row {
                0 => self.go(Match, 0),
                1 => self.start(),
                _ => self.go(Home, self.cup as usize),
            },
            Result if yes && self.elapsed > 0.35 => {
                if self.cup && matches!(self.game.phase, Phase::Won(0)) {
                    if self.trophy() {
                        self.go(Home, 1);
                    } else {
                        self.round += 1;
                        self.go(Draw, 0);
                    }
                } else {
                    self.start();
                }
            }
            _ => (),
        }
    }

    fn event(&mut self, event: Event) {
        let fx = &mut self.fx;
        match event {
            Event::Hit {
                side,
                shot,
                perfect,
            } => {
                let smash = matches!(shot, Shot::Super);
                let gain = if smash {
                    1.0
                } else if perfect {
                    0.7
                } else {
                    0.37
                };
                fx.age = 0.;
                fx.contact = self.game.ball;
                fx.trail.fill(fx.contact);
                fx.hands[side] = if (fx.contact[0] - self.game.players[side].x)
                    * (if side == 0 { -1. } else { 1. })
                    >= 0.
                {
                    1.
                } else {
                    -1.
                };
                fx.swings[side] = 0.25;
                fx.shot = shot;
                fx.bright = perfect || smash;
                fx.last = side;
                fx.flash = gain * if side == 0 { 1. } else { 0.46 };
                fx.stop = if side == 1 {
                    0.014
                } else if smash && !self.record.calm {
                    CUT_TIME
                } else if perfect {
                    0.053
                } else {
                    0.028
                };
                if side == 0 {
                    self.perfect += perfect as u32;
                    self.smashes += smash as u32;
                    if !self.record.calm {
                        fx.vibration = Some((gain, 0.5 * gain + 0.2, (gain * 90.0) as u32));
                    }
                }
                self.cues.push(if smash {
                    Cue::Super
                } else if perfect {
                    Cue::Perfect
                } else {
                    match shot {
                        Shot::Slice => Cue::Slice,
                        Shot::Lob => Cue::Lob,
                        _ => Cue::Hit,
                    }
                });
            }
            Event::Bounce => {
                fx.bounce = self.game.ball;
                fx.hop = 0.;
                self.cues.push(Cue::Bounce);
            }
            Event::Dash(side) => {
                if side == 0 {
                    self.cues.push(Cue::Dash);
                }
            }
            Event::Miss(side) => {
                fx.swings[side] = 0.12;
                self.cues.push(Cue::Miss);
            }
            Event::Point(winner) => {
                fx.point = 0.;
                self.cues.push(Cue::Point);
                self.cues
                    .push(Cue::Voice(if winner == 0 { self.hero } else { self.cpu }));
            }
        }
    }

    pub fn update(&mut self, dt: f32, mut pad: Pad) {
        self.time += dt;
        self.elapsed += dt;
        if pad.press(Button::Select) {
            self.record.cn ^= true;
            self.cues.push(Cue::Move);
            self.saved = true;
        }
        if self.screen != Screen::Match {
            self.menu(pad);
            return;
        }
        if pad.press(Button::Start) {
            self.cues.push(Cue::Accept);
            self.go(Screen::Pause, 0);
            return;
        }
        if self.locked {
            let face = (1 << Button::A as u32) | (1 << Button::B as u32) | (1 << Button::X as u32);
            self.locked = pad.held & face != 0 && pad.fresh & face == 0;
            if self.locked {
                pad.held &= !face;
            }
        }
        self.pending |= pad.held;
        if self.fx.stop > 0. {
            self.fx.stop -= dt;
            return;
        }
        self.remainder += dt;
        while self.remainder >= STEP {
            self.remainder -= STEP;
            self.fx.advance(STEP);
            pad.held |= std::mem::take(&mut self.pending);
            let control = if self.auto {
                self.game.autopilot()
            } else {
                pad.controls()
            };
            self.fx.trail.rotate_right(1);
            self.fx.trail[0] = self.game.ball;
            if let Some(event) = self.game.tick(STEP, control) {
                self.event(event);
            }
            self.longest = self.longest.max(self.game.rally);
            if let Phase::Won(winner) = self.game.phase {
                self.cues
                    .push(if winner == 0 { Cue::Win } else { Cue::Lose });
                self.record.best = self.record.best.max(self.longest);
                self.record.crowns += self.trophy() as u32;
                self.saved = true;
                self.go(Screen::Result, 0);
                break;
            }
            if self.fx.stop > 0. {
                self.remainder = 0.;
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::{Down, Right, Select, Start, Up, A, B};

    fn tap(tour: &mut Tour, button: Button) {
        let key = 1 << button as u32;
        tour.update(
            STEP,
            Pad {
                held: key,
                fresh: key,
                ..Default::default()
            },
        );
        tour.update(STEP, Pad::default());
    }

    #[test]
    fn settings_and_records_survive_restart() {
        let mut tour = Tour::new(Record::decode(None, true), 37);
        assert!(tour.record.cn);
        for key in [Select, Up, A, A, Down, A, Down, Right, B] {
            tap(&mut tour, key);
        }
        assert_eq!(tour.screen, Screen::Home);
        assert!(tour.saved);
        tour.record.best = 203;
        tour.record.crowns = 7;
        let record = Record::decode(Some(tour.record.encode()), true);
        assert!(!record.cn && record.quiet && record.mute && record.calm);
        assert_eq!((record.best, record.crowns), (203, 7));
        let maximum = Record::decode(Some(u32::MAX), false);
        assert_eq!((maximum.best, maximum.crowns), (4095, 4095));
    }

    #[test]
    fn restart_and_resume_do_not_serve_from_confirmation() {
        let mut tour = Tour::new(Record::default(), 91);
        for key in [A, Right, A, Down, Right, Down, Right, A] {
            tap(&mut tour, key);
        }
        assert_eq!(tour.screen, Screen::Match);
        assert_eq!(
            (tour.hero, tour.cpu, tour.level, tour.score_to()),
            (1, 2, 1, 7)
        );
        assert_eq!(tour.game.phase, Phase::Serve);
        tap(&mut tour, A);
        for _ in 0..30 {
            tour.update(STEP, Pad::default());
        }
        assert_eq!(tour.game.phase, Phase::Rally);
        tap(&mut tour, Start);
        let frozen = tour.game.ball;
        for _ in 0..60 {
            tour.update(STEP, Pad::default());
        }
        assert_eq!(tour.game.ball, frozen);
        tap(&mut tour, B);
        assert_eq!(tour.screen, Screen::Match);
        assert_ne!(tour.game.ball, frozen);
        for key in [Start, Down, A] {
            tap(&mut tour, key);
        }
        for _ in 0..90 {
            tour.update(STEP, Pad::default());
        }
        assert_eq!(tour.game.phase, Phase::Serve);
        assert_eq!(tour.game.score, [0; 2]);
    }

    #[test]
    fn cups_retry_current_round_and_award_a_single_trophy() {
        let mut tour = Tour::new(Record::default(), 113);
        for key in [Down, A, Right, Right, A] {
            tap(&mut tour, key);
        }
        tour.auto = true;
        let mut opponents = [false; 4];
        for _ in 0..150 {
            if tour.screen == Screen::Draw {
                tap(&mut tour, A);
            }
            assert_eq!(tour.screen, Screen::Match);
            let current = tour.round;
            let cpu = tour.cpu;
            assert_ne!(tour.hero, cpu);
            opponents[cpu] = true;
            for _ in 0..20000 {
                tour.update(1. / 60., Pad::default());
                tour.cues.clear();
                if tour.screen == Screen::Result {
                    break;
                }
            }
            assert_eq!(tour.screen, Screen::Result);
            assert!(tour.saved && tour.record.best >= tour.longest);
            let victory = tour.game.phase == Phase::Won(0);
            assert_eq!(tour.game.score[usize::from(!victory)], 5);
            let champion = tour.trophy();
            tour.update(0.4, Pad::default());
            tap(&mut tour, A);
            if champion {
                break;
            }
            assert_eq!(tour.round, current + usize::from(victory));
            assert_eq!(tour.record.crowns, 0);
            if !victory {
                assert_eq!(tour.cpu, cpu);
            }
        }
        assert_eq!(tour.screen, Screen::Home);
        assert_eq!(opponents, [true, true, false, true]);
        assert_eq!(tour.record.crowns, 1);
    }

    #[test]
    fn reduced_motion_retains_feedback_without_cut_or_rumble() {
        let mut tour = Tour::new(Record::default(), 12);
        tour.start();
        for calm in [true, false] {
            tour.record.calm = calm;
            tour.event(Event::Hit {
                side: 0,
                shot: Shot::Super,
                perfect: true,
            });
            assert_eq!(tour.cut().is_none(), calm);
            assert_eq!(tour.fx.vibration.take().is_none(), calm);
            assert!(tour.cues.contains(&Cue::Super));
            assert!(tour.fx.stop > 0.);
        }
    }
}
