use raylib_sys as rl;
use std::ffi::CStr;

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
    Bounce,
    Dash,
    Miss,
    Point,
    Win,
    Lose,
    Voice(usize),
}

const BANK: [(Cue, &CStr); 18] = [
    (Cue::Move, c"assets/audio/move.wav"),
    (Cue::Accept, c"assets/audio/accept.wav"),
    (Cue::Back, c"assets/audio/back.wav"),
    (Cue::Hit, c"assets/audio/hit.wav"),
    (Cue::Perfect, c"assets/audio/perfect.wav"),
    (Cue::Super, c"assets/audio/super.wav"),
    (Cue::Slice, c"assets/audio/slice.wav"),
    (Cue::Lob, c"assets/audio/lob.wav"),
    (Cue::Bounce, c"assets/audio/bounce.wav"),
    (Cue::Dash, c"assets/audio/dash.wav"),
    (Cue::Miss, c"assets/audio/miss.wav"),
    (Cue::Point, c"assets/audio/point.wav"),
    (Cue::Win, c"assets/audio/win.wav"),
    (Cue::Lose, c"assets/audio/lose.wav"),
    (Cue::Voice(0), c"assets/audio/voice_coral.wav"),
    (Cue::Voice(1), c"assets/audio/voice_gold.wav"),
    (Cue::Voice(2), c"assets/audio/voice_violet.wav"),
    (Cue::Voice(3), c"assets/audio/voice_blue.wav"),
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

    fn update(&mut self, selected: bool, target: f32, step: f32) {
        let previous = self.volume;
        self.volume += (target - previous).clamp(-step, step);
        unsafe {
            if previous != self.volume {
                rl::SetMusicVolume(self.stream, self.volume);
            }
            if self.volume > 0.0 {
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
    themes: [Option<Theme>; 2],
    sounds: [Option<rl::Sound>; BANK.len()],
    effects: bool,
    variation: usize,
    duck: f32,
}

impl Audio {
    pub fn new() -> Self {
        let mut audio = Self {
            owns_device: false,
            themes: [None, None],
            sounds: [None; BANK.len()],
            effects: true,
            variation: 0,
            duck: 0.0,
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
            audio.themes = [c"assets/audio/title.ogg", c"assets/audio/match.ogg"].map(Theme::load);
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

    pub fn update(&mut self, playing: bool, paused: bool, music: bool, effects: bool) {
        if self.effects && !effects {
            for sound in self.sounds.iter().flatten() {
                unsafe { rl::StopSound(*sound) };
            }
            self.duck = 0.0;
        }
        self.effects = effects;
        let elapsed = unsafe { rl::GetFrameTime() }.clamp(0.001, 0.1);
        self.duck = (self.duck - elapsed).max(0.0);
        let level = if playing { 0.62 } else { 0.78 };
        let gain = level * (1.0 - 0.68 * (self.duck * 4.0).min(1.0));
        for (index, theme) in self.themes.iter_mut().enumerate() {
            if let Some(theme) = theme {
                let selected = index == usize::from(playing);
                let audible = selected && music && !paused;
                theme.update(selected, if audible { gain } else { 0.0 }, elapsed * 5.0);
            }
        }
    }

    pub fn play(&mut self, cue: Cue) {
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
            Cue::Hit | Cue::Bounce | Cue::Slice | Cue::Dash | Cue::Lob => {
                let pitches = [1.0, 1.036, 0.982, 1.015, 0.965];
                unsafe { rl::SetSoundPitch(sound, pitches[self.variation]) };
                self.variation = (self.variation + 1) % pitches.len();
            }
            Cue::Win | Cue::Lose => self.duck = 1.65,
            Cue::Point | Cue::Super | Cue::Voice(_) => self.duck = self.duck.max(0.48),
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
