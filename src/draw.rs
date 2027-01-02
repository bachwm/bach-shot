use std::rc::Rc;

use bach_kit::look::{Face, Faces, WHITE, fading, fill, flat, glows, rounded, runs_leftwards};
use bach_kit::window::Dots;
use bach_kit::window::picture::DOT;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke,
    Transform,
};

use crate::colours::Colours;

const GLASS: f32 = 0.95;
const EDGE: f32 = 2.0;
const SPREAD: f32 = 9.0;
const SHINES: f32 = 0.5;
pub const AROUND: f32 = 26.0;
const ICON: f32 = 18.0;
const LINE: f32 = 1.7;

const PILL_HIGH: f32 = 46.0;
const PILL_END: f32 = 24.0;
const PILL_TEXT: f32 = 15.0;
const PILL_GAP: f32 = 9.0;
const PILL_BETWEEN: f32 = 26.0;
const LABEL_HIGH: f32 = 28.0;
const LABEL_END: f32 = 11.0;
const LABEL_TEXT: f32 = 13.0;
const LABEL_ROUND: f32 = 9.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Window,
    Region,
    Monitor,
    Copy,
    Link,
    Pen,
    Cross,
    Arrow,
    Line,
    Box,
    Oval,
    Wave,
    Text,
    Plate,
    Blur,
    Grip,
    Undo,
    Tick,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stamp {
    pub picture: Rc<Pixmap>,
    pub x: i32,
    pub y: i32,
}

impl Stamp {
    pub fn on(&self, (width, height): (u32, u32)) -> Option<Dots> {
        let side = |at: i32, long: u32, whole: u32| {
            let from = at.max(0).cast_unsigned();
            let to = at.saturating_add_unsigned(long).max(0).cast_unsigned();
            let long = to.min(whole).checked_sub(from)?;
            (long > 0).then_some((from, long))
        };
        let (x, across) = side(self.x, self.picture.width(), width)?;
        let (y, down) = side(self.y, self.picture.height(), height)?;
        Some(Dots {
            x,
            y,
            width: across,
            height: down,
        })
    }

    pub fn falls_on(&self, row: &mut [u8], y: u32) {
        let own = i64::from(y) - i64::from(self.y);
        let Some(own) = usize::try_from(own).ok() else {
            return;
        };
        let long = self.picture.width() as usize * DOT;
        let Some(dots) = self.picture.data().chunks_exact(long).nth(own) else {
            return;
        };
        let (left, cut) = if self.x < 0 {
            (0, self.x.unsigned_abs() as usize)
        } else {
            (self.x.unsigned_abs() as usize, 0)
        };
        let under = row.as_chunks_mut::<DOT>().0.iter_mut().skip(left);
        let over = dots.as_chunks::<DOT>().0.iter().skip(cut);
        for (under, [red, green, blue, alpha]) in under.zip(over) {
            let rest = u32::from(u8::MAX - alpha);
            for (part, colour) in under.iter_mut().zip([blue, green, red]) {
                let through = (u32::from(*part) * rest + 127) / 255;
                *part = colour.saturating_add(through as u8);
            }
        }
    }
}

pub struct Look {
    pub faces: Faces,
    pub colours: Colours,
}

impl Look {
    pub fn new(colours: Colours) -> Option<Self> {
        let faces = Faces::built_in()?;
        Some(Self { faces, colours })
    }
}

pub struct Canvas {
    pixmap: Pixmap,
    unit: f32,
    colours: Colours,
}

impl Canvas {
    pub fn new(width: f32, height: f32, unit: f32, colours: Colours) -> Option<Self> {
        let dots = |side: f32| (side * unit).round().max(1.0) as u32;
        Some(Self {
            pixmap: Pixmap::new(dots(width), dots(height))?,
            unit,
            colours,
        })
    }

    fn edge(&self) -> [[u8; 3]; 2] {
        [self.colours.accent, self.colours.accent_end]
    }

    pub fn lays(&mut self, under: &Pixmap) {
        let paint = PixmapPaint::default();
        let nowhere = Transform::identity();
        self.pixmap
            .draw_pixmap(0, 0, under.as_ref(), &paint, nowhere, None);
    }

    pub fn done(self) -> Pixmap {
        self.pixmap
    }

    fn scaled(&self) -> Transform {
        Transform::from_scale(self.unit, self.unit)
    }

    fn fills(&mut self, path: &Path, paint: &Paint<'_>) {
        let scaled = self.scaled();
        self.pixmap
            .fill_path(path, paint, FillRule::Winding, scaled, None);
    }

    pub fn boxed(&mut self, [x, y, width, height]: [f32; 4], round: f32, seen: f32) {
        if let Some(path) = rounded(x, y, width, height, round) {
            let mut paint = flat(self.colours.text);
            paint.shader.apply_opacity(seen);
            self.fills(&path, &paint);
        }
    }

    pub fn glass(&mut self, [x, y, width, height]: [f32; 4], round: f32) {
        let Some(path) = rounded(x, y, width, height, round) else {
            return;
        };
        let unit = self.unit;
        let around = Pixmap::new(self.pixmap.width(), self.pixmap.height());
        if let (Some(mut light), Some(path)) = (around, path.clone().transform(self.scaled())) {
            fill(&mut light, &path, &flat(WHITE), 0.0, 0.0);
            glows(&mut light, SPREAD * unit, self.colours.glow, SHINES);
            self.lays(&light);
        }
        self.fills(&path, &fading(self.edge(), x, y, width, height));
        let inner = rounded(
            x + EDGE,
            y + EDGE,
            width - 2.0 * EDGE,
            height - 2.0 * EDGE,
            round - EDGE,
        );
        if let Some(inner) = inner {
            let mut glass = flat(self.colours.background);
            glass.shader.apply_opacity(GLASS);
            self.fills(&inner, &glass);
        }
    }

    pub fn bright(&mut self, [x, y, width, height]: [f32; 4], round: f32) {
        if let Some(path) = rounded(x, y, width, height, round) {
            self.fills(&path, &fading(self.edge(), x, y, width, height));
        }
    }

    pub fn coloured(&mut self, [x, y, width, height]: [f32; 4], round: f32, colour: [u8; 3]) {
        if let Some(path) = rounded(x, y, width, height, round) {
            self.fills(&path, &flat(colour));
        }
    }

    pub fn stroke(&mut self, from: (f32, f32), to: (f32, f32), wide: f32, ink: [u8; 3]) {
        let stroke = Stroke {
            width: wide,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        if let Some(path) = open(&[from, to], false) {
            let scaled = self.scaled();
            self.pixmap
                .stroke_path(&path, &flat(ink), &stroke, scaled, None);
        }
    }

    pub fn plain(&mut self, [x, y, width, height]: [f32; 4], round: f32) {
        if let Some(path) = rounded(x, y, width, height, round) {
            let mut paint = flat(self.colours.background);
            paint.shader.apply_opacity(GLASS);
            self.fills(&path, &paint);
        }
    }

    pub fn writes(&mut self, face: &Face, text: &str, size: f32, at: (f32, f32), ink: [u8; 3]) {
        let line = face.line(text, size * self.unit, 0.0);
        if let Some(path) = line.path {
            let (x, y) = (at.0 * self.unit, at.1 * self.unit);
            fill(&mut self.pixmap, &path, &flat(ink), x, y);
        }
    }

    pub fn shows(&mut self, picture: &Pixmap, [x, y, width, height]: [f32; 4], round: f32) {
        let unit = self.unit;
        let left = (x + width / 2.0) * unit - picture.width() as f32 / 2.0;
        let top = (y + height / 2.0) * unit - picture.height() as f32 / 2.0;
        let mask = Mask::new(self.pixmap.width(), self.pixmap.height()).and_then(|mut mask| {
            let path = rounded(x, y, width, height, round)?;
            mask.fill_path(&path, FillRule::Winding, true, self.scaled());
            Some(mask)
        });
        self.pixmap.draw_pixmap(
            left.round() as i32,
            top.round() as i32,
            picture.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            mask.as_ref(),
        );
    }

    pub fn sign(&mut self, icon: Icon, at: (f32, f32), ink: [u8; 3]) {
        self.sign_of(icon, at, ICON, ink);
    }

    pub fn sign_of(&mut self, icon: Icon, (x, y): (f32, f32), side: f32, ink: [u8; 3]) {
        let stroke = Stroke {
            width: LINE,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let share = side / ICON;
        let at = self.scaled().pre_translate(x, y).pre_scale(share, share);
        for path in lines(icon) {
            self.pixmap
                .stroke_path(&path, &flat(ink), &stroke, at, None);
        }
    }
}

fn open(points: &[(f32, f32)], closed: bool) -> Option<Path> {
    let mut path = PathBuilder::new();
    let (first, rest) = points.split_first()?;
    path.move_to(first.0, first.1);
    for point in rest {
        path.line_to(point.0, point.1);
    }
    if closed {
        path.close();
    }
    path.finish()
}

fn oval(x: f32, y: f32, width: f32, height: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.push_oval(Rect::from_xywh(x, y, width, height)?);
    path.finish()
}

fn waves() -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(2.0, 12.0);
    path.cubic_to(4.2, 5.2, 6.5, 3.8, 7.6, 5.2);
    path.cubic_to(8.8, 6.8, 6.0, 12.0, 8.2, 12.0);
    path.cubic_to(10.5, 12.0, 11.2, 7.5, 12.8, 7.5);
    path.cubic_to(14.2, 7.5, 13.4, 11.2, 15.8, 11.2);
    path.finish()
}

fn turns_back() -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(3.0, 6.5);
    path.line_to(10.5, 6.5);
    path.cubic_to(13.1, 6.5, 15.2, 8.4, 15.2, 10.9);
    path.cubic_to(15.2, 13.4, 13.1, 15.3, 10.5, 15.3);
    path.line_to(8.5, 15.3);
    path.finish()
}

fn points(across: u8, down: u8, (left, top): (f32, f32), apart: f32) -> Vec<Option<Path>> {
    let row = |y: u8| (0..across).map(move |x| (f32::from(x), f32::from(y)));
    let each = (0..down).flat_map(row);
    let at = each.map(|(x, y)| (left + apart * x, top + apart * y));
    at.map(|(x, y)| rounded(x - 0.6, y - 0.6, 1.2, 1.2, 0.6))
        .collect()
}

fn lines(icon: Icon) -> Vec<Path> {
    let line = |points: &[(f32, f32)]| open(points, false);
    let all = match icon {
        Icon::Window => vec![
            rounded(2.0, 3.0, 14.0, 12.0, 2.5),
            line(&[(2.5, 7.0), (15.5, 7.0)]),
        ],
        Icon::Region => vec![
            line(&[(2.0, 6.0), (2.0, 2.0), (6.0, 2.0)]),
            line(&[(12.0, 2.0), (16.0, 2.0), (16.0, 6.0)]),
            line(&[(16.0, 12.0), (16.0, 16.0), (12.0, 16.0)]),
            line(&[(6.0, 16.0), (2.0, 16.0), (2.0, 12.0)]),
            line(&[(9.0, 6.5), (9.0, 11.5)]),
            line(&[(6.5, 9.0), (11.5, 9.0)]),
        ],
        Icon::Monitor => vec![
            rounded(1.5, 2.5, 15.0, 10.0, 2.0),
            line(&[(6.0, 15.8), (12.0, 15.8)]),
            line(&[(9.0, 12.5), (9.0, 15.8)]),
        ],
        Icon::Copy => vec![
            rounded(6.0, 6.0, 10.0, 10.0, 2.0),
            line(&[
                (12.0, 3.0),
                (12.0, 2.0),
                (2.0, 2.0),
                (2.0, 12.0),
                (3.0, 12.0),
            ]),
        ],
        Icon::Link => vec![
            line(&[
                (7.0, 5.0),
                (9.5, 2.5),
                (13.0, 2.0),
                (16.0, 5.0),
                (15.5, 8.5),
                (13.0, 11.0),
            ]),
            line(&[
                (11.0, 13.0),
                (8.5, 15.5),
                (5.0, 16.0),
                (2.0, 13.0),
                (2.5, 9.5),
                (5.0, 7.0),
            ]),
            line(&[(6.5, 11.5), (11.5, 6.5)]),
        ],
        Icon::Pen => vec![open(
            &[
                (2.5, 15.5),
                (3.5, 11.5),
                (12.5, 2.5),
                (15.5, 5.5),
                (6.5, 14.5),
            ],
            true,
        )],
        Icon::Arrow => vec![
            line(&[(3.5, 14.5), (14.5, 3.5)]),
            line(&[(7.5, 3.5), (14.5, 3.5), (14.5, 10.5)]),
        ],
        Icon::Box => vec![rounded(2.5, 3.5, 13.0, 11.0, 2.0)],
        Icon::Line => vec![line(&[(3.5, 14.5), (14.5, 3.5)])],
        Icon::Oval => vec![oval(1.5, 4.0, 15.0, 10.0)],
        Icon::Wave => vec![waves()],
        Icon::Text => vec![
            line(&[(3.5, 5.5), (3.5, 3.5), (14.5, 3.5), (14.5, 5.5)]),
            line(&[(9.0, 3.5), (9.0, 14.5)]),
            line(&[(6.5, 14.5), (11.5, 14.5)]),
        ],
        Icon::Plate => vec![
            rounded(1.5, 2.5, 15.0, 13.0, 3.0),
            line(&[(6.0, 12.5), (9.0, 5.5), (12.0, 12.5)]),
            line(&[(7.0, 10.2), (11.0, 10.2)]),
        ],
        Icon::Blur => points(4, 3, (3.0, 5.0), 4.0),
        Icon::Grip => points(2, 3, (6.5, 4.0), 5.0),
        Icon::Undo => vec![line(&[(6.5, 3.0), (3.0, 6.5), (6.5, 10.0)]), turns_back()],
        Icon::Tick => vec![line(&[(3.5, 9.5), (7.0, 13.0), (14.5, 5.0)])],
        Icon::Cross => vec![
            line(&[(4.5, 4.5), (13.5, 13.5)]),
            line(&[(13.5, 4.5), (4.5, 13.5)]),
        ],
    };
    all.into_iter().flatten().collect()
}

pub const ICON_SIDE: f32 = ICON;

pub fn pill(look: &Look, parts: &[(Option<Icon>, String)], unit: f32) -> Option<Pixmap> {
    let (face, colours) = (&look.faces.medium, look.colours);
    let wide = |(icon, text): &(Option<Icon>, String)| {
        let sign = if icon.is_some() { ICON + PILL_GAP } else { 0.0 };
        sign + face.width(text, PILL_TEXT)
    };
    let between = PILL_BETWEEN * parts.len().saturating_sub(1) as f32;
    let width = parts.iter().map(wide).sum::<f32>() + between + 2.0 * PILL_END;
    let whole = (width + 2.0 * AROUND, PILL_HIGH + 2.0 * AROUND);
    let mut canvas = Canvas::new(whole.0, whole.1, unit, colours)?;
    canvas.glass([AROUND, AROUND, width, PILL_HIGH], PILL_HIGH / 2.0);
    let leftwards = parts.iter().any(|(_, text)| runs_leftwards(text));
    let placed = |x: f32, long: f32| if leftwards { whole.0 - x - long } else { x };
    let mut x = AROUND + PILL_END;
    for part in parts {
        let ink = if part.0.is_some() {
            colours.text
        } else {
            colours.quiet_text
        };
        let long = wide(part);
        let mut text_at = x;
        if let Some(icon) = part.0 {
            let y = AROUND + (PILL_HIGH - ICON) / 2.0;
            canvas.sign(icon, (placed(x, ICON), y), ink);
            text_at += ICON + PILL_GAP;
        }
        let y = AROUND + face.baseline(PILL_TEXT, PILL_HIGH);
        let left = placed(text_at, face.width(&part.1, PILL_TEXT));
        canvas.writes(face, &part.1, PILL_TEXT, (left, y), ink);
        x += long + PILL_BETWEEN;
    }
    Some(canvas.done())
}

pub fn label(look: &Look, text: &str, unit: f32) -> Option<Pixmap> {
    let (face, colours) = (&look.faces.medium, look.colours);
    let width = face.width(text, LABEL_TEXT) + 2.0 * LABEL_END;
    let mut canvas = Canvas::new(width, LABEL_HIGH, unit, colours)?;
    canvas.plain([0.0, 0.0, width, LABEL_HIGH], LABEL_ROUND);
    let y = face.baseline(LABEL_TEXT, LABEL_HIGH);
    canvas.writes(face, text, LABEL_TEXT, (LABEL_END, y), colours.text);
    Some(canvas.done())
}
