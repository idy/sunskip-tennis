mod arena;
mod audio;
mod cast;
mod courts;
mod heads;
mod mesh;
mod net;
mod roster;
mod save;
mod scene;
mod tennis;
mod tour;
mod ui;

use audio::Audio;
use gizlet_device_input::{Input, InputConfig};
use raylib_sys as rl;
use save::Record;
use scene::Scene;
use tour::{Pad, Screen, Tour};
use ui::Hud;

const DEVICE: bool = cfg!(all(feature = "gizlet-os", target_os = "linux"));
const WEB: bool = cfg!(target_os = "emscripten");

#[cfg(target_os = "emscripten")]
extern "C" {
    fn emscripten_run_script_int(source: *const std::ffi::c_char) -> i32;
    fn emscripten_run_script_string(source: *const std::ffi::c_char) -> *const std::ffi::c_char;
    fn emscripten_set_main_loop_arg(
        callback: extern "C" fn(*mut std::ffi::c_void),
        arg: *mut std::ffi::c_void,
        fps: i32,
        simulate: i32,
    );
}

#[cfg(not(target_os = "emscripten"))]
fn save_dir() -> std::path::PathBuf {
    std::env::var_os("GIZLET_SAVE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "target/save".into())
}

fn record() -> Record {
    #[cfg(not(target_os = "emscripten"))]
    {
        let cn = std::env::var("GIZLET_LANG")
            .or_else(|_| std::env::var("LANG"))
            .is_ok_and(|lang| lang.starts_with("zh"));
        let dir = save_dir();
        let data = std::fs::read_to_string(dir.join("career.v1"))
            .ok()
            .and_then(|value| value.trim().parse::<u32>().ok());
        let mut rec = Record::decode_v1(data, cn);
        if let Ok(v2) = std::fs::read_to_string(dir.join("career.v2")) {
            rec.apply_v2(&v2);
        }
        rec
    }
    #[cfg(target_os = "emscripten")]
    unsafe {
        let cn =
            emscripten_run_script_int(c"navigator.language.startsWith('zh') ? 1 : 0".as_ptr()) != 0;
        let state = emscripten_run_script_int(
            c"(()=>{try{return Number(globalThis.gizletInput.storage.getItem('sunskip.v1')??-1)}catch{return -1}})()"
                .as_ptr(),
        );
        let mut rec = Record::decode_v1(u32::try_from(state).ok(), cn);
        let raw_v2 = emscripten_run_script_string(
            c"(()=>{try{return globalThis.gizletInput.storage.getItem('sunskip.v2')||''}catch{return ''}})()"
                .as_ptr(),
        );
        if !raw_v2.is_null() {
            if let Ok(s) = std::ffi::CStr::from_ptr(raw_v2).to_str() {
                if !s.is_empty() {
                    rec.apply_v2(s);
                }
            }
        }
        rec
    }
}

fn save(record: &Record) {
    #[cfg(not(target_os = "emscripten"))]
    {
        let dir = save_dir();
        let p1 = dir.join("career.v1");
        let p2 = dir.join("career.v2");
        let t1 = p1.with_extension("tmp");
        let t2 = p2.with_extension("tmp");
        let result = std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(&t1, record.encode_v1().to_string()))
            .and_then(|_| std::fs::rename(&t1, &p1))
            .and_then(|_| std::fs::write(&t2, record.encode_v2()))
            .and_then(|_| std::fs::rename(&t2, &p2));
        if let Err(error) = result {
            eprintln!("Unable to save progress: {error}");
        }
    }
    #[cfg(target_os = "emscripten")]
    unsafe {
        let v1 = record.encode_v1();
        let v2 = record.encode_v2().replace(['\'', '\\'], "");
        let source = std::ffi::CString::new(format!(
            "(()=>{{try{{globalThis.gizletInput.storage.setItem('sunskip.v1','{v1}');globalThis.gizletInput.storage.setItem('sunskip.v2','{v2}');return 1}}catch{{return 0}}}})()"
        ))
        .unwrap();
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

struct Engine {
    input: Input,
    pad: Pad,
    tour: Tour,
    scene: Scene,
    hud: Hud,
    audio: Option<Audio>,
    previous: f64,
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
        #[cfg(not(target_os = "emscripten"))]
        if !tool {
            let mut args = std::env::args().skip(1);
            while let Some(arg) = args.next() {
                if arg == "--join" {
                    if let Some(addr) = args.next() {
                        tour.start_join_cli(&addr);
                    }
                }
            }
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
            hud: Hud::new(swap),
            audio,
            previous: unsafe { rl::GetTime() },
        }
    }

    fn step(&mut self, delta: f32, pad: Pad, tools: bool) {
        self.tour.update(delta, pad);
        if let Some(audio) = &mut self.audio {
            let record = &self.tour.record;
            audio.update(
                self.tour.music_track(),
                self.tour.screen == Screen::Pause,
                !record.quiet,
                !record.mute,
                self.tour.screen == Screen::Match && self.tour.game.focus_slot.is_some(),
                self.tour.game.rally,
            );
            for &cue in &self.tour.cues {
                audio.play(cue, self.tour.game.rally);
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
                save(&self.tour.record);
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
            if self.tour.screen == Screen::Match && !self.tour.is_lan_active() {
                self.tour.go(Screen::Pause, 0);
                self.input.stop_rumble();
            }
            if let Some(audio) = &mut self.audio {
                audio.update(self.tour.music_track(), true, false, false, false, 0);
            }
        }
        unsafe {
            self.begin_frame(rl::GetScreenWidth().max(1), rl::GetScreenHeight().max(1));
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
