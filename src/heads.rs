//! Sculpted 3D heads for all 8 original aces with dynamic hair/visors, 8-state expressions,
//! and live ball-tracking eye gaze.

use crate::mesh::{add, scale, Builder, Model, V};
use crate::roster::{character, ROSTER_COUNT};
use raylib_sys as rl;
use std::{f32::consts::TAU, ffi::CString};

// [center_x, eye_y, eye_half_spacing, mouth_y] in 780x390 logical atlas coordinates
const EYES: [[f32; 4]; ROSTER_COUNT] = [
    [195., 242.5, 49.5, 294.], // 0 rin
    [204., 220., 45.4, 267.],  // 1 mio
    [207., 239., 52., 297.],   // 2 kai
    [209., 241., 50., 293.],   // 3 sora
    [195., 236., 52., 294.],   // 4 arashi
    [195., 242., 50., 298.],   // 5 gan
    [195., 236., 49., 290.],   // 6 shio
    [195., 238., 51., 286.],   // 7 sol (Sun-Penguin mascot)
];

type Section = (f32, f32, f32, f32, f32, f32, f32, f32);

struct Atlas(rl::Texture2D);
impl Atlas {
    fn new(id: usize) -> Self {
        let key = character(id).key;
        let file = CString::new(format!("assets/heads/{key}.png")).unwrap();
        unsafe {
            let mut texture = rl::LoadTexture(file.as_ptr());
            assert!(
                rl::IsTextureValid(texture),
                "missing head texture for {key}"
            );
            rl::GenTextureMipmaps(&mut texture);
            rl::SetTextureFilter(texture, rl::TextureFilter::TEXTURE_FILTER_TRILINEAR as i32);
            rl::SetTextureWrap(texture, rl::TextureWrap::TEXTURE_WRAP_CLAMP as i32);
            Self(texture)
        }
    }
}
impl Drop for Atlas {
    fn drop(&mut self) {
        unsafe { rl::UnloadTexture(self.0) }
    }
}

pub struct Head {
    id: usize,
    atlas: Atlas,
    skull: Model,
    tail: Option<Model>,
}

fn uv(x: f32, y: f32) -> [f32; 2] {
    [x / 780., y / 390.]
}

fn loft(mesh: &mut Builder, rows: &[Section], sides: usize) {
    for index in 0..sides {
        let rear = index >= sides / 2;
        let ring = |row: Section, step: usize| {
            let (x, y, z, rx, rz, u, v, span) = row;
            let (sin, cos) = (TAU * step as f32 / sides as f32).sin_cos();
            let position = [x + rx * cos, y, z + rz * sin];
            let shade = if rear {
                0xe8d2da
            } else if sin > 0.45 {
                0xffffff
            } else {
                0xf8e4e5
            };
            (position, shade, uv(u + span * cos, v))
        };
        for pair in rows.windows(2) {
            mesh.surface([
                ring(pair[0], index),
                ring(pair[1], index),
                ring(pair[1], index + 1),
                ring(pair[0], index + 1),
            ]);
        }
    }
}

fn head(id: usize) -> Model {
    let mut mesh = Builder::new();
    let center = EYES[id][0];
    let back = [584., 585., 565., 581., 585., 585., 585., 585.][id];
    let cheek = [1., 0.945, 1.015, 1., 0.98, 1.0, 0.98, 0.96][id];
    let depth_scale = [1., 0.965, 1.026, 1., 1.0, 1.0, 1.0, 0.98][id];
    let rows: [Section; 14] = [
        (0.515, 0.001, 0.001, -0.041, 57., 0., 65., 0.),
        (0.490, 0.165, 0.175, -0.042, 66., 54., 74., 50.),
        (0.435, 0.285, 0.295, -0.046, 82., 92., 92., 90.),
        (0.345, 0.382, 0.372, -0.048, 112., 120., 118., 116.),
        (0.250, 0.435, 0.425, -0.041, 142., 136., 146., 130.),
        (0.150, 0.459, 0.442, -0.033, 175., 144., 178., 137.),
        (0.055, 0.456, 0.444, -0.022, 206., 142., 212., 133.),
        (-0.040, 0.432, 0.430, -0.010, 234., 134., 234., 126.),
        (-0.125, 0.400, 0.404, 0.004, 258., 124., 256., 118.),
        (-0.205, 0.364, 0.363, 0.026, 279., 111., 275., 103.),
        (-0.275, 0.312, 0.318, 0.052, 298., 90., 295., 89.),
        (-0.340, 0.222, 0.236, 0.108, 316., 64., 308., 64.),
        (-0.385, 0.115, 0.130, 0.175, 327., 31., 320., 31.),
        (-0.404, 0.001, 0.001, 0.23, 331., 0., 324., 0.),
    ];
    // 28 sides keeps curves crisp while saving ~30% tris for 4-player doubles!
    const SIDES: usize = 28;
    for index in 0..SIDES {
        let rear = index >= SIDES / 2;
        let point = |section: Section, step: usize| {
            let (y, rx, rz, z, front_v, front_span, rear_v, rear_span) = section;
            let (sin, cos) = (TAU * step as f32 / SIDES as f32).sin_cos();
            let curve = if !rear && y < 0.22 {
                (1. - cos.abs().powf(2.56)).max(0.).sqrt()
            } else {
                sin
            };
            let nose = (1. - (y + 0.15).abs() / 0.11).max(0.)
                * (1. - cos.abs() * 5.).max(0.)
                * sin.max(0.);
            let pos = [rx * cos, y, z + curve * rz + 0.017 * nose];
            let hair = if front_v < 190. {
                [0., -16., -12., -15., -10., -8., -6., -4.][id] * (1. - front_v / 190.)
            } else {
                0.
            };
            let v_scale = [1., 0.9, 1.056, 1.0, 0.98, 0.98, 0.98, 0.96][id];
            let front_level = EYES[id][1] + (front_v - 242.5) * v_scale + hair;
            let pixel = if rear {
                uv(
                    back - rear_span * cos * depth_scale,
                    rear_v * [1., 0.917, 1., 1., 0.98, 0.98, 0.98, 0.96][id],
                )
            } else {
                uv(center + cos * front_span * cheek, front_level)
            };
            let tint = if y < -0.37 {
                0xffe5d9
            } else if sin.abs() < 0.13 {
                0xedd4d5
            } else if sin.abs() < 0.4 {
                0xffebe3
            } else {
                0xffffff
            };
            (pos, tint, pixel)
        };
        for pair in rows.windows(2) {
            mesh.surface([
                point(pair[0], index),
                point(pair[1], index),
                point(pair[1], index + 1),
                point(pair[0], index + 1),
            ]);
        }
    }

    // Side locks & hair tufts for human characters (Sol has sleek penguin plumage!)
    if id != 7 {
        for side in [-1., 1.] {
            let on_right = side > 0.;
            let tex = |a: f32| center + side * a;
            let len = [0.34, 0.315, 0.232, 0.302, 0.275, 0.240, 0.315, 0.2][id];
            let side_u = if id == 1 {
                [101., 305.][on_right as usize]
            } else {
                tex(117.)
            };
            let side_v = EYES[id][1];
            loft(
                &mut mesh,
                &[
                    (
                        side * 0.292,
                        0.235,
                        0.177,
                        0.063,
                        0.06,
                        side_u,
                        side_v - 103.,
                        side * 13.,
                    ),
                    (
                        side * 0.36,
                        0.112,
                        0.201,
                        0.092,
                        0.077,
                        side_u,
                        side_v - 70.,
                        side * 19.,
                    ),
                    (
                        side * 0.391,
                        -0.007,
                        0.184,
                        0.087,
                        0.092,
                        side_u,
                        side_v - 35.,
                        side * 19.,
                    ),
                    (
                        side * 0.389,
                        -0.113,
                        0.17,
                        0.069,
                        0.093,
                        side_u + side * 4.,
                        side_v,
                        side * 15.,
                    ),
                    (
                        side * 0.34,
                        -len + 0.03,
                        0.14,
                        0.035,
                        0.048,
                        side_u - side * 4.,
                        side_v + 18.,
                        side * 8.,
                    ),
                    (
                        side * 0.259,
                        -len,
                        0.145,
                        0.001,
                        0.001,
                        side_u - side * 8.,
                        side_v + 24.,
                        0.,
                    ),
                ],
                6,
            );
            for tuft in 0..2 {
                let stage = tuft as f32;
                let low = 0.07 - 0.14 * stage;
                let base = back - side * if id == 0 { 96. } else { 110. };
                loft(
                    &mut mesh,
                    &[
                        (
                            side * 0.34,
                            low + 0.19,
                            -0.04,
                            0.062,
                            0.093,
                            base,
                            220. + stage * 14.,
                            -side * 14.,
                        ),
                        (
                            side * 0.42,
                            low + 0.08,
                            -0.05,
                            0.080,
                            0.125,
                            base,
                            225. + stage * 14.,
                            -side * 19.,
                        ),
                        (
                            side * 0.49,
                            low - 0.01,
                            -0.09,
                            0.032,
                            0.060,
                            base,
                            245. + stage * 14.,
                            -side * 10.,
                        ),
                        (
                            side * (0.53 - stage * 0.02),
                            low + 0.015,
                            -0.113,
                            0.001,
                            0.001,
                            base,
                            253. + stage * 14.,
                            0.,
                        ),
                    ],
                    5,
                );
            }
        }
    }

    // 3D Sculpted Visors for Rin (teal), Gan (navy/gold), Shio (white/navy), Sol (gold crown visor)!
    match id {
        0 => sunshade(&mut mesh, [168., 108.], 0x72b4c3, 0xf6ffff),
        5 => sunshade(&mut mesh, [195., 118.], 0x1b3759, 0xffd54f),
        6 => sunshade(&mut mesh, [195., 118.], 0x173c73, 0xf8fbff),
        7 => sunshade(&mut mesh, [195., 150.], 0xd69618, 0xffe45c),
        _ => {}
    }

    mesh.finish()
}

fn ribbon(mesh: &mut Builder, path: &[(V, f32, [f32; 3])]) {
    let axis = |i: usize| {
        let p = path[i.saturating_sub(1)].0;
        let q = path[(i + 1).min(path.len() - 1)].0;
        let length = (q[0] - p[0]).hypot(q[1] - p[1]).max(0.0001);
        [(q[1] - p[1]) / length, (p[0] - q[0]) / length]
    };
    for i in 0..path.len() - 1 {
        let edge = |row: usize, idx: usize| {
            let (center, r, [u, v, span]) = path[row];
            let [nx, ny] = axis(row);
            let (sine, cosine) = (TAU * idx as f32 / 8.).sin_cos();
            let pos = add(center, scale([cosine * nx, cosine * ny, 0.83 * sine], r));
            let tint = if sine.abs() < 0.12 {
                0xe9c2bb
            } else {
                0xfefafa
            };
            (pos, tint, uv(u + span * cosine, v))
        };
        for col in 0..8 {
            mesh.surface([
                edge(i, col),
                edge(i + 1, col),
                edge(i + 1, col + 1),
                edge(i, col + 1),
            ]);
        }
    }
}

fn sunshade(mesh: &mut Builder, tex: [f32; 2], underside: u32, topside: u32) {
    let shell = |index: usize, reach: f32, level: f32| {
        let angle = (index as f32 - 8.) * 0.145;
        let (sin, cos) = angle.sin_cos();
        let reach = reach * ((cos - 0.38) / 0.62).max(0.);
        let point = [
            sin * (0.463 + 0.037 * reach),
            0.052 + 0.213 * cos - 0.052 * reach + level,
            cos * 0.462 - 0.036 + 0.144 * reach,
        ];
        (point, 0xffffff, uv(tex[0], tex[1]))
    };
    for index in 0..16 {
        let band = |a: f32, b: f32, lower: f32, upper: f32, color: u32| {
            let corner = |idx, reach, level| {
                let (point, _, t) = shell(idx, reach, level);
                (point, color, t)
            };
            [
                corner(index, a, lower),
                corner(index + 1, a, lower),
                corner(index + 1, b, upper),
                corner(index, b, upper),
            ]
        };
        mesh.surface(band(-0.45, 1., 0., 0., underside));
        mesh.surface(band(-0.45, 1., 0.024, 0.024, topside));
        mesh.surface(band(1., 1., 0., 0.024, topside));
    }
}

fn tail(id: usize) -> Option<Model> {
    let mut mesh = Builder::new();
    match id {
        0 => {
            // Rin high dynamic ponytail
            for layer in [-1., 0., 1.] {
                let shift = layer * 0.085;
                ribbon(
                    &mut mesh,
                    &[
                        ([-0.08, 0.432, -0.274], 0.06, [527., 32., 12.]),
                        ([-0.24, 0.58 + shift * 0.65, -0.43], 0.135, [513., 49., 26.]),
                        ([-0.46, 0.58 + shift, -0.58], 0.15, [517., 38., 28.]),
                        (
                            [-0.63 + shift * 0.3, 0.34 + shift, -0.68],
                            0.125,
                            [477., 83., 30.],
                        ),
                        (
                            [-0.82 - shift * 0.2, 0.17 + shift, -0.75],
                            0.062,
                            [437., 156., 12.],
                        ),
                        (
                            [-0.98 - shift * 0.5, 0.19 + shift * 1.15, -0.76],
                            0.001,
                            [429., 178., 1.],
                        ),
                    ],
                );
            }
            Some(mesh.finish())
        }
        1 => {
            // Mio twin spiral curls + pink bows
            for side in [-1., 1.] {
                loft(
                    &mut mesh,
                    &[
                        (side * 0.34, 0.34, -0.13, 0.085, 0.095, 76., 71., side * 14.),
                        (
                            side * 0.52,
                            0.22,
                            -0.22,
                            0.145,
                            0.175,
                            56.,
                            120.,
                            side * 23.,
                        ),
                        (
                            side * 0.58,
                            0.00,
                            -0.25,
                            0.145,
                            0.175,
                            65.,
                            188.,
                            side * 23.,
                        ),
                        (
                            side * 0.63,
                            -0.26,
                            -0.29,
                            0.115,
                            0.130,
                            60.,
                            268.,
                            side * 20.,
                        ),
                        (
                            side * 0.54,
                            -0.48,
                            -0.29,
                            0.065,
                            0.065,
                            54.,
                            331.,
                            side * 15.,
                        ),
                        (side * 0.54, -0.62, -0.27, 0.001, 0.001, 79., 351., 0.),
                    ],
                    7,
                );
                for wing in [1., -1.] {
                    loft(
                        &mut mesh,
                        &[
                            (side * 0.39, 0.31, 0.04, 0.055, 0.06, 103., 76., side * 9.),
                            (
                                side * (0.40 + 0.06 * wing),
                                0.42,
                                0.03,
                                0.09,
                                0.075,
                                90.,
                                50.,
                                side * 20.,
                            ),
                            (
                                side * (0.39 + 0.085 * wing),
                                0.54,
                                -0.04,
                                0.001,
                                0.001,
                                101.,
                                21.,
                                0.,
                            ),
                        ],
                        6,
                    );
                }
            }
            Some(mesh.finish())
        }
        4 => {
            // Arashi windswept dynamic spiky back plumes!
            for (dx, dy) in [(-0.18, 0.34), (0.0, 0.42), (0.18, 0.32)] {
                ribbon(
                    &mut mesh,
                    &[
                        ([dx, dy, -0.28], 0.07, [585., 110., 18.]),
                        ([dx * 1.4, dy + 0.10, -0.46], 0.08, [585., 140., 20.]),
                        ([dx * 1.9, dy - 0.04, -0.62], 0.001, [585., 180., 2.]),
                    ],
                );
            }
            Some(mesh.finish())
        }
        7 => {
            // Sol adorable bouncing golden sun-tuft feather crest on top of head!
            for (dx, h) in [(-0.09, 0.19), (0.0, 0.28), (0.09, 0.18)] {
                ribbon(
                    &mut mesh,
                    &[
                        ([dx, 0.46, -0.02], 0.065, [195., 68., 16.]),
                        ([dx * 1.5, 0.46 + h * 0.65, -0.06], 0.055, [195., 54., 14.]),
                        ([dx * 2.1, 0.46 + h, -0.10], 0.001, [195., 40., 2.]),
                    ],
                );
            }
            Some(mesh.finish())
        }
        _ => None,
    }
}

impl Head {
    pub fn new(id: usize) -> Self {
        Self {
            id,
            atlas: Atlas::new(id),
            skull: head(id),
            tail: tail(id),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        center: V,
        rotation: V,
        mood: f32,
        gaze: [f32; 2],
        brow: f32,
        hair_lag: V,
        time: f32,
        shader: &crate::mesh::MeshShader,
    ) {
        let size = if self.id == 7 { [1.02; 3] } else { [0.963; 3] };
        let cycle = (time + self.id as f32 * 0.33 + 0.47).rem_euclid(3.69);
        let blink = (1.55 - (cycle - 0.11).abs() * 17.).clamp(0., 1.);
        // mood encodings:
        // > 1.3: smash/power shout; 0.33..1.3: happy ^_^ win; 0.15..0.33: smug wink;
        // -0.3..-0.7: shocked O gasp; < -0.7: sad frown
        let (lid, mouth, style) = if mood > 1.3 {
            (0., 1., 0.)
        } else if mood > 0.33 {
            (1., 0.78, 1.)
        } else if mood > 0.15 {
            (1., 0.35, 2.) // Wink!
        } else if mood < -0.7 {
            (blink, -1., 0.)
        } else if mood < -0.25 {
            (0., -0.45, 0.) // Surprised 'O' gasp!
        } else {
            (blink, 0., 0.)
        };
        let skin_tan = if matches!(self.id, 2 | 5) { 1.0 } else { 0.0 };
        let is_mascot = if self.id == 7 { 1.0 } else { 0.0 };
        let expressive =
            lid > 0. || mouth != 0. || brow > 0.05 || gaze[0].abs() > 0.03 || gaze[1].abs() > 0.03;
        if expressive {
            shader.expression(
                EYES[self.id],
                [lid, mouth, style, skin_tan],
                [gaze[0], gaze[1], brow, is_mascot],
            );
        }
        unsafe {
            rl::rlEnableTexture(self.atlas.0.id);
        }
        self.skull.draw(center, rotation, size);
        if let Some(piece) = &self.tail {
            let sway = add(
                scale(
                    [(time * 6.3).sin(), (time * 4.1).cos(), (time * 5.6).cos()],
                    4.0,
                ),
                hair_lag,
            );
            let swing = if self.id == 0 && mood > 1.3 && rotation[2] > 0. {
                -1.
            } else {
                1.
            };
            piece.draw(
                center,
                add(rotation, sway),
                [size[0] * swing, size[1], size[2]],
            );
        }
        if expressive {
            shader.restore();
        } else {
            unsafe {
                rl::rlEnableTexture(rl::rlGetTextureIdDefault());
            }
        }
    }
}
