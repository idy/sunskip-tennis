use crate::{
    courts::Court,
    mesh,
    roster::ROSTER_COUNT,
    scene::Target,
    tennis::{Phase, Shot},
    tour::{Pad, Screen},
    Engine,
};
use raylib_sys as rl;
use std::{ffi::CString, path::Path, time::Instant};

fn snap(engine: &mut Engine, folder: &Path, name: &str, size: (i32, i32)) {
    let (width, height) = size;
    let target = Target::new(width, height);
    let file = folder.join(format!("{name}.png"));
    let output = CString::new(file.to_str().unwrap()).unwrap();
    unsafe {
        let camera = engine.scene.render(&engine.tour, width, height);
        rl::BeginDrawing();
        rl::BeginTextureMode(target.0);
        engine.scene.present(width, height);
        engine.hud.draw(&engine.tour, camera, width, height);
        rl::EndTextureMode();
        rl::EndDrawing();
        let mut image = rl::LoadImageFromTexture(target.0.texture);
        rl::ImageFlipVertical(&mut image);
        assert!(rl::ExportImage(image, output.as_ptr()));
        if name.starts_with("idle") {
            assert!(rl::IsImageValid(image));
            assert_eq!(
                image.format,
                rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32
            );
            let bytes = std::slice::from_raw_parts(
                image.data.cast::<u8>(),
                (image.width * image.height * 4) as usize,
            );
            let pixels = bytes.as_chunks::<4>().0;
            assert_skirt_visible(pixels, name);
        }
        rl::UnloadImage(image);
        let (draws, tris) = mesh::counts();
        println!("{name} {width}x{height} draws/triangles ({draws}, {tris})");
        assert!(
            draws <= 35 && tris <= 22000,
            "scene budget exceeded on {name}: draws={draws} tris={tris}"
        );
    }
}

fn capture(engine: &mut Engine, folder: &Path) {
    std::fs::create_dir_all(folder).unwrap();
    if std::env::var_os("SUNSKIP_LITE").is_some() {
        check_home(engine, folder);
    }
    let standard = (1024, 768);
    engine.tour.record.unlocked_chars = 0xFF;
    engine.tour.time = 1.91;
    for (screen, name) in [
        (Screen::Home, "home"),
        (Screen::Guide, "guide"),
        (Screen::Settings, "settings"),
        (Screen::Pick, "select"),
        (Screen::Rival, "rival"),
        (Screen::CupSelect, "cup_select"),
        (Screen::Draw, "cup"),
        (Screen::Arcade, "arcade"),
        (Screen::Trophy, "trophy"),
    ] {
        engine.tour.go(screen, 0);
        engine.tour.elapsed = 0.52;
        snap(engine, folder, name, standard);
    }
    for index in 0..ROSTER_COUNT {
        engine.tour.hero = index;
        engine.tour.go(Screen::Pick, 0);
        snap(engine, folder, &format!("hero{index}"), (640, 480));
    }
    // Capture all 4 living courts!
    engine.tour.hero = 0;
    engine.tour.cpu = 4;
    engine.tour.level = 1;
    engine.tour.auto = true;
    for (idx, court) in Court::ALL.into_iter().enumerate() {
        engine.tour.court = court;
        engine.tour.doubles = false;
        engine.tour.start();
        for _ in 0..90 {
            engine.step(1. / 60., Pad::default(), true);
        }
        snap(engine, folder, &format!("court{idx}"), (1024, 768));
    }

    // Capture 2v2 Doubles live rally & verify handheld draw/triangle budget!
    engine.tour.court = Court::Bay;
    engine.tour.doubles = true;
    engine.tour.hero = 0;
    engine.tour.cpu = 2;
    engine.tour.start();
    for _ in 0..240 {
        engine.step(1. / 60., Pad::default(), true);
        if engine.tour.game.phase == Phase::Rally && engine.tour.game.rally >= 2 {
            break;
        }
    }
    snap(engine, folder, "doubles", standard);

    // Classic Singles full capture run (serve, rally, cut, smash, point, results)
    engine.tour.doubles = false;
    engine.tour.court = Court::Bay;
    engine.tour.hero = 0;
    engine.tour.cpu = 1;
    engine.tour.level = 1;
    engine.tour.auto = true;
    engine.tour.start();
    snap(engine, folder, "serve", (640, 480));
    let mut rally = false;
    let mut exchanges = 0;
    let mut smash = false;
    let mut cut = false;
    let mut cuts = 0;
    let mut point = false;
    for _tick in 0..30000 {
        engine.step(1. / 60., Pad::default(), true);
        let game = &engine.tour.game;
        if game.phase == Phase::Rally
            && game.rally >= 3
            && engine.tour.fx.age > 0.15
            && engine.tour.fx.age < 0.24
            && engine.tour.fx.last == 0
            && !rally
        {
            snap(engine, folder, "rally", standard);
            snap(engine, folder, "wide", (1280, 720));
            snap(engine, folder, "small", (640, 480));
            rally = true;
        }
        let fx = &engine.tour.fx;
        if exchanges < 4
            && engine.tour.game.score[0] > 0
            && engine.tour.game.score[1] > 0
            && engine.tour.game.rally >= 3
            && fx.last == 0
            && (0.188..0.204).contains(&fx.age)
        {
            exchanges += 1;
            snap(engine, folder, &format!("exchange{exchanges}"), standard);
        }
        let fx = &engine.tour.fx;
        if !cut && fx.shot == Shot::Super && fx.last == 0 && fx.stop > 0. {
            snap(engine, folder, "cut", standard);
            cut = true;
        }
        if engine
            .tour
            .cut()
            .is_some_and(|progress| (0.69..0.76).contains(&progress))
            && cuts < 2
        {
            cuts += 1;
            snap(engine, folder, &format!("impact{cuts}"), standard);
        }
        let fx = &engine.tour.fx;
        if !smash && fx.shot == Shot::Super && fx.last == 0 && (0.065..0.12).contains(&fx.age) {
            snap(engine, folder, "smash", standard);
            smash = true;
        }
        if !point
            && matches!(engine.tour.game.phase, Phase::Point(_))
            && engine.tour.fx.point > 0.39
        {
            snap(engine, folder, "point", standard);
            point = true;
        }
        if engine.tour.screen == Screen::Result {
            if rally && smash {
                engine.step(0.59, Pad::default(), true);
                snap(engine, folder, "results", standard);
                break;
            }
            engine.tour.start();
        }
    }
    assert!(
        cut && smash && rally,
        "demo should reach a rally and a charged smash"
    );
    if std::env::var_os("SUNSKIP_POSES").is_some() {
        pose_checks(engine, folder);
    }
}

fn assert_skirt_visible(pixels: &[[u8; 4]], name: &str) {
    let patch = pixels
        .as_chunks::<640>()
        .0
        .iter()
        .skip(280)
        .take(24)
        .flat_map(|row| &row[455..510]);
    let mut navy = 0;
    let mut white = 0;
    for &[red, green, blue, _] in patch {
        if red < 52 && green < 116 && blue > 61 {
            navy += 1;
        }
        if red > 175 && green > 175 && blue > 175 {
            white += 1;
        }
    }
    assert!(
        navy < 90 && white > 350,
        "Rin's white skirt lost occlusion in {name}: {navy} navy and {white} white pixels"
    );
}

fn check_home(engine: &mut Engine, folder: &Path) {
    for frame in 0..24 {
        let time = frame as f32 * 0.25;
        engine.tour.time = time;
        engine.tour.elapsed = time;
        snap(engine, folder, &format!("idle-{frame:02}"), (640, 480));
    }
}

fn pose_checks(engine: &mut Engine, folder: &Path) {
    let tour = &mut engine.tour;
    tour.doubles = false;
    tour.start();
    tour.game.phase = Phase::Rally;
    tour.fx.last = 0;
    tour.fx.shot = Shot::Super;
    tour.fx.swings[0] = 0.25;
    tour.fx.stop = 0.079;
    tour.fx.age = 0.;
    for hero in 0..ROSTER_COUNT {
        for (index, offset) in [
            [-1.46f32, 0.36, 0.29],
            [0.14, 0.88, -0.91],
            [-0.26, 1.68, -0.3],
            [0.82, 2.31, 0.11],
        ]
        .into_iter()
        .enumerate()
        {
            let tour = &mut engine.tour;
            tour.hero = hero;
            tour.cpu = (hero + 1) % ROSTER_COUNT;
            tour.game.players[0].character = hero;
            tour.game.players[1].character = tour.cpu;
            let player = &mut tour.game.players[0];
            player.x = if index % 2 == 0 { -4.7 } else { 4.3 };
            player.z = if index < 2 { 8.8 } else { 1.64 };
            tour.fx.hands[0] = -offset[0].signum();
            tour.fx.contact = [player.x + offset[0], offset[1], player.z + offset[2]];
            tour.game.ball = tour.fx.contact;
            snap(engine, folder, &format!("pose-{hero}-{index}"), (640, 480));
        }
    }
}

pub fn run(engine: &mut Engine) {
    if let Some(folder) = std::env::var_os("SUNSKIP_CAPTURE") {
        capture(engine, Path::new(&folder));
    }
    if let Ok(length) = std::env::var("SUNSKIP_BENCH") {
        let length: usize = length.parse().unwrap_or(900).max(1);
        for &(label_mode, doubles) in &[("singles", false), ("doubles", true)] {
            let run_len = if doubles {
                (length / 4).max(180)
            } else {
                length
            };
            let mut frames = Vec::with_capacity(run_len);
            let mut work = Vec::with_capacity(run_len);
            let mut draws = 0;
            let mut triangles = 0;
            engine.tour.auto = true;
            engine.tour.doubles = doubles;
            engine.tour.court = Court::Bay;
            engine.tour.start();
            for iteration in 0..run_len + 120 {
                let clock = Instant::now();
                if engine.tour.screen == Screen::Result {
                    engine.tour.start();
                }
                engine.step(1. / 60., Pad::default(), true);
                unsafe {
                    engine.begin_frame(rl::GetScreenWidth(), rl::GetScreenHeight());
                }
                let measured = clock.elapsed().as_secs_f64() * 1000.;
                unsafe {
                    rl::EndDrawing();
                }
                if iteration >= 120 {
                    work.push(measured);
                    frames.push(clock.elapsed().as_secs_f64() * 1000.);
                    draws = draws.max(mesh::counts().0);
                    triangles = triangles.max(mesh::counts().1);
                }
            }
            for (label, mut values) in [("work", work), ("frame", frames)] {
                assert!(
                    draws <= 35 && triangles <= 22000,
                    "scene budget exceeded ({label_mode}): draws={draws} tris={triangles}"
                );
                values.sort_by(f64::total_cmp);
                let percentile = |percent: usize| values[(values.len() - 1) * percent / 100];
                println!(
                    "{label_mode} {run_len} {label} mean={:.3}ms p50={:.3} p95={:.3} p99={:.3} max={:.3} draws<={draws} tris<={triangles}",
                    values.iter().sum::<f64>() / run_len as f64,
                    percentile(50),
                    percentile(95),
                    percentile(99),
                    percentile(100)
                );
            }
        }
    }
}
