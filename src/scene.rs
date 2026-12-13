use crate::arena::Arena;
use crate::cast::{Actor, Pose};
use crate::mesh::{self, vector, Builder, Model, UNIT, V, ZERO};
use crate::tennis::{Phase, Shot};
use crate::tour::{Screen, Tour};
use raylib_sys as rl;
use std::f32::consts::TAU;

pub struct Target(pub rl::RenderTexture);

impl Target {
    pub fn new(width: i32, height: i32) -> Self {
        unsafe {
            let target = rl::LoadRenderTexture(width, height);
            assert!(rl::IsRenderTextureValid(target));
            rl::SetTextureFilter(
                target.texture,
                rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32,
            );
            Self(target)
        }
    }
}

impl Drop for Target {
    fn drop(&mut self) {
        unsafe {
            rl::UnloadRenderTexture(self.0);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HomeFrame {
    hero: usize,
    blink: bool,
    width: i32,
    height: i32,
}

impl HomeFrame {
    pub fn new(tour: &Tour, width: i32, height: i32) -> Self {
        Self {
            hero: tour.hero,
            blink: (tour.elapsed + 0.75).rem_euclid(3.69) < 0.116,
            width,
            height,
        }
    }
}

pub struct Scene {
    arena: Arena,
    actors: [Actor; 4],
    shadow: Model,
    circle: Model,
    ball: Model,
    target: Option<Target>,
    cached_home: Option<HomeFrame>,
    lite: bool,
    simple: bool,
}

fn ground(inner: f32, hex: u32) -> Model {
    let mut mesh = Builder::new();
    let polar = |step: usize, radius: f32| {
        let (sin, cos) = (step as f32 * TAU / 32.).sin_cos();
        [sin * radius, 0., cos * radius]
    };
    for step in 0..32 {
        mesh.flat(
            polar(step, inner),
            polar(step, 1.),
            polar(step + 1, 1.),
            polar(step + 1, inner),
            hex,
        );
    }
    mesh.finish()
}

fn camera(position: V, target: V, fovy: f32) -> rl::Camera3D {
    rl::Camera3D {
        position: vector(position),
        target: vector(target),
        up: vector([0., 1., 0.]),
        fovy,
        projection: 0,
    }
}

impl Scene {
    pub fn new(lite: bool, simple: bool) -> Self {
        let mut ball = Builder::new();
        ball.ball(ZERO, [0.16; 3], 0xebff19, 16, 9);
        let seam = |step: usize, offset: f32| {
            let angle = step as f32 * TAU / 48.;
            let (sin, cos) = angle.sin_cos();
            let (rise, radius) = (0.73 * (2. * angle + 0.26).sin() + offset).sin_cos();
            [radius * cos * 0.162, rise * 0.162, radius * sin * 0.162]
        };
        for step in 0..48 {
            ball.flat(
                seam(step, -0.062),
                seam(step, 0.062),
                seam(step + 1, 0.062),
                seam(step + 1, -0.062),
                0xffffef,
            );
        }
        Self {
            arena: Arena::new(),
            actors: std::array::from_fn(Actor::new),
            ball: ball.finish(),
            shadow: ground(0., 0x117592),
            circle: ground(0.87, 0xffff80),
            target: None,
            cached_home: None,
            lite,
            simple,
        }
    }

    fn draw_match(&self, tour: &Tour, blink: bool) {
        let game = &tour.game;
        let fx = &tour.fx;
        let cut = tour.cut().is_some();
        if let Some([across, along]) = game.target().filter(|_| !cut) {
            let pulse = 0.55 + 0.055 * (tour.time * 14.).sin();
            self.circle
                .draw([across, 0.045, along], ZERO, [pulse, 1., pulse]);
        }
        for (side, player) in game.players.iter().enumerate() {
            if cut && side == 1 {
                break;
            }
            let player_id = if side == 0 { tour.hero } else { tour.cpu };
            let origin = [player.x, 0., player.z];
            let footwork = if cut {
                (player.x - fx.contact[0] - 1.14 * fx.hands[side]).clamp(-0.64, 0.64)
            } else {
                0.
            };
            self.shadow.draw(
                [player.x + 0.13 - footwork, 0.037, player.z - 0.07],
                ZERO,
                [if cut { 0.98 } else { 0.74 }, 1., 0.52],
            );
            let winning = match game.phase {
                Phase::Point(id) | Phase::Won(id) => Some(id),
                _ => None,
            };
            let yaw = if side == 0 { 180. } else { 0. };
            let look = if winning.is_some() {
                0.
            } else {
                yaw + ((game.ball[0] - player.x) * if side == 0 { -4.2 } else { 4.2 })
                    .clamp(-39., 39.)
            };
            let speed = player.vx.hypot(player.vz);
            let pose = Pose {
                time: tour.time,
                blink,
                run: (speed / 6.3).min(1.),
                charge: player.charge,
                swing: fx.swings[side],
                hand: fx.hands[side],
                celebrate: if winning == Some(side) {
                    fx.point.min(1.)
                } else {
                    0.
                },
                sad: if winning == Some(1 - side) {
                    fx.point.min(1.)
                } else {
                    0.
                },
                serve: if game.phase == Phase::Serve && game.server == side {
                    1.
                } else {
                    0.
                },
            };
            let contact = (fx.last == side && fx.age < 0.16).then_some(fx.contact);
            self.actors[player_id].draw_with_contact(origin, look, pose, contact);
            if !cut && (player.dash > 0. || player.energy >= 0.999) {
                self.circle
                    .draw([player.x, 0.05, player.z], ZERO, [0.84, 1., 0.60]);
            }
        }
        if matches!(game.phase, Phase::Rally | Phase::Serve) {
            let [across, height, along] = game.ball;
            let scale = (0.24 - height * 0.015).max(0.12);
            self.shadow
                .draw([across, 0.05, along], ZERO, [scale, 1., scale]);
            self.ball
                .draw(game.ball, if cut { [0., 0., 29.] } else { ZERO }, UNIT);
        }
    }

    pub fn render(&mut self, tour: &Tour, width: i32, height: i32) -> rl::Camera3D {
        let aspect = width as f32 / height as f32;
        let framing_fov = |fov: f32, min_aspect: f32| {
            2. * ((fov.to_radians() * 0.5).tan() * (min_aspect / aspect).max(1.))
                .atan()
                .to_degrees()
        };
        let in_match = matches!(tour.screen, Screen::Match | Screen::Pause);
        let close_up = tour.cut();
        let home =
            (self.lite && tour.screen == Screen::Home).then(|| HomeFrame::new(tour, width, height));
        let scene_time = if home.is_some() { 1.91 } else { tour.time };
        let blink = home.map_or_else(|| tour.time.rem_euclid(3.69) < 0.116, |frame| frame.blink);
        let camera = if let Some(progress) = close_up {
            let player = tour.game.players[0];
            let sign = tour.fx.hands[0];
            let height = (tour.fx.contact[1] - 1.6).clamp(0., 1.);
            let framing = ((tour.fx.contact[0] - player.x).abs() - 0.8) * 0.64;
            let mut lens = camera(
                [
                    player.x + sign * (0.96 + 0.33 * progress - 0.92 * height),
                    0.85 + height,
                    player.z - 4.03 + 0.22 * progress,
                ],
                [
                    player.x + (0.14 - framing) * sign,
                    1.14 + height * 0.45,
                    player.z,
                ],
                framing_fov(42. + height * 1.5, 1.26),
            );
            lens.up = vector([sign * 0.17, 1., 0.]);
            lens
        } else if in_match {
            let shake = if tour.record.calm {
                0.
            } else {
                tour.fx.flash.powi(2)
            };
            let pan = (tour.game.players[0].x * 0.13).clamp(-0.8, 0.8);
            camera(
                [
                    pan + shake * (tour.time * 170.).sin() * 0.18,
                    12.6 + shake * (tour.time * 137.).cos() * 0.15,
                    20.2,
                ],
                [pan * 0.52, 0., 0.85],
                framing_fov(40., 1.26) - shake * 1.6,
            )
        } else {
            let drift = (scene_time * 0.48).sin();
            let far = if tour.screen == Screen::Guide {
                1.3
            } else {
                0.0
            };
            camera(
                [0.09 * drift, 1.67 + drift * 0.07, 10.01 + far],
                [0., 1.09, 4.0],
                framing_fov(35., 1.31),
            )
        };
        mesh::reset_counts();
        if home.is_some() && self.cached_home == home {
            return camera;
        }
        self.cached_home = home;
        let budget = if self.lite && in_match {
            150528
        } else if self.lite {
            307200
        } else if cfg!(target_os = "emscripten") {
            921600
        } else {
            3276800
        };
        let target_height = (((budget as f32 / aspect).sqrt().floor() as i32).min(
            if self.lite || cfg!(target_os = "emscripten") {
                height
            } else {
                height * 2
            },
        ))
        .clamp(1, 4096);
        let target_width = (target_height as f32 * aspect).round().clamp(1., 4096.) as i32;
        if self.target.as_ref().is_none_or(|target| {
            target.0.texture.width != target_width || target.0.texture.height != target_height
        }) {
            self.target = Some(Target::new(target_width, target_height));
        }
        let target = self.target.as_ref().unwrap().0;
        unsafe {
            rl::BeginTextureMode(target);
            rl::ClearBackground(mesh::color(0x36c4f7));
            if !in_match || close_up.is_some() {
                rl::DrawRectangleGradientV(
                    0,
                    0,
                    target_width,
                    target_height,
                    mesh::color(0x0879ec),
                    mesh::color(0xb2ffff),
                );
            }
        }
        let near = if close_up.is_some() {
            0.75
        } else if in_match {
            7.
        } else {
            3.
        };
        mesh::begin(camera, near);
        if !self.simple {
            let player = tour.game.players[0];
            self.arena.draw(
                scene_time,
                close_up.map(|_| [0., 0., (player.z - 5.7).min(0.)]),
            );
        }
        if in_match {
            self.draw_match(tour, blink);
        } else {
            let show = match tour.screen {
                Screen::Rival => tour.cpu,
                Screen::Draw => tour.rival(tour.round),
                _ => tour.hero,
            };
            let result = tour.screen == Screen::Result;
            let won = result && matches!(tour.game.phase, Phase::Won(0));
            let across = if aspect > 1.55 { 1.26 } else { 1.075 };
            let at = [across, 0., 4.50];
            self.shadow
                .draw([across + 0.13, 0.037, at[2] - 0.1], ZERO, [0.90, 1., 0.58]);
            let celebrate = if won {
                (tour.elapsed * 0.72).fract()
            } else if tour.screen == Screen::Pick {
                (tour.elapsed * 0.86).min(1.)
            } else {
                0.
            };
            let pose = Pose {
                time: scene_time,
                blink,
                hand: -1.0,
                celebrate,
                sad: if result && !won { 1.0 } else { 0. },
                ..Default::default()
            };
            self.actors[show].draw(at, -10. + (scene_time * 1.43).sin() * 6., pose);
        }
        mesh::end();
        unsafe {
            rl::EndTextureMode();
        }
        camera
    }

    pub fn present(&self, width: i32, height: i32) {
        let texture = self.target.as_ref().unwrap().0.texture;
        unsafe {
            rl::ClearBackground(mesh::color(0x36c4f7));
            rl::rlDisableColorBlend();
            rl::DrawTexturePro(
                texture,
                rl::Rectangle {
                    x: 0.,
                    y: 0.,
                    width: texture.width as f32,
                    height: -(texture.height as f32),
                },
                rl::Rectangle {
                    x: 0.,
                    y: 0.,
                    width: width as f32,
                    height: height as f32,
                },
                rl::Vector2 { x: 0., y: 0. },
                0.,
                mesh::color(0xffffff),
            );
            rl::rlDrawRenderBatchActive();
            rl::rlEnableColorBlend();
        }
    }
}

pub fn shot_color(shot: Shot) -> u32 {
    match shot {
        Shot::Super => 0xff7036,
        Shot::Slice => 0x49faff,
        Shot::Lob => 0xfa80ff,
        _ => 0xf9ff59,
    }
}
