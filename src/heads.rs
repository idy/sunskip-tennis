use crate::mesh::{add, scale, Builder, Model, V};
use std::f32::consts::{PI, TAU};

const SKIN: [u32; 4] = [0xffc495, 0xffd1ad, 0xc88258, 0xffd1ad];
const HAIR: [u32; 4] = [0xe94524, 0xffc547, 0x49316d, 0x1c498c];
const LIGHT: [u32; 4] = [0xff8040, 0xffeb7b, 0x8659c7, 0x367ded];
const SHADE: [u32; 4] = [0x902036, 0xc66921, 0x251c4b, 0x132954];
const ACCENT: [u32; 4] = [0x02c7bf, 0xff3479, 0xffcb26, 0xbdff39];

use raylib_sys as rl;
use std::ffi::CString;

struct Portrait(rl::Texture2D);

impl Portrait {
    fn new(id: usize, mood: usize) -> Self {
        let file = CString::new(format!("assets/faces/{id}-{mood}.png")).unwrap();
        unsafe {
            let mut texture = rl::LoadTexture(file.as_ptr());
            assert!(
                rl::IsTextureValid(texture),
                "missing expression for player {id}"
            );
            rl::GenTextureMipmaps(&mut texture);
            rl::SetTextureFilter(texture, rl::TextureFilter::TEXTURE_FILTER_TRILINEAR as i32);
            Self(texture)
        }
    }
}

impl Drop for Portrait {
    fn drop(&mut self) {
        unsafe {
            rl::UnloadTexture(self.0);
        }
    }
}

pub struct Head {
    base: Model,
    face: Model,
    expressions: [Portrait; 5],
    pony: Option<Model>,
}

fn mix(first: u32, second: u32, weight: f32) -> u32 {
    let channels = |value: u32| value.to_be_bytes().map(f32::from);
    let left = channels(first);
    let right = channels(second);
    u32::from_be_bytes(std::array::from_fn(|index| {
        (left[index] + (right[index] - left[index]) * weight.clamp(0., 1.)) as u8
    }))
}

fn face() -> Model {
    let mut base = Builder::new();
    let rings: [(f32, f32, f32, f32); 13] = [
        (-0.405, 0.001, 0.001, 0.21),
        (-0.397, 0.082, 0.094, 0.19),
        (-0.371, 0.155, 0.182, 0.15),
        (-0.319, 0.258, 0.264, 0.105),
        (-0.264, 0.329, 0.315, 0.066),
        (-0.197, 0.377, 0.358, 0.036),
        (-0.119, 0.404, 0.396, 0.009),
        (-0.029, 0.415, 0.41, 0.),
        (0.083, 0.416, 0.413, 0.),
        (0.21, 0.387, 0.382, 0.),
        (0.32, 0.31, 0.3, 0.),
        (0.4, 0.148, 0.141, 0.),
        (0.426, 0.001, 0.001, 0.),
    ];
    let sample = |ring: usize, slice: usize| {
        let (height, width, depth, offset) = rings[ring];
        let angle = if slice <= 20 {
            (slice as f32 - 10.) * PI / 20.
        } else {
            PI * 0.5 + (slice - 20) as f32 * PI / 10.
        };
        let (sin, cos) = angle.sin_cos();
        let round = cos.signum() * (1. - sin.abs().powf(2.5)).max(0.).sqrt();
        let turn = (1. - cos * 1.6).clamp(0., 1.);
        let jaw = ((-height - 0.29) * 10.).clamp(0., 1.);
        let lighting = mix(mix(0xffffff, 0xf2c7bc, turn * 0.71), 0xe79574, jaw * 0.47);
        ([sin * width, height, offset + round * depth], lighting)
    };
    for step in 0..rings.len() - 1 {
        for slice in 0..30 {
            base.painted([
                sample(step, slice),
                sample(step, slice + 1),
                sample(step + 1, slice + 1),
                sample(step + 1, slice),
            ]);
        }
    }
    base.project_face();
    base.finish()
}

fn lock(mesh: &mut Builder, id: usize, points: [V; 4], radius: f32, flat: f32, steps: usize) {
    let mut previous = [([0.; 3], 0); 6];
    for step in 0..=steps {
        let amount = step as f32 / steps as f32;
        let remain = 1. - amount;
        let [root, first, second, tip] = points;
        let center = add(
            add(scale(root, remain.powi(3)), scale(tip, amount.powi(3))),
            add(
                scale(first, 3. * amount * remain.powi(2)),
                scale(second, 3. * remain * amount.powi(2)),
            ),
        );
        let tangent = std::array::from_fn::<_, 3, _>(|axis| {
            (first[axis] - root[axis]) * remain.powi(2)
                + 2. * amount * remain * (second[axis] - first[axis])
                + (tip[axis] - second[axis]) * amount.powi(2)
        });
        let (sy, cy) = tangent[0].atan2(-tangent[1]).sin_cos();
        let (sz, cz) = tangent[2].atan2(tangent[1].hypot(tangent[0])).sin_cos();
        let width = radius * (0.46 * remain + 0.74 * (amount * PI).sin());
        let ring = std::array::from_fn::<_, 6, _>(|index| {
            let (sin, cos) = (TAU * index as f32 / 6.).sin_cos();
            let position = add(
                center,
                scale(
                    [
                        cos * cy - sy * sz * sin * flat,
                        cos * sy + cy * sz * sin * flat,
                        sin * cz * flat,
                    ],
                    width,
                ),
            );
            let light = match index {
                1 => 0.63,
                2 => 0.93,
                3 => 0.1,
                4 => 0.0,
                5 => 0.29,
                _ => 0.18,
            };
            let tint = mix(SHADE[id], HAIR[id], light + 0.14);
            let sheen = if step == steps / 2 && (index == 2 || index == 1) {
                0.88
            } else if index == 2 {
                0.25
            } else {
                0.
            };
            (position, mix(tint, LIGHT[id], sheen))
        });
        if step != 0 {
            for index in 0..6 {
                let next = (index + 1) % 6;
                mesh.painted([previous[index], previous[next], ring[next], ring[index]]);
            }
        }
        previous = ring;
    }
}

fn build(id: usize) -> Model {
    let mut mesh = Builder::new();
    let skin_tint = SKIN[id];
    for side in [-1., 1.] {
        mesh.ball(
            [side * 0.40, -0.117, -0.002],
            [0.073, 0.102, 0.071],
            skin_tint,
            8,
            5,
        );
        mesh.ball(
            [side * 0.433, -0.127, 0.043],
            [0.031, 0.053, 0.036],
            if id == 2 { 0x8e4537 } else { 0xf58d67 },
            7,
            4,
        );
        if id != 3 {
            mesh.ball([side * 0.428, -0.199, 0.043], [0.036; 3], 0xffcf32, 7, 4);
        }
    }

    for ring in 0..7 {
        let cap = |step: usize, section: usize| {
            let (sin, cos) = (TAU * section as f32 / 22.).sin_cos();
            let fringe = 0.118 - 0.44 * (1. - (cos + 0.085).clamp(0., 1.));
            let bottom = (fringe / 0.515f32).asin();
            let (height, radius) = (bottom + (PI * 0.5 - bottom) * step as f32 / 7.).sin_cos();
            let sun = (0.7 + height * 0.5 + 0.2 * cos - 0.2 * sin).clamp(0., 1.3);
            let tint = mix(mix(SHADE[id], HAIR[id], sun), LIGHT[id], (sun - 0.95) * 1.3);
            (
                [
                    radius * sin * 0.474,
                    height * 0.493 + 0.04,
                    radius * cos * 0.466 - 0.034,
                ],
                tint,
            )
        };
        for section in 0..22 {
            mesh.painted([
                cap(ring, section),
                cap(ring, section + 1),
                cap(ring + 1, section + 1),
                cap(ring + 1, section),
            ]);
        }
    }
    for side in [-1., 1.] {
        for index in 0..4 {
            let angle = 1.65 + index as f32 * 0.42;
            let (sin, cos) = angle.sin_cos();
            let point = |dist: f32, height: f32| [sin * side * dist, height, cos * dist - 0.04];
            let tip = if id == 1 { -0.39 } else { -0.299 } + (index % 2) as f32 * 0.075;
            lock(
                &mut mesh,
                id,
                [
                    point(0.37, 0.184),
                    point(0.425, 0.04),
                    point(0.39, -0.201),
                    point(if id >= 2 { 0.52 } else { 0.32 }, tip),
                ],
                0.118,
                1.,
                3,
            );
        }
        lock(
            &mut mesh,
            id,
            [
                [side * 0.27, 0.36, 0.201],
                [side * 0.477, 0.138, 0.186],
                [side * 0.339, -0.17, 0.222],
                [side * 0.395, -0.267, 0.134],
            ],
            0.078,
            0.94,
            6,
        );
        lock(
            &mut mesh,
            id,
            [
                [side * 0.29, 0.233, 0.253],
                [side * 0.361, 0.01, 0.283],
                [side * 0.502, -0.04, 0.198],
                [side * 0.584, 0.069, 0.015],
            ],
            0.068,
            0.82,
            5,
        );
    }
    let slant = if id == 0 || id == 2 { 1. } else { -1. };
    for (index, (start, across, tip)) in [
        (0.012, -0.456, 0.069),
        (0.095, -0.312, 0.041),
        (0.175, -0.044, -0.024),
        (0.208, 0.212, 0.085),
        (0.236, 0.362, 0.006),
    ]
    .into_iter()
    .enumerate()
    {
        let point = |horizontal: f32, height: f32, depth: f32| [horizontal * slant, height, depth];
        lock(
            &mut mesh,
            id,
            [
                point(start * 0.45, 0.489, 0.142),
                point(start * 1.14, 0.42, 0.406 - start * 0.29),
                point(across * 0.58 + 0.037, 0.095, 0.512 - across * across * 1.05),
                point(across, tip, 0.451 - across * across * 1.0),
            ],
            [0.109, 0.092, 0.112, 0.086, 0.094][index],
            0.58,
            6,
        );
    }
    if id == 0 || id == 2 {
        for index in 0..24 {
            let band = |section: usize, height: f32, radius: f32| {
                let (sin, cos) = (TAU * section as f32 / 24.).sin_cos();
                [
                    sin * (radius - 0.033),
                    height + 0.048 * cos,
                    cos * radius - 0.018,
                ]
            };
            for (base, top, tint) in [
                (0.101, 0.13, 0xfff9e7),
                (0.13, 0.246, ACCENT[id]),
                (0.246, 0.260, 0xffffff),
            ] {
                mesh.quad(
                    band(index, base, 0.54),
                    band(index + 1, base, 0.54),
                    band(index + 1, top, 0.54),
                    band(index, top, 0.54),
                    tint,
                );
            }
            mesh.flat(
                band(index, 0.26, 0.54),
                band(index + 1, 0.26, 0.54),
                band(index + 1, 0.26, 0.375),
                band(index, 0.26, 0.375),
                ACCENT[id],
            );
        }
    }
    if id == 0 {
        for index in 0..14 {
            let visor = |step: usize, front: f32, level: f32| {
                let (sin, cos) = ((step as f32 - 7.) * 0.151).sin_cos();
                [
                    sin * (0.507 + 0.018 * front),
                    0.129 + 0.048 * cos - front * 0.032 + level,
                    cos * 0.54 - 0.018 + front * 0.205 * (cos - 0.42) * 1.74,
                ]
            };
            for (level, tint) in [(0., 0x05646f), (0.031, 0x00d9ca)] {
                mesh.flat(
                    visor(index, 0., level),
                    visor(index + 1, 0., level),
                    visor(index + 1, 1., level),
                    visor(index, 1., level),
                    tint,
                );
            }
            mesh.flat(
                visor(index, 1., 0.),
                visor(index + 1, 1., 0.),
                visor(index + 1, 1., 0.031),
                visor(index, 1., 0.031),
                0xfff0b2,
            );
        }
        mesh.tri(
            [0.046, 0.312, 0.536],
            [-0.079, 0.22, 0.537],
            [0.017, 0.22, 0.538],
            0xffe834,
        );
        mesh.tri(
            [-0.035, 0.255, 0.539],
            [0.073, 0.255, 0.539],
            [-0.054, 0.166, 0.541],
            0xffea32,
        );
    } else if id == 1 {
        for side in [-1., 1.] {
            mesh.ball(
                [0.39 * side, 0.273, -0.13],
                [0.11, 0.11, 0.13],
                ACCENT[id],
                8,
                5,
            );
            mesh.ball(
                [0.52 * side, 0.36, -0.105],
                [0.113, 0.095, 0.07],
                ACCENT[id],
                8,
                4,
            );
            mesh.ball(
                [0.37 * side, 0.432, -0.099],
                [0.09, 0.113, 0.07],
                ACCENT[id],
                8,
                4,
            );
        }
    } else {
        for index in 0..7 {
            let angle = index as f32 * 0.94;
            let (sin, cos) = angle.sin_cos();
            let offset = if id == 2 { 0.14 } else { -0.19 };
            lock(
                &mut mesh,
                id,
                [
                    [sin * 0.13, 0.27, cos * 0.15],
                    [sin * 0.257, 0.392, cos * 0.244],
                    [sin * 0.29 + offset * 0.45, 0.538, cos * 0.25],
                    [
                        sin * 0.39 + offset,
                        0.683 - (index % 3) as f32 * 0.068,
                        cos * 0.265,
                    ],
                ],
                0.13,
                0.95,
                5,
            );
        }
    }
    mesh.finish()
}

fn hairpiece(id: usize) -> Model {
    let mut mesh = Builder::new();
    if id == 0 {
        mesh.ball([-0.1, 0.48, -0.268], [0.16, 0.14, 0.146], 0xffbf22, 10, 5);
        for (index, (offset, end, depth)) in [
            (-0.23, -0.96, -0.72),
            (-0.11, -0.86, -0.86),
            (0., -0.68, -0.99),
            (0.13, -0.58, -0.938),
            (0.26, -0.36, -0.89),
        ]
        .into_iter()
        .enumerate()
        {
            lock(
                &mut mesh,
                id,
                [
                    [-0.106 + offset * 0.27, 0.523, -0.336],
                    [-0.42 + offset, 1.019 - offset * 0.24, -0.537],
                    [-0.352 + offset, 0.157, -0.813],
                    [end, 0.18 - (index % 3) as f32 * 0.108, depth],
                ],
                0.175,
                0.92,
                7,
            );
        }
        lock(
            &mut mesh,
            id,
            [
                [-0.18, 0.545, -0.298],
                [-0.329, 0.956, -0.617],
                [-0.876, 0.886, -0.511],
                [-0.69, 0.479, -0.442],
            ],
            0.065,
            0.86,
            7,
        );
    } else {
        for side in [-1., 1.] {
            for index in 0..3 {
                let offset = index as f32 * 0.082;
                lock(
                    &mut mesh,
                    id,
                    [
                        [side * 0.39, 0.35, -0.2],
                        [side * (0.83 + offset), 0.352, -0.173],
                        [side * (0.37 + offset), -0.397, -0.29],
                        [side * (0.85 - offset), -0.23 - offset, -0.45],
                    ],
                    0.132,
                    1.08,
                    6,
                );
            }
        }
    }
    mesh.finish()
}

impl Head {
    pub fn new(id: usize) -> Self {
        Self {
            base: build(id),
            face: face(),
            expressions: std::array::from_fn(|mood| Portrait::new(id, mood)),
            pony: (id < 2).then(|| hairpiece(id)),
        }
    }

    pub fn draw(&self, center: V, rotation: V, mood: f32, time: f32) {
        let choice = if mood > 1.3 {
            4
        } else if mood > 0.33 {
            2
        } else if mood < -0.3 {
            3
        } else if time.rem_euclid(3.69) < 0.116 {
            1
        } else {
            0
        };
        let size = [0.942; 3];
        self.base.draw(center, rotation, size);
        unsafe {
            rl::rlEnableTexture(self.expressions[choice].0.id);
        }
        self.face.draw(center, rotation, size);
        unsafe {
            rl::rlEnableTexture(rl::rlGetTextureIdDefault());
        }
        if let Some(tail) = &self.pony {
            let wag = scale(
                [(time * 6.3).sin(), (time * 4.1).cos(), (time * 5.6).cos()],
                5.,
            );
            let sweep = if choice == 4 && rotation[2] > 0. {
                -1.
            } else {
                1.
            };
            tail.draw(
                center,
                add(rotation, wag),
                [sweep * size[0], size[1], size[2]],
            );
        }
    }
}
