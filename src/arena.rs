use crate::mesh::{Builder, Model, V};
use std::f32::consts::{PI, TAU};

const NAVY: u32 = 0x123663;
const WHITE: u32 = 0xfffff6;
const GOLD: u32 = 0xffc630;
const CORAL: u32 = 0xff5051;
const MINT: u32 = 0x69f6da;
const SIDES: [f32; 2] = [-1.0, 1.0];

pub struct Arena {
    venue: Model,
    fans: Model,
    boat: Model,
}

impl Arena {
    pub fn new() -> Self {
        let mut venue = Builder::new();
        let mut fans = Builder::new();
        let mut boat = Builder::new();
        court(&mut venue);
        net(&mut venue);
        stadium(&mut venue, &mut fans);
        coast(&mut venue);
        sailboat(&mut boat);
        Self {
            venue: venue.finish(),
            fans: fans.finish(),
            boat: boat.finish(),
        }
    }

    pub fn draw(&self, time: f32, cut_origin: Option<V>) {
        let rotation = [0., if cut_origin.is_some() { 180. } else { 0. }, 0.];
        let origin = cut_origin.unwrap_or([0.; 3]);
        self.venue.draw(origin, rotation, [1.0; 3]);
        let bounce = (time * 5.2).sin() * 0.045;
        self.fans
            .draw([origin[0], bounce, origin[2]], rotation, [1.0; 3]);
        if cut_origin.is_some() {
            return;
        }
        let swell = (time * 1.7).sin();
        let drift = (time * 0.16).sin() * 1.2;
        self.boat.draw(
            [2.36 + drift, -0.77 + swell * 0.065, -76.5],
            [0.0, -14.0, swell * 2.0],
            [1.0; 3],
        );
    }
}

fn mat(mesh: &mut Builder, level: f32, [left, right]: [f32; 2], [far, near]: [f32; 2], color: u32) {
    mesh.flat(
        [left, level, near],
        [right, level, near],
        [right, level, far],
        [left, level, far],
        color,
    );
}

fn oval(mesh: &mut Builder, [cx, cy, cz]: V, width: f32, depth: f32, color: u32) {
    let edge = |step: f32, side: f32| {
        let (sine, cosine) = (step * PI / 8.0).sin_cos();
        [cx + width * cosine, cy, cz + side * depth * sine]
    };
    for step in 0..8 {
        let from = step as f32;
        let to = from + 1.0;
        mesh.flat(
            edge(from, -1.0),
            edge(to, -1.0),
            edge(to, 1.0),
            edge(from, 1.0),
            color,
        );
    }
}

fn wordmark(mesh: &mut Builder, project: impl Fn(f32, f32) -> V, color: u32) {
    let point = |across: f32, up: f32| project((across + 0.9 * up - 15.95) * 0.2, up * 0.2);
    let mut stroke = |left: f32, low: f32, right: f32, high: f32, slant: f32| {
        mesh.flat(
            point(left, low),
            point(right, low),
            point(right + slant, high),
            point(left + slant, high),
            color,
        );
    };
    for start in [0.0, 14.7] {
        stroke(start, 0.0, start + 4.0, 1.1, 0.0);
        stroke(start + 2.7, 1.1, start + 4.0, 1.95, 0.0);
        stroke(start, 1.95, start + 4.0, 3.05, 0.0);
        stroke(start, 3.05, start + 1.3, 3.9, 0.0);
        stroke(start, 3.9, start + 4.0, 5.0, 0.0);
    }
    stroke(4.9, 0.0, 8.9, 1.1, 0.0);
    stroke(4.9, 1.1, 6.2, 5.0, 0.0);
    stroke(7.6, 1.1, 8.9, 5.0, 0.0);
    stroke(9.8, 0.0, 11.0, 5.0, 0.0);
    stroke(12.6, 0.0, 13.8, 5.0, 0.0);
    stroke(12.45, 0.0, 13.7, 5.0, -2.5);
    stroke(19.6, 0.0, 20.9, 5.0, 0.0);
    stroke(20.6, 2.3, 22.1, 5.0, 1.6);
    stroke(22.2, 0.0, 23.8, 2.7, -1.6);
    stroke(24.5, 0.0, 25.9, 5.0, 0.0);
    stroke(26.8, 0.0, 28.1, 5.0, 0.0);
    stroke(28.1, 3.9, 30.9, 5.0, 0.0);
    stroke(28.1, 1.65, 30.9, 2.75, 0.0);
    stroke(29.6, 2.75, 30.9, 3.9, 0.0);
}

fn crest(mesh: &mut Builder) {
    let center = 1.49;
    let point = |angle: f32, radius: f32| {
        let (sine, cosine) = angle.sin_cos();
        [cosine * radius, 0.004, center - sine * radius * 0.85]
    };
    for index in 0..12 {
        let from = index as f32 * PI / 12.0;
        let to = from + PI / 12.0;
        mesh.flat(
            point(from, 0.0),
            point(from, 1.07),
            point(to, 1.07),
            point(to, 0.0),
            0x32b6eb,
        );
        mesh.flat(
            point(from + 0.033, 1.25),
            point(from + 0.067, 1.61),
            point(to - 0.067, 1.61),
            point(to - 0.033, 1.25),
            0x21b4ea,
        );
    }
    for row in 0..3 {
        let span = [2.05, 1.57, 1.03][row];
        let wave = |across: f32, rim: f32| {
            let depth = center + 0.41 + 0.46 * row as f32 - 0.16 * (across * 3.2).sin();
            [span * across, 0.004, depth + rim * (1.0 - across * across)]
        };
        for section in -6..6 {
            let start = section as f32 / 6.0;
            let end = start + 1.0 / 6.0;
            mesh.flat(
                wave(start, 0.19),
                wave(end, 0.19),
                wave(end, -0.19),
                wave(start, -0.19),
                0x29b4ec,
            );
        }
    }
}

fn court(mesh: &mut Builder) {
    let service = 4.85;
    mat(mesh, 0.0, [-5.0, 5.0], [-service, service], 0x0c9be2);
    crest(mesh);
    for side in SIDES {
        let span = |inner: f32, outer: f32| [side * inner, side * outer];
        mat(mesh, 0.0, [-5.0, 5.0], span(service, 9.0), 0x0b85d7);
        mat(mesh, 0.0, span(5.0, 5.28), [-9.28, 9.28], 0x0861b6);
        mat(mesh, 0.0, [-5.0, 5.0], span(9.0, 9.28), 0x0861b6);
        mat(mesh, 0.0, span(5.28, 8.5), [-13.2, 13.2], 0x0ac8be);
        mat(mesh, 0.0, [-5.28, 5.28], span(9.28, 13.2), 0x0ac8be);
        mat(mesh, 0.003, span(7.66, 8.45), [-13.1, 13.1], 0x08a9b3);
        mat(mesh, 0.005, span(7.92, 8.45), [-13.1, 13.1], 0x078fa6);
        mat(mesh, 0.007, span(8.14, 8.45), [-13.1, 13.1], 0x11669a);
        mat(mesh, 0.003, span(5.28, 5.37), [-9.36, 9.36], 0x60f4d4);
        mat(mesh, 0.003, [-5.28, 5.28], span(9.28, 9.36), 0x60f4d4);
        for end in SIDES {
            let stripe = |across: f32, along: f32| [side * across, 0.005, end * along];
            for (outer, length, color) in [(7.58, 9.1, 0x0ab7b6), (7.02, 7.0, 0x12dcbd)] {
                mesh.flat(
                    stripe(outer, length - 9.5),
                    stripe(outer, length),
                    stripe(outer - 0.52, length + 1.0),
                    stripe(outer - 0.52, length - 4.8),
                    color,
                );
            }
            for step in 0..3 {
                let along = 8.36 + step as f32 * 0.54;
                let accent = |across: f32, along: f32| [side * across, 0.008, end * along];
                mesh.flat(
                    accent(7.48, along),
                    accent(7.48, along + 0.32),
                    accent(6.1, along + 1.69),
                    accent(6.1, along + 1.37),
                    [MINT, GOLD, 0xff9443][step],
                );
            }
        }
        mat(mesh, 0.01, span(4.95, 5.05), [-9.06, 9.06], WHITE);
        mat(mesh, 0.01, [-5.0, 5.0], span(8.91, 9.09), WHITE);
        let service_line = span(service - 0.075, service + 0.075);
        mat(mesh, 0.01, [-5.0, 5.0], service_line, WHITE);
        mat(mesh, 0.01, [-0.05, 0.05], span(8.63, 8.97), WHITE);
    }
    mat(mesh, 0.01, [-0.047, 0.047], [-service, service], WHITE);
    mat(mesh, 0.004, [-8.4, 8.4], [-13.1, -12.39], 0x08abb0);
    mat(mesh, 0.008, [-8.4, 8.4], [-13.1, -12.69], 0x086190);
    wordmark(
        mesh,
        |across, up| [across * 0.67, 0.006, 10.49 - up * 0.83],
        0x70f3d8,
    );
}

fn net(mesh: &mut Builder) {
    let width = 5.84;
    let height = |across: f32| 1.0 + 0.14 * (across / width).powi(2);
    let cord = 0x146298;
    for section in -4..4 {
        let left = section as f32 * width * 0.25;
        let right = left + width * 0.25;
        let mut band = |fraction: f32, offset: f32, thick: f32, color| {
            let low = (height(left) - 0.15) * fraction + offset;
            let high = (height(right) - 0.15) * fraction + offset;
            mesh.flat(
                [left, low, 0.0],
                [right, high, 0.0],
                [right, high + thick, 0.0],
                [left, low + thick, 0.0],
                color,
            );
        };
        for row in 0..5 {
            band(row as f32 * 0.2, 0.045, 0.038, cord);
        }
        band(1.0, 0.0, 0.039, NAVY);
        band(1.0, 0.039, 0.111, WHITE);
    }
    for index in -29..=29 {
        let across = index as f32 * width / 29.0;
        let strap = matches!(index, -29 | 0 | 29);
        let radius = if strap { 0.046 } else { 0.02 };
        let level = height(across) - 0.104;
        let depth = if strap { 0.012 } else { 0.0 };
        mesh.flat(
            [across - radius, 0.045, depth],
            [across + radius, 0.045, depth],
            [across + radius, level, depth],
            [across - radius, level, depth],
            if strap { WHITE } else { cord },
        );
    }
    mat(mesh, 0.005, [-5.0, 5.0], [-0.68, 0.04], 0x0c90d4);
    mat(mesh, 0.007, [-5.0, 5.0], [-0.13, 0.04], 0x0b7fc6);
    mat(mesh, 0.007, [-5.0, 5.0], [-0.78, -0.63], 0x0979bb);
    for side in SIDES {
        let post = (width + 0.08) * side;
        mesh.flat(
            [post - 0.13, 0.012, 0.0],
            [post + 0.13, 0.012, 0.0],
            [post + 0.61, 0.012, -0.83],
            [post + 0.39, 0.012, -0.83],
            0x08899e,
        );
        oval(mesh, [post, 0.015, 0.0], 0.34, 0.29, 0x106e87);
        for (bottom, top, radius, color) in [
            (0.0, 0.12, 0.21, NAVY),
            (0.12, 0.92, 0.132, 0x143f74),
            (0.92, 1.08, 0.135, GOLD),
            (1.08, 1.21, 0.132, NAVY),
            (1.21, 1.27, 0.14, WHITE),
        ] {
            let foot = [post, bottom, 0.0];
            mesh.tube(foot, [post, top, 0.0], radius, radius, color, 6);
        }
    }
}

fn stadium(mesh: &mut Builder, fans: &mut Builder) {
    mesh.block([0.0, 0.49, -13.03], [16.9, 1.0, 0.4], NAVY);
    mesh.block([0.0, 1.01, -13.03], [16.9, 0.09, 0.49], WHITE);
    wordmark(
        mesh,
        |across, up| [across * 0.59, 0.19 + up * 0.59, -12.81],
        WHITE,
    );
    for side in SIDES {
        let board = side * 8.32;
        mesh.block([board, 0.48, -0.45], [0.22, 0.96, 25.0], NAVY);
        mesh.block([board, 1.0, -0.45], [0.29, 0.08, 25.0], WHITE);
        mesh.block([board, 0.12, -0.45], [0.26, 0.1, 25.0], 0x27bde5);
        let back = |across: f32, up: f32| [across * side, up, -12.805];
        for (start, end, tint) in [
            (2.08, 2.33, GOLD),
            (2.49, 2.74, CORAL),
            (3.04, 4.05, 0x0b7ec7),
            (4.05, 7.53, 0x0ba7c3),
            (7.53, 7.9, MINT),
        ] {
            mesh.flat(
                back(start, 0.04),
                back(end, 0.04),
                back(end + 0.47, 0.96),
                back(start + 0.47, 0.96),
                tint,
            );
        }
        let badge = 5.86 * side;
        for index in 0..3 {
            let offset = index as f32 * 0.18;
            let left = badge - 1.18 + offset;
            let right = badge + 1.18 - offset;
            let low = 0.28 + offset;
            let high = low + 0.09;
            mesh.flat(
                [left, low, -12.77],
                [right, low, -12.77],
                [right, high, -12.77],
                [left, high, -12.77],
                MINT,
            );
        }
        for (radius, depth, tint) in [(0.44, -12.73, NAVY), (0.34, -12.7, GOLD)] {
            let point = |step: f32| {
                let (sine, cosine) = (step * TAU / 12.0).sin_cos();
                [badge + radius * cosine, 0.5 + radius * sine, depth]
            };
            for step in 0..6 {
                let start = step as f32;
                mesh.flat(
                    point(start),
                    point(start + 1.0),
                    point(-start - 1.0),
                    point(-start),
                    tint,
                );
            }
        }
        for end in SIDES {
            let face = |along: f32, up: f32| [side * 8.18, up, end * along];
            for (start, finish, tint) in [
                (0.8, 2.05, 0x09639f),
                (2.05, 5.48, 0x067dc2),
                (5.48, 5.8, MINT),
                (6.12, 6.43, GOLD),
                (6.75, 7.06, CORAL),
                (10.0, 11.2, 0x0866ac),
            ] {
                mesh.flat(
                    face(start, 0.18),
                    face(finish, 0.18),
                    face(finish + 0.52, 0.96),
                    face(start + 0.52, 0.96),
                    tint,
                );
            }
            let arrow = |along: f32, up: f32| [side * 8.15, up, end * along];
            for offset in [0.0, 0.69, 1.38] {
                let along = 3.11 + offset;
                for half in SIDES {
                    let rim = 0.57 + half * 0.25;
                    let tip = along - 0.31;
                    mesh.flat(
                        arrow(tip, 0.57),
                        arrow(tip + 0.4, 0.57),
                        arrow(along + 0.4, rim),
                        arrow(along, rim),
                        WHITE,
                    );
                }
            }
        }
        grandstand(mesh, fans, side, -11.6, 9);
        grandstand(mesh, fans, side, 1.85, 6);
        planter(mesh, side * 8.92, 0.0);
        planter(mesh, side * 8.92, -13.15);
        pennants(
            mesh,
            [side * 11.7, 4.4, -11.65],
            [side * 11.7, 4.4, -1.6],
            11,
        );
    }
}

fn grandstand(mesh: &mut Builder, fans: &mut Builder, side: f32, start: f32, seats: usize) {
    let length = seats as f32 * 1.1;
    let middle = start + length * 0.5;
    for row in 0..3 {
        let across = side * (9.03 + row as f32 * 1.05);
        let level = 0.68 + row as f32 * 0.59;
        mesh.block(
            [across, level * 0.5, middle],
            [1.05, level, length],
            0xe4fbf6,
        );
        mesh.block(
            [across, level, middle],
            [1.09, 0.14, length + 0.06],
            0x268bc4,
        );
        mat(
            mesh,
            level + 0.085,
            [across - 0.42, across + 0.42],
            [start, start + length],
            0x185381,
        );
        for seat in 0..seats {
            let index = seat + row * 17 + usize::from(side > 0.0) * 61 + seats * 47;
            let seed = (index * 1237 + index * index * 13) % 9887;
            let along = start + (seat as f32 + 0.39 + (seed % 6) as f32 * 0.046) * 1.1;
            let spot = [across, level, along];
            if seed % 4 == 1 {
                spectator(fans, spot, side, seed);
            } else {
                spectator(mesh, spot, side, seed);
            }
        }
    }
    mesh.block([11.78 * side, 1.18, middle], [0.24, 2.36, length], 0x1376b0);
    mesh.block([11.78 * side, 2.36, middle], [0.27, 0.1, length], GOLD);
}

fn spectator(mesh: &mut Builder, [cx, cy, cz]: V, side: f32, seed: usize) {
    let top = [
        CORAL, 0x31dfc4, 0xffaf1c, WHITE, 0x5478ef, 0xff72ac, 0xffea60, 0x36c1fa,
    ];
    let skin = [0xffcd96, 0xbc754c, 0xffd8aa, 0xec9960, 0xffbb81][seed % 5];
    let hair = [0x512e39, GOLD, 0x3a293d, 0xad4f26, WHITE, NAVY, CORAL][seed % 7];
    let jersey = top[(seed / 11) % top.len()];
    let height = 0.94 + (seed % 6) as f32 * 0.035;
    let local = |across: f32, up: f32, front: f32| {
        [
            cx + 0.6 * across - side * 0.8 * front,
            cy + up * height,
            cz + side * 0.8 * across + 0.6 * front,
        ]
    };
    let corner = |across: f32, forward: f32, level: f32| {
        local((0.36 - level * 0.18) * across, level, 0.2 * forward)
    };
    mesh.quad(
        corner(-1.0, 1.0, 0.0),
        corner(1.0, 1.0, 0.0),
        corner(1.0, 1.0, 0.51),
        corner(-1.0, 1.0, 0.51),
        jersey,
    );
    for edge in SIDES {
        mesh.quad(
            corner(edge, edge, 0.0),
            corner(edge, -edge, 0.0),
            corner(edge, -edge, 0.51),
            corner(edge, edge, 0.51),
            jersey,
        );
    }
    mesh.quad(
        corner(-1.0, 1.0, 0.51),
        corner(1.0, 1.0, 0.51),
        corner(1.0, -1.0, 0.51),
        corner(-1.0, -1.0, 0.51),
        jersey,
    );
    let head = |index: f32, up: f32, radius: f32| {
        let (sine, cosine) = ((index - 0.5) * TAU / 5.0).sin_cos();
        local(sine * radius, up, cosine * radius)
    };
    for panel in 0..5 {
        let start = panel as f32;
        let end = start + 1.0;
        let left = head(start, 0.82, 0.282);
        let right = head(end, 0.82, 0.282);
        mesh.quad(
            head(start, 0.51, 0.19),
            head(end, 0.51, 0.19),
            right,
            left,
            if panel == 2 || panel == 3 { hair } else { skin },
        );
        mesh.tri(left, right, local(0.0, 0.99, -0.036), hair);
    }
    for eye in [-0.078, 0.078] {
        mesh.flat(
            local(eye - 0.03, 0.64, 0.202),
            local(eye + 0.03, 0.64, 0.202),
            local(eye + 0.03, 0.74, 0.219),
            local(eye - 0.03, 0.74, 0.219),
            NAVY,
        );
    }
    if matches!(seed % 7, 1 | 4 | 6) {
        mesh.quad(
            local(-0.17, 0.8, 0.38),
            local(0.17, 0.8, 0.38),
            local(0.25, 0.83, 0.09),
            local(-0.25, 0.83, 0.09),
            hair,
        );
    }
    if seed % 4 == 1 {
        let hand = local(0.46, 0.85, 0.2);
        mesh.tube(local(0.23, 0.36, 0.09), hand, 0.097, 0.074, skin, 4);
        mesh.flat(
            hand,
            local(0.49, 0.85, 0.2),
            local(0.72, 1.44, 0.2),
            local(0.68, 1.44, 0.2),
            WHITE,
        );
        mesh.tri(
            local(0.68, 1.44, 0.2),
            local(0.58, 1.15, 0.2),
            local(1.16, 1.21, 0.05),
            jersey,
        );
    }
}

fn planter(mesh: &mut Builder, cx: f32, cz: f32) {
    mesh.block([cx, 0.54, cz], [1.13, 1.08, 2.72], 0xf7f4df);
    mesh.block([cx, 1.08, cz], [1.28, 0.13, 2.87], WHITE);
    mat(
        mesh,
        1.16,
        [cx - 0.52, cx + 0.52],
        [cz - 1.3, cz + 1.3],
        0x076058,
    );
    for index in 0..17 {
        let angle = index as f32 * 2.4;
        let (sine, cosine) = angle.sin_cos();
        let depth = cz - 1.07 + (index % 4) as f32 * 0.68;
        let base = [cx, 1.11, depth];
        let reach = 0.51 + (index % 5) as f32 * 0.11;
        let tip = [
            cx + cosine * reach,
            1.49 + 0.28 * sine,
            depth + sine * reach,
        ];
        let center = [cx + cosine * 0.42, 1.57, depth + sine * 0.42];
        let edge = |side: f32| {
            [
                center[0] - sine * 0.21 * side,
                1.44,
                center[2] + cosine * 0.21 * side,
            ]
        };
        let color = [0x0a9662, 0x44bf46, 0x159e51, 0x93d62d, 0x16b775][index % 5];
        mesh.quad(base, edge(1.0), tip, center, color);
        mesh.quad(base, center, tip, edge(-1.0), color);
    }
    for index in 0..5 {
        let point = [
            cx + 0.2 * (index as f32 * 3.0).cos(),
            1.66,
            cz - 1.04 + index as f32 * 0.52,
        ];
        mesh.ball(point, [0.16, 0.17, 0.16], [CORAL, GOLD][index % 2], 4, 2);
    }
}

fn pennants(mesh: &mut Builder, start: V, end: V, count: usize) {
    for [cx, cy, cz] in [start, end] {
        mesh.tube([cx, 0.0, cz], [cx, cy + 0.19, cz], 0.062, 0.048, WHITE, 4);
        mesh.ball([cx, cy + 0.2, cz], [0.12; 3], GOLD, 4, 2);
    }
    let point = |step: f32, drop: f32| {
        let part = step / count as f32;
        [
            start[0] + part * (end[0] - start[0]),
            start[1] + part * (end[1] - start[1]) - 2.85 * part * (1.0 - part) - drop,
            start[2] + part * (end[2] - start[2]),
        ]
    };
    for index in 0..count {
        let from = index as f32;
        let to = from + 1.0;
        mesh.flat(
            point(from, 0.0),
            point(to, 0.0),
            point(to, 0.05),
            point(from, 0.05),
            WHITE,
        );
        let tint = [GOLD, CORAL, WHITE, 0x25e6ce, 0xff8839][index % 5];
        mesh.tri(
            point(from + 0.08, 0.02),
            point(from + 0.59, 0.68),
            point(to - 0.08, 0.02),
            tint,
        );
    }
}

fn coast(mesh: &mut Builder) {
    shoreline(mesh);
    skyline(mesh);
    for side in SIDES {
        let far = [side * 8.85, -0.32, -14.64];
        palm(mesh, far, 4.24 + side * 0.17, -side * 0.95);
        palm(mesh, [side * 15.4, -0.32, -4.6], 5.9, -side * 0.64);
        palm(mesh, [side * 11.49, -0.32, 9.11], 5.1, -side * 0.46);
        palm(mesh, [side * 9.88, -0.32, -0.1], 3.77, -side * 0.23);
        palm_shadow(mesh, [side * 8.02, 0.014, 5.27], 2.18);
        palm_shadow(mesh, [side * 15.4 + 2.15, -0.29, -7.76], 2.74);
        oval(mesh, [side * 15.4, -0.28, -4.6], 0.69, 0.6, 0xe5aa64);
        umbrella(mesh, [side * 16.21, -0.32, -16.37], CORAL);
        umbrella(mesh, [side * 19.52, -0.32, -18.07], GOLD);
        umbrella(mesh, [side * 14.1, -0.32, 0.54], 0x338bfa);
        let tint = if side > 0.0 { GOLD } else { CORAL };
        umbrella(mesh, [side * 3.25, -0.32, -17.27], tint);
    }
    island(mesh);
}

fn shoreline(mesh: &mut Builder) {
    let sea = -0.91;
    let bands = [
        (-40.0, sea, 0x0ebfe2),
        (-32.0, sea, 0x10cfdd),
        (-27.6, sea, 0x28ded6),
        (-24.8, sea, 0x5cead6),
        (-22.8, sea, 0x89f7dc),
        (-21.1, -0.8, 0xf1ffef),
        (-20.5, -0.67, 0xffce7d),
        (-19.4, -0.32, 0xffe39c),
        (45.0, -0.32, 0),
    ];
    let edge = |index: usize, step: i32| {
        let (depth, level, _) = bands[index];
        let phase = index as f32 * 16.7 + step as f32 * 53.5;
        let offset = step as f32;
        let across = offset * (3.4 + 0.03 * offset * offset) + (phase * 0.61).sin() * 0.88;
        let ripple = (across * 0.54).sin() * 0.59 + phase.cos() * (0.01 - depth * 0.007);
        [across, level, depth + ripple]
    };
    for (far, near, tint) in [
        (-145.0, -68.0, 0x208cd3),
        (-68.0, -51.0, 0x159edd),
        (-51.0, -39.0, 0x0cafe5),
    ] {
        mat(mesh, sea - 0.04, [-110.0, 110.0], [far, near], tint);
    }
    for (index, &(_, _, tint)) in bands.iter().take(bands.len() - 1).enumerate() {
        for step in -11..11 {
            mesh.flat(
                edge(index, step),
                edge(index, step + 1),
                edge(index + 1, step + 1),
                edge(index + 1, step),
                tint,
            );
        }
    }
    for index in 0..56 {
        let depth = -22.2 - ((index * 137) % 503) as f32 * 0.104;
        let cx = ((index * 19) % 107) as f32 * 0.59 - 31.0;
        let length = 0.48 + 0.31 * (index % 7) as f32;
        let tint = [0x87f9ee, 0xb4ffff, 0x55e6f4, 0xeefffc][index % 4];
        mesh.flat(
            [cx, -0.86, depth],
            [cx + length, -0.86, depth],
            [cx + length - 0.24, -0.86, depth - 0.31],
            [cx - 0.24, -0.86, depth - 0.31],
            tint,
        );
    }
}

fn silhouette(
    mesh: &mut Builder,
    [cx, cy, cz]: V,
    width: f32,
    height: f32,
    contour: &[[f32; 2]],
    tint: u32,
) {
    for segment in contour.windows(2) {
        let [left, start] = segment[0];
        let [right, end] = segment[1];
        let from = cx + left * width;
        let to = cx + right * width;
        mesh.flat(
            [from, cy, cz],
            [to, cy, cz],
            [to, cy + end * height, cz],
            [from, cy + start * height, cz],
            tint,
        );
    }
}

fn cloud(mesh: &mut Builder, [cx, cy, cz]: V, width: f32, height: f32) {
    let billows = [
        [-1.0, 0.0],
        [-0.84, 0.08],
        [-0.78, 0.25],
        [-0.7, 0.34],
        [-0.57, 0.32],
        [-0.5, 0.59],
        [-0.41, 0.68],
        [-0.31, 0.65],
        [-0.22, 0.9],
        [-0.12, 0.98],
        [-0.01, 1.0],
        [0.08, 0.94],
        [0.16, 0.78],
        [0.19, 0.56],
        [0.26, 0.61],
        [0.36, 0.55],
        [0.44, 0.34],
        [0.46, 0.22],
        [0.55, 0.29],
        [0.64, 0.25],
        [0.71, 0.1],
        [1.0, 0.0],
    ];
    let shade = [
        [-0.92, 0.0],
        [-0.64, 0.14],
        [-0.44, 0.1],
        [-0.32, 0.33],
        [-0.19, 0.42],
        [-0.09, 0.37],
        [0.02, 0.25],
        [0.18, 0.29],
        [0.27, 0.19],
        [0.37, 0.06],
        [0.59, 0.11],
        [0.94, 0.0],
    ];
    silhouette(mesh, [cx, cy, cz], width, height, &billows, 0xfffef3);
    silhouette(mesh, [cx, cy, cz + 0.6], width, height, &shade, 0xcfedff);
    for (offset, rise, span) in [
        (-0.21, -0.08, 0.54),
        (0.55, -0.14, 0.23),
        (0.91, 0.11, 0.15),
    ] {
        let left = cx + width * offset;
        let level = cy + height * rise;
        mesh.flat(
            [left - width * span, level, cz],
            [left, level - height * 0.025, cz],
            [left + width * span, level, cz],
            [left - width * span * 0.26, level + height * 0.04, cz],
            0xe7f8ff,
        );
    }
}

fn skyline(mesh: &mut Builder) {
    for (cx, cy, width, height) in [
        (-40.0, 12.1, 18.8, 9.2),
        (32.2, 12.5, -19.2, 7.65),
        (-5.9, 5.4, 14.2, 4.85),
        (16.0, 6.6, -12.2, 4.9),
    ] {
        cloud(mesh, [cx, cy, -89.0], width, height);
    }
    for (cx, cy, span, bank) in [
        (1.25, 8.03, 1.17, 0.15),
        (3.97, 10.4, 0.8, -0.13),
        (5.04, 8.98, 0.54, -0.25),
        (-20.2, 11.03, 0.98, -0.18),
        (-18.48, 12.62, 0.66, 0.14),
    ] {
        let wing =
            |along: f32, up: f32| [cx + span * along, cy + span * (up + bank * along), -52.0];
        for side in SIDES {
            mesh.flat(
                wing(0.0, 0.0),
                wing(0.44 * side, 0.27),
                wing(side, 0.31),
                wing(side * 0.42, 0.43),
                0xfffff2,
            );
            mesh.tri(
                wing(0.0, 0.0),
                wing(side * 0.42, 0.43),
                wing(0.0, 0.22),
                0xf4fdff,
            );
        }
    }
    let hills = [
        [-1.0, 0.0],
        [-0.89, 0.13],
        [-0.72, 0.45],
        [-0.64, 0.51],
        [-0.49, 0.46],
        [-0.25, 0.83],
        [-0.11, 0.96],
        [0.0, 1.0],
        [0.17, 0.89],
        [0.31, 0.6],
        [0.43, 0.55],
        [0.56, 0.62],
        [0.7, 0.5],
        [0.86, 0.16],
        [1.0, 0.0],
    ];
    for side in SIDES {
        for (offset, depth, span, rise, shade) in [
            (22.9, -73.0, 23.6, 4.65, 0x9cdeea),
            (24.0, -68.0, 19.5, 5.49, 0x80d7e6),
            (21.9, -56.0, 13.0, 4.11, 0x57c5d1),
        ] {
            let stagger = if side > 0.0 { 3.6 } else { 0.0 };
            let origin = [(offset + stagger) * side, -0.91, depth];
            silhouette(mesh, origin, side * span, rise, &hills, shade);
        }
    }
    let mut gradient = |top: f32, bottom: f32, start: u32, end: u32, steps: usize| {
        let level = |step: usize| top + (bottom - top) * step as f32 / steps as f32;
        for step in 0..steps {
            let part = step as f32 / (steps - 1) as f32;
            let mix = |shift: u32| {
                let from = ((start >> shift) & 255) as f32;
                let to = ((end >> shift) & 255) as f32;
                ((1.0 - part) * from + part * to) as u32
            };
            mesh.flat(
                [-110.0, level(step), -127.0],
                [110.0, level(step), -127.0],
                [110.0, level(step + 1), -127.0],
                [-110.0, level(step + 1), -127.0],
                mix(16) << 16 | mix(8) << 8 | mix(0),
            );
        }
    };
    gradient(8.36, 1.28, 0x68caf7, 0xc8f7ff, 40);
    gradient(1.28, -1.12, 0x43dfff, 0x1197e4, 16);
    for (cx, cy, span) in [(-0.86, 0.48, 0.63), (4.1, 0.26, 0.47), (6.61, 0.95, 0.31)] {
        let point = |dx: f32, dy: f32| [cx + dx * span, cy + dy * span, -118.0];
        for side in SIDES {
            mesh.flat(
                point(0.0, 0.0),
                point(-0.16, 0.18 * side),
                point(0.0, side),
                point(0.16, 0.18 * side),
                WHITE,
            );
            mesh.flat(
                point(0.0, 0.0),
                point(side * 0.16, 0.18),
                point(side, 0.0),
                point(side * 0.16, -0.18),
                WHITE,
            );
        }
    }
    for index in 0..53 {
        let phase = index as f32 * 2.4;
        let across = 1.57 + phase.cos() * (0.1 + index as f32 * 0.23);
        let level = 0.09 + (phase * 1.72).sin() * 1.02;
        let span = 0.18 + (index % 6) as f32 * 0.13;
        let glow = if index % 3 == 0 { 0xa4ffff } else { WHITE };
        mesh.flat(
            [across - span, level, -120.0],
            [across, level - 0.095, -120.0],
            [across + span, level, -120.0],
            [across, level + 0.13, -120.0],
            glow,
        );
    }
}

fn palm_shadow(mesh: &mut Builder, [cx, cy, cz]: V, radius: f32) {
    let tint = if cy < 0.0 { 0xe9b570 } else { 0x099fa9 };
    for index in 0..9 {
        let (sine, cosine) = (index as f32 * TAU / 9.0).sin_cos();
        let point = |distance: f32, offset: f32| {
            [
                cx + radius * (distance * cosine - offset * sine),
                cy,
                cz + radius * (distance * sine + offset * cosine),
            ]
        };
        mesh.flat(
            point(-0.14, 0.0),
            point(0.52, 0.121),
            point(1.0, -0.12),
            point(0.47, -0.13),
            tint,
        );
    }
}

fn palm(mesh: &mut Builder, [cx, cy, cz]: V, height: f32, lean: f32) {
    let stem = |part: f32| {
        [
            cx + lean * (part * 1.7).sin(),
            cy + height * part,
            cz + part * 0.33,
        ]
    };
    for (low, high, base, tip, color) in [
        (0.0, 0.37, 0.055, 0.038, 0xad5e39),
        (0.37, 0.7, 0.038, 0.029, 0xe48847),
        (0.7, 1.0, 0.029, 0.035, 0xf7aa51),
    ] {
        mesh.tube(stem(low), stem(high), height * base, height * tip, color, 5);
    }
    let [px, py, pz] = stem(1.0);
    let colors = [0x089651, 0x21b64f, 0x54c833, 0x09a75e, 0x8ed732];
    for index in 0..10 {
        let (sine, cosine) = (index as f32 * 2.4 + lean).sin_cos();
        let upper = index >= 6;
        let reach = if upper { 0.39 } else { 0.55 };
        let lift = if upper { 0.17 } else { 0.0 };
        let point = |part: f32, across: f32, rise: f32| {
            let along = reach * part;
            [
                px + (cosine * along - sine * across) * height,
                py + (rise + lift * part) * height,
                pz + (sine * along + cosine * across) * height,
            ]
        };
        let base = point(0.0, 0.0, 0.0);
        let ridge = point(0.48, 0.0, 0.122);
        let tip = point(1.0, 0.014, if upper { 0.01 } else { -0.14 });
        for side in SIDES {
            let heel = point(0.37, 0.103 * side, 0.053);
            let wing = point(0.79, 0.074 * side, -0.031);
            let tint = colors[(index + usize::from(side > 0.0)) % colors.len()];
            if side > 0.0 {
                mesh.quad(base, heel, wing, ridge, tint);
                mesh.tri(ridge, wing, tip, tint);
            } else {
                mesh.quad(base, ridge, wing, heel, tint);
                mesh.tri(ridge, tip, wing, tint);
            }
        }
    }
    for side in SIDES {
        mesh.ball(
            [px + side * 0.17, py - 0.15, pz + 0.16],
            [0.21; 3],
            0x9d532b,
            5,
            2,
        );
    }
}

fn umbrella(mesh: &mut Builder, [cx, cy, cz]: V, color: u32) {
    oval(
        mesh,
        [cx + 0.51, cy + 0.033, cz - 0.66],
        1.42,
        1.23,
        0xe7ae6a,
    );
    mesh.tube([cx, cy, cz], [cx, cy + 2.34, cz], 0.06, 0.04, WHITE, 4);
    let edge = |index: usize| {
        let (sine, cosine) = (index as f32 * TAU / 10.0).sin_cos();
        [cx + 1.42 * cosine, cy + 1.79, cz + 1.42 * sine]
    };
    for panel in 0..10 {
        let tint = if panel % 2 == 0 { color } else { WHITE };
        let left = edge(panel);
        let right = edge(panel + 1);
        mesh.tri([cx, cy + 2.32, cz], right, left, tint);
        mesh.tri(
            left,
            right,
            [
                (left[0] + right[0]) * 0.5,
                cy + 1.6,
                (left[2] + right[2]) * 0.5,
            ],
            tint,
        );
    }
}

fn island(mesh: &mut Builder) {
    let base = [-6.92, -0.82, -39.5];
    oval(mesh, base, 4.65, 2.63, 0xc7fff3);
    mesh.ball([-6.92, -0.84, -39.5], [4.24, 0.76, 2.13], 0xffdc95, 10, 4);
    for (cx, cz, radius) in [
        (-9.28, -39.6, 1.36),
        (-7.76, -39.5, 1.62),
        (-6.41, -39.25, 1.5),
        (-5.13, -40.13, 1.22),
    ] {
        mesh.ball(
            [cx, -0.28, cz],
            [radius, radius * 0.53, radius],
            0x54ba52,
            6,
            3,
        );
    }
    palm(mesh, [-4.96, -0.18, -39.54], 2.2, 0.54);
    let tower = |level: f32| [-7.6, level, -39.63];
    for (bottom, top, lower, upper, tint) in [
        (0.03, 0.58, 0.94, 0.85, NAVY),
        (0.58, 1.36, 0.81, 0.72, WHITE),
        (1.36, 2.08, 0.72, 0.63, CORAL),
        (2.08, 2.86, 0.63, 0.55, WHITE),
        (2.86, 3.04, 0.8, 0.8, NAVY),
        (3.04, 3.69, 0.46, 0.46, 0xffdf52),
        (3.69, 4.29, 0.81, 0.0, CORAL),
    ] {
        mesh.tube(tower(bottom), tower(top), lower, upper, tint, 8);
    }
    for (cy, cz) in [(0.93, -38.83), (2.46, -38.98)] {
        mesh.block([-7.6, cy, cz], [0.21, 0.34, 0.1], NAVY);
    }
    for side in SIDES {
        mesh.block([-7.6 + 0.46 * side, 3.35, -39.56], [0.1, 0.7, 0.21], NAVY);
    }
}

fn sailboat(mesh: &mut Builder) {
    oval(mesh, [-0.14, -0.062, 0.0], 2.53, 0.88, 0xd8ffef);
    for side in SIDES {
        let stern = [-1.68, 0.63, side * 0.71];
        let bow = [1.96, 0.68, 0.0];
        mesh.quad(
            [-1.18, -0.22, side * 0.44],
            [1.27, -0.22, 0.0],
            bow,
            stern,
            WHITE,
        );
        mesh.flat(
            [-1.46, 0.28, side * 0.65],
            [1.7, 0.28, side * 0.11],
            [1.8, 0.44, side * 0.08],
            [-1.55, 0.44, side * 0.67],
            NAVY,
        );
    }
    mesh.tri(
        [-1.68, 0.63, 0.71],
        [1.96, 0.68, 0.0],
        [-1.68, 0.63, -0.71],
        0xb86735,
    );
    mesh.tube([0.17, 0.49, 0.0], [0.17, 4.82, 0.0], 0.067, 0.049, NAVY, 4);
    mesh.tri(
        [0.17, 4.82, 0.0],
        [-0.86, 4.59, 0.0],
        [0.17, 4.38, 0.0],
        GOLD,
    );
    mesh.tri(
        [0.35, 0.94, 0.02],
        [1.95, 1.17, 0.0],
        [0.35, 3.74, 0.02],
        WHITE,
    );
    let sail = |part: f32, edge: f32| {
        [
            0.042 - (1.0 - part) * edge * 2.04,
            1.0 + 3.34 * part,
            (1.0 - part) * (1.0 - edge) * edge * 1.04,
        ]
    };
    for (low, high, tint) in [
        (0.0, 0.17, CORAL),
        (0.17, 0.29, WHITE),
        (0.29, 0.54, 0xff8b24),
        (0.54, 0.64, WHITE),
        (0.64, 1.0, CORAL),
    ] {
        for start in [0.0, 0.5] {
            mesh.quad(
                sail(low, start + 0.5),
                sail(low, start),
                sail(high, start),
                sail(high, start + 0.5),
                tint,
            );
        }
    }
}
