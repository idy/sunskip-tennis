//! Deterministic 120 Hz Mario-Tennis-caliber simulation engine.
//! Supports:
//! - Singles (1v1) & Doubles (2v2 with Doubles Alleys, serve rotation, Team Combos)
//! - 5 core shots (Topspin / Slice / Flat / Lob / Drop) + StarSmash + 8 Signature Flash Specials
//! - Counter-Shot Rock-Paper-Scissors (Topspin <-> Slice, Flat <-> Flat) + Knockback Stagger
//! - Star Points, L1 Flash Focus (deterministic slow-mo), Frame-Perfect Flash Block, Dive Saves
//! - Arcade Tiebreak & Classic Tennis Rules (0-15-30-40-Deuce-Ad, Faults, Lets, km/h Radar)
//! - 4 Arcade Minigames (Ring Shot, Target Smash, Endless Rally, Lighthouse Cannon Boss)
//! - 5 Interactive Shot Academy Drills

use crate::courts::Court;
use crate::roster::{character, Character, SpecialKind};

pub const RADIUS: f32 = 0.14;
const GRAVITY: f32 = 23.0;
pub const BASELINE: f32 = 8.95;
pub const SINGLES_WIDTH: f32 = 5.0;
pub const DOUBLES_WIDTH: f32 = 6.2;
const READY_DEPTH: f32 = 7.15;
const BUFFER: f32 = 0.24;
const CHARGE_TIME: f32 = 0.56;
pub const TOSS_TIME: f32 = 0.66;
pub const SWEET_TOSS: f32 = 0.40;
pub const MAX_PLAYERS: usize = 4;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub x: f32,
    pub z: f32,
    pub drive: bool, // A: Topspin (or Auto-Drive in Simple mode)
    pub slice: bool, // B: Slice
    pub flat: bool,  // Y: Flat laser shot
    pub lob: bool,   // X: Lob (Down + X => Drop Shot!)
    pub dash: bool,  // R1: Dash / Dive Save
    pub focus: bool, // L1: Hold = Flash Focus slow-mo; Tap at contact/full meter = Signature Flash Shot
}

impl Controls {
    pub fn shot(self, side: usize, simple: bool) -> Option<Shot> {
        if self.lob {
            // Pulling back (away from net) + X triggers soft Drop Shot!
            let pull_back = self.z * court_sign(side) > 0.45;
            if pull_back && !simple {
                Some(Shot::Drop)
            } else {
                Some(Shot::Lob)
            }
        } else if self.flat {
            Some(Shot::Flat)
        } else if self.slice {
            Some(Shot::Slice)
        } else if self.drive {
            Some(Shot::Topspin)
        } else {
            None
        }
    }

    #[cfg_attr(target_os = "emscripten", allow(dead_code))]
    pub fn pack(self) -> [u8; 3] {
        let q = |v: f32| (v.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8;
        let mut bits = 0u8;
        if self.drive {
            bits |= 1 << 0;
        }
        if self.slice {
            bits |= 1 << 1;
        }
        if self.flat {
            bits |= 1 << 2;
        }
        if self.lob {
            bits |= 1 << 3;
        }
        if self.dash {
            bits |= 1 << 4;
        }
        if self.focus {
            bits |= 1 << 5;
        }
        [q(self.x), q(self.z), bits]
    }

    #[cfg_attr(target_os = "emscripten", allow(dead_code))]
    pub fn unpack(bytes: [u8; 3]) -> Self {
        let u = |b: u8| (b as i8 as f32) / 127.0;
        let bits = bytes[2];
        Self {
            x: u(bytes[0]),
            z: u(bytes[1]),
            drive: bits & (1 << 0) != 0,
            slice: bits & (1 << 1) != 0,
            flat: bits & (1 << 2) != 0,
            lob: bits & (1 << 3) != 0,
            dash: bits & (1 << 4) != 0,
            focus: bits & (1 << 5) != 0,
        }
    }

    #[cfg_attr(target_os = "emscripten", allow(dead_code))]
    pub fn mirror_team1(self) -> Self {
        Self {
            x: -self.x,
            z: -self.z,
            ..self
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shot {
    #[default]
    Serve,
    Topspin,   // Red/Orange - beats heavy Slice
    Slice,     // Cyan - beats heavy Topspin
    Flat,      // Purple/Gold - beats heavy Flat
    Lob,       // Yellow/Pink - arcs over net rushers
    Drop,      // Mint/Green - dies short behind net
    StarSmash, // Golden Star-Point enhanced shot / overhead slam
    Super,     // Character Signature Flash Shot
}

impl Shot {
    pub fn counters(self, incoming: Shot) -> bool {
        matches!(
            (self, incoming),
            (Shot::Slice, Shot::Topspin) | (Shot::Topspin, Shot::Slice) | (Shot::Flat, Shot::Flat)
        )
    }

    #[allow(dead_code)]
    pub fn is_power(self) -> bool {
        matches!(
            self,
            Shot::Topspin | Shot::Flat | Shot::StarSmash | Shot::Super
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rules {
    #[default]
    Arcade5,
    Arcade(u8),
    Classic {
        games_to_win: u8,
    },
}

impl Rules {
    pub fn is_classic(self) -> bool {
        matches!(self, Rules::Classic { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MiniKind {
    RingShot = 0,
    TargetSmash = 1,
    EndlessRally = 2,
    BossCannon = 3,
}

impl MiniKind {
    pub const ALL: [MiniKind; 4] = [
        MiniKind::RingShot,
        MiniKind::TargetSmash,
        MiniKind::EndlessRally,
        MiniKind::BossCannon,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MatchMode {
    #[default]
    Singles,
    Doubles,
    Minigame(MiniKind),
    Academy(u8), // 0..5 drills
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Intro,
    Serve,
    Rally,
    Point(usize), // winning team 0 or 1
    Won(usize),   // winning team 0 or 1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub enum Event {
    Hit {
        slot: usize,
        team: usize,
        shot: Shot,
        perfect: bool,
        charged: bool,
        counter: bool,
        star: bool,
        speed_kmh: u16,
        combo: bool,
    },
    FlashBlock {
        slot: usize,
        team: usize,
        speed_kmh: u16,
    },
    GuardBreak {
        slot: usize,
    },
    NetCord {
        x: i16, // decimeters for Eq
    },
    Bounce {
        court: Court,
    },
    Point {
        winner: usize,
        ace: bool,
        game_won: bool,
        deuce: bool,
        match_point: bool,
    },
    Fault {
        double_fault: bool,
    },
    Let,
    Dash(usize),
    FocusStart(usize),
    StarSpawn,
    Squeak(usize),
    MiniScore {
        points: u32,
        boss_hit: bool,
    },
    Miss(usize),
}

pub fn team_of(slot: usize) -> usize {
    slot & 1
}

pub fn partner_of(slot: usize) -> usize {
    slot ^ 2
}

pub fn court_sign(team: usize) -> f32 {
    if team == 0 {
        1.0
    } else {
        -1.0
    }
}

fn length(horizontal: f32, depth: f32) -> f32 {
    (horizontal * horizontal + depth * depth).sqrt()
}

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub active: bool,
    pub human: bool,
    pub character: usize,
    pub x: f32,
    pub z: f32,
    pub vx: f32,
    pub vz: f32,
    pub energy: f32,
    pub charge: f32,
    pub dash: f32,
    pub dive: f32,
    pub stagger: f32,
    pub streak: u8,
    pub focusing: bool,
    pub swing_kind: Shot,
    pub cooldown: f32,
    pub squeak_cd: f32,
}

impl Default for Player {
    fn default() -> Self {
        Self::new(0, false, false)
    }
}

impl Player {
    pub fn new(character_id: usize, active: bool, human: bool) -> Self {
        Self {
            active,
            human,
            character: character_id % crate::roster::ROSTER_COUNT,
            x: 0.0,
            z: 0.0,
            vx: 0.0,
            vz: 0.0,
            energy: 0.0,
            charge: 0.0,
            dash: 0.0,
            dive: 0.0,
            stagger: 0.0,
            streak: 0,
            focusing: false,
            swing_kind: Shot::Topspin,
            cooldown: 0.0,
            squeak_cd: 0.0,
        }
    }

    pub fn spec(&self) -> &'static Character {
        character(self.character)
    }

    fn effective_speed(&self) -> f32 {
        let base = self.spec().speed;
        // Rin's Streak Surge passive: +5% per consecutive perfect hit up to 3 stacks
        let streak_bonus = if self.character == 0 {
            1.0 + 0.05 * self.streak.min(3) as f32
        } else {
            1.0
        };
        let charge_slow = if self.charge > 0.05 { 0.68 } else { 1.0 };
        let focus_boost = if self.focusing { 1.15 } else { 1.0 };
        base * streak_bonus * charge_slow * focus_boost
    }

    fn run(
        &mut self,
        dt: f32,
        team: usize,
        direction: [f32; 2],
        dash: bool,
        half_width: f32,
        friction: f32,
    ) -> (bool, bool) {
        let [horizontal, depth] = direction;
        let magnitude = length(horizontal, depth);
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.dash = (self.dash - dt).max(0.0);
        self.dive = (self.dive - dt).max(0.0);
        self.stagger = (self.stagger - dt).max(0.0);
        self.squeak_cd = (self.squeak_cd - dt).max(0.0);

        let mut squeaked = false;
        if self.stagger > 0.0 {
            let drag = (-dt * 7.5 * friction).exp();
            self.vx *= drag;
            self.vz *= drag;
        } else if self.dive > 0.0 {
            let drag = (-dt * 5.2 * friction).exp();
            self.vx *= drag;
            self.vz *= drag;
        } else {
            let burst = dash && self.cooldown == 0.0 && magnitude > 0.05;
            if burst {
                self.dash = 0.14;
                self.cooldown = self.spec().dash_cd;
                self.vx = horizontal * 16.4 / magnitude;
                self.vz = depth * 16.4 / magnitude;
                return (true, false);
            } else if self.dash == 0.0 {
                let speed = self.effective_speed() / magnitude.max(1.0);
                let target_vx = horizontal * speed;
                let target_vz = depth * speed;
                let change_x = target_vx - self.vx;
                let change_z = target_vz - self.vz;
                // Trigger shoe squeak on sharp reversal while moving fast!
                let cur_spd = length(self.vx, self.vz);
                if cur_spd > 5.5
                    && self.squeak_cd == 0.0
                    && (self.vx * target_vx + self.vz * target_vz) < -10.0
                {
                    squeaked = true;
                    self.squeak_cd = 0.42;
                }
                let accel_rate = 85.0 * friction;
                let acceleration =
                    (dt * accel_rate / length(change_x, change_z).max(0.001)).min(1.0);
                self.vx += change_x * acceleration;
                self.vz += change_z * acceleration;
            }
        }
        let next_x = self.x + self.vx * dt;
        let next_z = self.z + self.vz * dt;
        let sign = court_sign(team);
        let limit_x = half_width + 0.55;
        self.x = next_x.clamp(-limit_x, limit_x);
        self.z = sign * (next_z * sign).clamp(1.05, BASELINE + 0.55);
        if next_x != self.x {
            self.vx = 0.0;
        }
        if next_z != self.z {
            self.vz = 0.0;
        }
        (false, squeaked)
    }

    fn steer(&self, target: [f32; 2], pace: f32) -> [f32; 2] {
        let horizontal = target[0] - self.x;
        let depth = target[1] - self.z;
        let scale = pace / length(horizontal, depth).max(0.68);
        [horizontal * scale, depth * scale]
    }
}

#[derive(Default, Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Flight {
    pub shot: Shot,
    pub charged: bool,
    pub special: Option<SpecialKind>,
    pub origin: [f32; 3],
    pub landing: [f32; 2],
    pub duration: f32,
    pub lift: f32,
    pub bend: f32,
    pub s_curve: f32, // Arashi / Sol helical or S-curve secondary bend!
    pub rebound: [f32; 3],
    pub stance: [f32; 2],
    pub arrival: f32,
    pub speed_kmh: u16,
    pub spin_axis: [f32; 3],
    pub net_clip: bool,
    pub net_clipped: bool,
}

impl Flight {
    #[allow(clippy::too_many_arguments)]
    fn launch(
        origin: [f32; 3],
        landing: [f32; 2],
        shot: Shot,
        charged: bool,
        special: Option<SpecialKind>,
        pace: f32,
        spin_mult: f32,
        court: Court,
        receiver_z: f32,
    ) -> Self {
        let spec = court.info();
        let horizontal = landing[0] - origin[0];
        let depth = landing[1] - origin[2];
        let distance = length(horizontal * 0.55, depth);
        let surface_pace = pace * spec.speed_mult;
        let travel = |speed: f32| ((distance + 1.35) / (speed * surface_pace)).max(0.36);

        let (base_speed, mut retention, mut bounce) = match shot {
            Shot::Serve => (19.6, 0.78, 6.2),
            Shot::Topspin => (19.2, 0.84, 7.2),
            Shot::Flat => (23.4, 0.78, 5.4),
            Shot::Slice => (15.8, 0.68, 3.6),
            Shot::Lob => (12.0, 0.52, 7.9),
            Shot::Drop => (11.5, 0.24, 2.8),
            Shot::StarSmash => (26.2, 0.86, 5.8),
            Shot::Super => (28.2, 0.88, 5.2),
        };
        if charged {
            retention *= 1.08;
        }
        bounce *= spec.bounce_mult;

        let mut duration = match shot {
            Shot::Lob => (0.68 + distance * 0.044) / surface_pace.sqrt(),
            Shot::Drop => (0.56 + distance * 0.038) / surface_pace.sqrt(),
            _ => travel(base_speed),
        };

        let crossing = (-origin[2] / depth).clamp(0.08, 0.92);
        let clearance = 1.0 + RADIUS + 0.11;
        let net_lift = (clearance - origin[1] * (1.0 - crossing) - RADIUS * crossing)
            / (4.0 * crossing * (1.0 - crossing));

        let mut lift = match shot {
            Shot::Slice => (2.0 * duration * duration).min(1.25),
            Shot::Flat => (1.8 * duration * duration).min(1.15),
            Shot::Lob => 4.1 + 0.055 * distance,
            Shot::Drop => 1.75 + 0.03 * distance,
            Shot::StarSmash => (1.5 * duration * duration).min(1.05),
            Shot::Super => (1.6 * duration * duration).min(1.15),
            _ => GRAVITY * duration * duration / 7.8,
        }
        .max(net_lift);

        let mut bend = match shot {
            Shot::Slice => -landing[0].signum() * 0.62 * spin_mult * spec.spin_mult,
            Shot::Topspin if spin_mult > 1.3 => {
                landing[0].signum() * 0.35 * (spin_mult - 1.0) * spec.spin_mult
            }
            _ => 0.0,
        };
        let mut s_curve = 0.0;
        let mut post_bounce_kick_x = 0.0;
        let mut post_bounce_boost = 1.0;

        // Character-unique Signature Flash Shot physics!
        if shot == Shot::Super {
            match special {
                Some(SpecialKind::VoltFlash) => {
                    duration *= 0.92;
                    lift = net_lift.max(0.55);
                }
                Some(SpecialKind::PetalMirage) => {
                    post_bounce_boost = 1.38;
                    post_bounce_kick_x = landing[0].signum() * 4.5;
                }
                Some(SpecialKind::MeteorSmash) => {
                    lift = (net_lift + 0.95).max(1.8);
                    bounce *= 1.28;
                }
                Some(SpecialKind::PrismDropMix) => {
                    lift = (net_lift + 1.45).max(2.35);
                    retention = 0.42;
                }
                Some(SpecialKind::MaelstromCurve) => {
                    bend = -landing[0].signum() * 1.65;
                    s_curve = landing[0].signum() * 1.15;
                    post_bounce_kick_x = -landing[0].signum() * 6.2;
                }
                Some(SpecialKind::TidalCounter) => {
                    lift = net_lift.max(0.45);
                    bounce *= 0.62;
                    post_bounce_boost = 1.28;
                }
                Some(SpecialKind::RiptideVolley) => {
                    duration *= 0.88;
                    lift = net_lift;
                    bounce *= 0.65;
                }
                Some(SpecialKind::SolarFlare) => {
                    lift = (net_lift + 1.1).max(2.1);
                    s_curve = 0.85;
                    bounce *= 1.2;
                }
                None => {}
            }
        }

        let speed_kmh = ((distance / duration) * 8.6 + if charged { 14.0 } else { 0.0 })
            .clamp(92.0, 232.0)
            .round() as u16;

        let spin_axis = match shot {
            Shot::Topspin | Shot::StarSmash => [18.0 * spin_mult, 0.0, 0.0],
            Shot::Slice => [-15.0 * spin_mult, 12.0 * bend.signum(), 0.0],
            Shot::Flat => [6.0, 0.0, 14.0],
            Shot::Lob => [10.0, 0.0, 0.0],
            Shot::Drop => [-14.0, 0.0, 0.0],
            Shot::Super => [24.0, 16.0, 18.0],
            Shot::Serve => [14.0, 4.0, 0.0],
        };

        // Low fast shots have a rare chance to clip top net tape visually!
        let net_clip = matches!(shot, Shot::Flat | Shot::Slice | Shot::Serve)
            && (lift - net_lift).abs() < 0.02;

        let mut flight = Self {
            shot,
            charged,
            special,
            origin,
            landing,
            duration,
            lift,
            bend,
            s_curve,
            rebound: [
                ((horizontal - 4.0 * bend) * retention / duration) * post_bounce_boost
                    + post_bounce_kick_x,
                bounce,
                (depth * retention / duration) * post_bounce_boost,
            ],
            stance: [0.0; 2],
            arrival: 0.0,
            speed_kmh,
            spin_axis,
            net_clip,
            net_clipped: false,
        };
        flight.arrival = flight.intercept_time(receiver_z.abs());
        let [contact_x, _, contact_z] = flight.position(flight.arrival);
        flight.stance = [
            contact_x - contact_x.clamp(-0.76, 0.76),
            (contact_z + contact_z.signum() * 0.45).clamp(-BASELINE, BASELINE),
        ];
        flight
    }

    pub fn position(&self, elapsed: f32) -> [f32; 3] {
        if elapsed < self.duration {
            let fraction = elapsed / self.duration.max(0.001);
            let left = 1.0 - fraction;
            let curve = 4.0 * fraction * left;
            let s = (fraction * std::f32::consts::TAU).sin() * fraction * left * self.s_curve;
            [
                self.origin[0] * left + self.landing[0] * fraction + self.bend * curve + s,
                self.origin[1] * left + RADIUS * fraction + self.lift * curve,
                self.origin[2] * left + self.landing[1] * fraction,
            ]
        } else {
            let after = elapsed - self.duration;
            [
                self.landing[0] + after * self.rebound[0],
                RADIUS + (after * (self.rebound[1] - 0.5 * GRAVITY * after)).max(0.0),
                self.landing[1] + after * self.rebound[2],
            ]
        }
    }

    fn intercept_time(&self, ready: f32) -> f32 {
        let depth = self.landing[1].abs();
        if ready < 6.4 && depth > ready + 0.6 && self.shot != Shot::Drop {
            let distance = self.origin[2].abs() + depth;
            let volley = self.duration * (1.0 - (depth - ready + 0.55) / distance.max(0.1));
            if volley > 0.1 && (0.45..=2.2).contains(&self.position(volley)[1]) {
                return volley;
            }
        }
        let delay = if self.rebound[2].abs() > 0.2 {
            (BASELINE - depth - 0.45) / self.rebound[2].abs()
        } else {
            0.05
        };
        self.duration + delay.clamp(0.0, 0.145)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Swing {
    shot: Option<Shot>,
    aim: [f32; 2],
    since_edge: f32,
    focus_tapped: bool,
}

impl Swing {
    fn update(
        &mut self,
        dt: f32,
        input: Controls,
        previous: Controls,
        team: usize,
        simple: bool,
        player: &mut Player,
    ) {
        let button = input.shot(team, simple);
        let prev_button = previous.shot(team, simple);
        let focus_edge = input.focus && !previous.focus;
        if focus_edge {
            self.focus_tapped = true;
        } else if !input.focus && self.since_edge > BUFFER {
            self.focus_tapped = false;
        }

        if button != prev_button || (focus_edge && player.energy >= 0.99) {
            self.since_edge = 0.0;
        } else {
            self.since_edge += dt;
        }

        if let Some(shot) = button {
            self.shot = Some(shot);
            player.swing_kind = shot;
            self.aim = [input.x, input.z];
            if player.stagger == 0.0 {
                player.charge = (player.charge + dt / CHARGE_TIME).min(1.0);
            }
        } else if focus_edge && player.energy >= 0.99 {
            self.shot = Some(Shot::Super);
            player.swing_kind = Shot::Super;
            self.aim = [input.x, input.z];
        } else if self.since_edge > BUFFER {
            self.shot = None;
            player.charge = 0.0;
        }
    }

    fn contact(
        &self,
        player: &Player,
        ball: [f32; 3],
        team: usize,
        incoming_super: bool,
    ) -> Option<(Shot, bool, bool)> {
        let shot = self.shot?;
        let depth = (player.z - ball[2]) * court_sign(team);
        let distance = length(player.x - ball[0], depth);
        let spec = player.spec();
        let reach = spec.reach + if player.dive > 0.0 { 0.85 } else { 0.0 };
        let timing = if incoming_super { 0.088 } else { spec.timing };
        let timed = self.since_edge <= timing;
        let ahead = if timed { 1.15 } else { 0.62 };
        if ball[2] * court_sign(team) < 0.55
            || !(0.24..=2.55).contains(&ball[1])
            || !(-0.78..=ahead).contains(&depth)
            || distance > reach
        {
            return None;
        }
        let perfect = timed && distance <= reach * 0.86 && depth >= -0.42;
        let charged = player.charge >= 0.70;
        Some((shot, perfect, charged))
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Tactic {
    keys: Controls,
    reaction: f32,
    hold: f32,
    release: f32,
    dash: bool,
    want_focus: bool,
}

#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)]
pub struct MiniTarget {
    pub active: bool,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub radius: f32,
    pub hp: u8,
    pub required_shot: Option<Shot>,
    pub phase: f32,
}

#[derive(Clone, Copy, Debug, Default)]
#[allow(dead_code)]
pub struct MinigameState {
    pub timer: f32,
    pub score: u32,
    pub combo: u32,
    pub targets: [MiniTarget; 6],
    pub boss_hp: i32,
    pub boss_max_hp: i32,
    pub drill_done: u8,
    pub drill_goal: u8,
}

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct Game {
    pub mode: MatchMode,
    pub court: Court,
    pub rules: Rules,
    pub specials_on: bool,
    pub simple_controls: bool,
    pub players: [Player; MAX_PLAYERS],
    pub ball: [f32; 3],
    pub ball_rot: [f32; 3],
    pub score: [u8; 2], // Points in Arcade / Points (0,1,2,3,4=Ad) in Classic
    pub games: [u8; 2], // Classic Games won in set
    pub tiebreak: bool, // Classic 7pt tiebreak
    pub faults: u8,     // Serve faults on current point
    pub phase: Phase,
    pub server: usize,        // Player slot 0..3
    pub receiver_team: usize, // Team 0 or 1 currently receiving
    pub rally: u32,
    pub last_hitter: usize,
    pub last_hit_shot: Shot,
    pub last_speed_kmh: u16,
    pub star_zone: Option<[f32; 3]>, // [x, z, team as f32]
    pub focus_slot: Option<usize>,
    pub time_scale: f32,
    pub match_point_announced: bool,
    pub minigame: MinigameState,
    pub tick_count: u32,
    difficulty: usize, // 0=Rookie, 1=Pro, 2=Ace, 3=Master
    random: u32,
    pub clock: f32,
    pub toss: f32,
    miss_time: Option<f32>,
    tactics: [Tactic; MAX_PLAYERS],
    pub flight: Flight,
    swings: [Swing; MAX_PLAYERS],
    previous: [Controls; MAX_PLAYERS],
}

impl Game {
    pub fn new(seed: u32, characters: [usize; 2], difficulty: usize, goal: u8) -> Self {
        Self::new_custom(
            seed,
            MatchMode::Singles,
            Court::Bay,
            Rules::Arcade(goal.max(1)),
            [
                characters[0],
                characters[1],
                (characters[0] + 2) % 8,
                (characters[1] + 2) % 8,
            ],
            [true, false, false, false],
            difficulty,
            true,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_custom(
        seed: u32,
        mode: MatchMode,
        court: Court,
        rules: Rules,
        chars: [usize; MAX_PLAYERS],
        humans: [bool; MAX_PLAYERS],
        difficulty: usize,
        specials_on: bool,
        simple_controls: bool,
    ) -> Self {
        let doubles = mode == MatchMode::Doubles;
        let players = [
            Player::new(chars[0], true, humans[0]),
            Player::new(chars[1], true, humans[1]),
            Player::new(chars[2], doubles, doubles && humans[2]),
            Player::new(chars[3], doubles, doubles && humans[3]),
        ];
        let mut game = Self {
            mode,
            court,
            rules,
            specials_on,
            simple_controls,
            players,
            ball: [0.0; 3],
            ball_rot: [0.0; 3],
            score: [0; 2],
            games: [0; 2],
            tiebreak: false,
            faults: 0,
            phase: Phase::Serve,
            server: 0,
            receiver_team: 1,
            rally: 0,
            last_hitter: 0,
            last_hit_shot: Shot::Serve,
            last_speed_kmh: 0,
            star_zone: None,
            focus_slot: None,
            time_scale: 1.0,
            match_point_announced: false,
            minigame: MinigameState::default(),
            tick_count: 0,
            difficulty: difficulty.min(3),
            random: seed ^ 0xa5b3_8961,
            clock: 0.0,
            toss: 0.0,
            miss_time: None,
            tactics: [Tactic::default(); MAX_PLAYERS],
            flight: Flight::default(),
            swings: [Swing::default(); MAX_PLAYERS],
            previous: [Controls::default(); MAX_PLAYERS],
        };
        game.setup_mode_state();
        game.ready();
        game
    }

    pub fn start_with_intro(&mut self) {
        self.phase = Phase::Intro;
        self.clock = 0.0;
    }

    #[allow(dead_code)]
    pub fn skip_intro(&mut self) {
        if self.phase == Phase::Intro {
            self.phase = Phase::Serve;
            self.clock = 0.0;
        }
    }

    pub fn half_width(&self) -> f32 {
        if self.mode == MatchMode::Doubles {
            DOUBLES_WIDTH
        } else {
            SINGLES_WIDTH
        }
    }

    pub fn is_doubles(&self) -> bool {
        self.mode == MatchMode::Doubles
    }

    pub fn is_deuce(&self) -> bool {
        self.rules.is_classic()
            && !self.tiebreak
            && self.score[0] >= 3
            && self.score[0] == self.score[1]
    }

    pub fn is_match_point(&self) -> bool {
        match self.mode {
            MatchMode::Minigame(_) | MatchMode::Academy(_) => false,
            _ => match self.rules {
                Rules::Arcade5 => self.score[0] >= 4 || self.score[1] >= 4,
                Rules::Arcade(g) => {
                    let target = g.saturating_sub(1);
                    self.score[0] >= target || self.score[1] >= target
                }
                Rules::Classic { games_to_win } => {
                    if self.tiebreak {
                        (self.score[0] >= 6 && self.score[0] > self.score[1])
                            || (self.score[1] >= 6 && self.score[1] > self.score[0])
                    } else {
                        let gp = |t: usize| self.score[t] >= 3 && self.score[t] > self.score[1 - t];
                        (self.games[0] + 1 >= games_to_win && gp(0))
                            || (self.games[1] + 1 >= games_to_win && gp(1))
                    }
                }
            },
        }
    }

    pub fn point_label(&self, team: usize) -> &'static str {
        if !self.rules.is_classic() || self.tiebreak {
            return match self.score[team] {
                0 => "0",
                1 => "1",
                2 => "2",
                3 => "3",
                4 => "4",
                5 => "5",
                6 => "6",
                7 => "7",
                8 => "8",
                9 => "9",
                _ => "10+",
            };
        }
        let s = self.score[team];
        let o = self.score[1 - team];
        match s {
            0 => "0",
            1 => "15",
            2 => "30",
            3 if o == 4 => "40",
            3 => "40",
            _ if s > o => "AD",
            _ => "40",
        }
    }

    #[cfg_attr(target_os = "emscripten", allow(dead_code))]
    pub fn state_hash(&self) -> u32 {
        let mut h = 0x811c_9dc5u32;
        let mut mix = |v: u32| {
            h ^= v;
            h = h.wrapping_mul(16_777_619);
        };
        mix(self.tick_count);
        mix(self.rally);
        mix(self.score[0] as u32 | ((self.score[1] as u32) << 8));
        mix(self.ball[0].to_bits());
        mix(self.ball[1].to_bits());
        mix(self.ball[2].to_bits());
        for p in &self.players {
            if p.active {
                mix(p.x.to_bits());
                mix(p.z.to_bits());
            }
        }
        h
    }

    fn setup_mode_state(&mut self) {
        match self.mode {
            MatchMode::Minigame(kind) => {
                self.minigame = MinigameState {
                    timer: match kind {
                        MiniKind::RingShot => 60.0,
                        MiniKind::TargetSmash => 60.0,
                        MiniKind::EndlessRally => 999.0,
                        MiniKind::BossCannon => 75.0,
                    },
                    score: 0,
                    combo: 0,
                    targets: [MiniTarget::default(); 6],
                    boss_hp: if kind == MiniKind::BossCannon { 12 } else { 0 },
                    boss_max_hp: if kind == MiniKind::BossCannon { 12 } else { 0 },
                    drill_done: 0,
                    drill_goal: 0,
                };
                self.spawn_minigame_targets(kind);
            }
            MatchMode::Academy(drill) => {
                self.minigame = MinigameState {
                    timer: 90.0,
                    drill_done: 0,
                    drill_goal: match drill {
                        0 => 4, // Charge shots
                        1 => 3, // Counter-shots
                        2 => 3, // Star Smashes
                        3 => 3, // Drop + Lob
                        _ => 2, // Flash Focus / Block
                    },
                    ..Default::default()
                };
                if drill == 4 {
                    self.players[0].energy = 1.0;
                    self.players[1].energy = 1.0;
                }
            }
            _ => {}
        }
    }

    fn spawn_minigame_targets(&mut self, kind: MiniKind) {
        match kind {
            MiniKind::RingShot => {
                for i in 0..3 {
                    let rx = (self.roll() - 0.5) * 7.2;
                    self.minigame.targets[i] = MiniTarget {
                        active: true,
                        x: rx,
                        y: 1.55 + (i as f32) * 0.45,
                        z: -0.25 - (i as f32) * 1.4,
                        radius: 1.05,
                        hp: 1,
                        required_shot: None,
                        phase: i as f32 * 1.7,
                    };
                }
            }
            MiniKind::TargetSmash => {
                for i in 0..6 {
                    let col = (i % 3) as f32 - 1.0;
                    let row = (i / 3) as f32;
                    self.minigame.targets[i] = MiniTarget {
                        active: true,
                        x: col * 2.8,
                        y: 0.45,
                        z: -3.6 - row * 3.5,
                        radius: 1.25,
                        hp: 1,
                        required_shot: None,
                        phase: i as f32,
                    };
                }
            }
            MiniKind::BossCannon => {
                self.minigame.targets[0] = MiniTarget {
                    active: true,
                    x: 0.0,
                    y: 1.45,
                    z: -7.4,
                    radius: 1.95,
                    hp: 12,
                    required_shot: Some(Shot::Slice),
                    phase: 0.0,
                };
            }
            MiniKind::EndlessRally => {}
        }
    }

    fn roll(&mut self) -> f32 {
        self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.random >> 8) as f32 / 16777216.0
    }

    pub fn ready(&mut self) {
        self.phase = Phase::Serve;
        let serve_team = team_of(self.server);
        self.receiver_team = 1 - serve_team;
        self.rally = 0;
        self.clock = 0.0;
        self.toss = 0.0;
        self.miss_time = None;
        self.star_zone = None;
        self.focus_slot = None;
        self.time_scale = 1.0;
        self.swings = [Swing::default(); MAX_PLAYERS];

        let total = usize::from(self.score[0]) + usize::from(self.score[1]);
        let lane = court_sign(total % 2);
        let doubles = self.is_doubles();

        for slot in 0..MAX_PLAYERS {
            let p = &mut self.players[slot];
            if !p.active {
                continue;
            }
            let t = team_of(slot);
            let sign = court_sign(t);
            let is_server = slot == self.server;
            let is_partner = doubles && slot == partner_of(self.server);
            let is_front_recv = doubles && t != serve_team && slot >= 2;
            if is_server {
                p.x = sign * lane * if doubles { 1.85 } else { 1.25 };
                p.z = sign * 8.45;
            } else if is_partner {
                // Server's partner starts up at the net on opposite side!
                p.x = -sign * lane * 2.15;
                p.z = sign * 3.15;
            } else if is_front_recv {
                // Returner's partner covers mid-net
                p.x = -sign * lane * 2.25;
                p.z = sign * 3.85;
            } else {
                p.x = sign * lane * if doubles { 2.1 } else { 0.45 };
                p.z = sign * READY_DEPTH;
            }
            p.vx = 0.0;
            p.vz = 0.0;
            p.charge = 0.0;
            p.dash = 0.0;
            p.dive = 0.0;
            p.stagger = 0.0;
            p.focusing = false;
            p.cooldown = 0.0;
        }
        self.ball = self.service_ball();
        self.plan(self.server);
        for s in 0..MAX_PLAYERS {
            if self.players[s].active && s != self.server {
                self.plan(s);
            }
        }
    }

    fn service_ball(&self) -> [f32; 3] {
        let player = self.players[self.server];
        let sign = court_sign(team_of(self.server));
        let progress = self.toss / SWEET_TOSS;
        [
            player.x + 0.72 * sign,
            1.15 + 1.42 * progress * (2.0 - progress),
            player.z - 0.44 * sign,
        ]
    }

    pub fn target(&self) -> Option<[f32; 2]> {
        (self.phase == Phase::Rally && self.clock < self.flight.duration)
            .then_some(self.flight.landing)
    }

    pub fn active_receiver_slot(&self) -> usize {
        let team = self.receiver_team;
        if !self.is_doubles() {
            return team;
        }
        let s0 = team;
        let s1 = team + 2;
        let st = self.flight.stance;
        let d0 = length(self.players[s0].x - st[0], self.players[s0].z - st[1]);
        let d1 = length(self.players[s1].x - st[0], self.players[s1].z - st[1]);
        if d0 <= d1 {
            s0
        } else {
            s1
        }
    }

    fn plan(&mut self, slot: usize) {
        if !self.players[slot].active {
            return;
        }
        let team = team_of(slot);
        let level = if team == 0 && !self.players[slot].human {
            // Helpful CPU partner in Co-op doubles!
            self.difficulty.max(1)
        } else {
            self.difficulty
        };
        let ai = self.players[slot].spec().ai;
        let opp_slot = if self.is_doubles() {
            let o0 = 1 - team;
            let o1 = o0 + 2;
            if self.players[o0].z.abs() > self.players[o1].z.abs() {
                o0
            } else {
                o1
            }
        } else {
            1 - team
        };
        let rival = self.players[opp_slot];
        let mut wing = if rival.x.abs() > 0.65 {
            -rival.x.signum()
        } else if self.roll() < 0.5 {
            -1.0
        } else {
            1.0
        };
        let smart_aim = [0.54, 0.72, 0.86, 0.94][level];
        if self.roll() > smart_aim {
            wing = -wing;
        }
        let width = [0.50, 0.58, 0.68, 0.78][level] + self.roll() * [0.42, 0.38, 0.32, 0.22][level];
        let variety = self.roll();
        let can_super = self.specials_on && self.players[slot].energy >= 1.0;

        // Smart AI counter-shot selection at higher difficulties!
        let counter_prob = [0.15, 0.42, 0.72, 0.90][level];
        let mut chosen = Shot::Topspin;
        if self.phase == Phase::Rally && self.flight.charged && self.roll() < counter_prob {
            chosen = match self.flight.shot {
                Shot::Topspin => Shot::Slice,
                Shot::Slice => Shot::Topspin,
                Shot::Flat => Shot::Flat,
                _ => Shot::Topspin,
            };
        } else if !can_super {
            let net_rush = self.phase == Phase::Rally && rival.z.abs() < 4.7;
            if variety
                < if net_rush {
                    ai.lob_bias + 0.28
                } else {
                    ai.lob_bias
                }
            {
                chosen = Shot::Lob;
            } else if variety < ai.lob_bias + ai.drop_bias && rival.z.abs() > 7.2 {
                chosen = Shot::Drop;
            } else if variety < ai.lob_bias + ai.drop_bias + ai.slice_bias {
                chosen = Shot::Slice;
            } else if variety < ai.lob_bias + ai.drop_bias + ai.slice_bias + ai.flat_bias {
                chosen = Shot::Flat;
            }
        }

        // Academy drills force helpful predictable CPU feeds!
        if let MatchMode::Academy(drill) = self.mode {
            if team == 1 {
                chosen = match drill {
                    1 => Shot::Topspin, // Feed heavy topspin to practice Slice counter
                    2 => Shot::Lob,     // Feed lob to trigger Star Smash
                    _ => Shot::Topspin,
                };
            }
        }

        let timed = self.roll() < [0.16, 0.42, 0.70, 0.88][level];
        let sign = court_sign(team);
        let z_aim = if chosen == Shot::Drop {
            sign * 0.9
        } else {
            sign * (self.roll() * 1.4 - 0.85)
        };
        self.tactics[slot] = Tactic {
            keys: Controls {
                x: wing * if can_super { 0.96 } else { width.min(1.0) },
                z: z_aim,
                drive: matches!(chosen, Shot::Topspin) || can_super,
                slice: chosen == Shot::Slice,
                flat: chosen == Shot::Flat,
                lob: matches!(chosen, Shot::Lob | Shot::Drop),
                dash: false,
                focus: can_super,
            },
            reaction: [0.21, 0.16, 0.11, 0.075][level] + self.roll() * 0.08,
            hold: if timed {
                0.38 + ai.charge_bias * 0.14
            } else {
                0.18 + self.roll() * 0.36
            },
            release: if timed { 0.045 } else { -1.0 },
            dash: self.roll() < [0.18, 0.34, 0.52, 0.72][level],
            want_focus: self.specials_on
                && self.flight.shot == Shot::Super
                && self.players[slot].energy >= 0.25
                && self.roll() < ai.focus_skill * [0.25, 0.50, 0.75, 0.92][level],
        };
    }

    pub fn autopilot(&self) -> Controls {
        self.automatic(0)
    }

    fn automatic(&self, slot: usize) -> Controls {
        let plan = self.tactics[slot];
        let idle = Controls::default();
        if !self.players[slot].active {
            return idle;
        }
        if self.phase == Phase::Serve && self.server == slot {
            return if self.clock > 0.22 + plan.reaction && self.toss < plan.hold {
                Controls {
                    focus: false,
                    ..plan.keys
                }
            } else {
                idle
            };
        }
        if self.phase != Phase::Rally || self.miss_time.is_some() {
            return idle;
        }
        let team = team_of(slot);
        if self.receiver_team != team {
            return idle;
        }
        if self.is_doubles() && self.active_receiver_slot() != slot {
            return idle;
        }
        let stance = self.flight.stance;
        let remaining = self.flight.arrival - self.clock;
        let player = self.players[slot];
        if self.clock < plan.reaction || remaining <= plan.release {
            return idle;
        }
        let distance = length(stance[0] - player.x, stance[1] - player.z);
        let dash = plan.dash && distance > 2.4 && distance > remaining * player.spec().speed * 0.66;
        let focus = plan.want_focus && remaining < 0.30 && remaining > 0.04;
        if remaining > plan.hold + 0.14 {
            let [x, z] = player.steer(stance, 1.0);
            Controls {
                x,
                z,
                dash,
                focus,
                ..idle
            }
        } else {
            Controls {
                dash,
                focus: focus || plan.keys.focus,
                ..plan.keys
            }
        }
    }

    fn footwork(&self, slot: usize, input: Controls) -> [f32; 2] {
        let player = self.players[slot];
        let team = team_of(slot);
        let stick = [input.x, input.z];
        let manual = length(input.x, input.z) > 0.12;
        let incoming = self.receiver_team == team
            && (!self.is_doubles() || self.active_receiver_slot() == slot);

        // Human player direct control when not mid-swing-lock
        if player.human && manual && (!incoming || self.swings[slot].shot.is_none()) {
            return stick;
        }

        // Non-receiving player (or Doubles partner) takes tactical court formation!
        if !incoming {
            let sign = court_sign(team);
            if self.is_doubles() {
                let partner = self.players[partner_of(slot)];
                let front_role = slot >= 2;
                let tx = if partner.x.abs() > 1.2 {
                    -partner.x.signum() * 2.25
                } else if front_role {
                    2.15 * sign
                } else {
                    -2.15 * sign
                };
                let tz = sign * if front_role { 3.35 } else { 6.85 };
                return player.steer([tx, tz], 0.56);
            }
            let net_bias = if self.flight.shot == Shot::Slice || self.flight.shot == Shot::Drop {
                3.7
            } else {
                6.65 - player.spec().ai.net_rush * 1.4
            };
            return player.steer([0.0, sign * net_bias], 0.50);
        }

        // Receiving player assisted/AI footwork
        let stance = self.flight.stance;
        let pace = if !player.human {
            if self.clock < self.tactics[slot].reaction {
                return [0.0; 2];
            }
            [0.72, 0.78, 0.85, 0.93][self.difficulty]
        } else if self.clock < 0.12 && !input.dash {
            return [0.0; 2];
        } else if self.simple_controls || self.difficulty == 0 {
            0.58
        } else {
            // Subtle assist on higher difficulties so D-pad still feels crisp without playing for you
            0.34
        };
        let mut direction = player.steer(stance, pace);
        if self.flight.shot == Shot::Lob && direction[1] * player.z > 0.0 {
            direction[1] *= 0.46;
        }
        direction
    }

    fn launch(
        &mut self,
        slot: usize,
        mut shot: Shot,
        perfect: bool,
        mut charged: bool,
        flash_block: bool,
    ) -> Event {
        let team = team_of(slot);
        let player = self.players[slot];
        let spec = player.spec();

        // Check Star Point bonus!
        let mut star = false;
        if let Some([sx, sz, steam]) = self.star_zone {
            if steam as usize == team && length(player.x - sx, player.z - sz) <= 1.65 {
                star = true;
                charged = true;
                if shot != Shot::Super && shot != Shot::Serve {
                    shot = Shot::StarSmash;
                }
            }
        }

        // Trigger Signature Flash Shot when meter full + A (in Simple) or L1/Focus!
        let wants_super = self.specials_on
            && player.energy >= 0.99
            && shot != Shot::Serve
            && (shot == Shot::Super
                || (self.simple_controls && matches!(shot, Shot::Topspin | Shot::Flat))
                || self.swings[slot].focus_tapped);
        if wants_super {
            shot = Shot::Super;
            charged = true;
        }

        // Check Counter-Shot Rock-Paper-Scissors!
        let incoming_charged = self.phase == Phase::Rally && self.flight.charged;
        let counter =
            self.phase == Phase::Rally && incoming_charged && shot.counters(self.flight.shot);
        let uncountered_heavy = self.phase == Phase::Rally
            && incoming_charged
            && !counter
            && !perfect
            && !flash_block
            && !matches!(shot, Shot::Super | Shot::StarSmash);

        // Apply Knockback Stagger if defender failed to counter a heavy charged shot!
        let mut weak_return = player.dive > 0.0;
        if uncountered_heavy {
            let hitter_spec = self.players[self.last_hitter].spec();
            let kb_mult = if hitter_spec.id == 2 { 1.75 } else { 1.0 } * (1.0 - spec.knockback_res);
            let push = court_sign(team) * 7.8 * kb_mult;
            self.players[slot].vz += push;
            self.players[slot].stagger = 0.25 * kb_mult;
            weak_return = true;
        }

        // Shio's Riptide Net passive: pre-bounce volleys gain +20% speed & +18% instant meter!
        let is_volley = self.phase == Phase::Rally && self.clock < self.flight.duration;
        let volley_bonus = if is_volley && spec.id == 6 { 1.20 } else { 1.0 };

        // Team Combo detection in 2v2 Doubles!
        let combo = self.is_doubles()
            && self.rally >= 2
            && is_volley
            && matches!(self.last_hit_shot, Shot::Slice | Shot::Drop | Shot::Lob);

        let [aim_x, aim_z] = self.swings[slot].aim;
        let forward = -court_sign(team);
        let court_w = self.half_width();
        let (width, depth, range) = match shot {
            Shot::Serve => (3.55, 5.45, 0.90),
            Shot::Topspin => (court_w * 0.85, 6.75, 1.45),
            Shot::Flat => (court_w * 0.88, 7.15, 1.40),
            Shot::Slice => (court_w * 0.84, 4.45, 1.20),
            Shot::Lob => (court_w * 0.78, 7.75, 0.80),
            Shot::Drop => (court_w * 0.72, 2.25, 0.65),
            Shot::StarSmash => (court_w * 0.92, 6.85, 1.35),
            Shot::Super => (court_w * 0.93, 7.10, 1.30),
        };
        let precision = if perfect || counter || flash_block || star {
            1.0
        } else {
            player.charge * 0.75
        };
        let scatter = if weak_return {
            0.95
        } else {
            (1.0 - precision) * 0.06 / spec.timing
        };
        let rival = self.players[1 - team];
        let aim = if aim_x.abs() >= 0.12 {
            aim_x * spec.aim_bonus
        } else if matches!(shot, Shot::Super | Shot::StarSmash) {
            -rival.x.signum() * 0.90
        } else {
            (-player.x * 0.15 - rival.x * 0.12).clamp(-0.68, 0.68)
        };
        let mut target_x = aim * (width + precision * 0.28) + (self.roll() - 0.5) * scatter;
        let mut target_z = depth + aim_z * forward * range + (self.roll() - 0.5) * scatter;
        if weak_return {
            target_x *= 0.55;
            target_z = target_z.clamp(3.2, 5.8);
        }
        let landing = [
            target_x.clamp(-(court_w - 0.25), court_w - 0.25),
            forward * target_z.clamp(1.75, 8.45),
        ];

        let mut pace = spec.power
            * volley_bonus
            * (0.88
                + 0.16 * player.charge
                + if perfect { 0.10 } else { 0.0 }
                + if counter { 0.12 } else { 0.0 }
                + if flash_block { 0.18 } else { 0.0 }
                + if star { 0.16 } else { 0.0 }
                - if weak_return { 0.16 } else { 0.0 })
            * (1.0 + self.rally.min(14) as f32 * 0.009);
        if spec.id == 5 && shot == Shot::Super {
            // Gan's Tidal Counter absorbs incoming pace!
            pace *= 1.15;
        }

        let special_kind = (shot == Shot::Super).then_some(spec.special);
        let spin_boost = spec.spin * if spec.id == 7 && perfect { 1.25 } else { 1.0 };
        self.flight = Flight::launch(
            self.ball,
            landing,
            shot,
            charged || counter || star,
            special_kind,
            pace,
            spin_boost,
            self.court,
            rival.z,
        );
        self.last_speed_kmh = self.flight.speed_kmh;

        // Energy & Streak updates
        if perfect || counter || flash_block {
            self.players[slot].streak = self.players[slot].streak.saturating_add(1).min(9);
        } else {
            self.players[slot].streak = 0;
        }
        self.players[slot].energy = if shot == Shot::Super {
            0.0
        } else {
            let mut gain = if shot == Shot::Serve { 0.07 } else { 0.14 };
            if perfect {
                gain += 0.09;
            }
            if counter {
                gain += 0.18;
            }
            if flash_block {
                gain += 0.25;
            }
            if combo {
                gain += 0.15;
            }
            if is_volley && spec.id == 6 {
                gain += 0.18;
            }
            if spec.id == 0 && perfect {
                gain *= 1.15;
            }
            (player.energy + gain).min(1.0)
        };
        self.players[slot].charge = 0.0;
        self.players[slot].focusing = false;
        self.focus_slot = None;
        self.time_scale = 1.0;
        self.swings[slot] = Swing::default();

        // Spawn Star Point on receiver's side if return was weak/shallow/lob, or Sol's passive!
        let next_team = 1 - team;
        let sol_bonus = if self.players[next_team].character == 7 {
            0.25
        } else {
            0.0
        };
        let spawn_star = weak_return
            || (shot == Shot::Lob && landing[1].abs() < 6.4)
            || (self.rally >= 3 && self.roll() < 0.14 + sol_bonus);
        self.star_zone = if spawn_star && !matches!(shot, Shot::Super | Shot::StarSmash) {
            Some([landing[0], landing[1], next_team as f32])
        } else {
            None
        };

        // Update Academy drill progress!
        if let MatchMode::Academy(drill) = self.mode {
            if team == 0 {
                let hit_goal = match drill {
                    0 => charged,
                    1 => counter,
                    2 => star || shot == Shot::StarSmash,
                    3 => matches!(shot, Shot::Drop | Shot::Lob),
                    _ => flash_block || self.players[slot].focusing,
                };
                if hit_goal {
                    self.minigame.drill_done = self.minigame.drill_done.saturating_add(1);
                }
            }
        }

        self.phase = Phase::Rally;
        self.rally += 1;
        self.last_hitter = slot;
        self.last_hit_shot = shot;
        self.receiver_team = next_team;
        self.clock = 0.0;
        for s in 0..MAX_PLAYERS {
            if self.players[s].active && team_of(s) == next_team {
                self.plan(s);
            }
        }

        if flash_block {
            Event::FlashBlock {
                slot,
                team,
                speed_kmh: self.flight.speed_kmh,
            }
        } else {
            Event::Hit {
                slot,
                team,
                shot,
                perfect,
                charged: self.flight.charged,
                counter,
                star,
                speed_kmh: self.flight.speed_kmh,
                combo,
            }
        }
    }

    fn award(&mut self) -> Event {
        let winner = 1 - self.receiver_team;
        let ace = self.rally == 1 && team_of(self.server) == winner;
        self.faults = 0;
        self.focus_slot = None;
        self.time_scale = 1.0;

        // Minigame Endless Rally ends on miss!
        if self.mode == MatchMode::Minigame(MiniKind::EndlessRally) {
            self.phase = Phase::Won(0);
            self.clock = 0.0;
            return Event::Point {
                winner,
                ace: false,
                game_won: true,
                deuce: false,
                match_point: false,
            };
        }

        let mut game_won = false;
        let mut match_won = false;
        let mut deuce = false;

        match self.rules {
            Rules::Arcade5 => {
                self.score[winner] += 1;
                if self.score[winner] >= 5 {
                    match_won = true;
                }
            }
            Rules::Arcade(goal) => {
                self.score[winner] += 1;
                if self.score[winner] >= goal {
                    match_won = true;
                }
            }
            Rules::Classic { games_to_win } => {
                if self.tiebreak {
                    self.score[winner] += 1;
                    if self.score[winner] >= 7 && self.score[winner] >= self.score[1 - winner] + 2 {
                        self.games[winner] += 1;
                        game_won = true;
                        match_won = true;
                    }
                } else {
                    let s = self.score[winner];
                    let o = self.score[1 - winner];
                    if s < 3 {
                        self.score[winner] += 1;
                        if self.score[winner] == 3 && o == 3 {
                            deuce = true;
                        }
                    } else if s == 3 && o < 3 {
                        game_won = true;
                    } else if s == 3 && o == 3 {
                        self.score[winner] = 4; // Advantage
                    } else if s == 3 && o == 4 {
                        self.score[1 - winner] = 3; // Back to Deuce!
                        deuce = true;
                    } else {
                        game_won = true;
                    }
                    if game_won {
                        self.games[winner] += 1;
                        self.score = [0, 0];
                        if self.games[winner] >= games_to_win
                            && self.games[winner] >= self.games[1 - winner] + 1
                        {
                            if self.games[winner] == self.games[1 - winner] {
                                self.tiebreak = true;
                            } else {
                                match_won = true;
                            }
                        } else if self.games[0] == games_to_win - 1
                            && self.games[1] == games_to_win - 1
                            && games_to_win >= 2
                        {
                            self.tiebreak = true;
                        }
                    }
                }
            }
        }

        // Academy win check
        if let MatchMode::Academy(_) = self.mode {
            if self.minigame.drill_done >= self.minigame.drill_goal {
                match_won = true;
            }
        }

        self.phase = if match_won {
            Phase::Won(winner)
        } else {
            Phase::Point(winner)
        };
        self.clock = 0.0;
        for p in &mut self.players {
            p.vx = 0.0;
            p.vz = 0.0;
            p.dash = 0.0;
            p.dive = 0.0;
            p.stagger = 0.0;
            p.charge = 0.0;
            p.focusing = false;
        }
        // Losing side gets slight comeback meter
        for s in 0..MAX_PLAYERS {
            if self.players[s].active && team_of(s) == self.receiver_team {
                self.players[s].energy = (self.players[s].energy + 0.12).min(1.0);
            }
        }
        let mp = !match_won && self.is_match_point();
        Event::Point {
            winner,
            ace,
            game_won,
            deuce,
            match_point: mp,
        }
    }

    fn advance_server(&mut self) {
        if self.is_doubles() {
            // Authentic doubles serve order: 0 (A1) -> 1 (B1) -> 2 (A2) -> 3 (B2)
            self.server = (self.server + 1) % 4;
        } else {
            self.server = 1 - self.server;
        }
    }

    fn serve(&mut self, dt: f32, input: Controls) -> Option<Event> {
        let slot = self.server;
        let team = team_of(slot);
        let court_f = self.court.info().friction;
        let hw = self.half_width();
        if self.swings[slot].shot.is_none() && self.toss == 0.0 {
            if self.players[slot].human {
                self.players[slot].run(dt, team, [input.x * 0.48, 0.0], false, hw, court_f);
                self.players[slot].x = self.players[slot].x.clamp(-3.4, 3.4);
                self.ball = self.service_ball();
            }
            return None;
        }
        self.players[slot].vx = 0.0;
        self.toss += dt;
        self.ball = self.service_ball();
        let released = input.shot(team, self.simple_controls).is_none();
        if self.toss >= TOSS_TIME || (released && self.toss >= 0.14) {
            let window = self.players[slot].spec().timing;
            let diff = (self.toss - SWEET_TOSS).abs();
            let perfect = released && diff < window;
            let chosen = self.swings[slot].shot.unwrap_or(Shot::Serve);

            // Classic Tennis Rules: wildly mistimed risky Flat serve triggers a Fault!
            if self.rules.is_classic()
                && chosen == Shot::Flat
                && diff > window * 2.15
                && self.players[slot].human
            {
                self.faults += 1;
                self.toss = 0.0;
                self.swings[slot] = Swing::default();
                if self.faults >= 2 {
                    self.receiver_team = team; // Double fault awards point to opponent!
                    self.award();
                    return Some(Event::Fault { double_fault: true });
                }
                self.ball = self.service_ball();
                return Some(Event::Fault {
                    double_fault: false,
                });
            }

            let serve_shot = if chosen == Shot::Slice {
                Shot::Slice
            } else if chosen == Shot::Flat {
                Shot::Flat
            } else {
                Shot::Serve
            };
            let ev = self.launch(slot, serve_shot, perfect, perfect, false);
            return Some(ev);
        }
        None
    }

    fn update_minigame_targets(&mut self, dt: f32) -> Option<Event> {
        let MatchMode::Minigame(kind) = self.mode else {
            return None;
        };
        if kind != MiniKind::EndlessRally {
            self.minigame.timer = (self.minigame.timer - dt).max(0.0);
            if self.minigame.timer <= 0.0 {
                self.phase = Phase::Won(0);
                return None;
            }
        }
        // Animate moving targets & check ball collisions
        let mut hit_ev = None;
        let ball = self.ball;
        let from_hero = self.phase == Phase::Rally && team_of(self.last_hitter) == 0;
        for target in &mut self.minigame.targets {
            if !target.active {
                continue;
            }
            target.phase += dt * 1.4;
            if kind == MiniKind::RingShot || kind == MiniKind::BossCannon {
                target.x = (target.phase * 0.85).sin() * 3.8;
            }
            if from_hero {
                let d = ((ball[0] - target.x).powi(2)
                    + (ball[1] - target.y).powi(2)
                    + (ball[2] - target.z).powi(2))
                .sqrt();
                if d <= target.radius {
                    if kind == MiniKind::BossCannon {
                        let bonus = if target.required_shot == Some(self.flight.shot)
                            || self.flight.charged
                        {
                            2
                        } else {
                            1
                        };
                        self.minigame.boss_hp = (self.minigame.boss_hp - bonus).max(0);
                        self.minigame.score += 250 * bonus as u32;
                        self.minigame.combo += 1;
                        // Rotate required weakness shot!
                        target.required_shot = Some(match self.minigame.combo % 3 {
                            0 => Shot::Slice,
                            1 => Shot::Topspin,
                            _ => Shot::Flat,
                        });
                        hit_ev = Some(Event::MiniScore {
                            points: 250 * bonus as u32,
                            boss_hit: true,
                        });
                        if self.minigame.boss_hp <= 0 {
                            self.minigame.score += 2000;
                            self.phase = Phase::Won(0);
                        }
                    } else {
                        target.active = false;
                        self.minigame.combo += 1;
                        let pts = 100 * self.minigame.combo.min(5);
                        self.minigame.score += pts;
                        if kind == MiniKind::RingShot {
                            self.minigame.timer = (self.minigame.timer + 3.0).min(75.0);
                        }
                        hit_ev = Some(Event::MiniScore {
                            points: pts,
                            boss_hit: false,
                        });
                    }
                    break;
                }
            }
        }
        // Respawn wave when cleared!
        if matches!(kind, MiniKind::RingShot | MiniKind::TargetSmash)
            && !self.minigame.targets.iter().any(|t| t.active)
        {
            self.minigame.score += 500;
            self.spawn_minigame_targets(kind);
        }
        if kind == MiniKind::EndlessRally {
            self.minigame.score = self.minigame.score.max(self.rally);
        }
        hit_ev
    }

    fn rally_tick(&mut self, dt: f32, inputs: [Controls; MAX_PLAYERS]) -> Option<Event> {
        let mut event = None;

        // L1 Flash Focus (Slow-Mo) handling — deterministic across single-player & 4P LAN!
        let mut active_focuser = None;
        if self.specials_on {
            for s in 0..MAX_PLAYERS {
                if !self.players[s].active {
                    continue;
                }
                // Full meter + L1 arms the Signature Super instead of draining it into slow-mo.
                let super_armed = self.players[s].energy >= 0.99
                    && (self.swings[s].focus_tapped || self.swings[s].shot == Some(Shot::Super));
                if super_armed {
                    self.players[s].focusing = false;
                    continue;
                }
                let want =
                    inputs[s].focus && self.players[s].energy >= 0.08 && self.miss_time.is_none();
                if want && (self.players[s].focusing || self.players[s].energy >= 0.18) {
                    if !self.players[s].focusing && self.focus_slot.is_none() {
                        event = Some(Event::FocusStart(s));
                    }
                    self.players[s].focusing = true;
                    self.players[s].energy = (self.players[s].energy - dt * 0.36).max(0.0);
                    if active_focuser.is_none() {
                        active_focuser = Some(s);
                    }
                } else {
                    self.players[s].focusing = false;
                }
            }
        }
        self.focus_slot = active_focuser;
        self.time_scale = if active_focuser.is_some() { 0.38 } else { 1.0 };

        let sim_dt = dt * self.time_scale;
        let bounce =
            self.clock < self.flight.duration && self.clock + sim_dt >= self.flight.duration;
        self.clock += sim_dt;
        if bounce {
            self.clock = self.flight.duration;
        }
        let prev_z = self.ball[2];
        self.ball = self.flight.position(self.clock);
        for axis in 0..3 {
            self.ball_rot[axis] = (self.ball_rot[axis] + self.flight.spin_axis[axis] * sim_dt)
                .rem_euclid(std::f32::consts::TAU);
        }

        // Net cord event when crossing z = 0 on a tight skimming shot!
        if self.flight.net_clip && !self.flight.net_clipped && prev_z * self.ball[2] <= 0.0 {
            self.flight.net_clipped = true;
            event = Some(Event::NetCord {
                x: (self.ball[0] * 10.0) as i16,
            });
        }

        let hw = self.half_width();
        let friction = self.court.info().friction;
        for slot in 0..MAX_PLAYERS {
            if !self.players[slot].active {
                continue;
            }
            let input = inputs[slot];
            let team = team_of(slot);
            // Focusing player moves at crisp speed even while world slows down!
            let p_dt = if self.players[slot].focusing {
                dt * 0.92
            } else {
                sim_dt
            };
            let direction = self.footwork(slot, input);
            let dash_edge = input.dash && !self.previous[slot].dash && self.miss_time.is_none();

            // Diving Save trigger when pressing R1 far from incoming ball!
            let ball_dist = length(
                self.ball[0] - self.players[slot].x,
                self.ball[2] - self.players[slot].z,
            );
            let can_dive = dash_edge
                && self.receiver_team == team
                && self.players[slot].dive == 0.0
                && self.players[slot].stagger == 0.0
                && ball_dist > self.players[slot].spec().reach * 0.92
                && ball_dist < self.players[slot].spec().reach + 1.55
                && (self.flight.arrival - self.clock).abs() < 0.28;
            if can_dive {
                let dx = self.ball[0] - self.players[slot].x;
                let dz = self.ball[2] - self.players[slot].z;
                let d = length(dx, dz).max(0.1);
                let dive_dur = if self.players[slot].character == 1 {
                    0.22
                } else {
                    0.34
                };
                self.players[slot].dive = dive_dur;
                self.players[slot].vx = dx / d * 14.2;
                self.players[slot].vz = dz / d * 14.2;
                // Auto-rescue shot on dive! (Tour detects `dive > 0` on the Hit event.)
                return Some(self.launch(slot, Shot::Lob, false, false, false));
            }

            let (dashed, squeaked) =
                self.players[slot].run(p_dt, team, direction, dash_edge, hw, friction);
            if dashed {
                event = Some(Event::Dash(slot));
            } else if squeaked && event.is_none() {
                event = Some(Event::Squeak(slot));
            }
        }

        // Gentle teammate separation in 2v2 Doubles so partners never visually merge!
        if self.is_doubles() {
            for (a, b) in [(0, 2), (1, 3)] {
                let dx = self.players[a].x - self.players[b].x;
                let dz = self.players[a].z - self.players[b].z;
                let dist = length(dx, dz);
                if dist < 1.05 && dist > 0.001 {
                    let push = (1.05 - dist) * 0.35;
                    let nx = dx / dist * push;
                    let nz = dz / dist * push;
                    self.players[a].x += nx;
                    self.players[a].z += nz;
                    self.players[b].x -= nx;
                    self.players[b].z -= nz;
                }
            }
        }

        if let Some(ev) = self.update_minigame_targets(sim_dt) {
            event = Some(ev);
        }

        if let Some(missed) = self.miss_time {
            if self.clock - missed >= 0.14 {
                return Some(self.award());
            }
            return event;
        }
        if bounce {
            return Some(Event::Bounce { court: self.court });
        }

        // Check contact for every active player on the receiving team!
        let rteam = self.receiver_team;
        let incoming_super = self.flight.shot == Shot::Super;
        for slot in [rteam, rteam + 2] {
            if !self.players[slot].active {
                continue;
            }
            if let Some((shot, perfect, charged)) =
                self.swings[slot].contact(&self.players[slot], self.ball, rteam, incoming_super)
            {
                if incoming_super {
                    if perfect {
                        return Some(self.launch(slot, Shot::Flat, true, true, true));
                    } else {
                        // Guard Break! Heavy knockback + weak pop-up
                        self.players[slot].stagger = 0.45;
                        self.players[slot].vz += court_sign(rteam) * 10.5;
                        self.launch(slot, Shot::Lob, false, false, false);
                        return Some(Event::GuardBreak { slot });
                    }
                }
                return Some(self.launch(slot, shot, perfect, charged, false));
            }
        }

        // Miss detection
        let active_r = self.active_receiver_slot();
        let receiver = &self.players[active_r];
        if self.clock > self.flight.duration
            && (self.ball[1] <= RADIUS
                || self.ball[0].abs() > hw + 1.85
                || self.ball[2].abs() > receiver.z.abs().max(BASELINE) + 0.82)
        {
            self.miss_time = Some(self.clock);
            return Some(Event::Miss(active_r));
        }
        event
    }

    pub fn tick(&mut self, dt: f32, input: Controls) -> Option<Event> {
        let mut all = [Controls::default(); MAX_PLAYERS];
        for slot in 0..MAX_PLAYERS {
            if !self.players[slot].active {
                continue;
            }
            all[slot] = if slot == 0 && self.players[0].human {
                input
            } else {
                self.automatic(slot)
            };
        }
        self.tick_multi(dt, all)
    }

    /// Multi-player deterministic tick accepting explicit controls for all 4 seats (human or AI).
    pub fn tick_multi(&mut self, dt: f32, mut inputs: [Controls; MAX_PLAYERS]) -> Option<Event> {
        if dt <= 0.0 || matches!(self.phase, Phase::Won(_)) {
            return None;
        }
        self.tick_count = self.tick_count.wrapping_add(1);

        // Fill AI inputs for any active non-human seat
        for slot in 0..MAX_PLAYERS {
            if self.players[slot].active && !self.players[slot].human {
                inputs[slot] = self.automatic(slot);
            }
        }

        if self.phase == Phase::Intro {
            self.clock += dt;
            if self.clock >= 1.95
                || inputs
                    .iter()
                    .enumerate()
                    .any(|(i, c)| self.players[i].human && (c.drive || c.slice || c.flat))
            {
                self.phase = Phase::Serve;
                self.clock = 0.0;
            }
            self.previous = inputs;
            return None;
        }

        if matches!(self.phase, Phase::Point(_)) {
            self.clock += dt;
            if self.clock >= 1.15 {
                if !self.rules.is_classic() || self.tiebreak || self.score == [0, 0] {
                    self.advance_server();
                }
                self.ready();
            }
            self.previous = inputs;
            return None;
        }

        let serving = self.phase == Phase::Serve;
        if serving {
            let s = self.server;
            self.swings[s].update(
                dt,
                inputs[s],
                self.previous[s],
                team_of(s),
                self.simple_controls,
                &mut self.players[s],
            );
            self.clock += dt;
            let event = self.serve(dt, inputs[s]);
            self.previous = inputs;
            return event;
        }

        for slot in 0..MAX_PLAYERS {
            if self.players[slot].active && team_of(slot) == self.receiver_team {
                self.swings[slot].update(
                    dt,
                    inputs[slot],
                    self.previous[slot],
                    team_of(slot),
                    self.simple_controls,
                    &mut self.players[slot],
                );
            }
        }
        let event = self.rally_tick(dt, inputs);
        self.previous = inputs;
        event
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STEP: f32 = 1.0 / 120.0;

    fn drive() -> Controls {
        Controls {
            drive: true,
            ..Controls::default()
        }
    }

    fn receive() -> Game {
        let mut game = Game::new(26, [0, 1], 1, 3);
        game.server = 1;
        game.ready();
        game.launch(1, Shot::Serve, false, false, false);
        game
    }

    fn next_hit(game: &mut Game, input: Controls) -> (usize, Shot, bool) {
        for _ in 0..300 {
            match game.tick(STEP, input) {
                Some(Event::Hit {
                    slot,
                    shot,
                    perfect,
                    ..
                }) => return (slot, shot, perfect),
                Some(Event::FlashBlock { slot, .. }) => return (slot, Shot::Flat, true),
                Some(Event::Miss(side)) => panic!("slot {side} missed"),
                _ => (),
            }
        }
        panic!("no hit after 2.5 seconds")
    }

    #[test]
    fn serve_waits_for_input_and_uses_toss_timing() {
        let mut tap = Game::new(0, [0, 1], 0, 1);
        for _ in 0..240 {
            assert_eq!(tap.tick(STEP, Controls::default()), None);
        }
        assert_eq!(tap.phase, Phase::Serve);
        assert_eq!(tap.target(), None);
        let mut timed = tap.clone();
        tap.tick(STEP, drive());
        assert_eq!(
            next_hit(&mut tap, Controls::default()),
            (0, Shot::Serve, false)
        );
        for _ in 0..48 {
            assert_eq!(timed.tick(STEP, drive()), None);
        }
        assert!(timed.players[0].charge > 0.70 && timed.ball[1] > 2.4);
        assert_eq!(
            next_hit(&mut timed, Controls::default()),
            (0, Shot::Serve, true)
        );
        assert!(timed.last_speed_kmh >= 120);
    }

    #[test]
    fn counter_shot_rock_paper_scissors_works() {
        assert!(Shot::Slice.counters(Shot::Topspin));
        assert!(Shot::Topspin.counters(Shot::Slice));
        assert!(Shot::Flat.counters(Shot::Flat));
        assert!(!Shot::Topspin.counters(Shot::Topspin));

        // Launch a heavy charged Topspin from CPU and return with Slice -> Counter!
        let mut game = Game::new(42, [0, 2], 1, 5);
        game.server = 1;
        game.ready();
        game.launch(1, Shot::Topspin, true, true, false);
        let slice = Controls {
            slice: true,
            ..Controls::default()
        };
        let mut got_counter = false;
        for _ in 0..240 {
            if let Some(Event::Hit {
                slot: 0, counter, ..
            }) = game.tick(STEP, slice)
            {
                got_counter = counter;
                break;
            }
        }
        assert!(got_counter, "Slice should counter incoming heavy Topspin");
    }

    #[test]
    fn doubles_mode_activates_four_players_and_rotates_serve() {
        let mut game = Game::new_custom(
            77,
            MatchMode::Doubles,
            Court::Clay,
            Rules::Arcade(3),
            [0, 1, 4, 5],
            [false, false, false, false],
            1,
            true,
            false,
        );
        assert!(game.is_doubles());
        assert_eq!(game.half_width(), DOUBLES_WIDTH);
        assert!(game.players.iter().all(|p| p.active));
        for _ in 0..20_000 {
            game.tick(STEP, Controls::default());
            if matches!(game.phase, Phase::Won(_)) {
                break;
            }
        }
        assert!(matches!(game.phase, Phase::Won(_)));
    }

    #[test]
    fn classic_tennis_scoring_reaches_deuce_and_wins_set() {
        let mut game = Game::new_custom(
            19,
            MatchMode::Singles,
            Court::Lawn,
            Rules::Classic { games_to_win: 2 },
            [0, 6, 2, 3],
            [false, false, false, false],
            1,
            true,
            false,
        );
        assert_eq!(game.point_label(0), "0");
        game.score = [3, 3];
        assert!(game.is_deuce());
        assert_eq!(game.point_label(0), "40");
        game.score = [4, 3];
        assert_eq!(game.point_label(0), "AD");
        // Play out full Classic match deterministically
        game.score = [0, 0];
        for _ in 0..60_000 {
            game.tick(STEP, Controls::default());
            if matches!(game.phase, Phase::Won(_)) {
                break;
            }
        }
        assert!(matches!(game.phase, Phase::Won(_)));
    }

    #[test]
    fn packed_controls_roundtrip_and_same_seed_replays_identically() {
        let ctrl = Controls {
            x: 0.75,
            z: -0.5,
            drive: true,
            slice: false,
            flat: true,
            lob: false,
            dash: true,
            focus: true,
        };
        let unpacked = Controls::unpack(ctrl.pack());
        assert!((unpacked.x - ctrl.x).abs() < 0.02);
        assert!((unpacked.z - ctrl.z).abs() < 0.02);
        assert_eq!(
            (
                unpacked.drive,
                unpacked.slice,
                unpacked.flat,
                unpacked.lob,
                unpacked.dash,
                unpacked.focus
            ),
            (ctrl.drive, ctrl.slice, ctrl.flat, ctrl.lob, ctrl.dash, ctrl.focus)
        );

        let mut a = receive();
        let mut b = a.clone();
        for _ in 0..600 {
            let ea = a.tick(STEP, Controls::default());
            let eb = b.tick(STEP, Controls::default());
            assert_eq!(ea, eb);
        }
        assert_eq!(a.state_hash(), b.state_hash());
    }

    #[test]
    fn all_eight_characters_and_four_courts_simulate_cleanly() {
        for hero in 0..8 {
            let rival = (hero + 1) % 8;
            let court = Court::from_index(hero);
            let mut game = Game::new_custom(
                100 + hero as u32,
                MatchMode::Singles,
                court,
                Rules::Arcade(2),
                [hero, rival, 0, 1],
                [false, false, false, false],
                hero % 4,
                true,
                false,
            );
            for _ in 0..18_000 {
                game.tick(STEP, Controls::default());
                if matches!(game.phase, Phase::Won(_)) {
                    break;
                }
            }
            assert!(
                matches!(game.phase, Phase::Won(_)),
                "match stalled for hero {hero}"
            );
        }
    }
}
