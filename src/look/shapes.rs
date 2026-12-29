use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, Rect,
    Shader, SpreadMode, Transform,
};

pub const WHITE: [u8; 3] = [0xff, 0xff, 0xff];
pub const DARK: [u8; 3] = [0x0a, 0x0e, 0x13];

pub fn rounded(x: f32, y: f32, width: f32, height: f32, round: f32) -> Option<Path> {
    const KAPPA: f32 = 0.552_284_8;
    let rect = Rect::from_xywh(x, y, width, height)?;
    let round = round.clamp(0.0, width.min(height) / 2.0);
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    let near = round * (1.0 - KAPPA);
    let mut path = PathBuilder::new();
    path.move_to(l + round, t);
    path.line_to(r - round, t);
    path.cubic_to(r - near, t, r, t + near, r, t + round);
    path.line_to(r, b - round);
    path.cubic_to(r, b - near, r - near, b, r - round, b);
    path.line_to(l + round, b);
    path.cubic_to(l + near, b, l, b - near, l, b - round);
    path.line_to(l, t + round);
    path.cubic_to(l, t + near, l + near, t, l + round, t);
    path.close();
    path.finish()
}

pub fn flat([red, green, blue]: [u8; 3]) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, u8::MAX);
    paint
}

pub fn fading(colours: [[u8; 3]; 2], x: f32, y: f32, width: f32, height: f32) -> Paint<'static> {
    let (across, down) = 100_f32.to_radians().sin_cos();
    let down = -down;
    let long = (width * across).abs() + (height * down).abs();
    let (middle_x, middle_y) = (x + width / 2.0, y + height / 2.0);
    let end = |side: f32| {
        Point::from_xy(
            middle_x + across * long / 2.0 * side,
            middle_y + down * long / 2.0 * side,
        )
    };
    let [first, last] = colours.map(|[red, green, blue]| Color::from_rgba8(red, green, blue, 255));
    let stops = vec![GradientStop::new(0.0, first), GradientStop::new(1.0, last)];
    let shader = LinearGradient::new(
        end(-1.0),
        end(1.0),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    );
    Paint {
        shader: shader.unwrap_or(Shader::SolidColor(first)),
        ..Paint::default()
    }
}

pub fn fill(pixmap: &mut Pixmap, path: &Path, paint: &Paint<'_>, x: f32, y: f32) {
    pixmap.fill_path(
        path,
        paint,
        FillRule::Winding,
        Transform::from_translate(x, y),
        None,
    );
}

pub fn glows(pixmap: &mut Pixmap, spread: f32, colour: [u8; 3], strength: f32) {
    let width = pixmap.width() as usize;
    let height = pixmap.height() as usize;
    let mut light: Vec<u32> = pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|&[.., alpha]| u32::from(alpha) * 257)
        .collect();
    let reach = ((((4.0 * spread * spread + 1.0).sqrt()) - 1.0) / 2.0)
        .round()
        .max(0.0) as usize;
    for side in [width, height] {
        for _ in 0..3 {
            light = smeared(&light, side, reach);
        }
        light = turned(&light, side);
    }
    for (dot, light) in pixmap
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(light)
    {
        let alpha = light as f32 / 65535.0 * strength;
        let [red, green, blue] = colour.map(|part| (f32::from(part) * alpha).round() as u8);
        *dot = [red, green, blue, (alpha * 255.0).round() as u8];
    }
}

fn smeared(light: &[u32], width: usize, reach: usize) -> Vec<u32> {
    let share = 2 * reach as u32 + 1;
    let mut out = Vec::with_capacity(light.len());
    for row in light.chunks_exact(width.max(1)) {
        let mut sum: u32 = row.iter().take(reach).sum();
        let after = row.iter().skip(reach).copied().chain(std::iter::repeat(0));
        let before = std::iter::repeat_n(0, reach + 1).chain(row.iter().copied());
        for (new, gone) in after.zip(before).take(row.len()) {
            sum = sum + new - gone;
            out.push(sum / share);
        }
    }
    out
}

fn turned(light: &[u32], width: usize) -> Vec<u32> {
    (0..width)
        .flat_map(|x| light.iter().skip(x).step_by(width.max(1)).copied())
        .collect()
}
