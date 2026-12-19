//! Four distinct living island arenas (`Bay`, `Clay`, `Lawn`, `Star`):
//! - Static merged venue VBO (1 draw)
//! - Separate Doubles Alley overlay lines (1 draw when in 2v2 Doubles)
//! - Separate Net mesh driven by vertex-shader ripple uniform on NetCord (1 draw)
//! - Separate Wind-swaying Foliage & Pennants driven by vertex-shader wind wave (1 draw)
//! - 3 staggered cheering spectator tiers reacting to rally heat & points (3 draws)
//! - Animated accent prop (sailboat / sunset hot-air balloon / lawn clouds / harbor cruise ship)

use crate::courts::{Court, CourtSpec, COURT_COUNT};
use crate::mesh::{Builder, MeshShader, Model, V};
use std::f32::consts::{PI, TAU};

const NAVY: u32 = 0x123663;
const WHITE: u32 = 0xfffff6;
const GOLD: u32 = 0xffc630;
const CORAL: u32 = 0xff5051;
const MINT: u32 = 0x69f6da;
const SIDES: [f32; 2] = [-1.0, 1.0];

struct VenuePack {
    venue: Model,
    doubles_lines: Model,
    net: Model,
    foliage: Model,
    fans: [Model; 3],
    prop: Model,
}

pub struct Arena {
    packs: [VenuePack; COURT_COUNT],
}

impl Arena {
    pub fn new() -> Self {
        Self {
            packs: std::array::from_fn(|i| build_venue(Court::from_index(i))),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &self,
        court: Court,
        doubles: bool,
        time: f32,
        rally: u32,
        hype: f32,
        net_hit: [f32; 4],
        cut_origin: Option<V>,
        shader: &MeshShader,
    ) {
        let pack = &self.packs[court.index()];
        let rotation = [0., if cut_origin.is_some() { 180. } else { 0. }, 0.];
        let origin = cut_origin.unwrap_or([0.; 3]);

        // 1. Main static stadium, court floor, umpire chair & coast (1 draw)
        shader.bind_scene(false, 0.0, [0.0; 4]);
        pack.venue.draw(origin, rotation, [1.0; 3]);

        // 2. Doubles outer alley lines when playing 2v2!
        if doubles {
            pack.doubles_lines.draw(origin, rotation, [1.0; 3]);
        }

        // 3. Dynamic Net with vertex-shader ripple on NetCord!
        shader.bind_scene(false, 0.0, net_hit);
        pack.net.draw(origin, rotation, [1.0; 3]);

        // 4. Wind-swaying palms, pennants, and flowers via vertex-shader wave (0 CPU work!)
        shader.bind_scene(false, 0.14, [0.0; 4]);
        pack.foliage.draw(origin, rotation, [1.0; 3]);

        // 5. Three staggered spectator groups that surge during long rallies & points!
        shader.bind_scene(false, 0.0, [0.0; 4]);
        let speed = 4.6 + (rally.min(18) as f32 * 0.25) + hype * 6.5;
        let amp = 0.04 + (rally.min(18) as f32 * 0.003) + hype * 0.16;
        for (i, group) in pack.fans.iter().enumerate() {
            let phase = i as f32 * 2.1;
            let bounce = ((time * speed + phase).sin() * 0.5 + 0.5) * amp;
            group.draw([origin[0], bounce, origin[2]], rotation, [1.0; 3]);
        }

        if cut_origin.is_some() {
            return;
        }
        // 6. Signature animated scenic centerpiece per venue!
        let swell = (time * 1.65).sin();
        let drift = (time * 0.15).sin() * 2.2;
        match court {
            Court::Bay | Court::Star => {
                pack.prop.draw(
                    [2.5 + drift, -0.75 + swell * 0.07, -72.0],
                    [0.0, -14.0, swell * 2.0],
                    [1.0; 3],
                );
            }
            Court::Clay | Court::Lawn => {
                // Floating scenic hot-air balloon drifting over the cliff/floating garden!
                pack.prop.draw(
                    [-11.0 + drift * 1.8, 12.5 + swell * 0.9, -58.0],
                    [0.0, time * 8.0, swell * 2.5],
                    [1.0; 3],
                );
            }
        }
    }
}

fn build_venue(court: Court) -> VenuePack {
    let spec = court.info();
    let mut venue = Builder::new();
    let mut doubles_lines = Builder::new();
    let mut net = Builder::new();
    let mut foliage = Builder::new();
    let mut fans = [Builder::new(), Builder::new(), Builder::new()];
    let mut prop = Builder::new();

    build_court(&mut venue, &mut doubles_lines, spec);
    build_net(&mut net, &mut venue, spec);
    build_umpire_chair(&mut venue, spec);
    build_stadium(&mut venue, &mut foliage, &mut fans, spec);
    build_coast(&mut venue, &mut foliage, spec);
    match court {
        Court::Bay | Court::Star => build_sailboat(&mut prop, spec.night),
        Court::Clay | Court::Lawn => build_balloon(&mut prop, court),
    }

    VenuePack {
        venue: venue.finish(),
        doubles_lines: doubles_lines.finish(),
        net: net.finish(),
        foliage: foliage.finish(),
        fans: fans.map(Builder::finish),
        prop: prop.finish(),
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
        let (sine, cosine) = (step * PI / 6.0).sin_cos();
        [cx + width * cosine, cy, cz + side * depth * sine]
    };
    for step in 0..6 {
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

fn build_court(mesh: &mut Builder, doubles: &mut Builder, spec: &CourtSpec) {
    let service = 4.85;
    // Main inner play area + Wimbledon lawn mowing stripes for Lawn court!
    if spec.court == Court::Lawn {
        for band in -6..6 {
            let z0 = band as f32 * 1.5;
            let z1 = z0 + 1.5;
            let col = if band % 2 == 0 {
                spec.inner_court
            } else {
                spec.outer_court
            };
            mat(mesh, 0.0, [-6.2, 6.2], [z0, z1], col);
        }
    } else {
        mat(
            mesh,
            0.0,
            [-5.0, 5.0],
            [-service, service],
            spec.inner_court,
        );
        for side in SIDES {
            let span = |a: f32, b: f32| [side * a, side * b];
            mat(mesh, 0.0, [-5.0, 5.0], span(service, 9.0), spec.outer_court);
            mat(mesh, 0.0, span(5.0, 6.2), [-9.0, 9.0], spec.alley);
        }
    }

    // Center court sun emblem
    let crest_col = if spec.night {
        0x3058b8
    } else {
        spec.apron_stripe
    };
    oval(mesh, [0.0, 0.004, 0.0], 1.55, 1.35, crest_col);

    for side in SIDES {
        let span = |inner: f32, outer: f32| [side * inner, side * outer];
        mat(mesh, 0.0, span(6.2, 6.46), [-9.26, 9.26], spec.border);
        mat(mesh, 0.0, [-6.2, 6.2], span(9.0, 9.26), spec.border);
        mat(mesh, 0.0, span(6.46, 8.8), [-13.2, 13.2], spec.apron);
        mat(mesh, 0.0, [-6.46, 6.46], span(9.26, 13.2), spec.apron);

        // Court corner speed chevrons
        for end in SIDES {
            for step in 0..3 {
                let along = 8.4 + step as f32 * 0.56;
                let accent = |across: f32, along: f32| [side * across, 0.008, end * along];
                mesh.flat(
                    accent(7.9, along),
                    accent(7.9, along + 0.30),
                    accent(6.8, along + 1.45),
                    accent(6.8, along + 1.15),
                    [MINT, GOLD, CORAL][step],
                );
            }
        }
        // Standard singles white/neon lines
        mat(mesh, 0.012, span(4.95, 5.05), [-9.06, 9.06], spec.line);
        mat(mesh, 0.012, [-5.0, 5.0], span(8.91, 9.09), spec.line);
        mat(
            mesh,
            0.012,
            [-5.0, 5.0],
            span(service - 0.07, service + 0.07),
            spec.line,
        );
        mat(mesh, 0.012, [-0.05, 0.05], span(8.62, 8.98), spec.line);

        // Doubles Alley bright lines (only drawn when in 2v2 Doubles!)
        mat(doubles, 0.014, span(6.14, 6.26), [-9.08, 9.08], GOLD);
        mat(doubles, 0.014, span(5.0, 6.24), [-9.09, -8.91], GOLD);
        mat(doubles, 0.014, span(5.0, 6.24), [8.91, 9.09], GOLD);
    }
    mat(mesh, 0.012, [-0.048, 0.048], [-service, service], spec.line);
}

fn build_net(net: &mut Builder, venue: &mut Builder, spec: &CourtSpec) {
    let width = 6.45;
    let height = |across: f32| 1.0 + 0.14 * (across / width).powi(2);
    let cord = if spec.night { 0x3cb8e8 } else { 0x146298 };
    let tape = if spec.night { 0x9efdff } else { WHITE };

    for section in -6..6 {
        let left = section as f32 * width / 6.0;
        let right = left + width / 6.0;
        let mut band = |fraction: f32, offset: f32, thick: f32, color| {
            let low = (height(left) - 0.14) * fraction + offset;
            let high = (height(right) - 0.14) * fraction + offset;
            net.flat(
                [left, low, 0.0],
                [right, high, 0.0],
                [right, high + thick, 0.0],
                [left, low + thick, 0.0],
                color,
            );
        };
        for row in 0..4 {
            band(row as f32 * 0.25, 0.05, 0.036, cord);
        }
        band(1.0, 0.0, 0.038, NAVY);
        band(1.0, 0.038, 0.112, tape);
    }
    for index in -20..=20 {
        let across = index as f32 * width / 20.0;
        let strap = matches!(index, -20 | 0 | 20);
        let radius = if strap { 0.046 } else { 0.020 };
        let level = height(across) - 0.10;
        net.flat(
            [across - radius, 0.05, 0.0],
            [across + radius, 0.05, 0.0],
            [across + radius, level, 0.0],
            [across - radius, level, 0.0],
            if strap { tape } else { cord },
        );
    }
    // Net ground shadow + net posts (static on venue)
    mat(venue, 0.006, [-6.2, 6.2], [-0.55, 0.06], spec.border);
    for side in SIDES {
        let post = (width + 0.08) * side;
        for (bottom, top, radius, color) in [
            (0.0, 0.12, 0.20, NAVY),
            (0.12, 0.94, 0.125, 0x164178),
            (0.94, 1.10, 0.130, GOLD),
            (1.10, 1.24, 0.132, tape),
        ] {
            venue.tube(
                [post, bottom, 0.0],
                [post, top, 0.0],
                radius,
                radius,
                color,
                6,
            );
        }
    }
}

fn build_umpire_chair(mesh: &mut Builder, spec: &CourtSpec) {
    let x = -7.75;
    let z = 0.0;
    let frame = if spec.court == Court::Clay {
        0xf4e8d4
    } else {
        WHITE
    };
    for sx in [-0.36, 0.36] {
        for sz in [-0.36, 0.36] {
            mesh.tube(
                [x + sx, 0.0, z + sz],
                [x + sx * 0.78, 1.95, z + sz * 0.78],
                0.045,
                0.038,
                frame,
                4,
            );
        }
    }
    mesh.block([x, 1.98, z], [0.76, 0.10, 0.76], NAVY);
    mesh.block([x - 0.32, 2.38, z], [0.10, 0.76, 0.72], CORAL);
    // Cute low-poly umpire sitting up top!
    mesh.block([x + 0.02, 2.32, z], [0.36, 0.56, 0.42], NAVY);
    mesh.ball([x + 0.04, 2.80, z], [0.24, 0.24, 0.24], 0xffd5a8, 6, 4);
    mesh.block([x + 0.14, 2.94, z], [0.32, 0.08, 0.32], GOLD); // Sun visor cap!
                                                               // Umbrella shade over umpire chair on sunny courts
    if !spec.night {
        mesh.tube(
            [x - 0.35, 1.98, z],
            [x - 0.35, 3.65, z],
            0.04,
            0.03,
            WHITE,
            4,
        );
        mesh.tube(
            [x - 0.35, 3.65, z],
            [x - 0.35, 3.35, z],
            0.0,
            1.05,
            if spec.court == Court::Clay {
                CORAL
            } else {
                spec.inner_court
            },
            8,
        );
    }
}

fn build_stadium(
    mesh: &mut Builder,
    foliage: &mut Builder,
    fans: &mut [Builder; 3],
    spec: &CourtSpec,
) {
    let wall_col = match spec.court {
        Court::Clay => 0x8a3022,
        Court::Lawn => 0x165232,
        Court::Star => 0x0b1636,
        Court::Bay => NAVY,
    };
    let trim_col = if spec.night { 0x4df9ff } else { WHITE };
    // Back LED scoreboard wall
    mesh.block([0.0, 0.52, -13.1], [17.6, 1.04, 0.42], wall_col);
    mesh.block([0.0, 1.06, -13.1], [17.6, 0.09, 0.50], trim_col);
    // Glowing LED strips along back wall
    for (start, end, tint) in [
        (-7.6, -3.2, spec.apron_stripe),
        (-2.8, 2.8, if spec.night { 0x22e8ff } else { GOLD }),
        (3.2, 7.6, CORAL),
    ] {
        mesh.flat(
            [start, 0.26, -12.86],
            [end, 0.26, -12.86],
            [end, 0.78, -12.86],
            [start, 0.78, -12.86],
            tint,
        );
    }

    for side in SIDES {
        let board = side * 8.65;
        mesh.block([board, 0.48, -0.45], [0.22, 0.96, 25.0], wall_col);
        mesh.block([board, 1.0, -0.45], [0.29, 0.08, 25.0], trim_col);

        grandstand(mesh, fans, side, -11.4, 8, spec);
        grandstand(mesh, fans, side, 2.0, 5, spec);

        // Court-specific venue architecture!
        match spec.court {
            Court::Clay => {
                // Warm Mediterranean stone arches behind stands!
                for z in [-9.0, -4.0, 4.0] {
                    mesh.block([side * 12.6, 2.2, z], [0.55, 4.4, 0.55], 0xf7e7cf);
                    mesh.block([side * 12.6, 4.5, z + 1.8], [0.55, 0.45, 3.8], 0xe8cfb0);
                }
            }
            Court::Lawn => {
                // Crisp Wimbledon-style white wooden pavilion roof!
                mesh.block([side * 12.4, 3.6, -5.0], [2.4, 0.22, 13.0], WHITE);
                mesh.block([side * 12.4, 3.8, -5.0], [2.6, 0.16, 13.2], 0x1a683a);
            }
            Court::Star => {
                // Towering glowing night stadium floodlights!
                for z in [-12.0, 4.0] {
                    mesh.tube(
                        [side * 12.4, 0.0, z],
                        [side * 12.0, 7.8, z],
                        0.22,
                        0.14,
                        0x263864,
                        5,
                    );
                    mesh.block([side * 11.4, 7.8, z], [1.4, 0.85, 2.2], 0x192547);
                    mesh.block([side * 10.9, 7.8, z], [0.16, 0.65, 1.9], 0xc9ffff);
                    // Bright LED lamp face!
                }
            }
            Court::Bay => {}
        }

        // Swaying festive pennant strings (in foliage VBO so they flutter in the wind!)
        pennants(
            foliage,
            [side * 12.0, 4.4, -11.5],
            [side * 12.0, 4.4, -1.5],
            8,
        );
    }
}

fn grandstand(
    mesh: &mut Builder,
    fans: &mut [Builder; 3],
    side: f32,
    start: f32,
    seats: usize,
    spec: &CourtSpec,
) {
    let length = seats as f32 * 1.15;
    let middle = start + length * 0.5;
    let riser = if spec.night {
        0x192954
    } else if spec.court == Court::Clay {
        0xf4dec4
    } else {
        0xe4fbf6
    };
    let bench = if spec.night {
        0x264488
    } else if spec.court == Court::Clay {
        0xc75c38
    } else {
        0x268bc4
    };

    for row in 0..3 {
        let across = side * (9.35 + row as f32 * 1.05);
        let level = 0.68 + row as f32 * 0.59;
        mesh.block([across, level * 0.5, middle], [1.05, level, length], riser);
        mesh.block([across, level, middle], [1.09, 0.14, length + 0.06], bench);
        for seat in 0..seats {
            let index = seat + row * 17 + usize::from(side > 0.0) * 61 + seats * 47;
            let seed = (index * 1237 + index * index * 13) % 9887;
            // Skip ~25% of seats for lighter tri budget & natural crowd look
            if seed % 4 == 0 {
                continue;
            }
            let along = start + (seat as f32 + 0.42) * 1.15;
            let group = seed % 3;
            spectator(
                &mut fans[group],
                [across, level, along],
                side,
                seed,
                spec.night,
            );
        }
    }
    mesh.block([12.1 * side, 1.18, middle], [0.24, 2.36, length], bench);
    mesh.block(
        [12.1 * side, 2.36, middle],
        [0.27, 0.1, length],
        if spec.night { 0x4df9ff } else { GOLD },
    );
}

fn spectator(mesh: &mut Builder, [cx, cy, cz]: V, side: f32, seed: usize, night: bool) {
    let top = [
        CORAL, 0x31dfc4, 0xffaf1c, WHITE, 0x5478ef, 0xff72ac, 0xffea60, 0x36c1fa,
    ];
    let skin = [0xffcd96, 0xbc754c, 0xffd8aa, 0xec9960][seed % 4];
    let hair = [0x512e39, GOLD, 0x3a293d, 0xad4f26, WHITE, NAVY, CORAL][seed % 7];
    let jersey = top[(seed / 11) % top.len()];
    let local = |across: f32, up: f32, front: f32| {
        [
            cx + 0.6 * across - side * 0.8 * front,
            cy + up,
            cz + side * 0.8 * across + 0.6 * front,
        ]
    };
    // Lean ~18-tri stylized chibi spectator (keeps 70 spectators < 1,500 tris total!)
    mesh.block(local(0.0, 0.28, 0.0), [0.46, 0.54, 0.34], jersey);
    mesh.block(local(0.0, 0.72, 0.0), [0.42, 0.40, 0.38], skin);
    mesh.block(local(0.0, 0.90, -0.02), [0.45, 0.18, 0.42], hair);
    if seed % 3 == 1 {
        let glow = if night {
            [0x5efffa, 0xffeb4d, 0xff6bb5][seed % 3]
        } else {
            jersey
        };
        mesh.tube(
            local(0.32, 0.38, 0.08),
            local(0.45, 1.05, 0.12),
            0.05,
            0.05,
            glow,
            4,
        );
    }
}

fn pennants(mesh: &mut Builder, start: V, end: V, count: usize) {
    let point = |step: f32, drop: f32| {
        let part = step / count as f32;
        [
            start[0] + part * (end[0] - start[0]),
            start[1] + part * (end[1] - start[1]) - 2.4 * part * (1.0 - part) - drop,
            start[2] + part * (end[2] - start[2]),
        ]
    };
    for index in 0..count {
        let from = index as f32;
        let to = from + 1.0;
        let tint = [GOLD, CORAL, WHITE, 0x25e6ce, 0xff8839][index % 5];
        mesh.tri(
            point(from + 0.08, 0.02),
            point(from + 0.55, 0.62),
            point(to - 0.08, 0.02),
            tint,
        );
    }
}

fn build_coast(mesh: &mut Builder, foliage: &mut Builder, spec: &CourtSpec) {
    // Ocean / sunset water + sand/terrace ground plane
    mat(mesh, -0.92, [-110.0, 110.0], [-145.0, -45.0], spec.sea_far);
    mat(mesh, -0.88, [-110.0, 110.0], [-45.0, -21.0], spec.sea_near);
    mat(mesh, -0.34, [-110.0, 110.0], [-21.0, 45.0], spec.sand);

    // Distant scenic hills / mountains
    let hills = [
        [-1.0, 0.0],
        [-0.72, 0.48],
        [-0.45, 0.42],
        [-0.15, 0.92],
        [0.08, 0.98],
        [0.34, 0.56],
        [0.68, 0.52],
        [1.0, 0.0],
    ];
    let hill_col = match spec.court {
        Court::Clay => 0xb55348,
        Court::Lawn => 0x45b874,
        Court::Star => 0x162552,
        Court::Bay => 0x57c5d1,
    };
    for side in SIDES {
        for segment in hills.windows(2) {
            let [l, s] = segment[0];
            let [r, e] = segment[1];
            let cx = side * 24.0;
            mesh.flat(
                [cx + l * side * 18.0, -0.9, -62.0],
                [cx + r * side * 18.0, -0.9, -62.0],
                [cx + r * side * 18.0, -0.9 + e * 5.2, -62.0],
                [cx + l * side * 18.0, -0.9 + s * 5.2, -62.0],
                hill_col,
            );
        }
    }

    // Trees / Palms placed in `foliage` so their crowns sway gently in the wind!
    for side in SIDES {
        palm(
            foliage,
            [side * 9.5, -0.34, -14.8],
            4.4,
            -side * 0.85,
            spec.court,
        );
        palm(
            foliage,
            [side * 15.6, -0.34, -4.5],
            5.6,
            -side * 0.6,
            spec.court,
        );
        palm(
            foliage,
            [side * 12.2, -0.34, 8.8],
            4.8,
            -side * 0.4,
            spec.court,
        );
        if !spec.night {
            umbrella(
                mesh,
                [side * 3.4, -0.34, -17.3],
                if side > 0.0 { GOLD } else { CORAL },
            );
            umbrella(mesh, [side * 15.8, -0.34, -16.2], spec.inner_court);
        }
    }

    // Iconic Lighthouse Island in bay!
    let base = [-7.0, -0.82, -39.5];
    mesh.ball(base, [4.2, 0.76, 2.2], spec.sand, 8, 3);
    for (bottom, top, r0, r1, tint) in [
        (0.0, 0.9, 0.88, 0.76, NAVY),
        (0.9, 1.8, 0.76, 0.66, WHITE),
        (1.8, 2.7, 0.66, 0.56, CORAL),
        (
            2.7,
            3.4,
            0.48,
            0.48,
            if spec.night { 0xfff88f } else { GOLD },
        ),
        (3.4, 4.1, 0.78, 0.0, CORAL),
    ] {
        mesh.tube([-7.6, bottom, -39.6], [-7.6, top, -39.6], r0, r1, tint, 6);
    }
}

fn palm(mesh: &mut Builder, [cx, cy, cz]: V, height: f32, lean: f32, court: Court) {
    let trunk_col = if court == Court::Star {
        0x3b2f4d
    } else {
        0xd98042
    };
    let stem = |t: f32| [cx + lean * (t * 1.7).sin(), cy + height * t, cz + t * 0.3];
    mesh.tube(
        stem(0.0),
        stem(0.55),
        height * 0.052,
        height * 0.032,
        trunk_col,
        4,
    );
    mesh.tube(
        stem(0.55),
        stem(1.0),
        height * 0.032,
        height * 0.028,
        trunk_col,
        4,
    );
    let [px, py, pz] = stem(1.0);
    let leaf_colors = match court {
        Court::Clay => [0x4c8c38, 0x6ea63a, 0x8fb83d],
        Court::Star => [0x146b75, 0x1e8f96, 0x2cb0ad],
        _ => [0x099c55, 0x26bd4c, 0x72d432],
    };
    for index in 0..7 {
        let (sine, cosine) = (index as f32 * 2.4 + lean).sin_cos();
        let reach = 0.52 * height;
        let tip = [px + cosine * reach, py - 0.12 * height, pz + sine * reach];
        let mid = [
            px + cosine * reach * 0.5,
            py + 0.12 * height,
            pz + sine * reach * 0.5,
        ];
        let side_v = [-sine * 0.14 * height, 0.0, cosine * 0.14 * height];
        let c = leaf_colors[index % 3];
        mesh.quad(
            [px, py, pz],
            [mid[0] + side_v[0], mid[1], mid[2] + side_v[2]],
            tip,
            [mid[0] - side_v[0], mid[1], mid[2] - side_v[2]],
            c,
        );
    }
}

fn umbrella(mesh: &mut Builder, [cx, cy, cz]: V, color: u32) {
    mesh.tube([cx, cy, cz], [cx, cy + 2.3, cz], 0.05, 0.04, WHITE, 4);
    let edge = |i: usize| {
        let (s, c) = (i as f32 * TAU / 8.0).sin_cos();
        [cx + 1.38 * c, cy + 1.76, cz + 1.38 * s]
    };
    for p in 0..8 {
        let tint = if p % 2 == 0 { color } else { WHITE };
        mesh.tri([cx, cy + 2.30, cz], edge(p + 1), edge(p), tint);
    }
}

fn build_sailboat(mesh: &mut Builder, night: bool) {
    mesh.block(
        [0.0, 0.35, 0.0],
        [3.4, 0.65, 1.2],
        if night { 0x263f78 } else { WHITE },
    );
    mesh.tube([0.15, 0.5, 0.0], [0.15, 4.6, 0.0], 0.07, 0.05, NAVY, 4);
    mesh.tri(
        [0.25, 0.9, 0.0],
        [2.0, 1.1, 0.0],
        [0.25, 3.9, 0.0],
        if night { 0x6bf7ff } else { WHITE },
    );
    mesh.tri(
        [0.0, 1.0, 0.0],
        [-1.9, 1.2, 0.0],
        [0.0, 4.2, 0.0],
        if night { GOLD } else { CORAL },
    );
}

fn build_balloon(mesh: &mut Builder, court: Court) {
    let col = if court == Court::Clay { CORAL } else { GOLD };
    mesh.ball([0.0, 2.2, 0.0], [1.9, 2.3, 1.9], col, 10, 6);
    mesh.block([0.0, -0.7, 0.0], [0.75, 0.65, 0.75], 0x8c5228);
    for sx in [-0.3, 0.3] {
        mesh.tube([sx, -0.4, 0.0], [sx * 1.4, 0.4, 0.0], 0.03, 0.03, WHITE, 4);
    }
}
