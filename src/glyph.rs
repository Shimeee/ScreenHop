// The mark: a screen with a small window flying out of its right side.
// Coordinates are in a 16 x 16 grid. Shared by the program and build.rs.

/// Strength (0..1) of the mark at a point of the grid.
fn glyph_at(x: f32, y: f32) -> f32 {
    let inside = |l: f32, t: f32, r: f32, b: f32| x >= l && x < r && y >= t && y < b;

    // the small window, with a thicker title bar
    if inside(10.0, 5.0, 16.0, 11.0) {
        return if inside(11.0, 7.0, 15.0, 10.0) { 0.0 } else { 1.0 };
    }
    // a gap around it, so it reads as being in front
    if inside(9.0, 4.0, 16.0, 12.0) {
        return 0.0;
    }
    // speed lines
    if inside(7.0, 5.0, 8.0, 11.0) {
        return 0.65;
    }
    if inside(5.0, 5.0, 6.0, 11.0) {
        return 0.35;
    }
    // the screen
    if inside(0.0, 2.0, 14.0, 14.0) && !inside(1.0, 3.0, 13.0, 13.0) {
        return 1.0;
    }
    0.0
}

/// Coverage (0..1) of pixel (px, py) when the mark is drawn `size` pixels wide.
pub fn glyph_pixel(px: i32, py: i32, size: i32) -> f32 {
    const N: i32 = 8;
    let mut sum = 0.0;
    for j in 0..N {
        for i in 0..N {
            let x = (px as f32 + (i as f32 + 0.5) / N as f32) * 16.0 / size as f32;
            let y = (py as f32 + (j as f32 + 0.5) / N as f32) * 16.0 / size as f32;
            sum += glyph_at(x, y);
        }
    }
    sum / (N * N) as f32
}
