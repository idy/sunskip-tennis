use crate::mesh::{color, V};
use crate::scene::shot_color;
use crate::tennis::{Phase, Shot};
use crate::tour::{Screen, Tour, COLORS};
use raylib_sys as rl;
use std::f32::consts::TAU;
use std::ffi::CString;
use std::path::PathBuf;

const NAVY: u32 = 0x102649;
const BLUE: u32 = 0x164675;
const YELLOW: u32 = 0xffe34b;
const WHITE: u32 = 0xfffff4;
const MINT: u32 = 0x5bffdf;
const PEACH: u32 = 0xff7550;

fn fade(hex: u32, alpha: f32) -> rl::Color {
    rl::Color {
        a: (255. * alpha.clamp(0., 1.)) as u8,
        ..color(hex)
    }
}

fn point(x: f32, y: f32) -> rl::Vector2 {
    rl::Vector2 { x, y }
}

fn wedge(start: rl::Vector2, end: rl::Vector2, half_width: f32, tint: rl::Color) {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let ratio = half_width / dx.hypot(dy).max(0.01);
    let left = point(start.x - dy * ratio, start.y + dx * ratio);
    let right = point(start.x + dy * ratio, start.y - dx * ratio);
    unsafe {
        rl::DrawTriangle(left, end, right, tint);
    }
}

pub struct Hud {
    font: rl::Font,
    scale: f32,
    ox: f32,
    oy: f32,
    width: f32,
    height: f32,
    swap: bool,
    lite: bool,
}

impl Drop for Hud {
    fn drop(&mut self) {
        unsafe {
            rl::UnloadFont(self.font);
        }
    }
}

impl Hud {
    pub fn new(swap: bool, lite: bool) -> Self {
        let path = std::env::var_os("GIZLET_FONT_DIR")
            .map(PathBuf::from)
            .map(|path| path.join("GizletSans-Bold.ttf"))
            .filter(|path| path.is_file())
            .unwrap_or_else(|| "assets/fonts/GizletSans-Bold.ttf".into());
        let file = CString::new(path.to_string_lossy().as_bytes()).unwrap();
        let mut glyphs: Vec<i32> = (32..=126)
            .chain(
                concat!(include_str!("ui.rs"), include_str!("tour.rs"))
                    .chars()
                    .filter(|glyph| !glyph.is_ascii())
                    .map(|glyph| glyph as i32),
            )
            .collect();
        glyphs.sort_unstable();
        glyphs.dedup();
        let font = unsafe {
            let font = rl::LoadFontEx(file.as_ptr(), 80, glyphs.as_ptr(), glyphs.len() as i32);
            rl::SetTextureFilter(
                font.texture,
                rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32,
            );
            font
        };
        Self {
            font,
            scale: 1.,
            ox: 0.,
            oy: 0.,
            width: 640.,
            height: 480.,
            swap,
            lite,
        }
    }

    fn pos(&self, x: f32, y: f32) -> rl::Vector2 {
        point(self.ox + x * self.scale, self.oy + y * self.scale)
    }

    fn bar(&self, x: f32, y: f32, width: f32, height: f32, tint: rl::Color) {
        let left = self.pos(x, y);
        let right = self.pos(x + width, y + height);
        let skew = height * self.scale * 0.19;
        unsafe {
            rl::rlSetTexture(rl::rlGetTextureIdDefault());
            rl::rlBegin(rl::RL_QUADS as i32);
            rl::rlColor4ub(tint.r, tint.g, tint.b, tint.a);
            for (px, py) in [
                (left.x + skew, left.y),
                (left.x, right.y),
                (right.x - skew, right.y),
                (right.x, left.y),
            ] {
                rl::rlTexCoord2f(0., 0.);
                rl::rlVertex2f(px, py);
            }
            rl::rlEnd();
        }
    }

    fn text(&self, label: &str, x: f32, y: f32, size: f32, hex: u32) {
        self.lettering(label, [x, y], size, hex, 0.);
    }

    fn lettering(&self, label: &str, [x, y]: [f32; 2], size: f32, hex: u32, angle: f32) {
        let mut buffer = [0u8; 384];
        if label.len() >= buffer.len() {
            return;
        }
        buffer[..label.len()].copy_from_slice(label.as_bytes());
        let pixels = size * self.scale;
        let spacing = pixels * 0.024;
        unsafe {
            let text = buffer.as_ptr().cast();
            let measure = rl::MeasureTextEx(self.font, text, pixels, spacing);
            rl::DrawTextPro(
                self.font,
                text,
                self.pos(x, y),
                point(measure.x * 0.5, measure.y * 0.5),
                angle,
                pixels,
                spacing,
                color(hex),
            );
        }
    }

    fn title(&self, label: &str, x: f32, y: f32, size: f32, hex: u32) {
        for (dx, dy) in [
            (-2., -2.),
            (2., -2.),
            (-3., 1.),
            (3., 1.),
            (0., 4.),
            (-2., 4.),
            (2., 4.),
        ] {
            self.lettering(label, [x + dx, y + dy], size, NAVY, -5.);
        }
        self.lettering(label, [x, y], size, hex, -5.);
        self.lettering(label, [x + 0.9, y], size, hex, -5.);
    }

    fn button(&self, label: &str) -> String {
        match label {
            "A" if self.swap => "B".into(),
            "B" if self.swap => "A".into(),
            _ => label.to_owned(),
        }
    }

    fn ribbon(&self, label: &str, x: f32, y: f32, width: f32, highlight: bool) {
        let (bg, fg) = if highlight {
            (YELLOW, NAVY)
        } else {
            (NAVY, WHITE)
        };
        self.bar(x + 2., y + 4., width, 38., fade(0x00162d, 0.53));
        self.bar(
            x,
            y,
            width,
            38.,
            fade(bg, if highlight { 1. } else { 0.94 }),
        );
        self.bar(
            x + 5.,
            y + 4.,
            6.5,
            30.,
            color(if highlight { PEACH } else { MINT }),
        );
        self.text(label, x + width * 0.5, y + 18., 25., fg);
        if highlight {
            self.text(">", x + width - 23., y + 17., 27., NAVY);
        }
    }

    fn band(&self, hex: u32, alpha: f32) {
        unsafe {
            rl::DrawRectangle(
                0,
                0,
                self.width as i32,
                self.height as i32,
                fade(hex, alpha),
            );
        }
    }

    fn footer(&self, tour: &Tour, command: &str) {
        let tr = |en, cn| tour.text(en, cn);
        let bottom = self.height as i32;
        let height = (self.scale * 38.).ceil() as i32;
        unsafe {
            rl::DrawRectangle(
                0,
                bottom - height,
                self.width as i32,
                height,
                fade(NAVY, 0.95),
            );
        }
        let mid = (bottom as f32 - self.oy) / self.scale - 20.;
        self.text(
            &format!("{}  {}", self.button("A"), command),
            86.,
            mid,
            20.,
            YELLOW,
        );
        if tour.screen != Screen::Home || !cfg!(target_os = "emscripten") {
            let back = if tour.screen == Screen::Home {
                tr("QUIT", "退出")
            } else if tour.screen == Screen::Result {
                tr("HOME", "主菜单")
            } else {
                tr("BACK", "返回")
            };
            self.text(
                &format!("{}  {}", self.button("B"), back),
                236.,
                mid,
                19.,
                WHITE,
            );
        }
        self.text(tr("SELECT   中文", "SELECT   EN"), 550., mid, 17., MINT);
    }

    fn panel(&self, x: f32, y: f32, width: f32, height: f32) {
        let at = self.pos(x, y);
        let rectangle = rl::Rectangle {
            x: at.x,
            y: at.y,
            width: width * self.scale,
            height: height * self.scale,
        };
        unsafe {
            rl::DrawRectangleRounded(rectangle, 0.09, 4, fade(NAVY, 0.94));
        }
    }

    fn home(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        let bob = if self.lite {
            0.
        } else {
            (tour.time * 2.3).sin() * 2.
        };
        self.bar(17., 32. + bob, 172., 22., color(NAVY));
        self.text("SUNSKIP   /   01", 102., 42. + bob, 17., MINT);
        self.bar(-20., 95. + bob, 333., 29., color(0xff6b3b));
        self.bar(-20., 130. + bob, 287., 15., color(YELLOW));
        if tour.record.cn {
            self.title("闪拍网球", 171., 103. + bob, 83., YELLOW);
            self.title("SUNSKIP TENNIS", 173., 154. + bob, 32., WHITE);
        } else {
            self.title("SUNSKIP", 168., 87. + bob, 68., WHITE);
            self.title("TENNIS", 178., 143. + bob, 74., YELLOW);
        }
        for (index, label) in [
            tr("QUICK PLAY", "快速对战"),
            tr("ISLAND CUP", "海岛杯"),
            tr("HOW TO PLAY", "操作指南"),
            tr("OPTIONS", "游戏设置"),
        ]
        .into_iter()
        .enumerate()
        {
            let active = tour.row == index;
            self.ribbon(
                label,
                39. - index as f32 * 5. + if active { 12. } else { 0. },
                203. + index as f32 * 49.,
                230.,
                active,
            );
        }
        self.bar(315., 399., 304., 31., fade(NAVY, 0.89));
        self.text(
            &format!(
                "{}  {}    /    {}  {}",
                tr("BEST RALLY", "最长回合"),
                tour.record.best,
                tr("CUPS", "奖杯"),
                tour.record.crowns
            ),
            467.,
            414.,
            18.,
            WHITE,
        );
        self.footer(tour, tr("PLAY", "确定"));
    }

    fn setup(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        let picking = tour.screen == Screen::Pick;
        let bracket = tour.screen == Screen::Draw;
        let levels = [tr("ROOKIE", "新秀"), tr("PRO", "高手"), tr("ACE", "王牌")];
        let title = if picking {
            tr("PICK YOUR ACE", "选择球手")
        } else if bracket {
            tr("ISLAND CUP", "海岛杯")
        } else {
            tr("QUICK PLAY", "快速对战")
        };
        self.title(
            title,
            169.,
            60.,
            if tour.record.cn { 54. } else { 41. },
            YELLOW,
        );
        self.panel(22., 112., 274., 288.);
        if picking {
            let hero = tour.hero;
            let stats = [[4, 4, 4], [5, 3, 4], [3, 5, 4], [4, 3, 5]][hero];
            let style = [
                tr("ALL-ROUND", "全能型"),
                tr("SPEED", "速度型"),
                tr("POWER", "力量型"),
                tr("CONTROL", "技巧型"),
            ][hero];
            self.bar(11., 128., 295., 59., color(COLORS[hero]));
            self.text("<", 38., 153., 34., NAVY);
            self.text(">", 279., 153., 34., NAVY);
            self.text(tour.name(hero), 159., 155., 43., NAVY);
            self.text(style, 159., 209., 24., MINT);
            for (index, name) in [
                tr("SPEED", "速度"),
                tr("POWER", "力量"),
                tr("TOUCH", "控球"),
            ]
            .into_iter()
            .enumerate()
            {
                let mid = 252. + index as f32 * 35.;
                self.text(name, 83., mid, 19., WHITE);
                for unit in 0..5 {
                    self.bar(
                        133. + unit as f32 * 27.,
                        mid - 7.,
                        24.,
                        15.,
                        color(if unit < stats[index] { YELLOW } else { BLUE }),
                    );
                }
            }
            for (index, tint) in COLORS.iter().enumerate() {
                let selected = hero == index;
                self.bar(
                    80. + index as f32 * 41.,
                    366.,
                    34.,
                    if selected { 10. } else { 5. },
                    color(if selected { *tint } else { 0x607693 }),
                );
            }
        } else if bracket {
            self.text(
                &format!("{}   {} / 3", tr("ROUND", "轮次"), tour.round + 1),
                158.,
                148.,
                24.,
                MINT,
            );
            for (stage, level) in levels.iter().enumerate() {
                let rival = tour.rival(stage);
                let top = 181. + stage as f32 * 59.;
                let current = tour.round == stage;
                self.bar(
                    33.,
                    top,
                    252.,
                    47.,
                    color(if current { YELLOW } else { BLUE }),
                );
                self.bar(41., top + 6., 13., 35., color(COLORS[rival]));
                self.text(
                    tour.name(rival),
                    109.,
                    top + 22.,
                    25.,
                    if current { NAVY } else { WHITE },
                );
                self.text(
                    if stage < tour.round {
                        tr("WON", "胜利")
                    } else {
                        level
                    },
                    225.,
                    top + 22.,
                    20.,
                    if current { NAVY } else { MINT },
                );
            }
            self.text(tr("FIRST TO 5", "先得 5 分获胜"), 159., 375., 19., WHITE);
        } else {
            let values = [
                tour.name(tour.cpu),
                levels[tour.level],
                ["3", "5", "7"][tour.length],
            ];
            for (index, label) in [
                tr("OPPONENT", "对手"),
                tr("LEVEL", "难度"),
                tr("POINTS TO WIN", "获胜分数"),
            ]
            .into_iter()
            .enumerate()
            {
                let mid = 142. + index as f32 * 89.;
                let selected = index == tour.row;
                self.text(label, 159., mid, 18., MINT);
                self.bar(
                    38.,
                    mid + 17.,
                    242.,
                    41.,
                    color(if selected { YELLOW } else { BLUE }),
                );
                self.text(
                    &format!("<    {}    >", values[index]),
                    159.,
                    mid + 36.,
                    25.,
                    if selected { NAVY } else { WHITE },
                );
            }
        }
        self.footer(
            tour,
            if picking {
                tr("CHOOSE", "选定")
            } else {
                tr("PLAY", "开赛")
            },
        );
    }

    fn info(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        if tour.screen == Screen::Guide {
            self.band(NAVY, 0.63);
            self.panel(36., 32., 568., 380.);
            self.title(tr("HOW TO PLAY", "操作指南"), 320., 66., 41., YELLOW);
            for (index, (key, action)) in [
                (
                    "+",
                    tr(
                        "Move and aim. Follow the bounce ring.",
                        "移动并瞄准，跟随落点光圈。",
                    ),
                ),
                (
                    "A",
                    tr(
                        "Serve or drive. Hold early to charge.",
                        "发球或平击。提前按住蓄力。",
                    ),
                ),
                (
                    "B",
                    tr("Slice low to change the pace.", "削球压低弧线，打乱节奏。"),
                ),
                (
                    "X",
                    tr(
                        "Lob over a rival near the net.",
                        "对手靠近球网时，挑高球越顶。",
                    ),
                ),
                (
                    "R",
                    tr("Dash to reach a distant ball.", "冲刺救球，追上远处来球。"),
                ),
                (
                    "START",
                    tr("Pause or resume the match.", "暂停或继续比赛。"),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let mid = 130. + index as f32 * 36.;
                self.bar(58., mid - 13., 83., 28., color(MINT));
                self.text(&self.button(key), 99., mid - 1., 18., NAVY);
                self.text(action, 368., mid - 1., 20., WHITE);
            }
            self.text(
                tr(
                    "Time returns just before contact to earn power.",
                    "球到身边的瞬间挥拍，精准回击能积攒能量。",
                ),
                320.,
                353.,
                21.,
                MINT,
            );
            self.text(
                &format!("{}  +  {}", tr("FULL POWER", "能量全满"), self.button("A")),
                320.,
                384.,
                24.,
                YELLOW,
            );
            self.footer(tour, tr("GOT IT", "知道了"));
        } else if tour.screen == Screen::Settings {
            self.title(tr("OPTIONS", "游戏设置"), 163., 68., 48., YELLOW);
            self.panel(21., 123., 291., 249.);
            for (index, (label, off)) in [
                (tr("MUSIC", "背景音乐"), tour.record.quiet),
                (tr("SOUND FX", "音效"), tour.record.mute),
                (tr("SHAKE", "震动与镜头"), tour.record.calm),
            ]
            .into_iter()
            .enumerate()
            {
                let mid = 171. + index as f32 * 74.;
                let selected = tour.row == index;
                self.bar(
                    33.,
                    mid - 24.,
                    267.,
                    49.,
                    color(if selected { YELLOW } else { BLUE }),
                );
                self.text(
                    label,
                    109.,
                    mid - 1.,
                    22.,
                    if selected { NAVY } else { WHITE },
                );
                self.text(
                    if off {
                        tr("OFF", "关")
                    } else {
                        tr("ON", "开")
                    },
                    246.,
                    mid - 1.,
                    22.,
                    if selected { NAVY } else { MINT },
                );
            }
            self.footer(tour, tr("TOGGLE", "开关"));
        } else {
            let pause = tour.screen == Screen::Pause;
            self.band(NAVY, 0.67);
            self.title(
                if pause {
                    tr("PAUSED", "暂停比赛")
                } else {
                    tr("QUIT GAME?", "退出游戏？")
                },
                320.,
                125.,
                52.,
                YELLOW,
            );
            let labels = if pause {
                [
                    tr("RESUME", "继续比赛"),
                    tr("RESTART", "重新开始"),
                    tr("MAIN MENU", "返回主菜单"),
                ]
            } else {
                [tr("STAY", "继续游戏"), tr("QUIT", "退出"), ""]
            };
            for (index, label) in labels
                .iter()
                .enumerate()
                .filter(|(_, label)| !label.is_empty())
            {
                self.ribbon(
                    label,
                    195.,
                    196. + index as f32 * 56.,
                    250.,
                    index == tour.row,
                );
            }
            self.footer(tour, tr("CHOOSE", "确定"));
        }
    }

    fn results(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        let won = matches!(tour.game.phase, Phase::Won(0));
        let trophy = tour.trophy();
        if won {
            for index in 0..54 {
                let px = (index as f32 * 188.7 + 12. * (tour.time * 2. + index as f32).sin())
                    .rem_euclid(640.);
                let py = (index as f32 * 64.5 + tour.elapsed * (66. + (index % 5) as f32 * 17.))
                    .rem_euclid(474.);
                self.bar(
                    px,
                    py,
                    7.,
                    11.,
                    color([YELLOW, MINT, PEACH, WHITE][index % 4]),
                );
            }
        }
        self.title(
            if trophy {
                tr("CHAMPION!", "海岛冠军！")
            } else if won {
                tr("VICTORY!", "比赛胜利！")
            } else {
                tr("SO CLOSE!", "再来一局！")
            },
            173.,
            69.,
            53.,
            YELLOW,
        );
        self.panel(28., 125., 285., 265.);
        let [first, second] = tour.game.score;
        self.text(&format!("{first}  -  {second}"), 170., 177., 61., WHITE);
        for (index, (label, value)) in [
            (tr("BEST RALLY", "最长回合"), tour.longest),
            (tr("PERFECT", "精准回击"), tour.perfect),
            (tr("SMASH", "闪拍扣杀"), tour.smashes),
        ]
        .into_iter()
        .enumerate()
        {
            let mid = 247. + index as f32 * 49.;
            self.text(label, 120., mid, 22., MINT);
            self.text(&value.to_string(), 258., mid, 29., YELLOW);
        }
        self.footer(
            tour,
            if trophy {
                tr("HOME", "主菜单")
            } else if won && tour.cup {
                tr("NEXT", "下一轮")
            } else {
                tr("REMATCH", "再来一局")
            },
        );
    }

    fn flight(&self, tour: &Tour, camera: rl::Camera3D) {
        let project = |position: V| unsafe {
            rl::GetWorldToScreenEx(
                crate::mesh::vector(position),
                camera,
                self.width as i32,
                self.height as i32,
            )
        };
        let fx = &tour.fx;
        let ball = project(tour.game.ball);
        let radius = (5.1 + tour.game.ball[2] * 0.12).clamp(4., 7.) * self.scale;
        let tint = shot_color(fx.shot);
        let smash = matches!(fx.shot, Shot::Super);
        let scale = self.scale;
        unsafe {
            if tour.game.phase == Phase::Rally {
                let mut prev = ball;
                for (index, at) in fx.trail.iter().enumerate() {
                    let next = project(*at);
                    let amount = 1. - index as f32 * 0.098;
                    let thickness = radius * amount;
                    if fx.bright {
                        rl::DrawLineEx(prev, next, 4.2 * thickness, fade(tint, 0.33 * amount));
                    }
                    rl::DrawLineEx(prev, next, 1.95 * thickness, fade(tint, amount));
                    rl::DrawLineEx(prev, next, thickness * 0.62, fade(WHITE, amount));
                    prev = next;
                }
                if fx.age < 0.30 {
                    let at = project(fx.contact);
                    let life = fx.age / 0.30;
                    let power = if smash {
                        1.6
                    } else if fx.bright {
                        1.12
                    } else {
                        0.72
                    };
                    let burst = scale * power;
                    let ring = (8. + life.sqrt() * 46.) * burst;
                    rl::DrawRing(
                        at,
                        ring - (1. - life) * 5. * scale,
                        ring,
                        0.,
                        360.,
                        18,
                        fade(WHITE, (1. - life) * 0.8),
                    );
                    for index in 0..12 {
                        let (sin, cos) = (index as f32 * TAU / 12. + 0.12).sin_cos();
                        let extent = burst * (12. + life.sqrt() * (38. + (index % 3) as f32 * 13.));
                        let tip =
                            extent + burst * (1. - life) * if index % 2 == 0 { 18. } else { 10. };
                        wedge(
                            point(at.x + extent * cos, at.y + extent * sin),
                            point(at.x + tip * cos, at.y + tip * sin),
                            burst * (3.6 - 2.5 * life),
                            fade(if index % 2 == 0 { WHITE } else { tint }, 1. - life),
                        );
                    }
                }
                if fx.hop < 0.22 {
                    let at = project(fx.bounce);
                    let life = fx.hop / 0.22;
                    let span = (6. + life * 25.) * scale;
                    rl::DrawEllipseLines(
                        at.x as i32,
                        at.y as i32,
                        span,
                        span * 0.42,
                        fade(WHITE, 1. - life),
                    );
                }
            }
            rl::DrawPoly(ball, 14, radius + 1.3 * scale, 0., color(0x344626));
            rl::DrawPoly(ball, 14, radius, 0., color(0xebff37));
            rl::DrawPoly(
                point(ball.x - radius * 0.23, ball.y - radius * 0.29),
                8,
                0.44 * radius,
                0.,
                color(WHITE),
            );
        }
    }

    fn smash_cut(&self, tour: &Tour, camera: rl::Camera3D, progress: f32) {
        let center = unsafe {
            rl::GetWorldToScreenEx(
                crate::mesh::vector(tour.fx.contact),
                camera,
                self.width as i32,
                self.height as i32,
            )
        };
        let side = tour.fx.hands[0];
        let scale = self.scale;
        let position = |across: f32, down: f32| {
            point(center.x + side * across * scale, center.y + down * scale)
        };
        let flare = 1. - progress.powi(2);
        for index in 0..54 {
            let seed = index as f32;
            let (sin, cos) = (seed * 2.4).sin_cos();
            let slide = (seed * 0.64 + progress * 1.4).fract();
            let offset = 0.36 + slide * 0.18;
            let ray = |amount: f32| {
                point(
                    self.width * (0.5 + amount * cos),
                    self.height * (0.48 + amount * sin),
                )
            };
            let shade = if index % 4 == 0 { YELLOW } else { WHITE };
            wedge(
                ray(offset + 0.2),
                ray(offset - 0.07),
                scale * (2. + seed % 5.),
                fade(shade, 0.61 * (1. - slide)),
            );
        }
        let overhead = tour.fx.contact[1] > 1.27;
        let ribbon = |spread: f32, width: f32, tint: rl::Color| {
            let edge = |step: usize, side: f32| {
                let amount = step as f32 / 36.;
                let curve = (amount * 3.41).sin();
                let thickness = side * (1. - amount) * width;
                if overhead {
                    position(
                        17. + curve * (40. + spread * 11.) + thickness,
                        amount * (178. + spread * 21.) + 18.,
                    )
                } else {
                    position(
                        -amount * (242. + spread * 29.) - 21.,
                        curve * (44. + 14. * spread) + 17. + thickness,
                    )
                }
            };
            let vertices: [_; 74] = std::array::from_fn(|index| {
                edge(
                    index / 2,
                    if (index % 2 == 0) == (side > 0.) {
                        1.
                    } else {
                        -1.
                    },
                )
            });
            unsafe {
                rl::DrawTriangleStrip(vertices.as_ptr().cast_mut(), vertices.len() as i32, tint);
            }
        };
        ribbon(0., 16., fade(0xff9220, 0.58));
        ribbon(0., 9., color(YELLOW));
        ribbon(0., 4.1, color(WHITE));
        ribbon(1., 1.8, color(WHITE));
        ribbon(-1.3, 1.9, color(YELLOW));
        let star = |across: f32, down: f32, size: f32| {
            let at = position(across, down);
            for (dx, dy) in [(0.24, -1.), (-0.24, 1.), (-0.85, -0.19), (0.85, 0.19)] {
                let tip = position(across + dx * size, down + dy * size);
                wedge(at, tip, scale * size * 0.23, color(0xffb718));
                wedge(at, tip, scale * size * 0.13, color(WHITE));
            }
        };
        for index in 0..10 {
            let seed = index as f32;
            let (sin, cos) = (seed * 2.4).sin_cos();
            let reach = (0.8 + progress) * ((seed * 0.39).fract() * 61. + 40.);
            let ray = |radius: f32| position(cos * radius, sin * radius);
            wedge(
                ray(29. + progress * 20.),
                ray(reach + 18.),
                (3. + 3. * flare) * scale,
                fade(0xffbd1a, 0.79 * flare),
            );
            wedge(
                ray(29. + progress * 20.),
                ray(reach),
                2.9 * scale,
                fade(WHITE, flare),
            );
            if index % 3 == 0 {
                star(cos * reach, sin * reach, 7. + (seed * 0.73).fract() * 10.);
            }
        }
        star(-24., -24., 21. + flare * 8.);
        star(24., 17., 11.);
        let caption = tour.text("SUN SMASH!", "闪拍扣杀！");
        let anchor = 320. + side * if overhead { -192. } else { 179. };
        let top = if overhead {
            427. + progress * 6.
        } else {
            72. - progress * 8.
        };
        self.bar(anchor - 124., top - 12., 249., 34., color(PEACH));
        self.bar(anchor - 101., top + 24., 200., 6., color(YELLOW));
        self.title(
            caption,
            anchor,
            top,
            if tour.record.cn { 46. } else { 38. },
            YELLOW,
        );
    }

    fn rally(&self, tour: &Tour, camera: rl::Camera3D) {
        if let Some(progress) = tour.cut() {
            self.smash_cut(tour, camera, progress);
            return;
        }
        let game = &tour.game;
        let tr = |en, cn| tour.text(en, cn);
        let fx = &tour.fx;
        if matches!(game.phase, Phase::Rally | Phase::Serve) {
            self.flight(tour, camera);
        }
        let margin = self.ox / self.scale;
        let left = 15. - margin;
        let right = 625. + margin;
        for (side, id) in [tour.hero, tour.cpu].into_iter().enumerate() {
            let px = if side == 0 { left } else { right - 161. };
            self.bar(px, 15., 161., 46., fade(NAVY, 0.96));
            self.bar(px + 6., 19., 7., 37., color(COLORS[id]));
            self.text(tour.name(id), px + 60., 35., 24., WHITE);
            self.bar(
                px + 111.,
                15.,
                50.,
                46.,
                color(if side == 0 { YELLOW } else { WHITE }),
            );
            self.text(&game.score[side].to_string(), px + 136., 36., 34., NAVY);
            if game.server == side {
                unsafe {
                    rl::DrawPoly(
                        self.pos(px + 101., 36.),
                        10,
                        4. * self.scale,
                        0.,
                        color(YELLOW),
                    );
                }
            }
            let energy = game.players[side].energy;
            self.bar(px, 65., 154., 9., color(NAVY));
            if energy > 0.02 {
                self.bar(
                    px + 2.,
                    67.,
                    150. * energy,
                    5.,
                    color(if energy > 0.99 { YELLOW } else { MINT }),
                );
            }
        }
        let win = game.score.contains(&(tour.score_to() - 1));
        self.bar(239., 16., 162., 32., fade(NAVY, 0.89));
        let label = if win {
            tr("MATCH POINT", "赛点").to_string()
        } else if game.rally > 1 {
            format!("{}  {}", tr("RALLY", "回合"), game.rally)
        } else {
            format!("{}  {}", tr("FIRST TO", "目标分数"), tour.score_to())
        };
        self.text(&label, 320., 31., 20., if win { YELLOW } else { WHITE });
        if game.players[0].energy > 0.99 {
            self.bar(left, 78., 140., 24., color(YELLOW));
            self.text(
                &format!("{}  {}", self.button("A"), tr("SMASH!", "闪拍扣杀")),
                left + 70.,
                89.,
                18.,
                NAVY,
            );
        }
        match game.phase {
            Phase::Serve => {
                let serve = game.server == 0;
                let label = if serve {
                    format!("{}   {}", self.button("A"), tr("SERVE", "发球"))
                } else {
                    tr("GET READY", "准备接发").into()
                };
                let top = 293. + (tour.time * 5.).sin() * 2.;
                self.bar(
                    244.,
                    top,
                    152.,
                    34.,
                    color(if serve { YELLOW } else { NAVY }),
                );
                self.text(
                    &label,
                    320.,
                    top + 16.,
                    23.,
                    if serve { NAVY } else { WHITE },
                );
                self.bar(142., 443., 356., 29., fade(NAVY, 0.90));
                self.text(
                    &format!(
                        "{}  {}    {}  {}    X  {}    R  {}",
                        self.button("A"),
                        tr("DRIVE", "平击"),
                        self.button("B"),
                        tr("SLICE", "削球"),
                        tr("LOB", "挑高"),
                        tr("DASH", "冲刺")
                    ),
                    320.,
                    456.,
                    17.,
                    WHITE,
                );
            }
            Phase::Point(winner) => {
                let label = if winner == 0 {
                    tr("YOUR POINT!", "我方得分！")
                } else {
                    tr("RIVAL POINT", "对方得分")
                };
                self.bar(144., 172., 352., 71., fade(NAVY, 0.93));
                self.title(
                    label,
                    320.,
                    204.,
                    44.,
                    if winner == 0 { YELLOW } else { WHITE },
                );
            }
            Phase::Rally => {
                if fx.age < 0.53 && (fx.bright || matches!(fx.shot, Shot::Lob | Shot::Slice)) {
                    let text = match fx.shot {
                        Shot::Super => tr("SUN SMASH!", "闪拍扣杀！"),
                        _ if fx.bright => tr("PERFECT!", "精准！"),
                        Shot::Lob => tr("LOB", "挑高"),
                        _ => tr("SLICE", "削球"),
                    };
                    let px = if fx.last == 0 {
                        left + 76.
                    } else {
                        right - 76.
                    };
                    self.title(
                        text,
                        px,
                        135. - fx.age * 28.,
                        26.,
                        if fx.bright { YELLOW } else { WHITE },
                    );
                }
                let charge = game.players[0].charge;
                if charge > 0.05 {
                    self.bar(left, 437., 99., 15., fade(NAVY, 0.9));
                    self.bar(left + 3., 440., 93. * charge, 9., color(YELLOW));
                }
            }
            _ => (),
        }
    }

    pub fn draw(&mut self, tour: &Tour, camera: rl::Camera3D, width: i32, height: i32) {
        self.width = width as f32;
        self.height = height as f32;
        self.scale = (self.width / 640.).min(self.height / 480.);
        self.ox = (self.width - 640. * self.scale) * 0.5;
        self.oy = (self.height - 480. * self.scale) * 0.5;
        match tour.screen {
            Screen::Home => self.home(tour),
            Screen::Pick | Screen::Rival | Screen::Draw => self.setup(tour),
            Screen::Match => self.rally(tour, camera),
            Screen::Result => self.results(tour),
            _ => self.info(tour),
        }
    }
}
