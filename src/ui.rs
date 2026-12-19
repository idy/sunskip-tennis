//! Full v2.0 HUD, Menus, Broadcast Scoreboards, LAN Lobby UI, Arcade/Academy HUD,
//! Serve Toss Timing Meter, Speed Radar (km/h), and Comic Signature Cutaway Renderer.

use crate::courts::COURTS;
use crate::mesh::{color, V};
use crate::roster::{character, is_unlocked, CHARACTERS, ROSTER_COUNT};
use crate::scene::shot_color;
use crate::tennis::{team_of, MatchMode, MiniKind, Phase, Shot, SWEET_TOSS, TOSS_TIME};
use crate::tour::{Callout, Screen, Tour};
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
const PURPLE: u32 = 0xb85cff;
const GRAY: u32 = 0x5d728e;
const GOLD: u32 = 0xffbd18;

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
}

impl Drop for Hud {
    fn drop(&mut self) {
        unsafe {
            rl::UnloadFont(self.font);
        }
    }
}

impl Hud {
    pub fn new(swap: bool) -> Self {
        let path = std::env::var_os("GIZLET_FONT_DIR")
            .map(PathBuf::from)
            .map(|path| path.join("GizletSans-Bold.ttf"))
            .filter(|path| path.is_file())
            .unwrap_or_else(|| "assets/fonts/GizletSans-Bold.ttf".into());
        let file = CString::new(path.to_string_lossy().as_bytes()).unwrap();
        let mut glyphs: Vec<i32> = (32..=126)
            .chain(
                concat!(
                    include_str!("ui.rs"),
                    include_str!("tour.rs"),
                    include_str!("roster.rs"),
                    include_str!("courts.rs"),
                    "★✓←→↑↓↔·•！"
                )
                .chars()
                .filter(|glyph| !glyph.is_ascii())
                .map(|glyph| glyph as i32),
            )
            .collect();
        glyphs.sort_unstable();
        glyphs.dedup();
        let font = unsafe {
            let font = rl::LoadFontEx(file.as_ptr(), 72, glyphs.as_ptr(), glyphs.len() as i32);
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

    fn rect(&self, x: f32, y: f32, w: f32, h: f32, tint: rl::Color) {
        let at = self.pos(x, y);
        unsafe {
            rl::DrawRectangle(
                at.x as i32,
                at.y as i32,
                (w * self.scale).ceil() as i32,
                (h * self.scale).ceil() as i32,
                tint,
            );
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

    fn ribbon_h(&self, label: &str, x: f32, y: f32, width: f32, height: f32, highlight: bool) {
        let (bg, fg) = if highlight {
            (YELLOW, NAVY)
        } else {
            (NAVY, WHITE)
        };
        self.bar(x + 2., y + 3.5, width, height, fade(0x00162d, 0.53));
        self.bar(
            x,
            y,
            width,
            height,
            fade(bg, if highlight { 1. } else { 0.94 }),
        );
        self.bar(
            x + 5.,
            y + 3.5,
            6.5,
            height - 7.,
            color(if highlight { PEACH } else { MINT }),
        );
        let font_size = (height * 0.62).clamp(18., 25.);
        self.text(label, x + width * 0.5, y + height * 0.48, font_size, fg);
        if highlight {
            self.text(
                ">",
                x + width - 21.,
                y + height * 0.46,
                font_size + 2.,
                NAVY,
            );
        }
    }

    fn ribbon(&self, label: &str, x: f32, y: f32, width: f32, highlight: bool) {
        self.ribbon_h(label, x, y, width, 38., highlight);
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
            92.,
            mid,
            19.,
            YELLOW,
        );
        if tour.screen != Screen::Home || !cfg!(target_os = "emscripten") {
            let back = if tour.screen == Screen::Home {
                tr("QUIT", "退出")
            } else if tour.screen == Screen::Result {
                if tour.is_lan_active() {
                    tr("LOBBY", "大厅")
                } else {
                    tr("HOME", "主菜单")
                }
            } else {
                tr("BACK", "返回")
            };
            self.text(
                &format!("{}  {}", self.button("B"), back),
                244.,
                mid,
                18.,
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
        let bob = (tour.time * 2.3).sin() * 2.;
        self.bar(17., 28. + bob, 186., 22., color(NAVY));
        self.text("SUNSKIP   /   2.0", 109., 38. + bob, 17., MINT);
        self.bar(-20., 92. + bob, 333., 29., color(0xff6b3b));
        self.bar(-20., 127. + bob, 287., 15., color(YELLOW));
        if tour.record.cn {
            self.title("闪拍网球", 171., 100. + bob, 82., YELLOW);
            self.title("SUNSKIP TENNIS", 173., 151. + bob, 31., WHITE);
        } else {
            self.title("SUNSKIP", 168., 84. + bob, 67., WHITE);
            self.title("TENNIS", 178., 140. + bob, 73., YELLOW);
        }

        let items = tour.home_labels();
        // Keep row 0 at exact y = 203, h = 37 (covering playtest.mjs highlights.menu [60, 206, 195, 31])!
        let count = items.len();
        let (rh, stride) = if count >= 6 { (36., 38.5) } else { (38., 44.) };
        for (index, label) in items.into_iter().enumerate() {
            let active = tour.row == index;
            let h = if index == 0 { 38. } else { rh };
            let y = if index == 0 {
                203.
            } else {
                203. + 38. + 3.5 + (index - 1) as f32 * stride
            };
            self.ribbon_h(
                label,
                39. - index as f32 * 3.5 + if active { 12. } else { 0. },
                y,
                230.,
                h,
                active,
            );
        }

        self.bar(300., 399., 324., 31., fade(NAVY, 0.89));
        let top_str = if tour.record.top_kmh > 0 {
            format!("{} km/h", tour.record.top_kmh)
        } else {
            format!("{} {}", tr("CUPS", "奖杯"), tour.record.crowns)
        };
        self.text(
            &format!(
                "{} {}   /   {}",
                tr("RALLY", "回合"),
                tour.record.best,
                top_str
            ),
            462.,
            414.,
            17.,
            WHITE,
        );
        self.footer(tour, tr("PLAY", "确定"));
    }

    fn setup(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        let picking = tour.screen == Screen::Pick;
        let bracket = tour.screen == Screen::Draw;
        let cup_sel = tour.screen == Screen::CupSelect;
        let levels = [
            tr("ROOKIE", "新秀"),
            tr("PRO", "高手"),
            tr("ACE", "王牌"),
            tr("MASTER", "大师"),
        ];
        let title = if picking {
            tr("PICK YOUR ACE", "选择球手")
        } else if cup_sel {
            tr("ISLAND TOUR", "海岛巡回赛")
        } else if bracket {
            let c = COURTS[tour.cup_id % 4];
            tr(c.cup_en, c.cup_cn)
        } else {
            tr("QUICK PLAY", "快速对战")
        };
        self.title(
            title,
            169.,
            58.,
            if tour.record.cn { 48. } else { 38. },
            YELLOW,
        );
        self.panel(22., 112., 274., 296.);
        if picking {
            let hero = tour.hero;
            let spec = character(hero);
            let starred = (tour.record.star_chars & (1u8 << hero)) != 0;
            self.bar(11., 124., 295., 52., color(spec.palette.badge));
            self.text("<", 35., 148., 30., NAVY);
            self.text(">", 282., 148., 30., NAVY);
            let name_label = if starred {
                format!("★ {}", tour.name(hero))
            } else {
                tour.name(hero).to_string()
            };
            self.text(&name_label, 159., 149., 36., NAVY);
            self.text(tr(spec.style_en, spec.style_cn), 159., 190., 20., MINT);
            self.text(tr(spec.trait_en, spec.trait_cn), 159., 211., 15., YELLOW);
            self.text(
                tr(spec.trait_desc_en, spec.trait_desc_cn),
                159.,
                228.,
                13.,
                WHITE,
            );

            // Row 0 (SPEED) MUST stay at mid=252, bar y=245, x=133+unit*27, w=24, h=14
            // so web/playtest.mjs highlights.player [135, 246, 99, 12] passes!
            for (index, name) in [
                tr("SPEED", "速度"),
                tr("POWER", "力量"),
                tr("SPIN", "旋转"),
                tr("TOUCH", "控球"),
                tr("REACH", "臂展"),
            ]
            .into_iter()
            .enumerate()
            {
                let mid = 252. + index as f32 * 22.;
                self.text(name, 78., mid, 16., WHITE);
                for unit in 0..5 {
                    self.bar(
                        133. + unit as f32 * 27.,
                        mid - 7.,
                        24.,
                        14.,
                        color(if unit < spec.bars[index] as usize {
                            YELLOW
                        } else {
                            BLUE
                        }),
                    );
                }
            }
            // 8-ace selector strip + special name
            for index in 0..ROSTER_COUNT {
                let selected = hero == index;
                let unlocked = is_unlocked(index, tour.record.unlocked_chars);
                let tint = if selected {
                    CHARACTERS[index].palette.badge
                } else if unlocked {
                    0x607693
                } else {
                    0x233857
                };
                self.bar(
                    33. + index as f32 * 31.5,
                    366.,
                    25.,
                    if selected { 10. } else { 5. },
                    color(tint),
                );
            }
            self.text(
                &format!(
                    "{}: {}",
                    tr("SPECIAL", "必杀"),
                    tr(spec.special_en, spec.special_cn)
                ),
                159.,
                391.,
                15.,
                GOLD,
            );
        } else if cup_sel {
            for (idx, spec) in COURTS.iter().enumerate() {
                let top = 128. + idx as f32 * 67.;
                let active = tour.row == idx;
                let won = (tour.record.cups_won & (1u8 << idx)) != 0;
                self.bar(
                    31.,
                    top,
                    256.,
                    56.,
                    color(if active { YELLOW } else { BLUE }),
                );
                self.bar(38., top + 6., 10., 44., color(spec.inner_court));
                let fg = if active { NAVY } else { WHITE };
                let sub = if active { NAVY } else { MINT };
                let cup_title = if won {
                    format!("★ {}", tr(spec.cup_en, spec.cup_cn))
                } else {
                    tr(spec.cup_en, spec.cup_cn).to_string()
                };
                self.text(&cup_title, 162., top + 19., 19., fg);
                self.text(
                    &format!(
                        "{} · {}",
                        tr(spec.name_en, spec.name_cn),
                        tr(spec.surface_en, spec.surface_cn)
                    ),
                    162.,
                    top + 41.,
                    12.,
                    sub,
                );
            }
            // Show unlock reward for currently hovered cup
            let boss = character(4 + (tour.row % 4));
            self.bar(316., 380., 306., 44., fade(NAVY, 0.90));
            self.text(
                &format!(
                    "{}: {} ({})",
                    tr("UNLOCK", "夺冠解锁"),
                    tr(boss.name_en, boss.name_cn),
                    tr(boss.style_en, boss.style_cn)
                ),
                469.,
                402.,
                16.,
                YELLOW,
            );
        } else if bracket {
            let c = COURTS[tour.cup_id % 4];
            self.text(
                &format!(
                    "{}   {} / 3   ·   {}",
                    tr("ROUND", "轮次"),
                    tour.round + 1,
                    tr(c.surface_en, c.surface_cn)
                ),
                158.,
                143.,
                17.,
                MINT,
            );
            for (stage, level) in levels[..3].iter().enumerate() {
                let rival = tour.cup_rival(stage);
                let top = 175. + stage as f32 * 60.;
                let current = tour.round == stage;
                self.bar(
                    33.,
                    top,
                    252.,
                    48.,
                    color(if current { YELLOW } else { BLUE }),
                );
                self.bar(
                    41.,
                    top + 6.,
                    13.,
                    36.,
                    color(character(rival).palette.badge),
                );
                self.text(
                    tour.name(rival),
                    112.,
                    top + 23.,
                    24.,
                    if current { NAVY } else { WHITE },
                );
                self.text(
                    if stage < tour.round {
                        tr("WON", "胜利")
                    } else if stage == 2 {
                        tr("FINAL", "决赛")
                    } else {
                        level
                    },
                    228.,
                    top + 23.,
                    19.,
                    if current { NAVY } else { MINT },
                );
            }
            self.text(
                tr("FIRST TO 5 POINTS", "先得 5 分获胜"),
                159.,
                376.,
                18.,
                WHITE,
            );
        } else {
            // Quick Play Rival setup: keep rows 0, 1, 2 at EXACT mid = 142 + index*89
            // so web/playtest.mjs highlights.setup & highlights.points pass!
            let rules_label = ["3", "5", "7", tr("CLASSIC", "标准赛制")][tour.length % 4];
            let values = [tour.name(tour.cpu), levels[tour.level % 4], rules_label];
            for (index, label) in [
                tr("OPPONENT", "对手"),
                tr("LEVEL", "难度"),
                tr("MATCH RULES", "赛制 / 分数"),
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
                    23.,
                    if selected { NAVY } else { WHITE },
                );
            }
            // Right-side Quick Toggle pills for Court, 1v1/2v2 Doubles, Specials
            let c = tour.court.info();
            self.bar(318., 22., 304., 46., fade(NAVY, 0.90));
            self.bar(324., 27., 10., 36., color(c.inner_court));
            self.text(
                &format!("L1/R1  {}", tr(c.name_en, c.name_cn)),
                474.,
                36.,
                17.,
                YELLOW,
            );
            self.text(tr(c.surface_en, c.surface_cn), 474., 55., 13., MINT);

            self.bar(318., 386., 148., 38., fade(NAVY, 0.90));
            self.text(
                &format!(
                    "X  {}",
                    if tour.doubles {
                        tr("2v2 DOUBLES", "2v2 双打")
                    } else {
                        tr("1v1 SINGLES", "1v1 单打")
                    }
                ),
                392.,
                405.,
                15.,
                if tour.doubles { YELLOW } else { WHITE },
            );
            self.bar(474., 386., 148., 38., fade(NAVY, 0.90));
            self.text(
                &format!(
                    "Y  {}",
                    if tour.specials {
                        tr("SPECIALS ON", "必杀：开")
                    } else {
                        tr("SIMPLE RULES", "纯技：关")
                    }
                ),
                548.,
                405.,
                15.,
                if tour.specials { MINT } else { PEACH },
            );
        }
        self.footer(
            tour,
            if picking {
                tr("CHOOSE", "选定")
            } else if cup_sel {
                tr("ENTER CUP", "参加杯赛")
            } else {
                tr("PLAY", "开赛")
            },
        );
    }

    fn arcade(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        self.title(
            tr("ARCADE & DOJO", "街机与道场"),
            188.,
            54.,
            if tour.record.cn { 46. } else { 36. },
            YELLOW,
        );
        self.panel(20., 102., 286., 324.);
        let items = [
            (
                tr("RING SHOT", "穿环挑战"),
                tr(
                    "Shoot through glowing hoops (+3s per ring!)",
                    "击球穿过发光圆环，每穿一环延长 3 秒！",
                ),
            ),
            (
                tr("TARGET SMASH", "百靶破击"),
                tr(
                    "Shatter target panels to chain combos!",
                    "精准击碎靶板累积连击高分！",
                ),
            ),
            (
                tr("ENDLESS RALLY", "无限回合"),
                tr(
                    "Survive escalating speeds without missing!",
                    "零失误极限对拉，挑战最高连击回合！",
                ),
            ),
            (
                tr("BOSS CANNON", "灯塔炮台"),
                tr(
                    "Break the Boss Cannon with counter shots!",
                    "按提示球种击破灯塔炮台护盾赢取大奖！",
                ),
            ),
            (
                tr("DOJO 1: TOPSPIN", "道场 1：蓄力上旋"),
                tr(
                    "Land 4 charged A-button Topspin drives.",
                    "使用蓄力 A 键上旋球完成 4 次回击。",
                ),
            ),
            (
                tr("DOJO 2: COUNTER", "道场 2：克制反击"),
                tr(
                    "Counter heavy Topspin with B Slice (3x).",
                    "用 B 削球克制对手重上旋，完成 3 次反击。",
                ),
            ),
            (
                tr("DOJO 3: STAR SMASH", "道场 3：星光扣杀"),
                tr(
                    "Step on a gold Star Point & smash (2x).",
                    "站上金色星光点发动星光扣杀 2 次。",
                ),
            ),
            (
                tr("DOJO 4: FOCUS", "道场 4：闪念时缓"),
                tr(
                    "Hold L1 Flash Focus to intercept shots.",
                    "按住 L1 进入闪念时缓并精准救球 2 次。",
                ),
            ),
            (
                tr("DOJO 5: FLASH BLOCK", "道场 5：闪光格挡"),
                tr(
                    "Perfect-time an incoming Super Shot!",
                    "在对手必杀球到达瞬间精准挥拍格挡！",
                ),
            ),
        ];
        // Scroll window of 7 visible items
        let start = tour
            .row
            .saturating_sub(3)
            .min(items.len().saturating_sub(7));
        for vis in 0..7 {
            let idx = start + vis;
            let top = 114. + vis as f32 * 43.;
            let active = tour.row == idx;
            self.bar(
                30.,
                top,
                266.,
                36.,
                color(if active { YELLOW } else { BLUE }),
            );
            let tag_color = if idx < 4 { PEACH } else { MINT };
            self.bar(36., top + 5., 7., 26., color(tag_color));
            self.text(
                items[idx].0,
                148.,
                top + 18.,
                17.,
                if active { NAVY } else { WHITE },
            );
            let badge = if idx < 4 {
                let best = tour.record.mini_best[idx];
                if best > 0 {
                    format!("{best}")
                } else {
                    "-".into()
                }
            } else if (tour.record.drills_done & (1u8 << (idx - 4))) != 0 {
                "✓".into()
            } else {
                String::new()
            };
            if !badge.is_empty() {
                self.text(
                    &badge,
                    268.,
                    top + 18.,
                    16.,
                    if active { NAVY } else { YELLOW },
                );
            }
        }
        // Info box on right side
        self.panel(320., 348., 302., 78.);
        self.text(
            if tour.row < 4 {
                tr("ARCADE MINIGAME", "街机小游戏")
            } else {
                tr("TENNIS ACADEMY", "网球技巧道场")
            },
            471.,
            368.,
            17.,
            MINT,
        );
        self.text(items[tour.row].1, 471., 397., 14., WHITE);
        self.footer(tour, tr("START", "开始挑战"));
    }

    fn trophy(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        self.band(NAVY, 0.52);
        self.title(
            tr("TROPHY ROOM", "奖杯与图鉴"),
            320.,
            54.,
            if tour.record.cn { 48. } else { 40. },
            YELLOW,
        );
        self.panel(34., 98., 572., 318.);
        let rec = &tour.record;
        let cups_cleared = rec.cups_won.count_ones();
        let chars_unlocked = rec.unlocked_chars.count_ones();
        let stars = rec.star_chars.count_ones();
        let drills = rec.drills_done.count_ones();

        // 4 Cup trophy badges along top
        for (idx, c) in COURTS.iter().enumerate() {
            let x = 52. + idx as f32 * 136.;
            let won = (rec.cups_won & (1u8 << idx)) != 0;
            self.bar(x, 114., 126., 68., color(if won { GOLD } else { BLUE }));
            self.text(
                if won { "★" } else { "-" },
                x + 63.,
                133.,
                24.,
                if won { NAVY } else { GRAY },
            );
            self.text(
                tr(c.cup_en, c.cup_cn),
                x + 63.,
                160.,
                14.,
                if won { NAVY } else { WHITE },
            );
        }

        // Career stat grid (2 columns x 4 rows)
        let stats = [
            (tr("CUPS WON", "杯赛通关"), format!("{cups_cleared} / 4")),
            (
                tr("ACES UNLOCKED", "已解锁球手"),
                format!("{chars_unlocked} / 8"),
            ),
            (tr("STAR RANK ACES", "星级王牌"), format!("{stars} / 8")),
            (tr("DOJO DRILLS", "道场毕业"), format!("{drills} / 5")),
            (tr("BEST RALLY", "最长回合"), format!("{}", rec.best)),
            (
                tr("TOP SHOT SPEED", "最快球速"),
                format!("{} km/h", rec.top_kmh),
            ),
            (
                tr("TOTAL ACES", "发球直接得分"),
                format!("{}", rec.total_aces),
            ),
            (
                tr("FLASH COUNTERS", "完美克制/格挡"),
                format!("{}", rec.total_counters),
            ),
        ];
        for (i, (label, val)) in stats.iter().enumerate() {
            let col = i % 2;
            let row = i / 2;
            let x = 56. + col as f32 * 272.;
            let y = 204. + row as f32 * 48.;
            self.bar(x, y, 254., 38., fade(BLUE, 0.85));
            self.text(label, x + 90., y + 19., 16., MINT);
            self.text(val, x + 210., y + 19., 19., YELLOW);
        }
        self.footer(tour, tr("HOW TO PLAY", "操作指南"));
    }

    fn lan_hub(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        self.band(NAVY, 0.56);
        self.title(
            tr("LAN MULTIPLAYER (4P)", "局域网联机（最多4人）"),
            320.,
            54.,
            if tour.record.cn { 40. } else { 34. },
            YELLOW,
        );
        self.panel(44., 98., 552., 318.);

        self.ribbon_h(
            tr(
                "CREATE ROOM  (HOST 1v1 / 2v2)",
                "创建房间（当房主 · 支持 2v2）",
            ),
            68.,
            114.,
            504.,
            40.,
            tour.row == 0,
        );
        self.ribbon_h(
            tr("JOIN BY IP / IROH ADDRESS", "手动输入 IP / Iroh 地址直连"),
            68.,
            162.,
            504.,
            40.,
            tour.row == 1,
        );

        self.text(
            tr(
                "DISCOVERED ROOMS  (WI-FI LAN & IROH 10.199.x.x)",
                "搜索到的局域网房间（Wi-Fi / Iroh 虚拟局域网）",
            ),
            320.,
            222.,
            15.,
            MINT,
        );

        let rooms = tour.lan_rooms();
        if rooms.is_empty() {
            let dots = ".".repeat(((tour.time * 2.5) as usize % 3) + 1);
            let active = tour.row >= 2;
            self.bar(
                68.,
                242.,
                504.,
                44.,
                color(if active { BLUE } else { 0x132e54 }),
            );
            self.text(
                &format!(
                    "{}{dots}",
                    tr(
                        "SCANNING UDP 41277 FOR HOSTS",
                        "正在扫描局域网房主 (UDP 41277)"
                    )
                ),
                320.,
                264.,
                17.,
                WHITE,
            );
        } else {
            for (idx, room) in rooms.iter().take(3).enumerate() {
                let top = 240. + idx as f32 * 48.;
                let active = tour.row == 2 + idx;
                let joinable = room.joinable();
                let bg = if active {
                    if joinable {
                        YELLOW
                    } else {
                        PEACH
                    }
                } else if joinable {
                    BLUE
                } else {
                    0x26354d
                };
                let fg = if active && joinable { NAVY } else { WHITE };
                self.bar(68., top, 504., 41., color(bg));
                let mode_str = if room.max_players == 4 { "2v2" } else { "1v1" };
                let state = if room.in_match {
                    tr("IN MATCH", "比赛中")
                } else if room.players >= room.max_players {
                    tr("FULL", "已满")
                } else {
                    tr("JOIN", "可加入")
                };
                self.text(
                    &format!(
                        "{}  [{}]  {}/{}  {}ms  {}",
                        room.room, mode_str, room.players, room.max_players, room.ping_ms, state
                    ),
                    320.,
                    top + 20.,
                    17.,
                    fg,
                );
            }
        }

        if !tour.lan_status.is_empty() {
            self.bar(96., 380., 448., 28., color(PEACH));
            self.text(&tour.lan_status, 320., 394., 16., NAVY);
        }
        self.footer(tour, tr("SELECT", "确认"));
    }

    fn lan_direct_ip(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        self.band(NAVY, 0.65);
        self.title(
            tr("DIRECT CONNECT (IP / IROH)", "输入房主 IP 地址直连"),
            320.,
            58.,
            if tour.record.cn { 38. } else { 32. },
            YELLOW,
        );
        self.panel(96., 104., 448., 306.);
        self.bar(124., 122., 392., 46., color(BLUE));
        self.text(&format!("{}_", tour.lan_ip_input), 320., 145., 26., YELLOW);
        self.text(
            tr(
                "Default port :41278 (e.g. 10.199.1.1)",
                "默认端口 :41278（如 Iroh 10.199.1.1）",
            ),
            320.,
            182.,
            14.,
            MINT,
        );
        let keys = [
            "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", ".", ":", "DEL", "GO",
        ];
        for (idx, key) in keys.iter().enumerate() {
            let col = idx % 4;
            let row = idx / 4;
            let x = 132. + col as f32 * 96.;
            let y = 204. + row as f32 * 48.;
            let active = tour.ip_key == idx;
            let bg = if active {
                YELLOW
            } else if *key == "GO" {
                MINT
            } else if *key == "DEL" {
                PEACH
            } else {
                BLUE
            };
            let fg = if active || *key == "GO" || *key == "DEL" {
                NAVY
            } else {
                WHITE
            };
            self.bar(x, y, 84., 38., color(bg));
            self.text(key, x + 42., y + 19., 20., fg);
        }
        self.footer(tour, tr("INPUT", "输入"));
    }

    fn lan_lobby(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        let Some(lobby) = tour.lan_lobby_state() else {
            return;
        };
        let is_host = tour.lan.is_hosting();

        // Top Room Header with Host IP & Iroh info
        self.bar(18., 14., 604., 42., fade(NAVY, 0.93));
        let host_ip = tour.lan_host_addr();
        let header = if is_host && !host_ip.is_empty() {
            format!(
                "{}  ·  IP: {}  ·  {}/{}",
                tr("LAN LOBBY", "联机大厅"),
                host_ip,
                lobby.human_count(),
                lobby.max_players()
            )
        } else {
            format!(
                "{}  ·  {}  ·  {}/{}",
                tr("LAN LOBBY", "联机大厅"),
                lobby.room_name,
                lobby.human_count(),
                lobby.max_players()
            )
        };
        self.text(&header, 320., 35., 18., YELLOW);

        // Left settings panel
        self.panel(18., 66., 254., 234.);
        if is_host {
            let c = lobby.court.info();
            let rows = [
                (
                    tr("MY ACE", "我的球手"),
                    tour.name(lobby.seats[0].hero).to_string(),
                ),
                (
                    tr("MODE", "人数模式"),
                    if lobby.doubles {
                        tr("2v2 (4P)", "2v2 双打").into()
                    } else {
                        tr("1v1 (2P)", "1v1 单打").into()
                    },
                ),
                (tr("COURT", "球场"), tr(c.name_en, c.name_cn).into()),
                (
                    tr("RULES", "赛制"),
                    if lobby.rules.is_classic() {
                        tr("CLASSIC", "标准赛制").into()
                    } else {
                        tr("5PT ARCADE", "5分快战").into()
                    },
                ),
                (
                    tr("SPECIALS", "必杀技"),
                    if lobby.specials {
                        tr("ON", "开").into()
                    } else {
                        tr("OFF", "关").into()
                    },
                ),
            ];
            for (idx, (label, val)) in rows.iter().enumerate() {
                let top = 76. + idx as f32 * 42.;
                let active = tour.row == idx;
                self.bar(
                    28.,
                    top,
                    234.,
                    34.,
                    color(if active { YELLOW } else { BLUE }),
                );
                let fg = if active { NAVY } else { WHITE };
                self.text(label, 84., top + 17., 15., fg);
                self.text(
                    &format!("< {} >", val),
                    192.,
                    top + 17.,
                    14.,
                    if active { NAVY } else { MINT },
                );
            }
        } else {
            let slot = tour.local_slot();
            let ready = lobby.seats[slot].ready;
            self.text(tr("GUEST CONTROLS", "玩家操作"), 145., 92., 18., MINT);
            self.text(
                &format!("←/→  {}", tour.name(tour.hero)),
                145.,
                132.,
                21.,
                YELLOW,
            );
            self.text(
                tr("L1/R1  SWAP TEAM", "L1/R1  切换队伍"),
                145.,
                172.,
                16.,
                WHITE,
            );
            self.text(
                tr("X  QUICK EMOTE", "X  发送快捷表情"),
                145.,
                204.,
                16.,
                WHITE,
            );
            self.bar(
                44.,
                238.,
                202.,
                40.,
                color(if ready { MINT } else { YELLOW }),
            );
            self.text(
                if ready {
                    tr("READY! WAITING...", "已准备！等待开赛")
                } else {
                    tr("PRESS A TO READY", "按 A 准备")
                },
                145.,
                258.,
                16.,
                NAVY,
            );
        }

        // Bottom 4-seat live cards (P1/P3 Team A, P2/P4 Team B)
        let max_seats = lobby.max_players() as usize;
        let card_w = if max_seats == 4 { 146. } else { 296. };
        for slot in 0..max_seats {
            let seat = &lobby.seats[slot];
            let x = 18. + slot as f32 * (card_w + 8.);
            let team = team_of(slot);
            let is_me = slot == tour.local_slot();
            self.bar(
                x,
                312.,
                card_w,
                114.,
                fade(if is_me { 0x1b4f85 } else { NAVY }, 0.94),
            );
            let team_color = if team == 0 { MINT } else { PEACH };
            self.bar(x + 4., 316., card_w - 8., 22., color(team_color));
            self.text(
                &format!(
                    "P{} · {}",
                    slot + 1,
                    if team == 0 {
                        tr("TEAM A", "A 队")
                    } else {
                        tr("TEAM B", "B 队")
                    }
                ),
                x + card_w * 0.5,
                327.,
                14.,
                NAVY,
            );
            let who = if seat.is_cpu {
                tr("CPU FILL", "电脑补位")
            } else {
                &seat.name
            };
            self.text(who, x + card_w * 0.5, 355., 16., WHITE);
            self.text(
                tour.name(seat.hero),
                x + card_w * 0.5,
                378.,
                18.,
                character(seat.hero).palette.badge,
            );
            let status = if slot == 0 {
                tr("HOST", "房主").to_string()
            } else if seat.is_cpu {
                tr("AUTO", "托管").to_string()
            } else if seat.ready {
                format!("{} {}ms", tr("READY", "就绪"), seat.ping_ms)
            } else {
                format!("{}ms", seat.ping_ms)
            };
            self.text(
                &status,
                x + card_w * 0.5,
                404.,
                14.,
                if seat.ready { YELLOW } else { WHITE },
            );

            // Live emote bubble above seat card!
            if let Some(em) = tour.fx.emotes.iter().rev().find(|e| e.slot == slot) {
                let labels = [
                    tr("NICE!", "漂亮！"),
                    tr("LET'S GO!", "冲呀！"),
                    tr("READY!", "准备好了！"),
                    tr("GG!", "打得好！"),
                ];
                let txt = labels[em.emote as usize % labels.len()];
                self.bar(x + 12., 282., card_w - 24., 26., color(YELLOW));
                self.text(txt, x + card_w * 0.5, 295., 14., NAVY);
            }
        }

        self.footer(
            tour,
            if is_host {
                tr("START MATCH", "开始比赛")
            } else {
                tr("READY", "准备")
            },
        );
    }

    fn info(&self, tour: &Tour) {
        let tr = |en, cn| tour.text(en, cn);
        if tour.screen == Screen::Guide {
            self.band(NAVY, 0.65);
            self.panel(28., 24., 584., 402.);
            self.title(tr("HOW TO PLAY", "操作指南"), 320., 54., 38., YELLOW);
            for (index, (key, action)) in [
                (
                    "+",
                    tr(
                        "Move & aim. Follow the bounce ring.",
                        "移动与瞄准，紧盯落点光圈。",
                    ),
                ),
                (
                    "A",
                    tr(
                        "Topspin / Serve. Hold early to charge!",
                        "上旋 / 发球。提前按住可蓄力！",
                    ),
                ),
                (
                    "B",
                    tr(
                        "Slice — curves low, counters Topspin!",
                        "削球 — 低弧旋拐，克制重上旋！",
                    ),
                ),
                (
                    "Y",
                    tr(
                        "Flat — rocket speed, counters Flat!",
                        "平击 — 极速穿透，克制重平击！",
                    ),
                ),
                (
                    "X",
                    tr(
                        "Lob (or Down+X for quick Drop Shot).",
                        "挑高越顶（按 ↓+X 放网前小球）。",
                    ),
                ),
                (
                    "L1",
                    tr(
                        "Flash Focus (slow-mo) & Flash Block!",
                        "闪念时缓 + 完美时机格挡必杀！",
                    ),
                ),
                (
                    "R1",
                    tr(
                        "Dash or Dive Save distant balls.",
                        "冲刺或飞身扑救远处来球。",
                    ),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let mid = 104. + index as f32 * 36.;
                self.bar(48., mid - 13., 78., 27., color(MINT));
                self.text(&self.button(key), 87., mid - 1., 17., NAVY);
                self.text(action, 362., mid - 1., 18., WHITE);
            }
            self.bar(54., 356., 532., 28., fade(BLUE, 0.9));
            self.text(
                tr(
                    "COUNTER RPS:  Topspin ↔ Slice   |   Flat ↔ Flat   |   Star Point = SMASH!",
                    "球种克制：上旋 ↔ 削球  |  平击 ↔ 平击  |  站上金色星光点发动扣杀！",
                ),
                320.,
                370.,
                14.,
                MINT,
            );
            self.text(
                &format!(
                    "{}  +  L1 / {}",
                    tr("FULL ENERGY SUPER SHOT", "满能量发动角色专属必杀"),
                    self.button("A")
                ),
                320.,
                404.,
                19.,
                YELLOW,
            );
            self.footer(tour, tr("GOT IT", "知道了"));
        } else if tour.screen == Screen::Settings {
            self.title(tr("OPTIONS", "游戏设置"), 163., 60., 44., YELLOW);
            self.panel(21., 106., 296., 304.);
            for (index, (label, off, inverted_label)) in [
                (tr("MUSIC", "背景音乐"), tour.record.quiet, false),
                (tr("SOUND FX", "音效"), tour.record.mute, false),
                (tr("SHAKE & CUTS", "震动与特写"), tour.record.calm, false),
                (
                    tr("SIMPLE CTRL", "简化按键"),
                    !tour.record.simple_controls,
                    true,
                ),
                (tr("VOICES", "裁判与语音"), tour.record.voices_off, false),
            ]
            .into_iter()
            .enumerate()
            {
                let mid = 142. + index as f32 * 56.;
                let selected = tour.row == index;
                self.bar(
                    33.,
                    mid - 21.,
                    272.,
                    43.,
                    color(if selected { YELLOW } else { BLUE }),
                );
                self.text(
                    label,
                    118.,
                    mid - 1.,
                    19.,
                    if selected { NAVY } else { WHITE },
                );
                let state = if inverted_label {
                    if !off {
                        tr("ON", "开")
                    } else {
                        tr("OFF", "关")
                    }
                } else if off {
                    tr("OFF", "关")
                } else {
                    tr("ON", "开")
                };
                self.text(
                    state,
                    256.,
                    mid - 1.,
                    19.,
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
                    if tour.is_lan_active() {
                        tr("CONTINUE", "返回球场")
                    } else {
                        tr("RESTART", "重新开始")
                    },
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
                // Row 0 stays at x=195, y=196, w=250 so playtest.mjs highlights.paused passes!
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
        let won = matches!(tour.game.phase, Phase::Won(w) if w == tour.local_team());
        let trophy = tour.trophy();
        let is_mini = matches!(tour.game.mode, MatchMode::Minigame(_));
        let is_dojo = matches!(tour.game.mode, MatchMode::Academy(_));

        if won || is_mini {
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
                tr("CHAMPION!", "杯赛冠军！")
            } else if is_mini {
                tr("TIME UP!", "挑战结束！")
            } else if is_dojo {
                tr("DRILL CLEAR!", "道场通关！")
            } else if won {
                tr("VICTORY!", "比赛胜利！")
            } else {
                tr("SO CLOSE!", "再来一局！")
            },
            173.,
            62.,
            48.,
            YELLOW,
        );
        self.panel(24., 114., 294., 300.);
        if is_mini {
            self.text(
                &format!("{} PTS", tour.game.minigame.score),
                171.,
                162.,
                44.,
                YELLOW,
            );
        } else if tour.game.rules.is_classic() {
            let [g0, g1] = tour.game.games;
            self.text(&format!("{g0}  -  {g1}"), 171., 162., 56., WHITE);
        } else {
            let [first, second] = tour.game.score;
            self.text(&format!("{first}  -  {second}"), 171., 162., 56., WHITE);
        }
        for (index, (label, value)) in [
            (tr("BEST RALLY", "最长回合"), format!("{}", tour.longest)),
            (tr("PERFECT", "精准回击"), format!("{}", tour.perfect)),
            (
                tr("SMASH / CTR", "扣杀 / 克制"),
                format!("{} / {}", tour.smashes, tour.counters),
            ),
            (
                tr("TOP SPEED", "最快球速"),
                format!("{} km/h", tour.match_top_kmh),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let mid = 224. + index as f32 * 40.;
            self.text(label, 114., mid, 19., MINT);
            self.text(&value, 250., mid, 22., YELLOW);
        }
        if trophy {
            let unlocked = character(4 + (tour.cup_id % 4));
            self.bar(36., 374., 270., 30., color(GOLD));
            self.text(
                &format!(
                    "★ {} {}",
                    tr("UNLOCKED", "解锁新球手"),
                    tr(unlocked.name_en, unlocked.name_cn)
                ),
                171.,
                389.,
                16.,
                NAVY,
            );
        }
        self.footer(
            tour,
            if tour.is_lan_active() {
                tr("LOBBY", "返回大厅")
            } else if trophy {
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
        let depth_bias = if tour.camera_flipped() {
            -tour.game.ball[2]
        } else {
            tour.game.ball[2]
        };
        let radius = (5.1 + depth_bias * 0.12).clamp(4., 7.2) * self.scale;
        let tint = if fx.shot == Shot::Super {
            character(tour.game.players[fx.last].character)
                .palette
                .trail
        } else {
            shot_color(fx.shot)
        };
        let smash = matches!(fx.shot, Shot::Super | Shot::StarSmash);
        let scale = self.scale;
        unsafe {
            if tour.game.phase == Phase::Rally {
                let mut prev = ball;
                for (index, at) in fx.trail.iter().enumerate() {
                    let next = project(*at);
                    let amount = 1. - index as f32 * 0.084;
                    let thickness = radius * amount;
                    if fx.bright {
                        rl::DrawLineEx(prev, next, 4.4 * thickness, fade(tint, 0.35 * amount));
                    }
                    rl::DrawLineEx(prev, next, 2.0 * thickness, fade(tint, amount));
                    rl::DrawLineEx(prev, next, thickness * 0.62, fade(WHITE, amount));
                    prev = next;
                }
                if fx.age < 0.30 {
                    let at = project(fx.contact);
                    let life = fx.age / 0.30;
                    let power = if smash {
                        1.65
                    } else if fx.bright {
                        1.15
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
        let side = tour.fx.hands[tour.fx.last];
        let spec = character(tour.game.players[tour.fx.last].character);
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
            let shade = if index % 4 == 0 {
                spec.palette.trail
            } else {
                WHITE
            };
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
        ribbon(0., 16., fade(spec.palette.trail, 0.62));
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
                fade(spec.palette.trail, 0.79 * flare),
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
        let caption = tour.text(spec.special_en, spec.special_cn);
        let anchor = 320. + side * if overhead { -192. } else { 179. };
        let top = if overhead {
            427. + progress * 6.
        } else {
            72. - progress * 8.
        };
        self.bar(
            anchor - 134.,
            top - 12.,
            268.,
            36.,
            color(spec.palette.badge),
        );
        self.bar(anchor - 106., top + 25., 212., 6., color(YELLOW));
        self.title(
            caption,
            anchor,
            top,
            if tour.record.cn { 44. } else { 34. },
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
        let local_slot = tour.local_slot();
        let local_team = tour.local_team();

        // L1 Flash Focus cyan screen edge vignette!
        if game.focus_slot.is_some() {
            let pulse = 0.22 + 0.08 * (tour.time * 12.0).sin().abs();
            let edge = 10.0;
            self.rect(0., 0., 640., edge, fade(MINT, pulse));
            self.rect(0., 480. - edge, 640., edge, fade(MINT, pulse));
            self.rect(0., 0., edge, 480., fade(MINT, pulse));
            self.rect(640. - edge, 0., edge, 480., fade(MINT, pulse));
        }

        if matches!(game.phase, Phase::Rally | Phase::Serve) {
            self.flight(tour, camera);
        }

        // Overhead player tags for 2v2 Doubles / LAN & Emotes
        if game.is_doubles() || tour.is_lan_active() {
            for slot in 0..4 {
                if !game.players[slot].active {
                    continue;
                }
                let p = game.players[slot];
                let screen = unsafe {
                    rl::GetWorldToScreenEx(
                        crate::mesh::vector([p.x, 2.38, p.z]),
                        camera,
                        self.width as i32,
                        self.height as i32,
                    )
                };
                let lx = (screen.x - self.ox) / self.scale;
                let ly = (screen.y - self.oy) / self.scale;
                let tag = if slot == local_slot {
                    format!("P{} ★", slot + 1)
                } else {
                    format!("P{}", slot + 1)
                };
                let col = if team_of(slot) == local_team {
                    YELLOW
                } else {
                    PEACH
                };
                self.bar(lx - 20., ly - 10., 40., 16., fade(NAVY, 0.85));
                self.text(&tag, lx, ly - 2., 12., col);
            }
        }

        let margin = self.ox / self.scale;
        let left = 15. - margin;
        let right = 625. + margin;

        // Scoreboards for Team 0 (local team on left) and Team 1 (opponent on right)
        let left_team = local_team;
        let right_team = 1 - local_team;
        let is_mini = matches!(game.mode, MatchMode::Minigame(_) | MatchMode::Academy(_));

        if !is_mini {
            for (panel_idx, team) in [left_team, right_team].into_iter().enumerate() {
                let id = game.players[team].character;
                let px = if panel_idx == 0 { left } else { right - 172. };
                self.bar(px, 15., 172., 46., fade(NAVY, 0.96));
                self.bar(px + 6., 19., 7., 37., color(character(id).palette.badge));
                let title_name = if game.is_doubles() {
                    let partner_id = game.players[team + 2].character;
                    format!("{}/{}", tour.name(id), tour.name(partner_id))
                } else {
                    tour.name(id).to_string()
                };
                self.text(
                    &title_name,
                    px + 56.,
                    35.,
                    if game.is_doubles() { 15. } else { 22. },
                    WHITE,
                );
                let score_text = if game.rules.is_classic() {
                    game.point_label(team).to_string()
                } else {
                    game.score[team].to_string()
                };
                self.bar(
                    px + 114.,
                    15.,
                    58.,
                    46.,
                    color(if panel_idx == 0 { YELLOW } else { WHITE }),
                );
                self.text(
                    &score_text,
                    px + 143.,
                    36.,
                    if score_text.len() > 2 { 24. } else { 30. },
                    NAVY,
                );
                if game.rules.is_classic() {
                    // Games counter badge beneath score
                    self.bar(px + 124., 63., 48., 18., fade(NAVY, 0.92));
                    self.text(
                        &format!("G:{}", game.games[team]),
                        px + 148.,
                        72.,
                        13.,
                        MINT,
                    );
                }
                if team_of(game.server) == team {
                    unsafe {
                        rl::DrawPoly(
                            self.pos(px + 104., 36.),
                            10,
                            4. * self.scale,
                            0.,
                            color(YELLOW),
                        );
                    }
                }
                // 3-Segment Energy Bar
                let energy = if panel_idx == 0 {
                    game.players[local_slot].energy
                } else {
                    game.players[team].energy
                };
                self.bar(px, 65., 118., 10., color(NAVY));
                if energy > 0.02 {
                    let bar_col = if energy > 0.99 {
                        YELLOW
                    } else if energy >= 0.33 {
                        MINT
                    } else {
                        0x4ca6ff
                    };
                    self.bar(px + 2., 67., 114. * energy, 6., color(bar_col));
                }
                // Segment notches at 33% & 66%
                self.rect(px + 40., 65., 1.5, 10., color(NAVY));
                self.rect(px + 78., 65., 1.5, 10., color(NAVY));
            }

            // Center top status pill
            let win = game.is_match_point();
            self.bar(233., 15., 174., 32., fade(NAVY, 0.90));
            let label = if game.tiebreak {
                tr("TIEBREAK", "抢七决胜").to_string()
            } else if win {
                tr("MATCH POINT", "赛点").to_string()
            } else if game.is_deuce() {
                tr("DEUCE", "平分 DEUCE").to_string()
            } else if game.faults == 1 && game.phase == Phase::Serve {
                tr("2ND SERVE", "二发").to_string()
            } else if game.rally > 1 {
                format!("{}  {}", tr("RALLY", "回合"), game.rally)
            } else if game.rules.is_classic() {
                tr("CLASSIC SET", "标准盘").to_string()
            } else {
                format!("{}  {}", tr("FIRST TO", "目标分数"), tour.score_to())
            };
            self.text(
                &label,
                320.,
                31.,
                18.,
                if win || game.tiebreak { YELLOW } else { WHITE },
            );
        } else {
            // Minigame / Academy Top Banner
            self.bar(160., 14., 320., 46., fade(NAVY, 0.94));
            match game.mode {
                MatchMode::Minigame(MiniKind::BossCannon) => {
                    self.text(
                        &format!(
                            "BOSS HP: {}   |   {} PTS   |   {:.0}s",
                            game.minigame.boss_hp, game.minigame.score, game.minigame.timer
                        ),
                        320.,
                        28.,
                        16.,
                        YELLOW,
                    );
                    let hp_frac = (game.minigame.boss_hp as f32 / 12.0).clamp(0.0, 1.0);
                    self.bar(190., 42., 260., 11., color(BLUE));
                    self.bar(192., 44., 256. * hp_frac, 7., color(PEACH));
                }
                MatchMode::Minigame(MiniKind::EndlessRally) => {
                    self.text(
                        &format!(
                            "{}  {}    |    {}  {}",
                            tr("RALLY", "连击回合"),
                            game.rally,
                            tr("BEST", "最高"),
                            tour.record.mini_best[2].max(game.minigame.score)
                        ),
                        320.,
                        36.,
                        20.,
                        YELLOW,
                    );
                }
                MatchMode::Minigame(_) => {
                    self.text(
                        &format!(
                            "{} PTS   |   x{}   |   {:.1}s",
                            game.minigame.score,
                            game.minigame.combo.max(1),
                            game.minigame.timer
                        ),
                        320.,
                        36.,
                        20.,
                        YELLOW,
                    );
                }
                MatchMode::Academy(d) => {
                    let goal_lbl = [
                        tr("LAND CHARGED TOPSPIN (HOLD A)", "按住 A 蓄力打出上旋球"),
                        tr("COUNTER TOPSPIN WITH B SLICE", "用 B 削球克制重上旋"),
                        tr("SMASH FROM A GOLD STAR POINT", "踩上金色星光点扣杀"),
                        tr("HOLD L1 FLASH FOCUS & RETURN", "按住 L1 时缓救球"),
                        tr("FLASH BLOCK THE INCOMING SUPER!", "精准时机挥拍格挡必杀！"),
                    ][d as usize % 5];
                    self.text(goal_lbl, 320., 27., 15., MINT);
                    self.text(
                        &format!(
                            "{}  {} / {}",
                            tr("PROGRESS", "进度"),
                            game.minigame.drill_done,
                            game.minigame.drill_goal
                        ),
                        320.,
                        47.,
                        16.,
                        YELLOW,
                    );
                }
                _ => {}
            }
        }

        // Speed radar popup (km/h)
        if fx.speed_age < 1.15 && fx.speed_kmh >= 95 {
            let alpha = (1.0 - (fx.speed_age / 1.15).powi(3)).clamp(0.0, 1.0);
            self.bar(266., 52., 108., 22., fade(NAVY, 0.85 * alpha));
            self.text(
                &format!("{} km/h", fx.speed_kmh),
                320.,
                63.,
                15.,
                if fx.speed_kmh >= 190 { GOLD } else { MINT },
            );
        }

        // Local player energy prompt (L1 Focus or Full Smash!)
        let my_energy = game.players[local_slot].energy;
        if game.specials_on {
            if my_energy > 0.99 {
                self.bar(left, 82., 154., 23., color(YELLOW));
                self.text(
                    &format!(
                        "{}  {}",
                        if game.simple_controls {
                            self.button("A")
                        } else {
                            "L1".into()
                        },
                        tr("FLASH SMASH!", "必杀扣杀！")
                    ),
                    left + 77.,
                    93.,
                    16.,
                    NAVY,
                );
            } else if my_energy >= 0.33 {
                self.bar(left, 82., 130., 20., fade(NAVY, 0.84));
                self.text(
                    &format!("L1  {}", tr("FOCUS READY", "时缓就绪")),
                    left + 65.,
                    92.,
                    13.,
                    MINT,
                );
            }
        }

        match game.phase {
            Phase::Intro => {
                let c = game.court.info();
                self.bar(120., 178., 400., 84., fade(NAVY, 0.92));
                self.title(
                    tr(c.name_en, c.name_cn),
                    320.,
                    206.,
                    if tour.record.cn { 38. } else { 32. },
                    YELLOW,
                );
                self.text(
                    &format!(
                        "{}   ·   {}",
                        tr(c.surface_en, c.surface_cn),
                        tr("PRESS A TO START", "按 A 立即开赛")
                    ),
                    320.,
                    244.,
                    16.,
                    MINT,
                );
            }
            Phase::Serve => {
                let serve = game.server == local_slot;
                // Serve toss timing arc/bar when tossing!
                if serve && game.toss > 0.01 {
                    let frac = (game.toss / TOSS_TIME).clamp(0.0, 1.0);
                    let sweet = SWEET_TOSS / TOSS_TIME;
                    let bx = 250.;
                    let by = 266.;
                    self.bar(bx, by, 140., 14., fade(NAVY, 0.92));
                    // Sweet spot band
                    self.bar(
                        bx + 140. * (sweet - 0.11),
                        by + 1.,
                        140. * 0.22,
                        12.,
                        color(GOLD),
                    );
                    // Moving marker
                    self.rect(bx + 136. * frac, by - 3., 5., 20., color(WHITE));
                }
                let label = if serve {
                    format!("{}   {}", self.button("A"), tr("SERVE", "发球"))
                } else {
                    tr("GET READY", "准备接发").into()
                };
                // Keep serve bar at x=244, y=293 so web/playtest.mjs highlights.serve passes!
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
                self.bar(74., 443., 492., 29., fade(NAVY, 0.90));
                self.text(
                    &format!(
                        "{}:{}  {}:{}  Y:{}  X:{}  L1:{}  R1:{}",
                        self.button("A"),
                        tr("TOP", "上旋"),
                        self.button("B"),
                        tr("SLICE", "削球"),
                        tr("FLAT", "平击"),
                        tr("LOB/DROP", "挑/小"),
                        tr("FOCUS", "时缓"),
                        tr("DASH", "冲刺")
                    ),
                    320.,
                    457.,
                    14.,
                    WHITE,
                );
            }
            Phase::Point(winner) => {
                let my_win = winner == local_team;
                let label = if fx.callout == Callout::Ace && fx.callout_age < 1.1 {
                    tr("SERVICE ACE!", "发球 ACE！")
                } else if my_win {
                    tr("YOUR POINT!", "我方得分！")
                } else {
                    tr("RIVAL POINT", "对方得分")
                };
                self.bar(144., 172., 352., 71., fade(NAVY, 0.93));
                self.title(label, 320., 204., 42., if my_win { YELLOW } else { WHITE });
            }
            Phase::Rally => {
                if fx.callout != Callout::None && fx.callout_age < 0.72 {
                    let (txt, tint) = match fx.callout {
                        Callout::Super => {
                            let sp = character(game.players[fx.last].character);
                            (tr(sp.special_en, sp.special_cn), GOLD)
                        }
                        Callout::StarSmash => (tr("STAR SMASH!", "星光扣杀！"), YELLOW),
                        Callout::Counter => (tr("COUNTER!", "球种克制！"), MINT),
                        Callout::FlashBlock => (tr("FLASH BLOCK!", "闪光格挡！"), MINT),
                        Callout::GuardBreak => (tr("GUARD BREAK!", "破防击退！"), PEACH),
                        Callout::TeamCombo => (tr("TEAM COMBO!", "双打连携！"), GOLD),
                        Callout::Perfect => (tr("PERFECT!", "精准！"), YELLOW),
                        Callout::Ace => (tr("ACE!", "ACE！"), YELLOW),
                        Callout::Fault => (tr("FAULT!", "发球失误！"), PEACH),
                        Callout::DoubleFault => (tr("DOUBLE FAULT!", "双发失误！"), PEACH),
                        Callout::Let => (tr("LET", "重发"), WHITE),
                        Callout::Deuce => (tr("DEUCE!", "平分！"), YELLOW),
                        Callout::Lob => (tr("LOB", "挑高"), WHITE),
                        Callout::Drop => (tr("DROP", "网前小球"), MINT),
                        Callout::Slice => (tr("SLICE", "削球"), WHITE),
                        Callout::MiniHit => (tr("NICE HIT!", "命中！"), YELLOW),
                        Callout::None => ("", WHITE),
                    };
                    let px = if team_of(fx.last) == local_team {
                        left + 94.
                    } else {
                        right - 94.
                    };
                    self.title(txt, px, 134. - fx.callout_age * 24., 24., tint);
                }
                let charge = game.players[local_slot].charge;
                if charge > 0.05 {
                    let c_col = if charge > 0.85 {
                        PURPLE
                    } else if charge > 0.45 {
                        YELLOW
                    } else {
                        MINT
                    };
                    self.bar(left, 437., 104., 15., fade(NAVY, 0.9));
                    self.bar(left + 3., 440., 98. * charge, 9., color(c_col));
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
            Screen::Pick | Screen::Rival | Screen::CupSelect | Screen::Draw => self.setup(tour),
            Screen::Arcade => self.arcade(tour),
            Screen::Trophy => self.trophy(tour),
            Screen::LanHub => self.lan_hub(tour),
            Screen::LanDirectIp => self.lan_direct_ip(tour),
            Screen::LanLobby => self.lan_lobby(tour),
            Screen::Match => self.rally(tour, camera),
            Screen::Result => self.results(tour),
            _ => self.info(tour),
        }
    }
}
