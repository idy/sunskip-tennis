use raylib_sys as rl;

fn main() {
    unsafe {
        rl::SetConfigFlags(rl::ConfigFlags::FLAG_WINDOW_RESIZABLE as u32);
        rl::InitWindow(960, 720, c"Sunskip Tennis".as_ptr());
        rl::SetTargetFPS(60);
        let mut frames = std::env::var("SUNSKIP_FRAMES").ok().and_then(|value| value.parse().ok()).unwrap_or(i32::MAX);
        while !rl::WindowShouldClose() && frames > 0 {
            rl::BeginDrawing();
            rl::ClearBackground(rl::Color { r: 0, g: 141, b: 154, a: 255 });
            let size = rl::GetScreenHeight() / 12;
            let title = c"SUNSKIP TENNIS".as_ptr();
            rl::DrawText(title, (rl::GetScreenWidth() - rl::MeasureText(title, size)) / 2, (rl::GetScreenHeight() - size) / 2, size, rl::Color { r: 255, g: 239, b: 85, a: 255 });
            rl::EndDrawing();
            frames -= 1;
        }
        rl::CloseWindow();
    }
}
