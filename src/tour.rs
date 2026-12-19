//! Complete v2.0 game flow: Quick Play (1v1/2v2), 4-Cup Island Tour, LAN 4P Multiplayer,
//! 4 Arcade Minigames, 5 Playable Academy Drills, Trophy Room, and Broadcast FX state.

use crate::audio::{Cue, Track, UmpireCall};
use crate::courts::Court;
use crate::mesh::V;
#[cfg(not(target_os = "emscripten"))]
use crate::net::NetNotice;
use crate::net::{EmotePing, LanRole, LobbyState, RoomListing, Seat};
use crate::roster::{character, is_unlocked, ROSTER_COUNT};
use crate::save::Record;
use crate::tennis::{
    team_of, Controls, Event, Game, MatchMode, MiniKind, Phase, Rules, Shot, MAX_PLAYERS,
};
use gizlet_device_input::{Button, Frame};

pub const STEP: f32 = 1.0 / 120.0;
pub const CUT_TIME: f32 = 0.235;
pub const GOALS: [u8; 4] = [3, 5, 7, 2]; // 3pt, 5pt, 7pt Arcade, or Classic 2-Game Set!

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Screen {
    Home,
    Pick,
    Rival,
    CupSelect,
    Draw,
    Arcade,
    Trophy,
    LanHub,
    LanDirectIp,
    LanLobby,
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

    pub fn now(&self, button: Button) -> bool {
        self.held & (1 << button as u32) != 0
    }
    pub fn press(&self, button: Button) -> bool {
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
            flat: self.now(Y),
            lob: self.now(X),
            dash: self.now(R1),
            focus: self.now(L1),
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct DustPuff {
    pub pos: V,
    pub vel: V,
    pub life: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Callout {
    None,
    Perfect,
    Counter,
    StarSmash,
    Super,
    FlashBlock,
    GuardBreak,
    TeamCombo,
    Ace,
    Fault,
    DoubleFault,
    Let,
    Deuce,
    Lob,
    Drop,
    Slice,
    MiniHit,
}

pub struct Fx {
    pub trail: [V; 12],
    pub contact: V,
    pub shot: Shot,
    pub last: usize,
    pub bright: bool,
    pub age: f32,
    pub flash: f32,
    pub bounce: V,
    pub hop: f32,
    pub hands: [f32; MAX_PLAYERS],
    pub swings: [f32; MAX_PLAYERS],
    pub shots: [Shot; MAX_PLAYERS],
    pub point: f32,
    pub stop: f32,
    pub net_x: f32,
    pub net_age: f32,
    pub split_step: f32,
    pub callout: Callout,
    pub callout_age: f32,
    pub speed_kmh: u16,
    pub speed_age: f32,
    pub puffs: [DustPuff; 6],
    pub puff_cursor: usize,
    pub emotes: Vec<EmotePing>,
    pub vibration: Option<(f32, f32, u32)>,
}

impl Fx {
    fn new() -> Self {
        Self {
            trail: [[0.; 3]; 12],
            contact: [0.; 3],
            shot: Shot::Serve,
            last: 0,
            bright: false,
            age: 10.,
            flash: 0.,
            bounce: [0.; 3],
            hop: 10.,
            hands: [1.; MAX_PLAYERS],
            swings: [0.; MAX_PLAYERS],
            shots: [Shot::Topspin; MAX_PLAYERS],
            point: 0.,
            stop: 0.,
            net_x: 0.0,
            net_age: 10.0,
            split_step: 0.0,
            callout: Callout::None,
            callout_age: 10.0,
            speed_kmh: 0,
            speed_age: 10.0,
            puffs: [DustPuff::default(); 6],
            puff_cursor: 0,
            emotes: Vec::new(),
            vibration: None,
        }
    }

    fn spawn_puff(&mut self, pos: V, vel: V) {
        let idx = self.puff_cursor % self.puffs.len();
        self.puff_cursor = idx + 1;
        self.puffs[idx] = DustPuff {
            pos,
            vel,
            life: 1.0,
        };
    }

    fn set_callout(&mut self, kind: Callout) {
        self.callout = kind;
        self.callout_age = 0.0;
    }

    fn advance(&mut self, dt: f32) {
        self.age += dt;
        self.hop += dt;
        self.net_age += dt;
        self.callout_age += dt;
        self.speed_age += dt;
        self.split_step = (self.split_step - dt * 5.5).max(0.0);
        self.flash = (self.flash - dt * 3.8).max(0.);
        self.point += dt;
        for progress in &mut self.swings {
            if *progress > 0. {
                *progress += dt * 3.0;
                if *progress >= 1. {
                    *progress = 0.;
                }
            }
        }
        for p in &mut self.puffs {
            if p.life > 0.0 {
                p.life = (p.life - dt * 2.6).max(0.0);
                p.pos[0] += p.vel[0] * dt;
                p.pos[1] += p.vel[1] * dt;
                p.pos[2] += p.vel[2] * dt;
            }
        }
        for e in &mut self.emotes {
            e.age += dt;
        }
        self.emotes.retain(|e| e.age < 2.4);
    }
}

pub struct Tour {
    pub screen: Screen,
    pub row: usize,
    pub hero: usize,
    pub cpu: usize,
    pub level: usize,  // 0..4 (Rookie/Pro/Ace/Master)
    pub length: usize, // 0..4 (3, 5, 7, Classic)
    pub court: Court,
    pub doubles: bool,
    pub specials: bool,
    pub cup: bool,
    pub cup_id: usize, // 0..4 (Coral/Sunset/Emerald/Starlight)
    pub round: usize,
    pub arcade_pick: usize, // 0..4 minigames, 4..9 academy drills
    pub game: Game,
    pub record: Record,
    pub fx: Fx,
    pub cues: Vec<Cue>,
    pub lan: LanRole,
    pub lan_status: String,
    pub lan_ip_input: String,
    pub ip_key: usize,
    pub time: f32,
    pub elapsed: f32,
    pub longest: u32,
    pub perfect: u32,
    pub smashes: u32,
    pub counters: u32,
    pub match_top_kmh: u16,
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
        let simple = record.simple_controls;
        let ip = if record.recent_host.is_empty() {
            "10.199.1.1".into()
        } else {
            record.recent_host.clone()
        };
        let mut game = Game::new(seed, [0, 1], 0, 5);
        game.simple_controls = simple;
        Self {
            screen: Screen::Home,
            row: 0,
            hero: 0,
            cpu: 1,
            level: 0,
            length: 1,
            court: Court::Bay,
            doubles: false,
            specials: true,
            cup: false,
            cup_id: 0,
            round: 0,
            arcade_pick: 0,
            game,
            record,
            fx: Fx::new(),
            cues: Vec::with_capacity(12),
            lan: LanRole::None,
            lan_status: String::new(),
            lan_ip_input: ip,
            ip_key: 0,
            time: 0.,
            elapsed: 0.,
            longest: 0,
            perfect: 0,
            smashes: 0,
            counters: 0,
            match_top_kmh: 0,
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
        let c = character(id);
        self.text(c.name_en, c.name_cn)
    }

    pub fn active_court(&self) -> Court {
        match self.screen {
            Screen::Match | Screen::Pause | Screen::Result => self.game.court,
            Screen::CupSelect | Screen::Draw => Court::from_index(self.cup_id),
            Screen::LanLobby => self
                .lan_lobby_state()
                .map(|l| l.court)
                .unwrap_or(self.court),
            _ => self.court,
        }
    }

    pub fn music_track(&self) -> Track {
        match self.screen {
            Screen::Home | Screen::Exit | Screen::Guide => Track::Title,
            Screen::Pick
            | Screen::Rival
            | Screen::CupSelect
            | Screen::Draw
            | Screen::Arcade
            | Screen::Trophy
            | Screen::LanHub
            | Screen::LanDirectIp
            | Screen::LanLobby
            | Screen::Settings => Track::Menu,
            Screen::Result => {
                if matches!(self.game.phase, Phase::Won(w) if w == self.local_team()) {
                    Track::Victory
                } else {
                    Track::Menu
                }
            }
            Screen::Match | Screen::Pause => {
                if matches!(self.game.mode, MatchMode::Minigame(_)) {
                    Track::Minigame
                } else if self.game.is_match_point() || self.game.is_deuce() || self.game.tiebreak {
                    Track::Climax
                } else {
                    Track::for_court(self.game.court)
                }
            }
        }
    }

    pub fn trophy(&self) -> bool {
        self.cup && self.round == 2 && matches!(self.game.phase, Phase::Won(0))
    }

    pub fn cut(&self) -> Option<f32> {
        let local = self.local_slot();
        let allowed = !self.record.calm
            && self.screen == Screen::Match
            && self.fx.shot == Shot::Super
            && self.fx.stop > 0.
            && (self.fx.last == local || self.is_lan_active());
        allowed.then(|| (1. - self.fx.stop / CUT_TIME).clamp(0., 1.))
    }

    pub fn is_lan_active(&self) -> bool {
        !matches!(self.lan, LanRole::None)
    }

    pub fn local_slot(&self) -> usize {
        #[cfg(not(target_os = "emscripten"))]
        if let LanRole::Joined(c) = &self.lan {
            return c.slot.unwrap_or(0);
        }
        0
    }

    pub fn local_team(&self) -> usize {
        team_of(self.local_slot())
    }

    pub fn camera_flipped(&self) -> bool {
        self.local_team() == 1
    }

    pub fn visual_offset(&self, slot: usize) -> [f32; 2] {
        #[cfg(not(target_os = "emscripten"))]
        if let LanRole::Joined(c) = &self.lan {
            return c.visual_offset[slot];
        }
        let _ = slot;
        [0.0, 0.0]
    }

    pub fn lan_lobby_state(&self) -> Option<&LobbyState> {
        #[cfg(not(target_os = "emscripten"))]
        match &self.lan {
            LanRole::Hosting(h) => Some(&h.lobby),
            LanRole::Joined(c) => Some(&c.lobby),
            _ => None,
        }
        #[cfg(target_os = "emscripten")]
        None
    }

    pub fn lobby_seats(&self) -> [Seat; MAX_PLAYERS] {
        self.lan_lobby_state()
            .map(|l| l.seats.clone())
            .unwrap_or_default()
    }

    pub fn lan_rooms(&self) -> &[RoomListing] {
        #[cfg(not(target_os = "emscripten"))]
        if let LanRole::Finding(f) = &self.lan {
            return &f.rooms;
        }
        &[]
    }

    pub fn lan_host_addr(&self) -> String {
        #[cfg(not(target_os = "emscripten"))]
        if let LanRole::Hosting(h) = &self.lan {
            return h.local_addr_label();
        }
        String::new()
    }

    pub fn cup_rival(&self, stage: usize) -> usize {
        // Each cup's finals pits you against that cup's unlockable signature ace!
        let boss = 4 + (self.cup_id % 4);
        if stage == 2 {
            if boss == self.hero {
                (boss + 1) % ROSTER_COUNT
            } else {
                boss
            }
        } else {
            let mut r = (self.hero + stage + 1 + self.cup_id) % ROSTER_COUNT;
            if r == self.hero || r == boss {
                r = (r + 1) % ROSTER_COUNT;
            }
            r
        }
    }

    pub fn current_rules(&self) -> Rules {
        if self.cup {
            Rules::Arcade(5)
        } else if self.length == 3 {
            Rules::Classic { games_to_win: 2 }
        } else {
            Rules::Arcade(GOALS[self.length])
        }
    }

    pub fn score_to(&self) -> u8 {
        match self.current_rules() {
            Rules::Arcade5 => 5,
            Rules::Arcade(g) => g,
            Rules::Classic { games_to_win } => games_to_win,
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

    pub fn start_join_cli(&mut self, addr: &str) {
        #[cfg(not(target_os = "emscripten"))]
        {
            self.lan_ip_input = addr.to_string();
            match crate::net::ClientSession::connect(addr, &self.record.nickname, self.hero) {
                Ok(client) => {
                    self.lan = LanRole::Joined(client);
                    self.lan_status = self.text("CONNECTING...", "正在连接房主...").into();
                    self.go(Screen::LanLobby, 0);
                }
                Err(_) => {
                    self.lan_status = self.text("CONNECTION FAILED", "连接失败").into();
                    self.go(Screen::LanHub, 0);
                }
            }
        }
        #[cfg(target_os = "emscripten")]
        let _ = addr;
    }

    pub fn start(&mut self) {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        if self.cup {
            self.cpu = self.cup_rival(self.round);
            self.court = Court::from_index(self.cup_id);
        }
        let level = if self.cup {
            (self.round + usize::from(self.cup_id >= 2)).min(3)
        } else {
            self.level
        };
        let mode = if self.doubles && !self.cup {
            MatchMode::Doubles
        } else {
            MatchMode::Singles
        };
        let partner = (self.hero + 2) % ROSTER_COUNT;
        let opp2 = (self.cpu + 2) % ROSTER_COUNT;
        self.game = Game::new_custom(
            self.seed,
            mode,
            self.court,
            self.current_rules(),
            [self.hero, self.cpu, partner, opp2],
            [true, false, false, false],
            level,
            self.specials,
            self.record.simple_controls,
        );
        // Play sweeping arena flyover intro on Cup finals (keep Quick Play instant!)
        if self.cup && !self.record.calm {
            self.game.start_with_intro();
        }
        self.reset_match_stats();
        self.go(Screen::Match, 0);
    }

    fn start_arcade(&mut self) {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let (mode, court) = if self.arcade_pick < 4 {
            let kind = MiniKind::ALL[self.arcade_pick];
            (
                MatchMode::Minigame(kind),
                Court::from_index(self.arcade_pick),
            )
        } else {
            (MatchMode::Academy((self.arcade_pick - 4) as u8), Court::Bay)
        };
        self.game = Game::new_custom(
            self.seed,
            mode,
            court,
            Rules::Arcade(99),
            [self.hero, (self.hero + 1) % ROSTER_COUNT, 2, 3],
            [true, false, false, false],
            1,
            true,
            self.record.simple_controls,
        );
        self.reset_match_stats();
        self.go(Screen::Match, 0);
    }

    #[cfg_attr(target_os = "emscripten", allow(dead_code))]
    fn start_lan_match(&mut self, seed: u32) {
        let Some(lobby) = self.lan_lobby_state().cloned() else {
            return;
        };
        let mode = if lobby.doubles {
            MatchMode::Doubles
        } else {
            MatchMode::Singles
        };
        self.game = Game::new_custom(
            seed,
            mode,
            lobby.court,
            lobby.rules,
            lobby.heroes(),
            lobby.humans_mask(),
            1,
            lobby.specials,
            self.record.simple_controls,
        );
        self.reset_match_stats();
        self.go(Screen::Match, 0);
    }

    fn reset_match_stats(&mut self) {
        self.fx = Fx::new();
        self.longest = 0;
        self.perfect = 0;
        self.smashes = 0;
        self.counters = 0;
        self.match_top_kmh = 0;
    }

    fn close_lan(&mut self) {
        #[cfg(not(target_os = "emscripten"))]
        if let LanRole::Joined(c) = &self.lan {
            c.leave();
        }
        self.lan = LanRole::None;
        self.lan_status.clear();
    }

    fn cycle(value: usize, delta: i32, count: usize) -> usize {
        (value as i32 + delta).rem_euclid(count as i32) as usize
    }

    fn home_items(&self) -> Vec<&'static str> {
        let mut items = vec![
            self.text("QUICK PLAY", "快速对战"),
            self.text("ISLAND TOUR", "海岛巡回赛"),
        ];
        if LanRole::available() {
            items.push(self.text("LAN PLAY (4P)", "局域网联机"));
        }
        items.push(self.text("ARCADE & DOJO", "街机与道场"));
        items.push(self.text("TROPHIES", "奖杯与图鉴"));
        items.push(self.text("OPTIONS", "游戏设置"));
        items
    }

    pub fn home_labels(&self) -> Vec<&'static str> {
        self.home_items()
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
                Pick => self.go(Home, self.cup as usize),
                Result => {
                    if self.is_lan_active() {
                        #[cfg(not(target_os = "emscripten"))]
                        if let LanRole::Hosting(h) = &mut self.lan {
                            h.return_to_lobby();
                        }
                        self.go(LanLobby, 0);
                    } else {
                        self.go(Home, self.cup as usize);
                    }
                }
                CupSelect => self.go(Pick, 0),
                Draw => self.go(CupSelect, self.cup_id),
                Rival => self.go(Pick, 0),
                LanDirectIp => self.go(LanHub, 1),
                LanHub | LanLobby => {
                    self.close_lan();
                    self.go(Home, 2);
                }
                Arcade | Trophy | Guide | Settings => self.go(Home, 0),
                _ => self.go(Home, 0),
            }
            return;
        }

        let home_count = self.home_items().len();
        let count = match self.screen {
            Home => home_count,
            Settings => 5,
            Pause | Rival => 3,
            CupSelect => 4,
            Arcade => 9, // 4 Minigames + 5 Academy drills
            LanHub => 2 + self.lan_rooms().len().max(1),
            LanLobby => 5,
            Exit => 2,
            _ => 1,
        };
        if vert != 0 && count > 1 && self.screen != LanDirectIp {
            self.row = Self::cycle(self.row, vert, count);
            self.cues.push(Cue::Move);
        }
        let delta = if horiz != 0 { horiz } else { vert };
        if yes && self.screen != LanDirectIp {
            self.cues.push(Cue::Accept);
        }

        match self.screen {
            Home if yes => {
                let lan_on = LanRole::available();
                let idx = self.row;
                if idx == 0 {
                    self.cup = false;
                    self.go(Pick, 0);
                } else if idx == 1 {
                    self.cup = true;
                    self.round = 0;
                    self.go(Pick, 0);
                } else if lan_on && idx == 2 {
                    #[cfg(not(target_os = "emscripten"))]
                    {
                        self.lan = crate::net::RoomFinder::new()
                            .map(LanRole::Finding)
                            .unwrap_or(LanRole::None);
                    }
                    self.lan_status.clear();
                    self.go(LanHub, 0);
                } else {
                    let off = idx - usize::from(lan_on);
                    match off {
                        2 => self.go(Arcade, 0),
                        3 => self.go(Trophy, 0),
                        _ => self.go(Settings, 0),
                    }
                }
            }
            Pick => {
                if delta != 0 {
                    for _ in 0..ROSTER_COUNT {
                        self.hero = Self::cycle(self.hero, delta, ROSTER_COUNT);
                        if is_unlocked(self.hero, self.record.unlocked_chars) {
                            break;
                        }
                    }
                    if self.cpu == self.hero {
                        self.cpu = (self.hero + 1) % ROSTER_COUNT;
                    }
                    if !self.record.voices_off {
                        self.cues.push(Cue::Voice(self.hero));
                    }
                }
                if yes {
                    if !self.record.voices_off {
                        self.cues.push(Cue::Voice(self.hero));
                    }
                    self.go(if self.cup { CupSelect } else { Rival }, 0);
                }
            }
            CupSelect => {
                self.cup_id = self.row % 4;
                if yes {
                    self.round = 0;
                    self.court = Court::from_index(self.cup_id);
                    self.go(Draw, 0);
                }
            }
            Rival => {
                if horiz != 0 {
                    match self.row {
                        0 => {
                            self.cpu = Self::cycle(self.cpu, horiz, ROSTER_COUNT);
                            if self.cpu == self.hero {
                                self.cpu = Self::cycle(self.cpu, horiz, ROSTER_COUNT);
                            }
                        }
                        1 => self.level = Self::cycle(self.level, horiz, 4),
                        _ => self.length = Self::cycle(self.length, horiz, 4),
                    }
                    self.cues.push(Cue::Move);
                }
                // Extra v2 toggles directly on Quick Play without disturbing web/playtest.mjs row Ys!
                if pad.press(Button::L1) || pad.press(Button::R1) {
                    let dir = if pad.press(Button::R1) { 1 } else { -1 };
                    self.court = Court::from_index(Self::cycle(self.court.index(), dir, 4));
                    self.cues.push(Cue::Move);
                }
                if pad.press(Button::X) {
                    self.doubles ^= true;
                    self.cues.push(Cue::Move);
                }
                if pad.press(Button::Y) {
                    self.specials ^= true;
                    self.cues.push(Cue::Move);
                }
                if yes {
                    self.start();
                }
            }
            Draw if yes => self.start(),
            Arcade => {
                self.arcade_pick = self.row;
                if yes {
                    self.start_arcade();
                }
            }
            Trophy => {
                if yes {
                    self.go(Guide, 0);
                }
            }
            Guide if yes => self.go(Home, 0),
            Settings if yes || horiz != 0 => {
                match self.row {
                    0 => self.record.quiet ^= true,
                    1 => self.record.mute ^= true,
                    2 => self.record.calm ^= true,
                    3 => self.record.simple_controls ^= true,
                    _ => self.record.voices_off ^= true,
                }
                self.saved = true;
            }
            LanHub => {
                #[cfg(not(target_os = "emscripten"))]
                if yes {
                    if self.row == 0 {
                        // Host a new 4P LAN room!
                        match crate::net::HostSession::start(&self.record.nickname, self.hero, true)
                        {
                            Ok(host) => {
                                self.lan = LanRole::Hosting(host);
                                self.lan_status.clear();
                                self.go(Screen::LanLobby, 0);
                            }
                            Err(_) => {
                                self.lan_status =
                                    self.text("CANNOT OPEN PORT", "无法开启联机端口").into();
                            }
                        }
                    } else if self.row == 1 {
                        self.go(Screen::LanDirectIp, 0);
                    } else {
                        let idx = self.row - 2;
                        if let Some(room) = self.lan_rooms().get(idx).cloned() {
                            if room.joinable() {
                                self.start_join_cli(&room.addr);
                            } else {
                                self.lan_status = self
                                    .text("ROOM FULL OR IN MATCH", "房间已满或正在比赛中")
                                    .into();
                            }
                        }
                    }
                }
            }
            LanDirectIp => {
                // Simple 4x4 handheld numeric keypad: 0-9 . : DEL OK
                let keys = [
                    "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", ".", ":", "DEL", "GO",
                ];
                if horiz != 0 {
                    self.ip_key = Self::cycle(self.ip_key, horiz, keys.len());
                    self.cues.push(Cue::Move);
                }
                if vert != 0 {
                    self.ip_key = Self::cycle(self.ip_key, vert * 4, keys.len());
                    self.cues.push(Cue::Move);
                }
                if yes {
                    self.cues.push(Cue::Accept);
                    match keys[self.ip_key] {
                        "DEL" => {
                            self.lan_ip_input.pop();
                        }
                        "GO" => {
                            let addr = self.lan_ip_input.clone();
                            self.record.recent_host = addr.clone();
                            self.saved = true;
                            self.start_join_cli(&addr);
                        }
                        ch => {
                            if self.lan_ip_input.len() < 24 {
                                self.lan_ip_input.push_str(ch);
                            }
                        }
                    }
                }
            }
            LanLobby =>
            {
                #[cfg(not(target_os = "emscripten"))]
                match &mut self.lan {
                    LanRole::Hosting(host) => {
                        let mut changed = false;
                        if horiz != 0 {
                            match self.row {
                                0 => {
                                    host.lobby.seats[0].hero =
                                        Self::cycle(host.lobby.seats[0].hero, horiz, ROSTER_COUNT);
                                    self.hero = host.lobby.seats[0].hero;
                                    if !self.record.voices_off {
                                        self.cues.push(Cue::Voice(self.hero));
                                    }
                                    changed = true;
                                }
                                1 => {
                                    host.lobby.doubles ^= true;
                                    changed = true;
                                }
                                2 => {
                                    host.lobby.court = Court::from_index(Self::cycle(
                                        host.lobby.court.index(),
                                        horiz,
                                        4,
                                    ));
                                    changed = true;
                                }
                                3 => {
                                    host.lobby.rules = if host.lobby.rules.is_classic() {
                                        Rules::Arcade(5)
                                    } else {
                                        Rules::Classic { games_to_win: 2 }
                                    };
                                    changed = true;
                                }
                                _ => {
                                    host.lobby.specials ^= true;
                                    changed = true;
                                }
                            }
                        }
                        if pad.press(Button::X) {
                            host.send_emote(0, (self.time as u8) % 4);
                        }
                        if changed {
                            host.broadcast_lobby();
                        }
                        if yes || pad.press(Button::Start) {
                            let seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
                            self.seed = seed;
                            host.start_match(seed);
                            self.start_lan_match(seed);
                        }
                    }
                    LanRole::Joined(client) => {
                        let mut hero = self.hero;
                        let mut swap = false;
                        let mut act = false;
                        if horiz != 0 {
                            hero = Self::cycle(hero, horiz, ROSTER_COUNT);
                            self.hero = hero;
                            if !self.record.voices_off {
                                self.cues.push(Cue::Voice(hero));
                            }
                            act = true;
                        }
                        if pad.press(Button::L1) || pad.press(Button::R1) {
                            swap = true;
                            act = true;
                        }
                        let ready = client
                            .slot
                            .map(|s| client.lobby.seats[s].ready)
                            .unwrap_or(false);
                        if yes {
                            client.send_lobby_action(hero, !ready, false);
                        } else if act {
                            client.send_lobby_action(hero, ready, swap);
                        }
                        if pad.press(Button::X) {
                            client.send_emote((self.time as u8) % 4);
                        }
                    }
                    _ => {}
                }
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
                1 => {
                    if self.is_lan_active() {
                        self.go(Match, 0);
                    } else if matches!(
                        self.game.mode,
                        MatchMode::Minigame(_) | MatchMode::Academy(_)
                    ) {
                        self.start_arcade();
                    } else {
                        self.start();
                    }
                }
                _ => {
                    self.close_lan();
                    self.go(Home, self.cup as usize);
                }
            },
            Result if yes && self.elapsed > 0.35 => {
                if self.is_lan_active() {
                    #[cfg(not(target_os = "emscripten"))]
                    if let LanRole::Hosting(h) = &mut self.lan {
                        h.return_to_lobby();
                    }
                    self.go(LanLobby, 0);
                } else if self.cup && matches!(self.game.phase, Phase::Won(0)) {
                    if self.trophy() {
                        self.go(Home, 1);
                    } else {
                        self.round += 1;
                        self.go(Draw, 0);
                    }
                } else if matches!(
                    self.game.mode,
                    MatchMode::Minigame(_) | MatchMode::Academy(_)
                ) {
                    self.start_arcade();
                } else {
                    self.start();
                }
            }
            _ => (),
        }
    }

    fn push_voice(&mut self, cue: Cue) {
        if !self.record.voices_off {
            self.cues.push(cue);
        }
    }

    fn event(&mut self, event: Event) {
        let local = self.local_slot();
        let cn = self.record.cn;
        let calm = self.record.calm;
        match event {
            Event::Hit {
                slot,
                team,
                shot,
                perfect,
                charged,
                counter,
                star,
                speed_kmh,
                combo,
            } => {
                let smash = matches!(shot, Shot::Super | Shot::StarSmash);
                let gain = if shot == Shot::Super {
                    1.0
                } else if counter || star {
                    0.85
                } else if perfect || charged {
                    0.70
                } else {
                    0.37
                };
                self.fx.age = 0.;
                self.fx.contact = self.game.ball;
                self.fx.trail.fill(self.fx.contact);
                let sign = if team == 0 { -1. } else { 1. };
                self.fx.hands[slot] =
                    if (self.fx.contact[0] - self.game.players[slot].x) * sign >= 0. {
                        1.
                    } else {
                        -1.
                    };
                self.fx.swings[slot] = 0.25;
                self.fx.shots[slot] = shot;
                self.fx.shot = shot;
                self.fx.bright = perfect || smash || counter || charged;
                self.fx.last = slot;
                self.fx.split_step = 1.0;
                self.fx.flash = gain * if slot == local { 1. } else { 0.48 };
                self.fx.speed_kmh = speed_kmh;
                self.fx.speed_age = 0.0;
                if speed_kmh > self.match_top_kmh {
                    self.match_top_kmh = speed_kmh;
                }
                self.fx.stop =
                    if shot == Shot::Super && !calm && (slot == local || self.is_lan_active()) {
                        CUT_TIME
                    } else if counter || star {
                        0.068
                    } else if perfect || charged {
                        0.044
                    } else if slot == local {
                        0.022
                    } else {
                        0.012
                    };

                if combo {
                    self.fx.set_callout(Callout::TeamCombo);
                } else if shot == Shot::Super {
                    self.fx.set_callout(Callout::Super);
                    self.push_voice(Cue::SpecialVoice(self.game.players[slot].character));
                } else if counter {
                    self.fx.set_callout(Callout::Counter);
                } else if star || shot == Shot::StarSmash {
                    self.fx.set_callout(Callout::StarSmash);
                } else if perfect {
                    self.fx.set_callout(Callout::Perfect);
                } else if shot == Shot::Drop {
                    self.fx.set_callout(Callout::Drop);
                } else if shot == Shot::Lob {
                    self.fx.set_callout(Callout::Lob);
                } else if shot == Shot::Slice {
                    self.fx.set_callout(Callout::Slice);
                }

                // Diving save: dust burst + crowd gasp!
                if self.game.players[slot].dive > 0.0 {
                    let p = self.game.players[slot];
                    self.fx.spawn_puff([p.x, 0.16, p.z], [0.0, 0.8, 0.0]);
                    self.cues.push(Cue::Dash);
                    self.cues.push(Cue::CrowdGasp);
                }
                // Dust puff under player's feet on heavy swing!
                if charged || smash {
                    let p = self.game.players[slot];
                    self.fx.spawn_puff([p.x, 0.16, p.z], [0.0, 0.9, 0.0]);
                }

                if slot == local {
                    self.perfect += perfect as u32;
                    self.smashes += smash as u32;
                    self.counters += counter as u32;
                    if !calm {
                        self.fx.vibration = Some((gain, 0.5 * gain + 0.2, (gain * 95.0) as u32));
                    }
                }
                self.cues.push(if shot == Shot::Super {
                    Cue::Super
                } else if counter {
                    Cue::Counter
                } else if perfect || star {
                    Cue::Perfect
                } else {
                    match shot {
                        Shot::Slice | Shot::Drop => Cue::Slice,
                        Shot::Lob => Cue::Lob,
                        _ => Cue::Hit,
                    }
                });
            }
            Event::FlashBlock {
                slot, speed_kmh, ..
            } => {
                self.fx.age = 0.;
                self.fx.contact = self.game.ball;
                self.fx.trail.fill(self.fx.contact);
                self.fx.swings[slot] = 0.25;
                self.fx.shots[slot] = Shot::Flat;
                self.fx.shot = Shot::Flat;
                self.fx.bright = true;
                self.fx.last = slot;
                self.fx.flash = 1.0;
                self.fx.stop = 0.095;
                self.fx.speed_kmh = speed_kmh;
                self.fx.speed_age = 0.0;
                self.fx.set_callout(Callout::FlashBlock);
                if slot == local {
                    self.counters += 1;
                    if !calm {
                        self.fx.vibration = Some((1.0, 0.9, 130));
                    }
                }
                self.cues.push(Cue::FlashBlock);
                self.cues.push(Cue::CrowdGasp);
            }
            Event::GuardBreak { slot } => {
                self.fx.set_callout(Callout::GuardBreak);
                self.fx.flash = 0.85;
                let p = self.game.players[slot];
                self.fx.spawn_puff([p.x, 0.2, p.z], [0.0, 1.4, 0.0]);
                self.cues.push(Cue::Miss);
                self.cues.push(Cue::CrowdGasp);
            }
            Event::NetCord { x } => {
                self.fx.net_x = x as f32 * 0.1;
                self.fx.net_age = 0.0;
                self.cues.push(Cue::NetCord);
            }
            Event::Bounce { court } => {
                self.fx.bounce = self.game.ball;
                self.fx.hop = 0.;
                self.fx.spawn_puff(
                    [self.fx.bounce[0], 0.10, self.fx.bounce[2]],
                    [0.0, 0.5, 0.0],
                );
                self.cues.push(match court {
                    Court::Clay => Cue::BounceClay,
                    Court::Lawn => Cue::BounceGrass,
                    _ => Cue::BounceHard,
                });
            }
            Event::Dash(slot) => {
                let p = self.game.players[slot];
                self.fx
                    .spawn_puff([p.x, 0.12, p.z], [-p.vx * 0.12, 0.5, -p.vz * 0.12]);
                if slot == local {
                    self.cues.push(Cue::Dash);
                }
            }
            Event::Squeak(_) => {
                self.cues.push(Cue::Squeak);
            }
            Event::FocusStart(_) => {
                self.cues.push(Cue::FocusIn);
            }
            Event::StarSpawn => {}
            Event::Fault { double_fault } => {
                self.fx.set_callout(if double_fault {
                    Callout::DoubleFault
                } else {
                    Callout::Fault
                });
                self.push_voice(Cue::Umpire(UmpireCall::Fault, cn));
            }
            Event::Let => {
                self.fx.set_callout(Callout::Let);
                self.push_voice(Cue::Umpire(UmpireCall::Let, cn));
            }
            Event::MiniScore { .. } => {
                self.fx.set_callout(Callout::MiniHit);
                self.cues.push(Cue::Perfect);
            }
            Event::Miss(slot) => {
                self.fx.swings[slot] = 0.12;
                self.cues.push(Cue::Miss);
            }
            Event::Point {
                winner,
                ace,
                deuce,
                match_point,
                ..
            } => {
                self.fx.point = 0.;
                self.cues.push(Cue::Point);
                if ace {
                    self.fx.set_callout(Callout::Ace);
                    if winner == self.local_team() {
                        self.record.total_aces += 1;
                    }
                    self.push_voice(Cue::Umpire(UmpireCall::Ace, cn));
                } else if deuce {
                    self.fx.set_callout(Callout::Deuce);
                    self.push_voice(Cue::Umpire(UmpireCall::Deuce, cn));
                } else if match_point {
                    self.push_voice(Cue::Umpire(UmpireCall::MatchPoint, cn));
                } else {
                    let who = self.game.players[winner].character;
                    self.push_voice(Cue::Voice(who));
                }
            }
        }
    }

    fn poll_lan(&mut self) {
        #[cfg(not(target_os = "emscripten"))]
        {
            let mut notices = Vec::new();
            match &mut self.lan {
                LanRole::Finding(f) => f.poll(),
                LanRole::Hosting(h) => {
                    h.poll();
                    notices.append(&mut h.notices);
                }
                LanRole::Joined(c) => {
                    c.poll();
                    notices.append(&mut c.notices);
                }
                LanRole::None => {}
            }
            for n in notices {
                match n {
                    NetNotice::Connected { .. } => {
                        self.lan_status = self.text("CONNECTED!", "已进入房间！").into();
                    }
                    NetNotice::Rejected(code) => {
                        self.lan = LanRole::None;
                        self.lan_status = match code {
                            1 => self
                                .text("ROOM IS FULL (MAX 4)", "房间已满（最多4人）")
                                .into(),
                            2 => self
                                .text("MATCH IN PROGRESS", "比赛已开始，不可加入")
                                .into(),
                            _ => self.text("VERSION MISMATCH", "游戏版本不一致").into(),
                        };
                        self.go(Screen::LanHub, 0);
                    }
                    NetNotice::MatchStarted { seed } => {
                        self.start_lan_match(seed);
                    }
                    NetNotice::Disconnected => {
                        self.lan = LanRole::None;
                        self.lan_status = self.text("HOST DISCONNECTED", "与房主断开连接").into();
                        self.go(Screen::LanHub, 0);
                    }
                    NetNotice::Emote { slot, emote } => {
                        self.fx.emotes.push(EmotePing {
                            slot,
                            emote,
                            age: 0.0,
                        });
                        self.cues.push(Cue::Move);
                    }
                }
            }
        }
    }

    pub fn update(&mut self, dt: f32, mut pad: Pad) {
        self.time += dt;
        self.elapsed += dt;
        self.poll_lan();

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
            let face = (1 << Button::A as u32)
                | (1 << Button::B as u32)
                | (1 << Button::X as u32)
                | (1 << Button::Y as u32);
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

            let event = self.step_game_sim(control);
            if let Some(ev) = event {
                self.event(ev);
            }
            self.longest = self.longest.max(self.game.rally);
            if let Phase::Won(winner) = self.game.phase {
                self.finish_match(winner);
                break;
            }
            if self.fx.stop > 0. {
                self.remainder = 0.;
                break;
            }
        }
    }

    fn step_game_sim(&mut self, local_control: Controls) -> Option<Event> {
        #[cfg(not(target_os = "emscripten"))]
        match &mut self.lan {
            LanRole::Hosting(host) => {
                let all = host.collect_inputs(local_control);
                let ev = self.game.tick_multi(STEP, all);
                let force_snap = matches!(
                    ev,
                    Some(Event::Hit { .. } | Event::Point { .. } | Event::FlashBlock { .. })
                );
                if self.game.tick_count % 2 == 0 || force_snap {
                    host.broadcast_frame(&self.game, all, force_snap);
                }
                return ev;
            }
            LanRole::Joined(client) => {
                if self.game.tick_count % 2 == 0 {
                    client.send_input(self.game.tick_count, local_control);
                }
                let mut all = client.latest_frame_inputs;
                if let Some(slot) = client.slot {
                    all[slot] = if client.my_team() == 1 {
                        local_control.mirror_team1()
                    } else {
                        local_control
                    };
                }
                let ev = self.game.tick_multi(STEP, all);
                client.reconcile(&mut self.game, STEP);
                return ev;
            }
            _ => {}
        }
        self.game.tick(STEP, local_control)
    }

    fn finish_match(&mut self, winner: usize) {
        let local_won = winner == self.local_team();
        let cn = self.record.cn;
        self.cues.push(if local_won { Cue::Win } else { Cue::Lose });
        self.push_voice(Cue::Umpire(UmpireCall::MatchOver, cn));
        self.record.best = self.record.best.max(self.longest);
        self.record.top_kmh = self.record.top_kmh.max(self.match_top_kmh);
        self.record.total_counters += self.counters;
        if self.trophy() {
            self.record.crowns += 1;
            self.record.unlock_cup_reward(self.cup_id, self.hero);
        }
        if let MatchMode::Minigame(kind) = self.game.mode {
            let i = kind as usize;
            self.record.mini_best[i] = self.record.mini_best[i].max(self.game.minigame.score);
        }
        if let MatchMode::Academy(drill) = self.game.mode {
            if self.game.minigame.drill_done >= self.game.minigame.drill_goal {
                self.record.drills_done |= 1u8 << drill;
            }
        }
        self.saved = true;
        self.go(Screen::Result, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::{Down, Left, Right, Select, Start, Up, A, B};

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
        let mut tour = Tour::new(Record::decode_v1(None, true), 37);
        assert!(tour.record.cn);
        for key in [Select, Up, A, A, Down, A, Down, Right, B] {
            tap(&mut tour, key);
        }
        assert_eq!(tour.screen, Screen::Home);
        assert!(tour.saved);
        tour.record.best = 203;
        tour.record.crowns = 7;
        let record = Record::decode_v1(Some(tour.record.encode_v1()), true);
        assert!(!record.cn && record.quiet && record.mute && record.calm);
        assert_eq!((record.best, record.crowns), (203, 7));
    }

    #[test]
    fn quick_play_and_pause_preserve_web_playtest_flow() {
        let mut tour = Tour::new(Record::default(), 91);
        // Home -> Pick -> Rival -> Points left (3) -> Match (immediate Serve!)
        for key in [A, A, Down, Down, Left, A] {
            tap(&mut tour, key);
        }
        assert_eq!(tour.screen, Screen::Match);
        assert_eq!(tour.score_to(), 3);
        assert_eq!(tour.game.phase, Phase::Serve);
        tap(&mut tour, Start);
        assert_eq!(tour.screen, Screen::Pause);
        tap(&mut tour, Start);
        assert_eq!(tour.screen, Screen::Match);
    }

    #[test]
    fn cups_unlock_new_ace_and_star_rank() {
        let mut tour = Tour::new(Record::default(), 113);
        tour.cup = true;
        tour.cup_id = 0; // Coral Cup unlocks Arashi (#4)!
        tour.round = 2;
        tour.hero = 0;
        tour.start();
        tour.game.phase = Phase::Won(0);
        tour.finish_match(0);
        assert_eq!(tour.record.crowns, 1);
        assert!(is_unlocked(4, tour.record.unlocked_chars));
        assert_ne!(tour.record.star_chars & 1, 0);
    }

    #[test]
    fn reduced_motion_retains_feedback_without_cut_or_rumble() {
        let mut tour = Tour::new(Record::default(), 12);
        tour.start();
        for calm in [true, false] {
            tour.record.calm = calm;
            tour.event(Event::Hit {
                slot: 0,
                team: 0,
                shot: Shot::Super,
                perfect: true,
                charged: true,
                counter: false,
                star: false,
                speed_kmh: 212,
                combo: false,
            });
            assert_eq!(tour.cut().is_none(), calm);
            assert_eq!(tour.fx.vibration.take().is_none(), calm);
            assert!(tour.cues.contains(&Cue::Super));
            assert!(tour.fx.stop > 0.);
        }
    }
}
