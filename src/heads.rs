use crate::mesh::{add, scale, Builder, Model, V};
use raylib_sys as rl;
use std::{f32::consts::TAU, ffi::CString};

const CAST: [&str; 4] = ["rin", "mio", "kai", "sora"];
const EYES: [[f32; 4]; 4] = [
    [195., 242.5, 49.5, 294.],
    [204., 220., 45.4, 267.],
    [207., 239., 52., 297.],
    [209., 241., 50., 293.],
];

type Section = (f32, f32, f32, f32, f32, f32, f32, f32);

struct Atlas(rl::Texture2D);
impl Atlas {
    fn new(id: usize) -> Self {
        let file = CString::new(format!("assets/heads/{}.png", CAST[id])).unwrap();
        unsafe {
            let mut texture = rl::LoadTexture(file.as_ptr());
            assert!(rl::IsTextureValid(texture), "missing head texture");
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
    let back = [584., 585., 565., 581.][id];
    let cheek = [1., 0.945, 1.015, 1.][id];
    let depth_scale = [1., 0.965, 1.026, 1.][id];
    // y, horizontal radius, longitudinal radius, forward displacement,
    // front texture ordinate and half-span, rear ordinate and half-span.
    let rows: [Section; 16] = [
        (0.515, 0.001, 0.001, -0.041, 57., 0., 65., 0.),
        (0.495, 0.144, 0.155, -0.041, 64., 49., 72., 46.),
        (0.446, 0.263, 0.275, -0.046, 78., 86., 90., 85.),
        (0.355, 0.371, 0.363, -0.049, 108., 116., 115., 114.),
        (0.268, 0.427, 0.418, -0.043, 137., 133., 142., 129.),
        (0.164, 0.459, 0.441, -0.035, 172., 144., 176., 137.),
        (0.061, 0.457, 0.445, -0.024, 204., 143., 211., 133.),
        (-0.023, 0.438, 0.434, -0.013, 228., 136., 230., 128.),
        (-0.091, 0.412, 0.415, -0.003, 248., 128., 248., 122.),
        (-0.15, 0.388, 0.395, 0.009, 265., 119., 261., 114.),
        (-0.207, 0.365, 0.364, 0.026, 279., 111., 275., 103.),
        (-0.267, 0.32, 0.324, 0.046, 296., 93., 293., 92.),
        (-0.328, 0.241, 0.254, 0.098, 314., 71., 305., 71.),
        (-0.37, 0.161, 0.175, 0.146, 324., 43., 316., 46.),
        (-0.396, 0.078, 0.092, 0.199, 329., 21., 322., 21.),
        (-0.404, 0.001, 0.001, 0.23, 331., 0., 324., 0.),
    ];
    const SIDES: usize = 36;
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
                [0., -16., -12., -15.][id] * (1. - front_v / 190.)
            } else {
                0.
            };
            let front_level = EYES[id][1] + (front_v - 242.5) * [1., 0.9, 1.056, 1.0][id] + hair;
            let pixel = if rear {
                uv(
                    back - rear_span * cos * depth_scale,
                    rear_v * [1., 0.917, 1., 1.][id],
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
    for side in [-1., 1.] {
        let on_right = side > 0.;
        let tex = |a: f32| center + side * a;
        let len = [0.34, 0.315, 0.232, 0.302][id];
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
                    side * 0.36,
                    -0.2,
                    0.15,
                    0.049,
                    0.066,
                    side_u + side * 1.,
                    side_v + 13.,
                    side * 10.,
                ),
                (
                    side * 0.32,
                    -len + 0.012,
                    0.136,
                    0.026,
                    0.04,
                    side_u - side * 6.,
                    side_v + 20.,
                    side * 6.,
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
            8,
        );
        for tuft in 0..3 {
            let stage = tuft as f32;
            let low = 0.084 - 0.103 * stage;
            let base = back - side * if id == 0 { 96. } else { 112. };
            loft(
                &mut mesh,
                &[
                    (
                        side * 0.334,
                        low + 0.201,
                        -0.037,
                        0.062,
                        0.093,
                        base,
                        220. + stage * 12.,
                        -side * 14.,
                    ),
                    (
                        side * 0.407,
                        low + 0.115,
                        -0.047,
                        0.083,
                        0.13,
                        base,
                        222. + stage * 12.,
                        -side * 20.,
                    ),
                    (
                        side * 0.439,
                        low + 0.028,
                        -0.065,
                        0.067,
                        0.123,
                        base,
                        233. + stage * 15.,
                        -side * 19.,
                    ),
                    (
                        side * 0.488,
                        low - 0.016,
                        -0.094,
                        0.029,
                        0.059,
                        base,
                        245. + stage * 13.,
                        -side * 10.,
                    ),
                    (
                        side * (0.526 - stage * 0.02),
                        low + 0.015,
                        -0.113,
                        0.001,
                        0.001,
                        base,
                        253. + stage * 13.,
                        0.,
                    ),
                ],
                6,
            )
        }
    }
    if id == 0 {
        sunshade(&mut mesh);
    }
    mesh.finish()
}
fn ribbon(mesh: &mut Builder, path: &[(V, f32, [f32; 3])]) {
    let mut curved = Vec::with_capacity(path.len() * 2);
    curved.push(path[0]);
    for segment in path.windows(2) {
        let (start, radius, uv_start) = segment[0];
        let (end, next_radius, uv_end) = segment[1];
        for t in [0.25, 0.75] {
            let blend = |a: V, b: V| add(scale(a, 1. - t), scale(b, t));
            curved.push((
                blend(start, end),
                radius * (1. - t) + next_radius * t,
                blend(uv_start, uv_end),
            ));
        }
    }
    curved.push(path[path.len() - 1]);
    let path = &curved;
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
            let (sine, cosine) = (TAU * idx as f32 / 10.).sin_cos();
            let pos = add(center, scale([cosine * nx, cosine * ny, 0.83 * sine], r));
            let tint = if sine.abs() < 0.12 {
                0xe9c2bb
            } else {
                0xfefafa
            };
            (pos, tint, uv(u + span * cosine, v))
        };
        for col in 0..10 {
            mesh.surface([
                edge(i, col),
                edge(i + 1, col),
                edge(i + 1, col + 1),
                edge(i, col + 1),
            ]);
        }
    }
}

fn sunshade(mesh: &mut Builder) {
    let shell = |index: usize, reach: f32, level: f32| {
        let angle = (index as f32 - 11.) * 0.107;
        let (sin, cos) = angle.sin_cos();
        let reach = reach * ((cos - 0.38) / 0.62).max(0.);
        let point = [
            sin * (0.463 + 0.037 * reach),
            0.052 + 0.213 * cos - 0.052 * reach + level,
            cos * 0.462 - 0.036 + 0.144 * reach,
        ];
        (point, 0xffffff, uv(159. + 10. * sin, 109.))
    };
    for index in 0..22 {
        let band = |a: f32, b: f32, lower: f32, upper: f32, texture: [f32; 2], color: u32| {
            let corner = |index, reach, level| {
                let (point, _, _) = shell(index, reach, level);
                (point, color, uv(texture[0], texture[1]))
            };
            [
                corner(index, a, lower),
                corner(index + 1, a, lower),
                corner(index + 1, b, upper),
                corner(index, b, upper),
            ]
        };
        mesh.surface(band(-0.48, 1., 0., 0., [168., 108.], 0x72b4c3));
        mesh.surface(band(-0.48, 1., 0.024, 0.024, [168., 108.], 0xf6ffff));
        mesh.surface(band(1., 1., 0., 0.018, [2., 5.], 0xeaf5ff));
        mesh.surface(band(1., 1., 0.018, 0.024, [151., 104.], 0xffffff));
    }
}

fn tail(id: usize) -> Model {
    let mut mesh = Builder::new();
    if id == 0 {
        for layer in [-1., 0., 1.] {
            let shift = layer * 0.087;
            ribbon(
                &mut mesh,
                &[
                    ([-0.08, 0.432, -0.274], 0.06, [527., 32., 12.]),
                    (
                        [-0.154, 0.52 + shift * 0.24, -0.381],
                        0.095,
                        [519., 43., 20.],
                    ),
                    (
                        [-0.264, 0.59 + shift * 0.69, -0.447],
                        0.136,
                        [513., 49., 26.],
                    ),
                    ([-0.399, 0.626 + shift, -0.525], 0.15, [523., 34., 26.]),
                    ([-0.503, 0.556 + shift, -0.615], 0.153, [517., 38., 29.]),
                    (
                        [-0.583 + shift * 0.26, 0.443 + shift, -0.661],
                        0.148,
                        [499., 65., 32.],
                    ),
                    (
                        [-0.637 + shift * 0.4, 0.313 + shift, -0.685],
                        0.123,
                        [477., 83., 32.],
                    ),
                    (
                        [-0.72 + shift * 0.1, 0.226 + shift, -0.739],
                        0.101,
                        [452., 117., 24.],
                    ),
                    (
                        [-0.825 - shift * 0.18, 0.172 + shift, -0.756],
                        0.060,
                        [437., 156., 12.],
                    ),
                    (
                        [-0.909 - shift * 0.37, 0.15 + shift * 0.94, -0.765],
                        0.024,
                        [432., 165., 8.],
                    ),
                    (
                        [
                            -0.985 - shift * 0.5,
                            0.189 + shift * 1.17 + 0.055 * layer * layer,
                            -0.757,
                        ],
                        0.001,
                        [429., 178., 1.],
                    ),
                ],
            );
        }
        ribbon(
            &mut mesh,
            &[
                ([-0.169, 0.557, -0.386], 0.021, [514., 44., 8.]),
                ([-0.298, 0.726, -0.444], 0.044, [503., 59., 11.]),
                ([-0.446, 0.834, -0.505], 0.042, [489., 72., 13.]),
                ([-0.571, 0.842, -0.515], 0.03, [468., 90., 9.]),
                ([-0.672, 0.788, -0.517], 0.017, [470., 113., 6.]),
                ([-0.713, 0.68, -0.521], 0.001, [465., 136., 1.]),
            ],
        );
        loft(
            &mut mesh,
            &[
                (-0.06, 0.431, -0.215, 0.147, 0.155, 196., 54., 18.),
                (-0.07, 0.487, -0.278, 0.161, 0.148, 196., 49., 19.),
                (-0.089, 0.54, -0.317, 0.152, 0.144, 196., 45., 13.),
                (-0.125, 0.562, -0.344, 0.104, 0.1, 196., 44., 8.),
            ],
            10,
        );
    } else {
        for side in [-1., 1.] {
            for offset in [-0.07, 0.055] {
                let x = |across: f32| side * (across + offset);
                loft(
                    &mut mesh,
                    &[
                        (x(0.33), 0.347, -0.126, 0.077, 0.09, 76., 71., side * 14.),
                        (x(0.45), 0.337, -0.195, 0.114, 0.16, 68., 86., side * 17.),
                        (x(0.552), 0.213, -0.24, 0.128, 0.167, 56., 120., side * 23.),
                        (x(0.584), 0.081, -0.25, 0.137, 0.176, 59., 162., side * 26.),
                        (x(0.548), -0.042, -0.251, 0.117, 0.16, 68., 188., side * 19.),
                        (x(0.601), -0.159, -0.287, 0.119, 0.14, 65., 228., side * 24.),
                        (x(0.643), -0.281, -0.29, 0.095, 0.112, 60., 268., side * 19.),
                        (
                            x(0.626),
                            -0.386,
                            -0.301,
                            0.098,
                            0.103,
                            50.,
                            299.,
                            side * 23.,
                        ),
                        (x(0.54), -0.464, -0.298, 0.066, 0.065, 54., 331., side * 17.),
                        (
                            x(0.475),
                            -0.565 + offset,
                            -0.273,
                            0.019,
                            0.039,
                            69.,
                            344.,
                            side * 8.,
                        ),
                        (
                            x(0.549),
                            -0.622 + offset,
                            -0.275,
                            0.001,
                            0.001,
                            79.,
                            351.,
                            0.,
                        ),
                    ],
                    8,
                );
            }
            for wing in [1., -1.] {
                loft(
                    &mut mesh,
                    &[
                        (
                            side * 0.388,
                            0.31,
                            0.038,
                            0.054,
                            0.059,
                            103.,
                            76.,
                            side * 9.,
                        ),
                        (
                            side * (0.4 + 0.048 * wing),
                            0.366,
                            0.043,
                            0.096,
                            0.089,
                            90.,
                            60.,
                            side * 17.,
                        ),
                        (
                            side * (0.395 + 0.073 * wing),
                            0.449,
                            0.026,
                            0.083,
                            0.069,
                            90.,
                            45.,
                            side * 22.,
                        ),
                        (
                            side * (0.386 + 0.086 * wing),
                            0.521,
                            -0.009,
                            0.055,
                            0.056,
                            95.,
                            30.,
                            side * 12.,
                        ),
                        (
                            side * (0.394 + 0.085 * wing),
                            0.544,
                            -0.045,
                            0.001,
                            0.001,
                            101.,
                            21.,
                            0.,
                        ),
                    ],
                    8,
                )
            }
        }
    }
    mesh.finish()
}

impl Head {
    pub fn new(id: usize) -> Self {
        Self {
            id,
            atlas: Atlas::new(id),
            skull: head(id),
            tail: (id < 2).then(|| tail(id)),
        }
    }
    pub fn draw(
        &self,
        center: V,
        rotation: V,
        mood: f32,
        time: f32,
        shader: &crate::mesh::MeshShader,
    ) {
        let size = [0.963; 3];
        let cycle = (time + self.id as f32 * 0.33 + 0.47).rem_euclid(3.69);
        let blink = (1.55 - (cycle - 0.11).abs() * 17.).clamp(0., 1.);
        let (lid, mouth, happy) = if mood > 1.3 {
            (0., 1., 0.)
        } else if mood > 0.33 {
            (1., 0.75, 1.)
        } else if mood < -0.3 {
            (blink, -1., 0.)
        } else {
            (blink, 0., 0.)
        };
        let expressive = lid > 0. || mouth != 0.;
        if expressive {
            shader.expression(
                EYES[self.id],
                [lid, mouth, happy, (self.id == 2) as u8 as f32],
            );
        }
        unsafe {
            rl::rlEnableTexture(self.atlas.0.id);
        }
        self.skull.draw(center, rotation, size);
        if let Some(piece) = &self.tail {
            let sway = scale(
                [(time * 6.3).sin(), (time * 4.1).cos(), (time * 5.6).cos()],
                4.,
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
