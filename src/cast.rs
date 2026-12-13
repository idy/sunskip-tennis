use crate::heads::Head;
use crate::mesh::{add, scale, sub, Builder, Model, UNIT, V};
use std::f32::consts::TAU;

#[derive(Default, Clone, Copy)]
pub struct Pose {
    pub time: f32,
    pub run: f32,
    pub charge: f32,
    pub swing: f32,
    pub hand: f32,
    pub celebrate: f32,
    pub sad: f32,
    pub serve: f32,
}

const WHITE: u32 = 0xfffdf9;
const SIDES: [f32; 2] = [-1.0, 1.0];
const HIP: f32 = 0.85;
const UPPER: f32 = 0.277;
const GRIP: f32 = 0.284;
const HOOP: f32 = 0.735;

struct Kit {
    skin: u32,
    jersey: u32,
    shorts: u32,
    accent: u32,
    skirt: Option<u32>,
}

const KITS: [Kit; 4] = [
    Kit {
        skin: 0xffdcc4,
        jersey: 0x00baa9,
        shorts: 0x114968,
        accent: 0xffdc32,
        skirt: Some(WHITE),
    },
    Kit {
        skin: 0xffe0c8,
        jersey: 0xff4085,
        shorts: 0x931b5c,
        accent: 0xffbc49,
        skirt: Some(0xff498e),
    },
    Kit {
        skin: 0xf39f70,
        jersey: 0x8146ea,
        shorts: 0x311d68,
        accent: 0xffce2a,
        skirt: None,
    },
    Kit {
        skin: 0xffe0c8,
        jersey: 0xacf12e,
        shorts: 0x142f62,
        accent: 0x03c9e2,
        skirt: None,
    },
];

fn strip(mesh: &mut Builder, steps: usize, color: u32, edge: impl Fn(usize) -> (V, V)) {
    let mut last = edge(0);
    for index in 1..=steps {
        let next = edge(index);
        if last.0 == next.0 {
            mesh.tri(last.0, next.1, last.1, color);
        } else if last.1 == next.1 {
            mesh.tri(last.0, next.0, next.1, color);
        } else {
            mesh.quad(last.0, next.0, next.1, last.1, color);
        }
        last = next;
    }
}

type Ring = (f32, f32, f32, f32, u32);

fn loft(mesh: &mut Builder, count: usize, along_arm: bool, rings: &[Ring]) {
    shape(mesh, count, along_arm, rings, None, |point| point);
}

fn shape(
    mesh: &mut Builder,
    count: usize,
    along_arm: bool,
    rings: &[Ring],
    skin: Option<u32>,
    transform: impl Fn(V) -> V,
) {
    for pair in rings.windows(2) {
        let edge = |index: usize| {
            let (sine, cosine) = (index as f32 * TAU / count as f32).sin_cos();
            let point = |(along, width, depth, shift, _): Ring| {
                let forward = cosine * depth + shift;
                if along_arm {
                    transform([along, -width * sine, forward])
                } else {
                    transform([width * sine, along, forward])
                }
            };
            (point(pair[0]), point(pair[1]))
        };
        let color = pair[0].4;
        if skin != Some(color) || pair[0].1 == 0.0 || pair[1].1 == 0.0 {
            strip(mesh, count, color, edge);
            continue;
        }
        let column = |index: usize| {
            let (sine, cosine) = (index as f32 * TAU / count as f32).sin_cos();
            let light = 0.944 + 0.052 * cosine - 0.082 * sine;
            let [_, red, green, blue] = color.to_be_bytes();
            let tint = u32::from_be_bytes([
                0,
                (red as f32 * light) as u8,
                (green as f32 * light) as u8,
                (blue as f32 * light + 6.0) as u8,
            ]);
            let (bottom, top) = edge(index);
            ((bottom, tint), (top, tint))
        };
        let mut last = column(0);
        for index in 1..=count {
            let next = column(index);
            mesh.painted([last.0, next.0, next.1, last.1]);
            last = next;
        }
    }
}

fn uniform(id: usize, kit: &Kit) -> Model {
    let mut mesh = Builder::new();
    let shoulder = if kit.skirt.is_some() { 0.238 } else { 0.283 };
    let waist = if kit.skirt.is_some() { 0.178 } else { 0.215 };
    let chest = match id {
        1 => 0xff78a0,
        2 => 0x5427bf,
        3 => kit.shorts,
        _ => kit.jersey,
    };
    loft(
        &mut mesh,
        14,
        false,
        &[
            (-0.106, 0.0, 0.0, 0.0, kit.shorts),
            (-0.078, 0.216, 0.157, 0.0, kit.shorts),
            (0.056, 0.236, 0.184, 0.0, kit.shorts),
            (
                0.095,
                waist + 0.026,
                0.165,
                0.0,
                if id == 2 { kit.accent } else { WHITE },
            ),
            (0.123, waist + 0.021, 0.157, 0.0, kit.jersey),
            (0.183, waist, 0.145, 0.0, kit.jersey),
            (0.342, shoulder * 0.91, 0.187, 0.018, kit.jersey),
            (0.412, shoulder, 0.174, 0.009, chest),
            (0.469, shoulder * 0.94, 0.151, 0.0, chest),
            (0.513, 0.124, 0.117, 0.0, WHITE),
            (0.523, 0.096, 0.094, 0.0, kit.skin),
            (0.646, 0.093, 0.091, 0.0, kit.skin),
        ],
    );
    if let Some(skirt) = kit.skirt {
        let trim = if id == 0 { kit.jersey } else { WHITE };
        let pleat = |index: usize, height: f32, width: f32| {
            let (sine, cosine) = (index as f32 * TAU / 28.0).sin_cos();
            let radius = width * if index.is_multiple_of(2) { 1.0 } else { 0.921 };
            [
                radius * sine,
                height + 0.017 * sine * sine,
                radius * 0.855 * cosine,
            ]
        };
        for (low, bottom, high, top, color) in [
            (-0.205, 0.375, -0.184, 0.368, skirt),
            (-0.184, 0.368, -0.16, 0.356, trim),
            (-0.16, 0.356, 0.086, 0.229, skirt),
        ] {
            strip(&mut mesh, 28, color, |index| {
                (pleat(index, low, bottom), pleat(index, high, top))
            });
        }
    }
    for side in SIDES {
        mesh.flat(
            [0.0, 0.372, 0.201],
            [side * 0.158, 0.481, 0.128],
            [side * 0.117, 0.498, 0.123],
            [0.0, 0.414, 0.19],
            WHITE,
        );
        mesh.tri(
            [0.0, 0.414, 0.19],
            [side * 0.117, 0.498, 0.123],
            [0.0, 0.51, 0.127],
            kit.skin,
        );
        if kit.skirt.is_some() {
            mesh.flat(
                [side * 0.163, 0.478, 0.125],
                [side * 0.196, 0.476, 0.095],
                [side * 0.211, 0.353, 0.084],
                [side * 0.18, 0.4, 0.137],
                WHITE,
            );
        }
        for front in SIDES {
            let panel = |height: f32, width: f32, depth: f32| [side * width, height, front * depth];
            let base = panel(0.113, waist * 0.73, 0.126);
            let seam = panel(0.339, shoulder * 0.77, 0.129);
            mesh.quad(
                base,
                panel(0.113, waist, 0.08),
                panel(0.39, shoulder * 0.97, 0.066),
                seam,
                kit.shorts,
            );
            mesh.quad(
                panel(0.113, waist * 0.62, 0.14),
                base,
                seam,
                panel(0.321, shoulder * 0.69, 0.15),
                WHITE,
            );
        }
    }
    let front = |across: f32, high: f32| {
        let depth = 0.216 - (0.343 - high).clamp(0.0, 0.149) * 0.352;
        [across, high, depth - 1.68 * across * across]
    };
    match id {
        0 => {
            mesh.flat(
                front(-0.082, 0.231),
                front(0.005, 0.356),
                front(0.073, 0.356),
                front(-0.013, 0.231),
                kit.accent,
            );
            mesh.tri(
                front(-0.054, 0.248),
                front(0.079, 0.248),
                front(-0.064, 0.144),
                kit.accent,
            );
        }
        1 | 3 => {
            let color = if id == 1 { WHITE } else { kit.shorts };
            for side in SIDES {
                for (base, thickness) in [(0.249, 0.036), (0.21, 0.014)] {
                    strip(&mut mesh, 4, color, |index| {
                        let step = index as f32 / 4.0;
                        let across = side * step * 0.151;
                        let height = base + 0.085 * step;
                        (front(across, height), front(across, height + thickness))
                    });
                }
            }
        }
        _ => {
            for (base, thickness, color) in [(0.238, 0.084, kit.accent), (0.193, 0.026, WHITE)] {
                strip(&mut mesh, 8, color, |index| {
                    let across = (index as f32 - 4.0) * 0.037;
                    let height = base + across * 0.46;
                    (front(across, height), front(across, height + thickness))
                });
            }
        }
    }
    let strokes = [0b0000110, 0b1011011, 0b1001111, 0b1100110];
    for (index, (across, high, horizontal)) in [
        (0.0, 0.382, true),
        (0.058, 0.329, false),
        (0.058, 0.224, false),
        (0.0, 0.171, true),
        (-0.058, 0.224, false),
        (-0.058, 0.329, false),
        (0.0, 0.276, true),
    ]
    .into_iter()
    .enumerate()
    {
        if strokes[id] & (1 << index) == 0 {
            continue;
        }
        let (width, height) = if horizontal {
            (0.072, 0.02)
        } else {
            (0.02, 0.059)
        };
        let corner = |right: f32, up: f32| {
            let center = if id == 0 { 0.0 } else { across };
            [-center - right - up * 0.14, high + up, -0.181]
        };
        mesh.flat(
            corner(-width, -height),
            corner(width, -height),
            corner(width, height),
            corner(-width, height),
            if id == 3 { kit.shorts } else { WHITE },
        );
    }
    if id == 0 {
        mesh.flat(
            [-0.035, 0.352, -0.182],
            [0.042, 0.397, -0.182],
            [0.042, 0.351, -0.182],
            [-0.035, 0.309, -0.182],
            WHITE,
        );
        mesh.block([0.0, 0.173, -0.178], [0.124, 0.035, 0.012], WHITE);
    }
    mesh.finish()
}

struct Leg {
    model: Model,
    socket: V,
}

fn leg(kit: &Kit, split: f32) -> Leg {
    let mut mesh = Builder::new();
    let (hem, thigh) = if kit.skirt.is_some() {
        (0.676, 0.121)
    } else {
        (0.612, 0.143)
    };
    let lower = if split >= 0.0 {
        10.0 * split
    } else {
        -36.0 * split
    };
    let upper = if split >= 0.0 {
        -61.0 * split
    } else {
        -13.0 * split
    };
    let ankle = [0.0, 0.151, 0.0];
    let knee = [0.0, 0.464, 0.078];
    let bend = |point: V| {
        let pivot = ease(0.37, 0.55, point[1]);
        let shin = rotate(sub(point, ankle), [lower, 0.0, 0.0]);
        let joint = rotate(sub(knee, ankle), [lower, 0.0, 0.0]);
        let thigh = rotate(sub(point, knee), [upper, 0.0, 0.0]);
        add(ankle, blend(shin, add(joint, thigh), pivot))
    };
    let rings = [
        (0.143, 0.077, 0.08, 0.0, WHITE),
        (0.225, 0.077, 0.079, 0.003, WHITE),
        (0.273, 0.087, 0.085, 0.013, kit.jersey),
        (0.302, 0.093, 0.09, 0.018, WHITE),
        (0.322, 0.096, 0.091, 0.024, kit.skin),
        (0.361, 0.091, 0.093, 0.033, kit.skin),
        (0.415, 0.083, 0.088, 0.061, kit.skin),
        (0.464, 0.089, 0.094, 0.078, kit.skin),
        (0.502, 0.091, 0.097, 0.075, kit.skin),
        (0.565, 0.098, 0.102, 0.056, kit.skin),
        (hem, 0.113, 0.113, 0.036, kit.shorts),
        (hem, thigh, thigh, 0.036, kit.accent),
        (hem + 0.024, thigh, thigh, 0.029, kit.shorts),
        (0.849, 0.13, 0.135, 0.0, kit.shorts),
        (0.905, 0.0, 0.0, 0.0, kit.shorts),
    ];
    shape(&mut mesh, 8, false, &rings, Some(kit.skin), bend);
    if kit.skirt.is_none() {
        for side in SIDES {
            mesh.quad(
                bend([side * 0.141, hem + 0.02, 0.087]),
                bend([side * 0.141, hem + 0.02, 0.024]),
                bend([side * 0.13, 0.84, -0.051]),
                bend([side * 0.13, 0.84, 0.017]),
                kit.jersey,
            );
            mesh.tri(
                bend([side * 0.142, hem + 0.026, 0.026]),
                bend([side * 0.139, hem + 0.026, -0.005]),
                bend([side * 0.134, 0.79, -0.028]),
                WHITE,
            );
        }
    }
    loft(
        &mut mesh,
        12,
        false,
        &[
            (0.0, 0.0, 0.0, 0.064, kit.shorts),
            (0.0, 0.119, 0.194, 0.064, kit.shorts),
            (0.023, 0.134, 0.208, 0.065, WHITE),
            (0.065, 0.137, 0.21, 0.066, kit.jersey),
            (0.103, 0.135, 0.208, 0.066, kit.jersey),
            (0.139, 0.13, 0.19, 0.058, kit.jersey),
            (0.183, 0.112, 0.128, 0.011, kit.shorts),
            (0.194, 0.096, 0.101, -0.003, kit.shorts),
            (0.18, 0.073, 0.074, 0.0, kit.shorts),
        ],
    );
    for side in SIDES {
        mesh.flat(
            [side * 0.132, 0.077, 0.136],
            [side * 0.139, 0.077, 0.058],
            [side * 0.115, 0.163, -0.041],
            [side * 0.128, 0.145, 0.023],
            WHITE,
        );
        mesh.tri(
            [side * 0.139, 0.078, 0.036],
            [side * 0.128, 0.076, -0.017],
            [side * 0.111, 0.151, -0.061],
            kit.accent,
        );
    }
    mesh.block([0.0, 0.126, -0.129], [0.06, 0.111, 0.031], kit.accent);
    for (height, depth) in [(0.144, 0.237), (0.163, 0.195), (0.181, 0.153)] {
        strip(&mut mesh, 4, WHITE, |index| {
            let across = (index as f32 - 2.0) * 0.034;
            let high = height + 0.009 - 1.6 * across * across;
            ([across, high, depth], [across, high + 0.01, depth - 0.022])
        });
    }
    Leg {
        model: mesh.finish(),
        socket: bend([0.0, HIP, 0.0]),
    }
}

fn upper_arm(kit: &Kit) -> Model {
    let mut mesh = Builder::new();
    let (size, sleeve, cuff) = if kit.skirt.is_some() {
        (0.083, kit.skin, kit.skin)
    } else {
        (0.107, kit.jersey, kit.accent)
    };
    shape(
        &mut mesh,
        10,
        true,
        &[
            (-0.079, 0.0, 0.0, 0.0, sleeve),
            (-0.049, size * 0.801, size * 0.801, 0.0, sleeve),
            (0.002, size * 1.05, size * 1.05, 0.0, sleeve),
            (0.061, size * 1.04, size, 0.0, sleeve),
            (0.111, size, size * 0.96, 0.0, cuff),
            (0.158, size * 0.94, size * 0.94, 0.0, cuff),
            (0.16, 0.074, 0.074, 0.0, kit.skin),
            (0.222, 0.068, 0.067, 0.0, kit.skin),
            (UPPER, 0.065, 0.065, 0.0, kit.skin),
            (UPPER + 0.039, 0.051, 0.051, 0.0, kit.skin),
            (UPPER + 0.064, 0.0, 0.0, 0.0, kit.skin),
        ],
        Some(kit.skin),
        |point| point,
    );
    mesh.finish()
}

fn forearm(kit: &Kit) -> Model {
    let mut mesh = Builder::new();
    shape(
        &mut mesh,
        8,
        true,
        &[
            (-0.06, 0.0, 0.0, 0.0, kit.skin),
            (-0.035, 0.053, 0.053, 0.0, kit.skin),
            (0.01, 0.071, 0.071, 0.0, kit.skin),
            (0.061, 0.075, 0.073, 0.0, kit.skin),
            (0.15, 0.058, 0.058, 0.0, WHITE),
            (0.154, 0.073, 0.073, 0.0, WHITE),
            (0.178, 0.074, 0.074, 0.0, kit.jersey),
            (0.214, 0.071, 0.071, 0.0, kit.shorts),
            (0.222, 0.06, 0.06, 0.0, kit.skin),
            (GRIP, 0.052, 0.052, 0.0, kit.skin),
        ],
        Some(kit.skin),
        |point| point,
    );
    let palm = if kit.skin == KITS[2].skin {
        0xffb481
    } else {
        0xffe4cf
    };
    mesh.ball(
        [GRIP - 0.007, 0.0, -0.006],
        [0.091, 0.084, 0.074],
        palm,
        8,
        4,
    );
    for (offset, size) in [(-0.038, 0.027), (0.0, 0.029), (0.038, 0.026)] {
        mesh.ball(
            [GRIP + 0.034, offset, 0.027],
            [0.054, size, 0.045],
            palm,
            6,
            3,
        );
    }
    mesh.ball(
        [GRIP - 0.016, 0.035, 0.049],
        [0.062, 0.042, 0.045],
        palm,
        6,
        3,
    );
    mesh.finish()
}

fn racquet(kit: &Kit) -> Model {
    let mut mesh = Builder::new();
    loft(
        &mut mesh,
        8,
        true,
        &[
            (-0.162, 0.0, 0.0, 0.0, kit.shorts),
            (-0.161, 0.049, 0.049, 0.0, kit.accent),
            (-0.126, 0.045, 0.045, 0.0, kit.shorts),
            (0.129, 0.039, 0.039, 0.0, WHITE),
            (0.158, 0.041, 0.041, 0.0, kit.jersey),
            (0.221, 0.036, 0.036, 0.0, kit.shorts),
            (0.23, 0.0, 0.0, 0.0, kit.shorts),
        ],
    );
    for start in [-0.112, 0.081] {
        strip(&mut mesh, 8, 0x7586b8, |index| {
            let fraction = index as f32 / 8.0;
            let (sine, cosine) = (fraction * TAU).sin_cos();
            let position = start + 0.037 * fraction;
            let radius = 0.044 - position * 0.024;
            (
                [position, -radius * sine, radius * cosine],
                [position + 0.01, -radius * sine, radius * cosine],
            )
        });
    }
    for side in SIDES {
        let throat = |amount: f32| [0.19 + amount * 0.32, side * (0.008 + 0.188 * amount), 0.0];
        mesh.tube(throat(0.0), throat(0.45), 0.026, 0.022, kit.shorts, 6);
        mesh.tube(throat(0.44), throat(0.71), 0.024, 0.024, WHITE, 6);
        mesh.tube(throat(0.7), throat(1.0), 0.026, 0.033, kit.jersey, 6);
    }
    let rim = |step: usize, section: usize| {
        let (sine, cosine) = (TAU * step as f32 / 28.0).sin_cos();
        let (depth, offset) = (TAU * section as f32 / 6.0).sin_cos();
        [
            HOOP + (0.32 + 0.031 * offset) * cosine,
            (0.259 + 0.031 * offset) * sine,
            0.034 * depth,
        ]
    };
    for step in 0..28 {
        let color = match step.min(27 - step) {
            0..=1 => kit.shorts,
            2 | 8 => kit.accent,
            3 | 9 => WHITE,
            _ => kit.jersey,
        };
        strip(&mut mesh, 6, color, |section| {
            (rim(step + 1, section), rim(step, section))
        });
    }
    for across in [false, true] {
        let (count, along, span) = if across {
            (4, 0.303, 0.232)
        } else {
            (5, 0.242, 0.298)
        };
        for index in -count..=count {
            let unit = index as f32 / (count as f32 + 0.56);
            let length = along * (1.0 - unit * unit).sqrt();
            let corner = |high, shift| {
                let offset = unit * span + shift;
                if across {
                    [HOOP + high, offset, 0.001]
                } else {
                    [HOOP + offset, high, 0.0]
                }
            };
            let color = if across { 0xfffbed } else { 0xc7eafa };
            mesh.flat(
                corner(-length, -0.0045),
                corner(length, -0.0045),
                corner(length, 0.0045),
                corner(-length, 0.0045),
                color,
            );
        }
    }
    mesh.finish()
}

fn ease(start: f32, end: f32, progress: f32) -> f32 {
    let amount = ((progress - start) / (end - start)).clamp(0.0, 1.0);
    amount * amount * (3.0 - 2.0 * amount)
}

fn blend<const SIZE: usize>(from: [f32; SIZE], to: [f32; SIZE], weight: f32) -> [f32; SIZE] {
    std::array::from_fn(|index| from[index] + (to[index] - from[index]) * weight)
}

fn rotate([across, height, depth]: V, rotation: V) -> V {
    let [pitch, yaw, roll] = rotation.map(f32::to_radians);
    let (pitch_sin, pitch_cos) = pitch.sin_cos();
    let (roll_sin, roll_cos) = roll.sin_cos();
    let (yaw_sin, yaw_cos) = yaw.sin_cos();
    let vertical = height * pitch_cos - depth * pitch_sin;
    let forward = height * pitch_sin + depth * pitch_cos;
    let right = across * roll_cos - vertical * roll_sin;
    [
        right * yaw_cos + forward * yaw_sin,
        across * roll_sin + vertical * roll_cos,
        forward * yaw_cos - right * yaw_sin,
    ]
}

fn dot(left: V, right: V) -> f32 {
    left[0] * right[0] + left[1] * right[1] + left[2] * right[2]
}

fn length(vector: V) -> f32 {
    dot(vector, vector).sqrt()
}

fn hinge(target: V, first: f32, second: f32, pole: V) -> V {
    let distance = length(target).max(0.0001);
    let axis = scale(target, distance.recip());
    let along = (first * first - second * second + distance * distance) / (2.0 * distance);
    let height = (first * first - along * along).max(0.0).sqrt();
    let mut normal = sub(pole, scale(axis, dot(pole, axis)));
    if length(normal) < 0.001 {
        normal = [axis[2], 0.0, -axis[0]];
    }
    add(
        scale(axis, along),
        scale(normal, height / length(normal).max(0.0001)),
    )
}

fn bearing([right, up, forward]: V) -> [f32; 2] {
    [
        (-forward).atan2(right).to_degrees(),
        up.atan2(right.hypot(forward)).to_degrees(),
    ]
}

fn contact_angles(target: V) -> ([f32; 4], V, f32) {
    let distance = length(target);
    let ball = if distance < 0.001 {
        [0.001, 0.0, 0.0]
    } else {
        target
    };
    let impact = (HOOP.min(distance + 0.119))
        .clamp(0.536, 0.94)
        .max(distance - 0.543);
    let reach = (distance - impact + 0.043)
        .clamp(0.526, 0.55)
        .max(impact - distance + 0.0001);
    let stretch = (reach / (UPPER + GRIP - 0.008)).max(1.0);
    let pole = blend(
        [0.22, -0.45, 1.0],
        [0.81, 0.09, 0.82],
        ease(0.09, 0.44, target[1]),
    );
    let grip = hinge(ball, reach, impact, pole);
    let elbow = hinge(grip, UPPER * stretch, GRIP * stretch, [1.0, -0.68, -0.41]);
    let [upper, lift] = bearing(elbow);
    let [lower, curl] = bearing(sub(grip, elbow));
    let [sweep, tilt] = bearing(sub(ball, grip));
    let (sine, cosine) = sweep.to_radians().sin_cos();
    let twist = (-sine * tilt.to_radians().sin()).atan2(cosine).to_degrees();
    let pitch = (twist + 90.0).rem_euclid(180.0) - 90.0;
    ([upper, lift, lower, curl], [pitch, sweep, tilt], stretch)
}

fn angle_blend<const SIZE: usize>(from: [f32; SIZE], to: [f32; SIZE], weight: f32) -> [f32; SIZE] {
    std::array::from_fn(|index| {
        let delta = (to[index] - from[index] + 180.0).rem_euclid(360.0) - 180.0;
        from[index] + delta * weight
    })
}

pub struct Actor {
    id: usize,
    head: Head,
    uniform: Model,
    legs: [Leg; 7],
    upper: Model,
    forearm: Model,
    racquet: Model,
}

struct Motion {
    hand: f32,
    breath: f32,
    sway: f32,
    run: f32,
    stride: f32,
    step: f32,
    load: f32,
    toss: f32,
    drive: f32,
    follow: f32,
    cheer: f32,
    jump: f32,
    crouch: f32,
    droop: f32,
    wave: f32,
}

impl Motion {
    fn sample(pose: Pose, id: usize) -> Self {
        let Pose {
            time,
            charge,
            swing,
            celebrate,
            sad,
            serve,
            ..
        } = pose;
        let phase = id as f32 * 1.51;
        let breath = (time * [3.67, 4.23, 3.05, 4.31][id] + phase).sin();
        let sway = (time * 1.96 + phase).sin();
        let cheer = ease(0.045, 0.218, celebrate) * (1.0 - ease(0.811, 1.0, celebrate));
        let droop = ease(0.03, 0.48, sad);
        let play = (1.0 - cheer) * (1.0 - droop);
        let run = pose.run * play;
        let (stride, step) = (time * 13.3 + phase).sin_cos();
        let toss = serve * (1.0 - ease(0.08, 0.25, swing)) * play;
        let windup = charge.max(ease(0.0, 0.105, swing));
        let load = windup * (1.0 - ease(0.105, 0.25, swing)) * (1.0 - toss) * play;
        let drive = ease(0.105, 0.25, swing) * (1.0 - ease(0.55, 1.0, swing)) * play;
        let follow = ease(0.25, 0.56, swing);
        let hop = |start: f32, end: f32| {
            let progress = ((celebrate - start) / (end - start)).clamp(0.0, 1.0);
            4.0 * progress * (1.0 - progress)
        };
        let jump = [0.34, 0.41, 0.27, 0.31][id] * (hop(0.137, 0.492) + hop(0.567, 0.87) * 0.72);
        let crouch = hop(0.0, 0.158) + hop(0.46, 0.584) + hop(0.841, 0.969) * 0.61;
        let wave = (celebrate * TAU * 2.45).sin() * cheer;
        Self {
            hand: if pose.hand < 0.0 { -1.0 } else { 1.0 },
            breath,
            sway,
            run,
            stride,
            step,
            load,
            toss,
            drive,
            follow,
            cheer,
            jump,
            crouch,
            droop,
            wave,
        }
    }

    fn stroke(&self) -> ([f32; 4], V, [f32; 4]) {
        let pump = self.stride * self.hand * self.run;
        let bob = self.breath + self.sway * 0.5;
        let ready = blend(
            [
                16.,
                -62.,
                -65.,
                -12. + 5. * bob,
                -8.,
                13.,
                54. + 4. * bob,
                6.,
                -37.,
                -138.,
                -18. - 3. * bob,
            ],
            [
                12. + 46. * pump,
                -46.,
                -45. + 57. * pump,
                -19.,
                -14.,
                -9. + 28. * pump,
                22. + 5. * bob,
                12. - 59. * pump,
                -43.,
                -101. - 60. * pump,
                -8. - 5. * bob,
            ],
            self.run,
        );
        let set = blend(
            ready,
            [54., -23., 15., -10., -32., 67., 27., -54., -24., -98., 6.],
            self.load,
        );
        let serve = blend(
            set,
            [
                48.,
                -2.,
                38.,
                51.,
                8.,
                25.,
                74. + bob * 4.,
                -24.,
                -31.,
                -48.,
                6.,
            ],
            self.toss,
        );
        let strike = blend(
            [-16., -21., -43., -6., -4., -9., 3., 4., 1., -14., 11.],
            [-94., 4., -122., 34., 24., -149., 36., 56., -16., 15., -9.],
            self.follow,
        );
        let rally = blend(serve, strike, self.drive);
        let wave = self.wave * 14.0;
        let win = blend(
            rally,
            [
                -9.,
                17. + wave,
                -19.,
                52.,
                -6.,
                7.,
                62. - wave,
                -3.,
                16.,
                -17.,
                68. - wave,
            ],
            self.cheer,
        );
        let [upper, lift, lower, bend, pitch, sweep, tilt, free, reach, fist, curl] = blend(
            win,
            [
                17., -71., -57., -73., 19., -52., -24., -35., -75., -105., -68.,
            ],
            self.droop,
        );
        (
            [upper, lift, lower, bend],
            [pitch, sweep, tilt],
            [free, reach, fist, curl],
        )
    }
}

impl Actor {
    pub fn new(id: usize) -> Self {
        let kit = &KITS[id];
        Self {
            id,
            head: Head::new(id),
            uniform: uniform(id, kit),
            legs: std::array::from_fn(|index| leg(kit, (index as f32 - 3.0) / 3.0)),
            upper: upper_arm(kit),
            forearm: forearm(kit),
            racquet: racquet(kit),
        }
    }

    pub fn draw(&self, at: V, yaw: f32, pose: Pose, shader: &crate::mesh::MeshShader) {
        self.draw_with_contact(at, yaw, pose, None, shader);
    }

    pub fn draw_with_contact(
        &self,
        at: V,
        yaw: f32,
        pose: Pose,
        contact: Option<V>,
        shader: &crate::mesh::MeshShader,
    ) {
        let motion = Motion::sample(pose, self.id);
        let Motion {
            hand,
            breath,
            sway,
            run,
            stride,
            step,
            load,
            toss,
            drive,
            follow,
            cheer,
            mut jump,
            crouch,
            droop,
            wave,
        } = motion;
        let lock = drive * (1.0 - ease(0.25, 0.57, pose.swing));
        let height = contact.map_or(1.16, |ball| ball[1] - at[1]);
        jump += (height - 1.85).clamp(0.0, 0.32) * lock;
        let low = (1.0 - ease(0.53, 1.17, height)) * lock;
        let split = 0.49 * drive + 0.51 * low;
        let sprint = run * stride * (1.0 - drive);
        let relaxed = (1.0 - run - load - toss - drive - cheer - droop).max(0.0);
        let turn =
            hand * (31.0 * load + 21.0 * toss - drive * (17.0 + 37.0 * follow) - 23.0 * relaxed);
        let dip = 0.112 * load + 0.107 * crouch + 0.064 * droop + 0.235 * split;
        let weight = hand * (0.055 * load + (0.046 - 0.124 * follow) * drive - 0.062 * relaxed);
        let bob =
            (run * (0.087 * step.abs() - 0.063) + 0.017 * breath * (1.0 - run)) * (1.0 - drive);
        let mut shift = [
            0.019 * sway + weight - 0.036 * sprint,
            HIP + jump + bob - dip,
            0.048 * run + 0.053 * drive - 0.027 * load,
        ];
        if let Some(ball) = contact.filter(|_| lock > 0.0) {
            let [right, _, forward] = rotate(sub(ball, at), [0.0, -yaw, 0.0]);
            let space = 1.12 + 0.17 * low - 0.42 * ease(1.25, 2.13, height);
            let side_step = (right * hand - space).clamp(-0.74, 0.36);
            let retreat = (forward - 0.63).clamp(-0.69, 0.16);
            shift = blend(shift, [hand * side_step, shift[1], retreat], lock);
        }
        let mut hip = add(at, rotate(shift, [0.0, yaw, 0.0]));
        let spine = [
            12.0 * run * (1.0 - drive) + 10.0 * droop - 5.0 * toss
                + 12.0 * load
                + 14.0 * drive
                + 6.0 * low,
            yaw + turn - 10.0 * sprint + 3.5 * sway + 9.0 * wave + hand * 31.0 * low,
            3.5 * sprint + 5.0 * wave
                - hand * (8.0 * load + (15.0 - 26.0 * follow) * drive + 12.0 * low - 5.0 * relaxed),
        ];
        let width = if self.id < 2 { 0.225 } else { 0.262 };
        if let Some(ball) = contact.filter(|_| lock > 0.0) {
            let shoulder = add(hip, rotate([hand * width, 0.414, 0.0], spine));
            let [right, up, forward] = sub(ball, shoulder);
            let reach = (1.463_f32.powi(2) - up * up).max(0.0).sqrt();
            let distance = right.hypot(forward);
            if distance > reach {
                let shift = lock * (distance - reach) / distance;
                hip = add(hip, [right * shift, 0.0, forward * shift]);
            }
        }
        let joint = |offset| add(hip, rotate(offset, spine));
        self.uniform.draw(hip, spine, UNIT);
        for side in SIDES {
            let leg = &self.legs[(3.0 + (side * hand * split * 3.0).round()) as usize];
            let kick = jump * (1.0 - side * 0.55);
            let heel = if side == hand { 0.0 } else { 26.0 * split };
            let pitch = heel - 24.0 * sprint * side
                + 57.0 * kick
                + side * hand * (7.0 * load - 3.0 * relaxed);
            let roll = side * (7.0 + 8.0 * load + 4.0 * run + 21.0 * kick + 3.0 * relaxed)
                - 1.8 * sway
                - weight * 51.0;
            let foot_yaw = side * (13.0 + 8.0 * load) - 12.0 * hand * relaxed;
            let stride_yaw = hand * if side == hand { 36.0 } else { 78.0 };
            let foot_turn = [
                pitch,
                yaw + foot_yaw * (1.0 - split) + stride_yaw * split,
                roll,
            ];
            let rise = 0.132 * roll.to_radians().sin().abs()
                + pitch.to_radians().sin().abs() * if pitch > 0.0 { 0.24 } else { 0.119 };
            let lift = 0.152 * run * (step * side).max(0.0) * (1.0 - drive) + 0.24 * kick;
            let height = ((HIP + bob - dip - lift - rise) / roll.to_radians().cos()
                + leg.socket[2] * pitch.to_radians().sin())
                / pitch.to_radians().cos();
            let socket = add(
                hip,
                rotate([side * 0.114, 0.0, 0.0], [0.0, yaw + turn * 0.25, 0.0]),
            );
            let foot = add(socket, rotate([0.0, -height, -leg.socket[2]], foot_turn));
            leg.model
                .draw(foot, foot_turn, [1.0, height / leg.socket[1], 1.0]);
        }
        let nod = [
            -3.0 + 2.0 * breath + 3.0 * run - 15.0 * toss + 23.0 * droop - 7.0 * cheer
                + 5.0 * crouch
                + 8.0 * drive
                + 2.0 * low,
            yaw + 5.0 * sway - 4.0 * sprint
                + hand
                    * (12.0 * load - 8.0 * toss + (11.0 - 25.0 * follow) * drive + 6.0 * relaxed)
                + 12.0 * wave
                + 10.0 * droop * (pose.sad * TAU * 2.0).sin(),
            -3.0 * sway + 3.0 * sprint + 6.0 * wave
                - 9.0 * droop
                - hand * (6.0 * load + 8.0 * drive + 2.0 * low),
        ];
        let mood = if drive > 0.36 { 2.0 } else { cheer - droop };
        let neck = joint([0.0, 0.559 - 0.046 * droop - 0.042 * drive, 0.01]);
        let center = add(neck, rotate([0.0, 0.391, 0.016], blend(spine, nod, 0.56)));
        self.head.draw(center, nod, mood, pose.time, shader);
        let (mut swing_arm, mut wrist, free_arm) = motion.stroke();
        let mut stretch = 1.0;
        if let Some(ball) = contact.filter(|_| lock > 0.0) {
            let [right, up, forward] = rotate(
                sub(ball, joint([hand * width, 0.414, 0.0])),
                [0.0, -yaw, 0.0],
            );
            let (arm, racquet, extension) = contact_angles([hand * right, up, forward]);
            swing_arm = angle_blend(swing_arm, arm, lock);
            wrist = angle_blend(wrist, racquet, lock);
            stretch += lock * (extension - 1.0);
        }
        for (side, [reach, lift, bend, curl]) in [(hand, swing_arm), (-hand, free_arm)] {
            let shoulder = joint([side * width, 0.414, 0.0]);
            let mirror = |direction: f32| {
                yaw + if side > 0.0 {
                    direction
                } else {
                    180.0 - direction
                }
            };
            let upper = [0.0, mirror(reach), lift];
            let lower = [0.0, mirror(bend), curl];
            let reach = if side == hand { stretch } else { 1.0 };
            let elbow = add(shoulder, rotate([UPPER * reach, 0.0, 0.0], upper));
            self.upper.draw(shoulder, upper, [reach, 1.0, 1.0]);
            self.forearm.draw(elbow, lower, [reach, 1.0, 1.0]);
            if side == hand {
                let grip = add(elbow, rotate([GRIP * reach, 0.0, 0.0], lower));
                self.racquet
                    .draw(grip, [wrist[0], mirror(wrist[1]), wrist[2]], UNIT);
            }
        }
    }
}
