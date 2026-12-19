//! Broadcast 3D scene renderer:
//! - Dynamic camera (Arena Intro Flyover, Serve Zoom, Rally Breathing, Team-1 Mirrored LAN Camera,
//!   Signature Flash Cutaways, Point Victory Orbit — respecting `record.calm`)
//! - Spinning + squash-and-stretch tennis ball
//! - On-court 3-tier charge rings, spinning golden Star Points, 3D minigame rings/targets/Boss Cannon,
//!   and lightweight court dust / impact spark particles.

use crate::arena::Arena;
use crate::cast::{Actor, Pose};
use crate::mesh::{self, vector, Builder, Model, UNIT, V, ZERO};
use crate::roster::{character, ROSTER_COUNT};
use crate::tennis::{team_of, MatchMode, MiniKind, Phase, Shot, MAX_PLAYERS};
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

pub struct Scene {
    shader: mesh::MeshShader,
    arena: Arena,
    actors: [Actor; ROSTER_COUNT],
    shadow: Model,
    ring_gold: Model,
    ring_red: Model,
    ring_cyan: Model,
    ring_purple: Model,
    star_pad: Model,
    boss_mesh: Model,
    dust_puff: Model,
    ball: Model,
    target: Option<Target>,
    lite: bool,
    simple: bool,
}

fn ground_ring(inner: f32, hex: u32, segs: usize) -> Model {
    let mut mesh = Builder::new();
    let polar = |step: usize, radius: f32| {
        let (sin, cos) = (step as f32 * TAU / segs as f32).sin_cos();
        [sin * radius, 0., cos * radius]
    };
    for step in 0..segs {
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

fn star_pad_mesh() -> Model {
    let mut mesh = Builder::new();
    for i in 0..10 {
        let a0 = i as f32 * TAU / 10.0;
        let a1 = (i + 1) as f32 * TAU / 10.0;
        let r0 = if i % 2 == 0 { 1.15 } else { 0.52 };
        let r1 = if (i + 1) % 2 == 0 { 1.15 } else { 0.52 };
        mesh.tri(
            [0.0, 0.0, 0.0],
            [a0.sin() * r0, 0.0, a0.cos() * r0],
            [a1.sin() * r1, 0.0, a1.cos() * r1],
            0xffe347,
        );
    }
    mesh.finish()
}

fn boss_cannon_mesh() -> Model {
    let mut mesh = Builder::new();
    mesh.tube([0.0, 0.0, 0.0], [0.0, 1.3, 0.0], 1.15, 0.85, 0x163866, 8);
    mesh.ball([0.0, 1.5, 0.0], [1.1, 0.95, 1.1], 0xff5a3c, 10, 6);
    mesh.tube([0.0, 1.5, 0.3], [0.0, 1.75, 1.8], 0.42, 0.52, 0x263452, 8);
    mesh.ball([0.0, 2.35, 0.0], [0.45, 0.45, 0.45], 0xffe042, 8, 4);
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
        let shader = mesh::MeshShader::new();
        let bones_attr = shader.skin_bones_attr;

        let mut ball = Builder::new();
        ball.ball(ZERO, [0.16; 3], 0xebff19, 14, 8);
        let seam = |step: usize, offset: f32| {
            let angle = step as f32 * TAU / 36.;
            let (sin, cos) = angle.sin_cos();
            let (rise, radius) = (0.73 * (2. * angle + 0.26).sin() + offset).sin_cos();
            [radius * cos * 0.163, rise * 0.163, radius * sin * 0.163]
        };
        for step in 0..36 {
            ball.flat(
                seam(step, -0.062),
                seam(step, 0.062),
                seam(step + 1, 0.062),
                seam(step + 1, -0.062),
                0xffffef,
            );
        }

        let mut dust = Builder::new();
        dust.ball(ZERO, [0.22, 0.14, 0.22], 0xfff8e8, 6, 4);

        Self {
            shader,
            arena: Arena::new(),
            actors: std::array::from_fn(|id| Actor::new(id, bones_attr)),
            ball: ball.finish(),
            shadow: ground_ring(0., 0x114968, 20),
            ring_gold: ground_ring(0.84, 0xffe44d, 24),
            ring_red: ground_ring(0.80, 0xff5a2c, 24),
            ring_cyan: ground_ring(0.80, 0x28e8ff, 24),
            ring_purple: ground_ring(0.80, 0xb85cff, 24),
            star_pad: star_pad_mesh(),
            boss_mesh: boss_cannon_mesh(),
            dust_puff: dust.finish(),
            target: None,
            lite,
            simple,
        }
    }

    fn draw_match(&self, tour: &Tour) {
        let game = &tour.game;
        let fx = &tour.fx;
        let cut = tour.cut().is_some();

        // 1. Bounce target ring
        if let Some([across, along]) = game.target().filter(|_| !cut) {
            let pulse = 0.56 + 0.06 * (tour.time * 14.).sin();
            self.ring_gold
                .draw([across, 0.045, along], ZERO, [pulse, 1., pulse]);
        }

        // 2. Spinning Golden Star Point marker!
        if let Some([sx, sz, _]) = game.star_zone.filter(|_| !cut) {
            let pulse = 1.0 + 0.14 * (tour.time * 12.).sin();
            self.star_pad.draw(
                [sx, 0.055, sz],
                [0.0, tour.time * 135.0, 0.0],
                [pulse, 1.0, pulse],
            );
        }

        // 3. Minigame 3D Rings / Targets / Boss Cannon!
        if let MatchMode::Minigame(kind) = game.mode {
            for target in &game.minigame.targets {
                if !target.active {
                    continue;
                }
                match kind {
                    MiniKind::RingShot => {
                        self.ring_gold.draw(
                            [target.x, target.y, target.z],
                            [
                                90.0,
                                (tour.time * 40.0 + target.phase * 20.0).sin() * 15.0,
                                0.0,
                            ],
                            [target.radius, 1.0, target.radius],
                        );
                    }
                    MiniKind::TargetSmash => {
                        self.ring_red.draw(
                            [target.x, 0.06, target.z],
                            ZERO,
                            [target.radius, 1.0, target.radius],
                        );
                        self.star_pad.draw(
                            [target.x, 0.07, target.z],
                            [0.0, tour.time * 90.0, 0.0],
                            [target.radius * 0.6, 1.0, target.radius * 0.6],
                        );
                    }
                    MiniKind::BossCannon => {
                        self.boss_mesh.draw(
                            [target.x, 0.0, target.z],
                            [0.0, (tour.time * 1.5).sin() * 14.0, 0.0],
                            [1.0; 3],
                        );
                    }
                    MiniKind::EndlessRally => {}
                }
            }
        }

        // 4. All active players (2 in Singles, 4 in Doubles!)
        let cut_slot = fx.last;
        for slot in 0..MAX_PLAYERS {
            let player = &game.players[slot];
            if !player.active {
                continue;
            }
            if cut && slot != cut_slot {
                continue;
            }
            let team = team_of(slot);
            let off = tour.visual_offset(slot);
            let px = player.x + off[0];
            let pz = player.z + off[1];
            let origin = [px, 0., pz];

            self.shadow.draw(
                [px + 0.12, 0.037, pz - 0.06],
                ZERO,
                [if cut { 0.96 } else { 0.72 }, 1., 0.50],
            );

            // On-court 3-tier color-coded Charge Ring & Energy Ready Ring!
            if !cut {
                if player.charge > 0.12 {
                    let r = 0.65 + player.charge * 0.55;
                    let ring = match player.swing_kind {
                        Shot::Topspin => &self.ring_red,
                        Shot::Slice => &self.ring_cyan,
                        Shot::Flat => &self.ring_purple,
                        _ => &self.ring_gold,
                    };
                    ring.draw([px, 0.052, pz], [0., tour.time * 160., 0.], [r, 1., r]);
                } else if player.dash > 0. || player.energy >= 0.99 || player.focusing {
                    let ring = if player.focusing {
                        &self.ring_cyan
                    } else {
                        &self.ring_gold
                    };
                    ring.draw([px, 0.052, pz], ZERO, [0.88, 1., 0.64]);
                }
            }

            let winning = match game.phase {
                Phase::Point(w) | Phase::Won(w) => Some(w),
                _ => None,
            };
            let yaw = if team == 0 { 180. } else { 0. };
            let look = if winning.is_some() {
                if tour.camera_flipped() {
                    180.
                } else {
                    0.
                }
            } else {
                yaw + ((game.ball[0] - px) * if team == 0 { -4.2 } else { 4.2 }).clamp(-38., 38.)
            };
            let speed = player.vx.hypot(player.vz);
            // Live eye-gaze vector toward ball!
            let gaze = [
                ((game.ball[0] - px) * 0.22 * if team == 0 { -1. } else { 1. }).clamp(-0.9, 0.9),
                ((game.ball[1] - 1.5) * 0.28).clamp(-0.7, 0.7),
            ];
            let pose = Pose {
                time: tour.time,
                run: (speed / 6.3).min(1.),
                charge: player.charge,
                swing: fx.swings[slot],
                shot: if fx.swings[slot] > 0.0 {
                    fx.shots[slot]
                } else {
                    player.swing_kind
                },
                hand: fx.hands[slot],
                celebrate: if winning == Some(team) {
                    fx.point.min(1.)
                } else {
                    0.
                },
                sad: if winning == Some(1 - team) {
                    fx.point.min(1.)
                } else {
                    0.
                },
                serve: if game.phase == Phase::Serve && game.server == slot {
                    1.
                } else {
                    0.
                },
                dive: player.dive,
                stagger: player.stagger,
                split_step: fx.split_step,
                gaze,
                aura_color: if player.focusing {
                    Some(0x38eeff)
                } else if player.energy >= 0.99 {
                    Some(character(player.character).palette.trail)
                } else {
                    None
                },
                aura_strength: if player.focusing {
                    0.95
                } else if player.energy >= 0.99 {
                    0.45 + 0.25 * (tour.time * 8.0).sin()
                } else {
                    0.0
                },
            };
            let contact = (fx.last == slot && fx.age < 0.16).then_some(fx.contact);
            self.actors[player.character].draw_with_contact(
                origin,
                look,
                pose,
                contact,
                &self.shader,
            );
        }

        // 5. Lightweight 3D dust / bounce / impact particles (up to 6 active puffs — super lean!)
        self.shader.bind_scene(false, 0.0, [0.0; 4]);
        for p in &fx.puffs {
            if p.life > 0.0 {
                let s = (0.45 + (1.0 - p.life) * 0.9) * p.life.sqrt();
                self.dust_puff.draw(p.pos, ZERO, [s, s * 0.7, s]);
            }
        }

        // 6. Spinning + Squash-and-Stretch Tennis Ball!
        if matches!(game.phase, Phase::Rally | Phase::Serve) {
            let [across, height, along] = game.ball;
            let scale = (0.25 - height * 0.015).max(0.12);
            self.shadow
                .draw([across, 0.05, along], ZERO, [scale, 1., scale]);
            // Squash along impact normal on racquet hit or ground bounce!
            let squash = if fx.hop < 0.09 {
                let k = 1.0 - fx.hop / 0.09;
                [1.0 + 0.34 * k, 1.0 - 0.36 * k, 1.0 + 0.34 * k]
            } else if fx.age < 0.07 {
                let k = 1.0 - fx.age / 0.07;
                [1.0 - 0.22 * k, 1.0 + 0.26 * k, 1.0 + 0.30 * k]
            } else {
                UNIT
            };
            let rot = [
                game.ball_rot[0].to_degrees(),
                game.ball_rot[1].to_degrees(),
                game.ball_rot[2].to_degrees(),
            ];
            self.ball.draw(game.ball, rot, squash);
        }
    }

    fn draw_lobby_actors(&self, tour: &Tour) {
        let seats = tour.lobby_seats();
        let positions: [V; 4] = [
            [-1.75, 0.0, 5.2],
            [-1.75, 0.0, 2.6],
            [1.75, 0.0, 5.2],
            [1.75, 0.0, 2.6],
        ];
        for (i, seat) in seats.iter().enumerate() {
            if !seat.occupied {
                continue;
            }
            let pos = positions[i];
            self.shadow
                .draw([pos[0] + 0.1, 0.037, pos[2] - 0.08], ZERO, [0.76, 1., 0.52]);
            let pose = Pose {
                time: tour.time + i as f32 * 0.7,
                hand: if i % 2 == 0 { 1.0 } else { -1.0 },
                celebrate: if seat.ready {
                    ((tour.time * 0.65 + i as f32 * 0.25).fract()) * 0.6
                } else {
                    0.0
                },
                ..Default::default()
            };
            self.actors[seat.hero].draw(pos, -12.0 + (i as f32 - 1.5) * 8.0, pose, &self.shader);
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
        let flip = if tour.camera_flipped() { -1.0 } else { 1.0 };

        let cam = if let Some(progress) = close_up {
            let slot = tour.fx.last;
            let player = tour.game.players[slot];
            let sign = tour.fx.hands[slot];
            let h = (tour.fx.contact[1] - 1.6).clamp(0., 1.);
            let team_dir = if team_of(slot) == 0 { 1.0 } else { -1.0 };
            let mut lens = camera(
                [
                    player.x + sign * (1.0 + 0.32 * progress - 0.85 * h),
                    0.90 + h,
                    player.z - team_dir * (3.95 - 0.22 * progress),
                ],
                [player.x + 0.15 * sign, 1.18 + h * 0.4, player.z],
                framing_fov(42. + h * 1.5, 1.26),
            );
            lens.up = vector([sign * 0.17, 1., 0.]);
            lens
        } else if in_match && tour.game.phase == Phase::Intro && !tour.record.calm {
            // Sweeping 1.95s Arena Intro Flyover!
            let t = (tour.game.clock / 1.95).clamp(0.0, 1.0);
            let ease_t = t * t * (3.0 - 2.0 * t);
            let ang = (1.0 - ease_t) * 1.15;
            camera(
                [
                    ang.sin() * 14.0 * flip,
                    4.2 + ease_t * 8.4,
                    flip * (6.0 + ease_t * 14.2),
                ],
                [0.0, 1.2 * (1.0 - ease_t), flip * 0.85],
                framing_fov(44.0 - ease_t * 4.0, 1.26),
            )
        } else if in_match {
            let shake = if tour.record.calm {
                0.
            } else {
                tour.fx.flash.powi(2)
            };
            let focus_slot = tour.local_slot();
            let hero = tour.game.players[focus_slot];
            let pan = (hero.x * 0.13).clamp(-0.95, 0.95);
            // Serve subtle zoom-in + high lob elevation lift + rally intensity FOV tighten!
            let serve_zoom = if tour.game.phase == Phase::Serve && !tour.record.calm {
                1.6
            } else {
                0.0
            };
            let lob_lift = (tour.game.ball[1] - 2.8).max(0.0) * 0.55;
            let rally_fov = if tour.record.calm {
                0.0
            } else {
                (tour.game.rally.min(16) as f32 * 0.16)
                    + if tour.game.focus_slot.is_some() {
                        2.4
                    } else {
                        0.0
                    }
            };
            let mut cam_z = flip * (20.2 - serve_zoom);
            let mut cam_y = 12.6 + lob_lift - serve_zoom * 0.45;
            let mut look_at = [pan * 0.52, lob_lift * 0.25, flip * 0.85];
            // Victory / Point close-up orbit!
            if let Phase::Point(winner) | Phase::Won(winner) = tour.game.phase {
                if !tour.record.calm {
                    let w_slot = if tour.game.is_doubles() && winner == tour.local_team() {
                        focus_slot
                    } else {
                        winner
                    };
                    let wp = tour.game.players[w_slot];
                    let t = (tour.fx.point * 1.6).min(1.0);
                    let ease = t * (2.0 - t);
                    cam_z = cam_z + (wp.z + flip * 5.8 - cam_z) * ease * 0.65;
                    cam_y = cam_y + (3.6 - cam_y) * ease * 0.65;
                    look_at = [
                        look_at[0] + (wp.x - look_at[0]) * ease * 0.7,
                        1.15 * ease,
                        look_at[2] + (wp.z - look_at[2]) * ease * 0.7,
                    ];
                }
            }
            camera(
                [
                    pan + shake * (tour.time * 170.).sin() * 0.18,
                    cam_y + shake * (tour.time * 137.).cos() * 0.15,
                    cam_z,
                ],
                look_at,
                framing_fov(40.5 - rally_fov, 1.26) - shake * 1.6,
            )
        } else if tour.screen == Screen::LanLobby {
            camera([0.0, 2.35, 11.4], [0.0, 1.15, 3.8], framing_fov(39., 1.31))
        } else {
            let drift = (tour.time * 0.48).sin();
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
        if self.target.as_ref().is_none_or(|t| {
            t.0.texture.width != target_width || t.0.texture.height != target_height
        }) {
            self.target = Some(Target::new(target_width, target_height));
        }
        let target = self.target.as_ref().unwrap().0;
        let court = tour.active_court();
        let spec = court.info();

        unsafe {
            rl::BeginTextureMode(target);
            rl::ClearBackground(mesh::color(spec.sky_bot));
            rl::DrawRectangleGradientV(
                0,
                0,
                target_width,
                target_height,
                mesh::color(spec.sky_top),
                mesh::color(spec.sky_bot),
            );
        }
        let near = if close_up.is_some() {
            0.75
        } else if in_match {
            5.0
        } else {
            3.0
        };
        self.shader.begin(cam, near, court, tour.time);

        if !self.simple {
            let hype = match tour.game.phase {
                Phase::Point(_) | Phase::Won(_) => 1.0,
                _ => tour.fx.flash,
            };
            let net_hit = if tour.fx.net_age < 0.65 {
                [
                    tour.fx.net_x,
                    1.0,
                    tour.fx.net_age,
                    (1.0 - tour.fx.net_age / 0.65).powi(2),
                ]
            } else {
                [0.0; 4]
            };
            let cut_o =
                close_up.map(|_| [0., 0., (tour.game.players[tour.fx.last].z - 5.7).min(0.)]);
            self.arena.draw(
                court,
                tour.game.is_doubles() || tour.doubles,
                tour.time,
                tour.game.rally,
                hype,
                net_hit,
                cut_o,
                &self.shader,
            );
        }

        if in_match {
            self.draw_match(tour);
        } else if tour.screen == Screen::LanLobby {
            self.draw_lobby_actors(tour);
        } else {
            let show = match tour.screen {
                Screen::Rival => tour.cpu,
                Screen::Draw => tour.cup_rival(tour.round),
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
                time: tour.time,
                hand: -1.0,
                celebrate,
                sad: if result && !won { 1.0 } else { 0. },
                ..Default::default()
            };
            self.actors[show].draw(at, -10. + (tour.time * 1.43).sin() * 6., pose, &self.shader);
        }
        mesh::end();
        unsafe {
            rl::EndTextureMode();
        }
        cam
    }

    pub fn present(&self, width: i32, height: i32) {
        let texture = self.target.as_ref().unwrap().0.texture;
        unsafe {
            rl::ClearBackground(mesh::color(0x0b1636));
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
        Shot::Topspin => 0xff5a2c,   // Fiery Red-Orange
        Shot::Slice => 0x28e8ff,     // Crisp Ice Cyan
        Shot::Flat => 0xb85cff,      // Electric Purple
        Shot::Lob => 0xffd633,       // Sunburst Gold
        Shot::Drop => 0x49f59e,      // Feather Emerald
        Shot::StarSmash => 0xffe84d, // Star Gold
        Shot::Super => 0xff6e2b,     // Blazing Super Orange
        Shot::Serve => 0xf9ff59,
    }
}
