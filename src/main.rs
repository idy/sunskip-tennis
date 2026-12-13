mod arena;
mod audio;
mod cast;
mod heads;
mod mesh;
mod scene;
mod tennis;
mod tour;
mod ui;

use audio::Audio;
use gizlet_device_input::{Input, InputConfig};
use raylib_sys as rl;
use scene::{HomeFrame, Scene};
use tour::{Pad, Record, Screen, Tour};
use ui::Hud;

const DEVICE: bool = cfg!(all(feature = "gizlet-os", target_os = "linux"));
const WEB: bool = cfg!(target_os = "emscripten");

#[cfg(target_os = "emscripten")]
extern "C" {
    fn emscripten_run_script_int(source: *const std::ffi::c_char) -> i32;
    fn emscripten_set_main_loop_arg(
        callback: extern "C" fn(*mut std::ffi::c_void),
        arg: *mut std::ffi::c_void,
        fps: i32,
        simulate: i32,
    );
}

#[cfg(not(target_os = "emscripten"))]
fn save_path() -> std::path::PathBuf {
    std::env::var_os("GIZLET_SAVE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "target/save".into())
        .join("career.v1")
}

fn record() -> Record {
    #[cfg(not(target_os = "emscripten"))]
    {
        let cn = std::env::var("GIZLET_LANG")
            .or_else(|_| std::env::var("LANG"))
            .is_ok_and(|lang| lang.starts_with("zh"));
        let data = std::fs::read_to_string(save_path())
            .ok()
            .and_then(|value| value.trim().parse::<u32>().ok());
        Record::decode(data, cn)
    }
    #[cfg(target_os = "emscripten")]
    unsafe {
        let cn =
            emscripten_run_script_int(c"navigator.language.startsWith('zh') ? 1 : 0".as_ptr()) != 0;
        let state=emscripten_run_script_int(c"(()=>{try{return Number(globalThis.gizletInput.storage.getItem('sunskip.v1')??-1)}catch{return -1}})()".as_ptr());
        Record::decode(u32::try_from(state).ok(), cn)
    }
}

fn save(record: Record) {
    #[cfg(not(target_os = "emscripten"))]
    {
        let path = save_path();
        let tmp = path.with_extension("tmp");
        let result = std::fs::create_dir_all(path.parent().unwrap())
            .and_then(|_| std::fs::write(&tmp, record.encode().to_string()))
            .and_then(|_| std::fs::rename(tmp, path));
        if let Err(error) = result {
            eprintln!("Unable to save progress: {error}");
        }
    }
    #[cfg(target_os = "emscripten")]
    unsafe {
        let source=std::ffi::CString::new(format!("(()=>{{try{{globalThis.gizletInput.storage.setItem('sunskip.v1','{}');return 1}}catch{{return 0}}}})()",record.encode())).unwrap();
        emscripten_run_script_int(source.as_ptr());
    }
}

#[cfg(target_os = "emscripten")]
fn browser_size() -> (i32, i32) {
    unsafe {
        let width =
            emscripten_run_script_int(c"globalThis.gizletViewport?.pixelWidth || 640".as_ptr());
        let height =
            emscripten_run_script_int(c"globalThis.gizletViewport?.pixelHeight || 480".as_ptr());
        (width.max(1), height.max(1))
    }
}

#[derive(Default)]
struct MenuRefresh {
    last: Option<(HomeFrame, usize, u32)>,
    retry_flip: bool,
}

impl MenuRefresh {
    fn needs_frame(&mut self, tour: &Tour, width: i32, height: i32, hidden: bool) -> bool {
        if hidden || tour.screen != Screen::Home {
            *self = Self::default();
            return true;
        }
        let next = (
            HomeFrame::new(tour, width, height),
            tour.row,
            tour.record.encode(),
        );
        let changed = self.last.replace(next) != Some(next);
        let present = changed || self.retry_flip;
        self.retry_flip = changed;
        present
    }
}

struct Engine {
    input: Input,
    pad: Pad,
    tour: Tour,
    scene: Scene,
    hud: Hud,
    audio: Option<Audio>,
    previous: f64,
    menu_refresh: MenuRefresh,
}

impl Engine {
    fn new(tool: bool) -> Self {
        let mut config = InputConfig::load_mapping();
        let swap =
            std::env::var("GIZLET_SWAP_AB").is_ok_and(|value| value == "1") && !config.from_file;
        config.swap_ab(swap);
        let seed = if tool {
            113
        } else {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u32
        };
        let mut tour = Tour::new(if tool { Record::default() } else { record() }, seed);
        let lite = DEVICE || std::env::var_os("SUNSKIP_LITE").is_some();
        if tool {
            tour.record.cn = std::env::var("GIZLET_LANG").is_ok_and(|lang| lang.starts_with("zh"));
        }
        let audio = if tool && std::env::var_os("SUNSKIP_AUDIO").is_none() {
            None
        } else {
            Some(Audio::new())
        };
        Self {
            input: Input::new(config),
            pad: Pad::default(),
            tour,
            scene: Scene::new(lite, tool && std::env::var_os("SUNSKIP_NO_ARENA").is_some()),
            hud: Hud::new(swap, lite),
            audio,
            previous: unsafe { rl::GetTime() },
            menu_refresh: MenuRefresh::default(),
        }
    }

    fn step(&mut self, delta: f32, pad: Pad, tools: bool) {
        self.tour.update(delta, pad);
        if let Some(audio) = &mut self.audio {
            let record = &self.tour.record;
            audio.update(
                matches!(self.tour.screen, Screen::Match | Screen::Pause),
                self.tour.screen == Screen::Pause,
                !record.quiet,
                !record.mute,
                delta,
            );
            for &cue in &self.tour.cues {
                audio.play(cue);
            }
        }
        self.tour.cues.clear();
        if let Some((strong, weak, ms)) = self.tour.fx.vibration.take() {
            if !tools {
                self.input.rumble(strong, weak, ms);
            }
        }
        if self.tour.saved {
            self.tour.saved = false;
            if !tools {
                save(self.tour.record);
            }
        }
    }

    fn begin_frame(&mut self, width: i32, height: i32) {
        let camera = self.scene.render(&self.tour, width, height);
        unsafe {
            rl::BeginDrawing();
        }
        self.scene.present(width, height);
        self.hud.draw(&self.tour, camera, width, height);
    }

    fn frame(&mut self) {
        #[cfg(target_os = "emscripten")]
        let active = unsafe {
            let (width, height) = browser_size();
            if (width, height) != (rl::GetScreenWidth(), rl::GetScreenHeight()) {
                rl::SetWindowSize(width, height);
            }
            emscripten_run_script_int(c"globalThis.gizletInput.active() ? 1 : 0".as_ptr()) == 1
        };
        #[cfg(not(target_os = "emscripten"))]
        let active = DEVICE || unsafe { rl::IsWindowFocused() };
        let now = unsafe { rl::GetTime() };
        let delta = ((now - self.previous) as f32).clamp(0., 0.075);
        self.previous = now;
        self.pad = Pad::read(&self.input.read(now), self.pad);
        if active {
            self.step(delta, self.pad, false);
        } else {
            if self.tour.screen == Screen::Match {
                self.tour.go(Screen::Pause, 0);
                self.input.stop_rumble();
            }
            if let Some(audio) = &mut self.audio {
                audio.update(false, true, false, false, delta);
            }
        }
        unsafe {
            let width = rl::GetScreenWidth().max(1);
            let height = rl::GetScreenHeight().max(1);
            if DEVICE
                && !self.menu_refresh.needs_frame(
                    &self.tour,
                    width,
                    height,
                    rl::IsWindowState(rl::ConfigFlags::FLAG_WINDOW_HIDDEN as u32),
                )
            {
                let remaining = 1. / 60. - (rl::GetTime() - now);
                if remaining > 0. {
                    rl::WaitTime(remaining);
                }
                rl::PollInputEvents();
                return;
            }
            self.begin_frame(width, height);
            rl::EndDrawing();
        }
    }
}

#[cfg(target_os = "emscripten")]
extern "C" fn frame(engine: *mut std::ffi::c_void) {
    unsafe {
        (*engine.cast::<Engine>()).frame();
    }
}

#[cfg(not(target_os = "emscripten"))]
mod preview;

fn main() {
    use rl::ConfigFlags as Flag;
    let tools = !WEB
        && (std::env::var_os("SUNSKIP_CAPTURE").is_some()
            || std::env::var_os("SUNSKIP_BENCH").is_some());
    let flags = if tools && !DEVICE {
        Flag::FLAG_WINDOW_HIDDEN as u32
    } else if WEB {
        0
    } else if DEVICE {
        Flag::FLAG_VSYNC_HINT as u32
    } else {
        Flag::FLAG_VSYNC_HINT as u32
            | Flag::FLAG_WINDOW_RESIZABLE as u32
            | Flag::FLAG_WINDOW_HIGHDPI as u32
    };
    #[cfg(target_os = "emscripten")]
    let (width, height) = browser_size();
    #[cfg(not(target_os = "emscripten"))]
    let (width, height) = if DEVICE {
        (0, 0)
    } else if tools {
        (640, 480)
    } else {
        (960, 720)
    };
    unsafe {
        rl::SetTraceLogLevel(rl::TraceLogLevel::LOG_WARNING as i32);
        rl::SetConfigFlags(flags);
        rl::InitWindow(width, height, c"Sunskip Tennis".as_ptr());
        if !rl::IsWindowReady() {
            return;
        }
        rl::SetExitKey(0);
        if !WEB && !tools {
            rl::SetTargetFPS(60);
        }
        let engine = Box::new(Engine::new(tools));
        #[cfg(target_os = "emscripten")]
        {
            emscripten_set_main_loop_arg(frame, Box::into_raw(engine).cast(), 0, 0);
        }
        #[cfg(not(target_os = "emscripten"))]
        {
            let mut engine = engine;
            if tools {
                preview::run(&mut engine);
            } else {
                let mut remaining = std::env::var("SUNSKIP_FRAMES")
                    .ok()
                    .and_then(|value| value.parse().ok())
                    .unwrap_or(u64::MAX);
                while !rl::WindowShouldClose() && !engine.tour.quit && remaining > 0 {
                    engine.frame();
                    remaining -= 1;
                }
            }
            engine.input.stop_rumble();
            drop(engine);
            rl::CloseWindow();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_menu_holds_the_scanout_and_retries_each_changed_frame() {
        let mut tour = Tour::new(Record::default(), 113);
        let mut refresh = MenuRefresh::default();
        let mut frames = Vec::new();
        for step in 0..360 {
            tour.update(1. / 60., Pad::default());
            if refresh.needs_frame(&tour, 640, 480, false) {
                frames.push(step);
            }
        }
        assert_eq!(frames.len(), 6);
        for [change, retry] in frames.as_chunks::<2>().0 {
            assert_eq!(*retry, change + 1);
        }
    }

    #[test]
    fn menu_refreshes_for_controls_scores_resize_and_resume() {
        let mut tour = Tour::new(Record::default(), 113);
        let mut refresh = MenuRefresh::default();
        let settle = |refresh: &mut MenuRefresh, tour: &Tour, width, height| {
            assert!(refresh.needs_frame(tour, width, height, false));
            assert!(refresh.needs_frame(tour, width, height, false));
            assert!(!refresh.needs_frame(tour, width, height, false));
        };
        settle(&mut refresh, &tour, 640, 480);
        for button in [
            gizlet_device_input::Button::Down,
            gizlet_device_input::Button::Select,
        ] {
            let press = 1 << button as u32;
            tour.update(
                1. / 60.,
                Pad {
                    held: press,
                    fresh: press,
                    ..Default::default()
                },
            );
            settle(&mut refresh, &tour, 640, 480);
        }
        tour.hero = 2;
        settle(&mut refresh, &tour, 640, 480);
        tour.record.best = 17;
        settle(&mut refresh, &tour, 640, 480);
        settle(&mut refresh, &tour, 1024, 768);
        assert!(refresh.needs_frame(&tour, 1024, 768, true));
        settle(&mut refresh, &tour, 1024, 768);
        tour.go(Screen::Match, 0);
        for _ in 0..120 {
            assert!(refresh.needs_frame(&tour, 1024, 768, false));
        }
        tour.go(Screen::Home, 0);
        settle(&mut refresh, &tour, 1024, 768);
    }
}
