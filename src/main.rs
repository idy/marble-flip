fn main() {
    use raylib_sys as rl;
    unsafe {
        rl::SetConfigFlags(rl::ConfigFlags::FLAG_WINDOW_RESIZABLE as u32);
        rl::InitWindow(960, 720, c"Marble Flip".as_ptr());
        if !rl::IsWindowReady() {
            return;
        }
        rl::SetTargetFPS(60);
        while !rl::WindowShouldClose() {
            rl::BeginDrawing();
            rl::ClearBackground(rl::Color {
                r: 25,
                g: 29,
                b: 49,
                a: 255,
            });
            rl::DrawCircle(
                rl::GetScreenWidth() / 2,
                rl::GetScreenHeight() / 2,
                rl::GetScreenHeight() as f32 / 8.,
                rl::Color {
                    r: 255,
                    g: 118,
                    b: 102,
                    a: 255,
                },
            );
            rl::EndDrawing();
            if std::env::var_os("MARBLE_SMOKE").is_some() {
                break;
            }
        }
        rl::CloseWindow();
    }
}
