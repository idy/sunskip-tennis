const RADIUS: f32 = 0.14;
const GRAVITY: f32 = 23.0;
const BASELINE: f32 = 8.95;
const READY_DEPTH: f32 = 7.15;
const REACH: f32 = 1.64;
const BUFFER: f32 = 0.23;
const CHARGE_TIME: f32 = 0.48;
const TOSS_TIME: f32 = 0.60;

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Controls {
    pub x: f32,
    pub z: f32,
    pub drive: bool,
    pub slice: bool,
    pub lob: bool,
    pub dash: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Serve,
    Rally,
    Point(usize),
    Won(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Hit {
        side: usize,
        shot: Shot,
        perfect: bool,
    },
    Bounce,
    Point(usize),
    Dash(usize),
    Miss(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shot {
    Drive,
    Slice,
    Lob,
    Super,
    #[default]
    Serve,
}

impl Controls {
    fn shot(self) -> Option<Shot> {
        if self.lob {
            Some(Shot::Lob)
        } else if self.slice {
            Some(Shot::Slice)
        } else if self.drive {
            Some(Shot::Drive)
        } else {
            None
        }
    }
}

fn court_sign(side: usize) -> f32 {
    if side == 0 {
        1.0
    } else {
        -1.0
    }
}

fn length(horizontal: f32, depth: f32) -> f32 {
    (horizontal * horizontal + depth * depth).sqrt()
}

#[derive(Clone, Copy, Debug)]
struct Stats {
    speed: f32,
    power: f32,
    timing: f32,
}

const ROSTER: [Stats; 4] = [
    Stats {
        speed: 8.4,
        power: 1.00,
        timing: 0.095,
    },
    Stats {
        speed: 9.6,
        power: 0.95,
        timing: 0.080,
    },
    Stats {
        speed: 7.5,
        power: 1.10,
        timing: 0.075,
    },
    Stats {
        speed: 8.1,
        power: 0.97,
        timing: 0.145,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct Player {
    pub x: f32,
    pub z: f32,
    pub vx: f32,
    pub vz: f32,
    pub energy: f32,
    pub charge: f32,
    pub dash: f32,
    stats: Stats,
    cooldown: f32,
}

impl Player {
    fn new(character: usize) -> Self {
        Self {
            x: 0.0,
            z: 0.0,
            vx: 0.0,
            vz: 0.0,
            energy: 0.0,
            charge: 0.0,
            dash: 0.0,
            stats: ROSTER[character % ROSTER.len()],
            cooldown: 0.0,
        }
    }

    fn run(&mut self, dt: f32, side: usize, direction: [f32; 2], dash: bool) -> bool {
        let [horizontal, depth] = direction;
        let magnitude = length(horizontal, depth);
        self.cooldown = (self.cooldown - dt).max(0.0);
        self.dash = (self.dash - dt).max(0.0);
        let burst = dash && self.cooldown == 0.0 && magnitude > 0.05;
        if burst {
            self.dash = 0.13;
            self.cooldown = 1.25;
            self.vx = horizontal * 16.0 / magnitude;
            self.vz = depth * 16.0 / magnitude;
        } else if self.dash == 0.0 {
            let speed = self.stats.speed / magnitude.max(1.0);
            let change_x = horizontal * speed - self.vx;
            let change_z = depth * speed - self.vz;
            let acceleration = (dt * 87.0 / length(change_x, change_z).max(0.001)).min(1.0);
            self.vx += change_x * acceleration;
            self.vz += change_z * acceleration;
        }
        let next_x = self.x + self.vx * dt;
        let next_z = self.z + self.vz * dt;
        let sign = court_sign(side);
        self.x = next_x.clamp(-5.0, 5.0);
        self.z = sign * (next_z * sign).clamp(1.05, BASELINE);
        if next_x != self.x {
            self.vx = 0.0;
        }
        if next_z != self.z {
            self.vz = 0.0;
        }
        burst
    }

    fn steer(&self, target: [f32; 2], pace: f32) -> [f32; 2] {
        let horizontal = target[0] - self.x;
        let depth = target[1] - self.z;
        let scale = pace / length(horizontal, depth).max(0.68);
        [horizontal * scale, depth * scale]
    }
}

#[derive(Default, Clone, Copy, Debug)]
struct Flight {
    shot: Shot,
    origin: [f32; 3],
    landing: [f32; 2],
    duration: f32,
    lift: f32,
    bend: f32,
    rebound: [f32; 3],
    stance: [f32; 2],
    arrival: f32,
}

impl Flight {
    fn launch(
        origin: [f32; 3],
        landing: [f32; 2],
        shot: Shot,
        pace: f32,
        receiver: &Player,
    ) -> Self {
        let horizontal = landing[0] - origin[0];
        let depth = landing[1] - origin[2];
        let distance = length(horizontal * 0.55, depth);
        let travel = |speed: f32| ((distance + 1.45) / (speed * pace)).max(0.43);
        let (duration, retention, bounce) = match shot {
            Shot::Serve => (travel(18.8), 0.76, 6.3),
            Shot::Drive => (travel(19.6), 0.76, 6.0),
            Shot::Slice => (travel(15.8), 0.85, 4.1),
            Shot::Lob => ((0.64 + distance * 0.045) / pace.sqrt(), 0.54, 8.0),
            Shot::Super => (travel(27.0), 0.84, 5.0),
        };
        let crossing = -origin[2] / depth;
        let clearance = 1.0 + RADIUS + 0.12;
        let net_lift = (clearance - origin[1] * (1.0 - crossing) - RADIUS * crossing)
            / (4.0 * crossing * (1.0 - crossing));
        let lift = match shot {
            Shot::Slice => (2.2 * duration * duration).min(1.35),
            Shot::Lob => 3.8 + 0.05 * distance,
            _ => GRAVITY * duration * duration / 8.0,
        }
        .max(net_lift);
        let bend = if shot == Shot::Slice {
            -landing[0].signum() * 0.58
        } else {
            0.0
        };
        let mut flight = Self {
            shot,
            origin,
            landing,
            duration,
            lift,
            bend,
            rebound: [
                (horizontal - 4.0 * bend) * retention / duration,
                bounce,
                depth * retention / duration,
            ],
            ..Self::default()
        };
        flight.arrival = flight.intercept_time(receiver.z.abs());
        let [contact_x, _, contact_z] = flight.position(flight.arrival);
        flight.stance = [
            contact_x - contact_x.clamp(-0.76, 0.76),
            (contact_z + contact_z.signum() * 0.45).clamp(-BASELINE, BASELINE),
        ];
        flight
    }

    fn position(&self, elapsed: f32) -> [f32; 3] {
        if elapsed < self.duration {
            let fraction = elapsed / self.duration;
            let left = 1.0 - fraction;
            let curve = 4.0 * fraction * left;
            [
                self.origin[0] * left + self.landing[0] * fraction + self.bend * curve,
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
        if ready < 6.8 && depth > ready + 0.6 {
            let distance = self.origin[2].abs() + depth;
            let volley = self.duration * (1.0 - (depth - ready + 0.55) / distance);
            if (0.45..=2.2).contains(&self.position(volley)[1]) {
                return volley;
            }
        }
        let delay = (BASELINE - depth - 0.45) / self.rebound[2].abs();
        self.duration + delay.clamp(0.0, 0.135)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Swing {
    shot: Option<Shot>,
    aim: [f32; 2],
    since_edge: f32,
}

impl Swing {
    fn update(&mut self, dt: f32, input: Controls, previous: Controls, player: &mut Player) {
        let button = input.shot();
        if button != previous.shot() {
            self.since_edge = 0.0;
        } else {
            self.since_edge += dt;
        }
        if let Some(shot) = button {
            self.shot = Some(shot);
            self.aim = [input.x, input.z];
            player.charge = (player.charge + dt / CHARGE_TIME).min(1.0);
        } else if self.since_edge > BUFFER {
            self.shot = None;
            player.charge = 0.0;
        }
    }

    fn contact(&self, player: &Player, ball: [f32; 3], side: usize) -> Option<(Shot, bool)> {
        let shot = self.shot?;
        let depth = (player.z - ball[2]) * court_sign(side);
        let distance = length(player.x - ball[0], depth);
        let timed = self.since_edge <= player.stats.timing;
        let ahead = if timed { 1.05 } else { 0.55 };
        if ball[2] * court_sign(side) < 0.6
            || !(0.32..=2.36).contains(&ball[1])
            || !(-0.68..=ahead).contains(&depth)
            || distance > REACH
        {
            return None;
        }
        let perfect = timed && distance <= 1.38 && depth >= -0.38;
        Some((shot, perfect))
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Tactic {
    keys: Controls,
    reaction: f32,
    hold: f32,
    release: f32,
    dash: bool,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub players: [Player; 2],
    pub ball: [f32; 3],
    pub score: [u8; 2],
    pub phase: Phase,
    pub server: usize,
    pub receiver: usize,
    pub rally: u32,
    difficulty: usize,
    goal: u8,
    random: u32,
    clock: f32,
    toss: f32,
    miss_time: Option<f32>,
    tactic: Tactic,
    flight: Flight,
    swing: Swing,
    previous: [Controls; 2],
}

impl Game {
    pub fn new(seed: u32, players: [usize; 2], difficulty: usize, goal: u8) -> Self {
        let mut game = Self {
            players: players.map(Player::new),
            ball: [0.0; 3],
            score: [0; 2],
            phase: Phase::Serve,
            server: 0,
            receiver: 1,
            rally: 0,
            difficulty: difficulty.min(2),
            goal: goal.max(1),
            random: seed ^ 0xa5b3_8961,
            clock: 0.0,
            toss: 0.0,
            miss_time: None,
            tactic: Tactic::default(),
            flight: Flight::default(),
            swing: Swing::default(),
            previous: [Controls::default(); 2],
        };
        game.ready();
        game
    }

    fn roll(&mut self) -> f32 {
        self.random = self.random.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.random >> 8) as f32 / 16777216.0
    }

    fn ready(&mut self) {
        self.phase = Phase::Serve;
        self.receiver = 1 - self.server;
        self.rally = 0;
        self.clock = 0.0;
        self.toss = 0.0;
        self.miss_time = None;
        self.swing = Swing::default();
        let total = usize::from(self.score[0]) + usize::from(self.score[1]);
        let lane = court_sign((total / 2) % 2);
        for (side, player) in self.players.iter_mut().enumerate() {
            let serving = side == self.server;
            player.x = court_sign(side) * lane * if serving { 1.25 } else { 0.45 };
            player.z = court_sign(side) * if serving { 8.45 } else { READY_DEPTH };
            player.cooldown = 0.0;
        }
        self.ball = self.service_ball();
        self.plan(self.server);
    }

    fn service_ball(&self) -> [f32; 3] {
        let player = self.players[self.server];
        let progress = self.toss / 0.39;
        [
            player.x + 0.72 * court_sign(self.server),
            1.15 + 1.35 * progress * (2.0 - progress),
            player.z - 0.44 * court_sign(self.server),
        ]
    }

    pub fn target(&self) -> Option<[f32; 2]> {
        (self.phase == Phase::Rally && self.clock < self.flight.duration)
            .then_some(self.flight.landing)
    }

    fn plan(&mut self, side: usize) {
        let level = if side == 0 { 1 } else { self.difficulty };
        let rival = self.players[1 - side];
        let mut wing = if rival.x.abs() > 0.65 {
            -rival.x.signum()
        } else if self.roll() < 0.5 {
            -1.0
        } else {
            1.0
        };
        if self.roll() > [0.53, 0.72, 0.86][level] {
            wing = -wing;
        }
        let width = [0.51, 0.56, 0.61][level] + self.roll() * [0.46, 0.44, 0.39][level];
        let variety = self.roll();
        let smash = self.players[side].energy >= 1.0;
        let net_rush =
            self.phase == Phase::Rally && (self.flight.shot == Shot::Slice || rival.z.abs() < 4.8);
        let lob = !smash && variety < if net_rush { 0.35 } else { 0.07 };
        let slice = !smash && !lob && variety < if rival.z.abs() > 7.6 { 0.46 } else { 0.32 };
        let timed = self.roll() < [0.15, 0.40, 0.70][level];
        self.tactic = Tactic {
            keys: Controls {
                x: wing * if smash { 1.0 } else { width },
                z: court_sign(side) * (self.roll() * 1.5 - 0.95),
                drive: !lob && !slice,
                slice,
                lob,
                dash: false,
            },
            reaction: [0.20, 0.16, 0.13][level] + self.roll() * 0.10,
            hold: if timed {
                0.38
            } else {
                0.19 + self.roll() * 0.37
            },
            release: if timed { 0.045 } else { -1.0 },
            dash: self.roll() < [0.16, 0.32, 0.46][level],
        };
    }

    pub fn autopilot(&self) -> Controls {
        self.automatic(0)
    }

    fn automatic(&self, side: usize) -> Controls {
        let plan = self.tactic;
        let idle = Controls::default();
        if self.phase == Phase::Serve && self.server == side {
            return if self.clock > 0.21 + plan.reaction && self.toss < plan.hold {
                plan.keys
            } else {
                idle
            };
        }
        if self.phase != Phase::Rally || self.receiver != side || self.miss_time.is_some() {
            return idle;
        }
        let stance = self.flight.stance;
        let remaining = self.flight.arrival - self.clock;
        let player = self.players[side];
        if self.clock < plan.reaction || remaining <= plan.release {
            return idle;
        }
        let distance = length(stance[0] - player.x, stance[1] - player.z);
        let dash = plan.dash && distance > 2.5 && distance > remaining * player.stats.speed * 0.66;
        if remaining > plan.hold + 0.14 {
            let [x, z] = player.steer(stance, 1.0);
            Controls { x, z, dash, ..idle }
        } else {
            Controls { dash, ..plan.keys }
        }
    }

    fn footwork(&self, side: usize, input: Controls) -> [f32; 2] {
        let player = self.players[side];
        let stick = [input.x, input.z];
        let manual = length(input.x, input.z) > 0.12;
        let incoming = self.receiver == side;
        if side == 0 && manual && (!incoming || self.swing.shot.is_none()) {
            return stick;
        }
        if !incoming {
            let depth = if self.flight.shot == Shot::Slice {
                3.8
            } else {
                6.65
            };
            return player.steer([0.0, court_sign(side) * depth], 0.49);
        }
        let stance = self.flight.stance;
        let pace = if side == 1 {
            if self.clock < self.tactic.reaction {
                return [0.0; 2];
            }
            [0.72, 0.77, 0.81][self.difficulty]
        } else if self.clock < 0.12 && !input.dash {
            return [0.0; 2];
        } else {
            0.57
        };
        let mut direction = player.steer(stance, pace);
        if self.flight.shot == Shot::Lob && direction[1] * player.z > 0.0 {
            direction[1] *= 0.44;
        }
        direction
    }

    fn launch(&mut self, side: usize, mut shot: Shot, perfect: bool) -> Event {
        let player = self.players[side];
        if shot == Shot::Drive && player.energy >= 1.0 {
            shot = Shot::Super;
        }
        let [aim_x, aim_z] = self.swing.aim;
        let forward = -court_sign(side);
        let (width, depth, range) = match shot {
            Shot::Serve => (3.45, 5.5, 0.92),
            Shot::Drive => (4.12, 6.4, 1.52),
            Shot::Slice => (3.93, 3.85, 1.12),
            Shot::Lob => (3.90, 7.48, 0.84),
            Shot::Super => (4.48, 6.88, 1.26),
        };
        let precision = if perfect { 1.0 } else { player.charge * 0.72 };
        let scatter = (1.0 - precision) * 0.065 / player.stats.timing;
        let rival = self.players[1 - side];
        let aim = if aim_x.abs() >= 0.12 {
            aim_x
        } else if shot == Shot::Super {
            -rival.x.signum() * 0.88
        } else {
            (-player.x * 0.16 - rival.x * 0.10).clamp(-0.64, 0.64)
        };
        let landing = [
            (aim * (width + precision * 0.25) + (self.roll() - 0.5) * scatter).clamp(-4.68, 4.68),
            forward
                * (depth + aim_z * forward * range + (self.roll() - 0.5) * scatter)
                    .clamp(2.45, 8.35),
        ];
        let pace = player.stats.power
            * (0.89 + 0.14 * player.charge + if perfect { 0.10 } else { 0.0 })
            * (1.0 + self.rally.min(12) as f32 * 0.008);
        self.flight = Flight::launch(self.ball, landing, shot, pace, &rival);
        self.players[side].energy = if shot == Shot::Super {
            0.0
        } else {
            let gain = if shot == Shot::Serve { 0.06 } else { 0.15 };
            (player.energy + gain + if perfect { 0.09 } else { 0.0 }).min(1.0)
        };
        self.players[side].charge = 0.0;
        self.swing = Swing::default();
        self.phase = Phase::Rally;
        self.rally += 1;
        self.receiver = 1 - side;
        self.clock = 0.0;
        self.plan(self.receiver);
        Event::Hit {
            side,
            shot,
            perfect,
        }
    }

    fn award(&mut self) -> Event {
        let winner = 1 - self.receiver;
        self.score[winner] += 1;
        self.phase = if self.score[winner] >= self.goal {
            Phase::Won(winner)
        } else {
            Phase::Point(winner)
        };
        self.clock = 0.0;
        for player in &mut self.players {
            player.vx = 0.0;
            player.vz = 0.0;
            player.dash = 0.0;
            player.charge = 0.0;
        }
        let missed = &mut self.players[self.receiver];
        missed.energy = (missed.energy + 0.10).min(1.0);
        Event::Point(winner)
    }

    fn serve(&mut self, dt: f32, input: Controls) -> Option<Event> {
        if self.swing.shot.is_none() && self.toss == 0.0 {
            if self.server == 0 {
                let player = &mut self.players[0];
                player.run(dt, 0, [input.x * 0.45, 0.0], false);
                player.x = player.x.clamp(-3.2, 3.2);
                self.ball = self.service_ball();
            }
            return None;
        }
        self.players[self.server].vx = 0.0;
        self.toss += dt;
        self.ball = self.service_ball();
        let released = input.shot().is_none();
        if self.toss >= TOSS_TIME || (released && self.toss >= 0.14) {
            let window = self.players[self.server].stats.timing;
            let perfect = released && (self.toss - 0.39).abs() < window;
            return Some(self.launch(self.server, Shot::Serve, perfect));
        }
        None
    }

    fn rally_tick(&mut self, dt: f32, inputs: [Controls; 2]) -> Option<Event> {
        let bounce = self.clock < self.flight.duration && self.clock + dt >= self.flight.duration;
        self.clock += dt;
        if bounce {
            self.clock = self.flight.duration;
        }
        self.ball = self.flight.position(self.clock);
        let mut event = None;
        for (side, input) in inputs.into_iter().enumerate() {
            let direction = self.footwork(side, input);
            let dash = input.dash && !self.previous[side].dash && self.miss_time.is_none();
            if self.players[side].run(dt, side, direction, dash) {
                event = Some(Event::Dash(side));
            }
        }
        if let Some(missed) = self.miss_time {
            if self.clock - missed >= 0.12 {
                return Some(self.award());
            }
            return None;
        }
        if bounce {
            return Some(Event::Bounce);
        }
        let side = self.receiver;
        let player = &self.players[side];
        if let Some((shot, perfect)) = self.swing.contact(player, self.ball, side) {
            return Some(self.launch(side, shot, perfect));
        }
        if self.clock > self.flight.duration
            && (self.ball[1] <= RADIUS
                || self.ball[0].abs() > 5.0 + REACH
                || self.ball[2].abs() > player.z.abs() + 0.72)
        {
            self.miss_time = Some(self.clock);
            return Some(Event::Miss(side));
        }
        event
    }

    pub fn tick(&mut self, dt: f32, input: Controls) -> Option<Event> {
        if dt <= 0.0 || matches!(self.phase, Phase::Won(_)) {
            return None;
        }
        let inputs = [input, self.automatic(1)];
        if matches!(self.phase, Phase::Point(_)) {
            self.clock += dt;
            if self.clock >= 1.0 {
                self.server = 1 - self.server;
                self.ready();
            }
            self.previous = inputs;
            return None;
        }
        let serving = self.phase == Phase::Serve;
        let active = if serving { self.server } else { self.receiver };
        self.swing.update(
            dt,
            inputs[active],
            self.previous[active],
            &mut self.players[active],
        );
        let event = if serving {
            self.clock += dt;
            self.serve(dt, inputs[active])
        } else {
            self.rally_tick(dt, inputs)
        };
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
        game.launch(1, Shot::Serve, false);
        game
    }

    fn next_hit(game: &mut Game, input: Controls) -> (usize, Shot, bool) {
        for _ in 0..240 {
            match game.tick(STEP, input) {
                Some(Event::Hit {
                    side,
                    shot,
                    perfect,
                }) => return (side, shot, perfect),
                Some(Event::Miss(side)) => panic!("side {side} missed"),
                _ => (),
            }
        }
        panic!("no hit after two seconds")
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
        let mut held = tap.clone();
        tap.tick(STEP, drive());
        assert_eq!(
            next_hit(&mut tap, Controls::default()),
            (0, Shot::Serve, false)
        );
        for _ in 0..46 {
            assert_eq!(timed.tick(STEP, drive()), None);
        }
        assert!(timed.players[0].charge > 0.75 && timed.ball[1] > 2.4);
        assert_eq!(
            next_hit(&mut timed, Controls::default()),
            (0, Shot::Serve, true)
        );
        assert_eq!(next_hit(&mut held, drive()), (0, Shot::Serve, false));
        assert!(timed.flight.duration < held.flight.duration);
        assert!(held.flight.duration < tap.flight.duration);
        assert_eq!(held.players[0].charge, 0.0);
        assert_eq!(
            (held.phase, held.rally, held.receiver),
            (Phase::Rally, 1, 1)
        );
    }

    #[test]
    fn movement_is_bounded_and_dash_requires_an_edge() {
        let mut game = receive();
        let sprint = Controls {
            x: 1.0,
            z: -1.0,
            dash: true,
            ..Controls::default()
        };
        let origin = game.players[0];
        assert_eq!(game.tick(STEP, sprint), Some(Event::Dash(0)));
        let moving = game.players[0];
        assert!(moving.dash > 0.0 && moving.x > origin.x && moving.z < origin.z);
        for _ in 0..24 {
            assert_eq!(game.tick(STEP, sprint), None);
        }
        assert_eq!(game.players[0].dash, 0.0);
        game.players[0].cooldown = 0.0;
        assert_eq!(game.tick(STEP, sprint), None);
        game.tick(STEP, Controls::default());
        assert_eq!(game.tick(STEP, sprint), Some(Event::Dash(0)));
        for (side, player) in game.players.iter_mut().enumerate() {
            for direction in [[-1.0, -1.0], [1.0, 1.0]] {
                for _ in 0..300 {
                    player.run(STEP, side, direction, false);
                    assert!(player.x.abs() <= 5.0);
                    assert!((1.0..=9.0).contains(&(court_sign(side) * player.z)));
                }
            }
        }
    }

    #[test]
    fn release_near_contact_preserves_charge_and_rewards_timing() {
        let mut timed = receive();
        let aim = Controls {
            x: 1.0,
            z: -1.0,
            ..drive()
        };
        let frames = ((timed.flight.arrival - 0.065) / STEP).ceil() as usize;
        for _ in 0..frames {
            timed.tick(STEP, aim);
        }
        assert_eq!(timed.players[0].charge, 1.0);
        let mut held = timed.clone();
        assert_eq!(
            next_hit(&mut timed, Controls::default()),
            (0, Shot::Drive, true)
        );
        assert_eq!(next_hit(&mut held, aim), (0, Shot::Drive, false));
        assert!(timed.players[0].energy > held.players[0].energy);
        assert!(timed.flight.duration < held.flight.duration);
        let [horizontal, depth] = timed.target().unwrap();
        assert!(horizontal > 4.0 && depth < -7.0);
    }

    #[test]
    fn tap_buffer_expires_but_late_press_is_perfect() {
        let mut game = receive();
        game.tick(STEP, drive());
        for _ in 0..60 {
            game.tick(STEP, Controls::default());
        }
        assert_eq!(game.players[0].charge, 0.0);
        assert!(game.swing.shot.is_none());
        let frames = ((game.flight.arrival - game.clock - 0.075) / STEP) as usize;
        for _ in 0..frames {
            game.tick(STEP, Controls::default());
        }
        game.tick(STEP, drive());
        assert_eq!(
            next_hit(&mut game, Controls::default()),
            (0, Shot::Drive, true)
        );
    }

    #[test]
    fn only_drive_spends_full_energy() {
        let mut armed = receive();
        armed.players[0].energy = 1.0;
        let mut slice = armed.clone();
        let mut lob = armed.clone();
        let cut = Controls {
            slice: true,
            ..Controls::default()
        };
        let lift = Controls {
            lob: true,
            ..Controls::default()
        };
        assert_eq!(next_hit(&mut slice, cut), (0, Shot::Slice, false));
        assert_eq!(next_hit(&mut lob, lift), (0, Shot::Lob, false));
        assert_eq!(next_hit(&mut armed, drive()), (0, Shot::Super, false));
        assert_eq!(slice.players[0].energy, 1.0);
        assert_eq!(lob.players[0].energy, 1.0);
        assert_eq!(armed.players[0].energy, 0.0);
        assert!(armed.flight.duration < slice.flight.duration);
        assert!(slice.flight.duration < lob.flight.duration);
        assert!(slice.flight.rebound[1] < lob.flight.rebound[1]);
        assert!(slice.flight.landing[1].abs() < lob.flight.landing[1].abs());
    }

    #[test]
    fn trajectories_clear_net_and_land_at_target() {
        let receiver = Player::new(3);
        let shots = [
            Shot::Drive,
            Shot::Super,
            Shot::Slice,
            Shot::Serve,
            Shot::Lob,
        ];
        for shot in shots {
            for origin in [[4.8, 0.32, -0.61], [-4.9, 2.36, 8.9], [0.0, 1.2, 3.6]] {
                let landing = [-4.65, if origin[2] > 0.0 { -2.5 } else { 8.3 }];
                let flight = Flight::launch(origin, landing, shot, 1.3, &receiver);
                let crossing = origin[2] / (origin[2] - landing[1]);
                let [_, height, depth] = flight.position(flight.duration * crossing);
                assert!(depth.abs() < 0.001 && height > 1.0 + RADIUS);
                assert_eq!(flight.position(0.0), origin);
                assert_eq!(
                    flight.position(flight.duration),
                    [landing[0], RADIUS, landing[1]]
                );
                assert!(flight.position(flight.duration + 0.12)[1] > RADIUS);
            }
        }
    }

    #[test]
    fn bounce_miss_point_then_alternate_service() {
        let mut game = receive();
        let [horizontal, depth] = game.target().unwrap();
        let mut events = Vec::new();
        for _ in 0..400 {
            if let Some(event) = game.tick(STEP, Controls::default()) {
                events.push(event);
                assert_eq!(game.target(), None);
                if event == Event::Bounce {
                    assert_eq!(game.ball, [horizontal, RADIUS, depth]);
                }
                if event == Event::Point(1) {
                    assert_eq!(game.phase, Phase::Point(1));
                }
            }
            if game.phase == Phase::Serve {
                break;
            }
        }
        assert_eq!(events, [Event::Bounce, Event::Miss(0), Event::Point(1)]);
        assert_eq!(game.score, [0, 1]);
        assert_eq!(game.phase, Phase::Serve);
        assert_eq!((game.server, game.receiver, game.rally), (0, 1, 0));
        assert!(game.players[0].energy > 0.0);
    }

    #[test]
    fn athletes_change_speed_power_and_sweet_spot() {
        let mut players = [0, 1, 2, 3].map(Player::new);
        for player in &mut players {
            for _ in 0..40 {
                player.run(STEP, 0, [1.0, 0.0], false);
            }
        }
        assert!(players[1].x > players[0].x && players[0].x > players[2].x);
        let mut fox = Game::new(9, [0, 0], 1, 3);
        let mut panda = Game::new(9, [2, 0], 1, 3);
        next_hit(&mut fox, drive());
        next_hit(&mut panda, drive());
        assert!(panda.flight.duration < fox.flight.duration);
        let swing = Swing {
            shot: Some(Shot::Drive),
            since_edge: 0.12,
            ..Swing::default()
        };
        for (kind, player) in players.iter().enumerate() {
            let ball = [player.x + 0.5, 1.2, player.z];
            assert_eq!(
                swing.contact(player, ball, 0),
                Some((Shot::Drive, kind == 3))
            );
        }
    }

    #[test]
    fn same_seed_and_controls_replay_exactly() {
        for seed in [0, 513, u32::MAX] {
            let mut demo = Game::new(seed, [1, 2], 2, 3);
            let mut replay = Game::new(seed, [1, 2], 2, 3);
            for _ in 0..120 * 180 {
                let keys = demo.autopilot();
                assert_eq!(demo.tick(STEP, keys), replay.tick(STEP, keys));
                assert_eq!(demo.ball, replay.ball);
                assert_eq!(demo.target(), replay.target());
                assert_eq!(demo.phase, replay.phase);
                if matches!(demo.phase, Phase::Won(_)) {
                    break;
                }
            }
            assert!(matches!(demo.phase, Phase::Won(_)));
        }
    }

    #[test]
    fn demos_finish_across_seeds_roster_and_difficulty() {
        let mut wins = [0; 3];
        let mut seen = [false; 5];
        for (level, human_wins) in wins.iter_mut().enumerate() {
            for seed in 0..48 {
                let players = [seed % 4, (seed / 4) % 4];
                let goal = [1, 3, 5, 7][seed / 12];
                let mut game = Game::new(seed as u32, players, level, goal);
                let mut scores = [0; 2];
                let mut next_server = 0;
                for _ in 0..120 * 240 {
                    match game.tick(STEP, game.autopilot()) {
                        Some(Event::Hit { side, shot, .. }) => {
                            seen[shot as usize] = true;
                            assert_eq!(game.receiver, 1 - side);
                            if shot == Shot::Serve {
                                assert_eq!(side, next_server);
                                next_server = 1 - side;
                            }
                            let [horizontal, depth] = game.target().unwrap();
                            assert!(horizontal.abs() < 5.0 && depth.abs() < 9.0);
                            assert!(depth * court_sign(side) < 0.0);
                        }
                        Some(Event::Point(side)) => scores[side] += 1,
                        _ => (),
                    }
                    assert_eq!(scores, game.score);
                    assert!(game.ball[1] >= RADIUS && game.ball.iter().all(|val| val.is_finite()));
                    for player in &game.players {
                        assert!((0.0..=1.0).contains(&player.charge));
                        assert!((0.0..=1.0).contains(&player.energy));
                    }
                    if let Phase::Won(winner) = game.phase {
                        assert_eq!(scores[winner], goal);
                        assert!(scores[1 - winner] < goal);
                        *human_wins += usize::from(winner == 0);
                        assert_eq!(game.tick(STEP, drive()), None);
                        assert_eq!(game.phase, Phase::Won(winner));
                        assert_eq!(game.score, scores);
                        break;
                    }
                }
                assert!(
                    matches!(game.phase, Phase::Won(_)),
                    "seed {seed}, level {level}"
                );
            }
        }
        assert!(seen.into_iter().all(|played| played));
        assert!(wins[0] > wins[1] && wins[1] > wins[2], "{wins:?}");
    }
}
