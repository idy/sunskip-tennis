//! Dynamic multi-track OST, surface Foley SFX, 8 character voice banks, and bilingual umpire.

use crate::courts::Court;
use raylib_sys as rl;
use std::ffi::CStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Title = 0,
    Menu = 1,
    Bay = 2,
    Clay = 3,
    Lawn = 4,
    Star = 5,
    Climax = 6,
    Minigame = 7,
    Victory = 8,
}

impl Track {
    pub const COUNT: usize = 9;
    pub fn for_court(court: Court) -> Self {
        match court {
            Court::Bay => Self::Bay,
            Court::Clay => Self::Clay,
            Court::Lawn => Self::Lawn,
            Court::Star => Self::Star,
        }
    }
}

const TRACK_PATHS: [&CStr; Track::COUNT] = [
    c"assets/audio/title.mp3",
    c"assets/audio/menu.mp3",
    c"assets/audio/court_bay.mp3",
    c"assets/audio/court_clay.mp3",
    c"assets/audio/court_lawn.mp3",
    c"assets/audio/court_star.mp3",
    c"assets/audio/climax.mp3",
    c"assets/audio/minigame.mp3",
    c"assets/audio/victory.mp3",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UmpireCall {
    Ace,
    Deuce,
    MatchPoint,
    MatchOver,
    Fault,
    Let,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Move,
    Accept,
    Back,
    Hit,
    Perfect,
    Super,
    Slice,
    Lob,
    BounceHard,
    BounceClay,
    BounceGrass,
    Dash,
    Miss,
    Point,
    Win,
    Lose,
    Squeak,
    NetCord,
    FocusIn,
    Counter,
    FlashBlock,
    CrowdGasp,
    Voice(usize),
    SpecialVoice(usize),
    Umpire(UmpireCall, bool), // (call, cn)
}

const BANK: [(Cue, &CStr); 50] = [
    (Cue::Move, c"assets/audio/move.wav"),
    (Cue::Accept, c"assets/audio/accept.wav"),
    (Cue::Back, c"assets/audio/back.wav"),
    (Cue::Hit, c"assets/audio/hit.wav"),
    (Cue::Perfect, c"assets/audio/perfect.wav"),
    (Cue::Super, c"assets/audio/super.wav"),
    (Cue::Slice, c"assets/audio/slice.wav"),
    (Cue::Lob, c"assets/audio/lob.wav"),
    (Cue::BounceHard, c"assets/audio/bounce.wav"),
    (Cue::BounceClay, c"assets/audio/bounce_clay.wav"),
    (Cue::BounceGrass, c"assets/audio/bounce_grass.wav"),
    (Cue::Dash, c"assets/audio/dash.wav"),
    (Cue::Miss, c"assets/audio/miss.wav"),
    (Cue::Point, c"assets/audio/point.wav"),
    (Cue::Win, c"assets/audio/win.wav"),
    (Cue::Lose, c"assets/audio/lose.wav"),
    (Cue::Squeak, c"assets/audio/squeak.wav"),
    (Cue::NetCord, c"assets/audio/net_cord.wav"),
    (Cue::FocusIn, c"assets/audio/focus_in.wav"),
    (Cue::Counter, c"assets/audio/counter.wav"),
    (Cue::FlashBlock, c"assets/audio/flash_block.wav"),
    (Cue::CrowdGasp, c"assets/audio/crowd_gasp.wav"),
    // 8 character cheer/greeting lines
    (Cue::Voice(0), c"assets/audio/v_rin_0.mp3"),
    (Cue::Voice(1), c"assets/audio/v_mio_0.mp3"),
    (Cue::Voice(2), c"assets/audio/v_kai_0.mp3"),
    (Cue::Voice(3), c"assets/audio/v_sora_0.mp3"),
    (Cue::Voice(4), c"assets/audio/v_arashi_0.mp3"),
    (Cue::Voice(5), c"assets/audio/v_gan_0.mp3"),
    (Cue::Voice(6), c"assets/audio/v_shio_0.mp3"),
    (Cue::Voice(7), c"assets/audio/v_sol_0.mp3"),
    // 8 character signature smash callouts
    (Cue::SpecialVoice(0), c"assets/audio/v_rin_1.mp3"),
    (Cue::SpecialVoice(1), c"assets/audio/v_mio_1.mp3"),
    (Cue::SpecialVoice(2), c"assets/audio/v_kai_1.mp3"),
    (Cue::SpecialVoice(3), c"assets/audio/v_sora_1.mp3"),
    (Cue::SpecialVoice(4), c"assets/audio/v_arashi_1.mp3"),
    (Cue::SpecialVoice(5), c"assets/audio/v_gan_1.mp3"),
    (Cue::SpecialVoice(6), c"assets/audio/v_shio_1.mp3"),
    (Cue::SpecialVoice(7), c"assets/audio/v_sol_1.mp3"),
    // Bilingual umpire calls (EN + ZH-CN)
    (
        Cue::Umpire(UmpireCall::Ace, false),
        c"assets/audio/ump_ace_en.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::Ace, true),
        c"assets/audio/ump_ace_cn.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::Deuce, false),
        c"assets/audio/ump_deuce_en.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::Deuce, true),
        c"assets/audio/ump_deuce_cn.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::MatchPoint, false),
        c"assets/audio/ump_mp_en.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::MatchPoint, true),
        c"assets/audio/ump_mp_cn.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::MatchOver, false),
        c"assets/audio/ump_match_en.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::MatchOver, true),
        c"assets/audio/ump_match_cn.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::Fault, false),
        c"assets/audio/ump_fault_en.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::Fault, true),
        c"assets/audio/ump_fault_cn.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::Let, false),
        c"assets/audio/ump_let_en.mp3",
    ),
    (
        Cue::Umpire(UmpireCall::Let, true),
        c"assets/audio/ump_let_cn.mp3",
    ),
];

struct Theme {
    stream: rl::Music,
    started: bool,
    volume: f32,
}

impl Theme {
    fn load(path: &CStr) -> Option<Self> {
        unsafe {
            let mut stream = rl::LoadMusicStream(path.as_ptr());
            if !rl::IsMusicValid(stream) || !rl::IsAudioStreamValid(stream.stream) {
                rl::UnloadMusicStream(stream);
                return None;
            }
            stream.looping = true;
            Some(Self {
                stream,
                started: false,
                volume: 0.0,
            })
        }
    }

    fn update(&mut self, selected: bool, target: f32, step: f32, pitch: f32) {
        let previous = self.volume;
        self.volume += (target - previous).clamp(-step, step);
        unsafe {
            if previous != self.volume {
                rl::SetMusicVolume(self.stream, self.volume);
            }
            if self.volume > 0.0 {
                rl::SetMusicPitch(self.stream, pitch);
                if !self.started {
                    rl::PlayMusicStream(self.stream);
                    self.started = true;
                } else if previous == 0.0 {
                    rl::ResumeMusicStream(self.stream);
                }
                rl::UpdateMusicStream(self.stream);
            } else if self.started && !selected {
                rl::StopMusicStream(self.stream);
                self.started = false;
            } else if previous > 0.0 {
                rl::PauseMusicStream(self.stream);
            }
        }
    }
}

pub struct Audio {
    owns_device: bool,
    themes: [Option<Theme>; Track::COUNT],
    sounds: [Option<rl::Sound>; BANK.len()],
    effects: bool,
    variation: usize,
    duck: f32,
    rally_pitch: f32,
}

impl Audio {
    pub fn new() -> Self {
        let mut audio = Self {
            owns_device: false,
            themes: std::array::from_fn(|_| None),
            sounds: [None; BANK.len()],
            effects: true,
            variation: 0,
            duck: 0.0,
            rally_pitch: 1.0,
        };
        unsafe {
            if !rl::IsAudioDeviceReady() {
                rl::InitAudioDevice();
                if !rl::IsAudioDeviceReady() {
                    return audio;
                }
                audio.owns_device = true;
                rl::SetAudioStreamBufferSizeDefault(4096);
            }
            audio.themes = TRACK_PATHS.map(Theme::load);
            if audio.owns_device {
                rl::SetAudioStreamBufferSizeDefault(0);
            }
            audio.sounds = BANK.map(|(_, path)| {
                let sound = rl::LoadSound(path.as_ptr());
                if rl::IsSoundValid(sound) {
                    Some(sound)
                } else {
                    rl::UnloadSound(sound);
                    None
                }
            });
        }
        audio
    }

    pub fn update(
        &mut self,
        track: Track,
        paused: bool,
        music: bool,
        effects: bool,
        slow_mo: bool,
        rally: u32,
    ) {
        if self.effects && !effects {
            for sound in self.sounds.iter().flatten() {
                unsafe { rl::StopSound(*sound) };
            }
            self.duck = 0.0;
        }
        self.effects = effects;
        let elapsed = unsafe { rl::GetFrameTime() }.clamp(0.001, 0.1);
        self.duck = (self.duck - elapsed).max(0.0);
        // Subtle pitch rise during intense rallies; drop pitch during L1 slow-mo focus!
        let target_pitch = if slow_mo {
            0.78
        } else if rally >= 14 {
            1.04
        } else if rally >= 8 {
            1.02
        } else {
            1.0
        };
        self.rally_pitch += (target_pitch - self.rally_pitch) * (elapsed * 9.0).min(1.0);
        let base_level = match track {
            Track::Title | Track::Menu | Track::Victory => 0.72,
            Track::Climax => 0.66,
            _ => 0.58,
        };
        let slow_duck = if slow_mo { 0.42 } else { 1.0 };
        let gain = base_level * slow_duck * (1.0 - 0.65 * (self.duck * 4.0).min(1.0));
        let active_idx = track as usize;
        for (index, theme) in self.themes.iter_mut().enumerate() {
            if let Some(theme) = theme {
                let selected = index == active_idx;
                let audible = selected && music && !paused;
                theme.update(
                    selected,
                    if audible { gain } else { 0.0 },
                    elapsed * 3.6,
                    self.rally_pitch,
                );
            }
        }
    }

    pub fn play(&mut self, cue: Cue, rally: u32) {
        if !self.effects {
            return;
        }
        let Some(index) = BANK.iter().position(|&(key, _)| key == cue) else {
            return;
        };
        let Some(sound) = self.sounds[index] else {
            return;
        };
        match cue {
            Cue::Hit
            | Cue::BounceHard
            | Cue::BounceClay
            | Cue::BounceGrass
            | Cue::Slice
            | Cue::Dash
            | Cue::Lob
            | Cue::Squeak => {
                let pitches = [1.0, 1.036, 0.982, 1.015, 0.965];
                unsafe { rl::SetSoundPitch(sound, pitches[self.variation]) };
                self.variation = (self.variation + 1) % pitches.len();
            }
            Cue::Perfect | Cue::Counter => {
                // Pentatonic harmonic escalation across consecutive rallies!
                let steps = [1.0, 1.059, 1.122, 1.189, 1.260, 1.335];
                let step = steps[(rally as usize / 2).min(steps.len() - 1)];
                unsafe { rl::SetSoundPitch(sound, step) };
            }
            Cue::Win | Cue::Lose => self.duck = 1.65,
            Cue::Point
            | Cue::Super
            | Cue::FlashBlock
            | Cue::Voice(_)
            | Cue::SpecialVoice(_)
            | Cue::Umpire(_, _) => self.duck = self.duck.max(0.55),
            _ => {}
        }
        unsafe { rl::PlaySound(sound) };
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        unsafe {
            for theme in self.themes.iter().flatten() {
                rl::UnloadMusicStream(theme.stream);
            }
            for sound in self.sounds.iter().flatten() {
                rl::UnloadSound(*sound);
            }
            if self.owns_device {
                rl::CloseAudioDevice();
            }
        }
    }
}
