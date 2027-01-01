use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

use bach_kit::look::{DARK, Faces, WHITE, flat, rounded};
use bach_kit::window::Dots;
use bach_kit::window::picture::DOT;
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Rect, Stroke, StrokeDash,
    Transform,
};

const ROUND: f32 = 6.0;
const HEAD: f32 = 12.0;
const HEAD_WIDER: f32 = 2.0;
const SHADE: f32 = 0.3;
const SHADE_WIDER: f32 = 3.0;
const LABEL_HIGH: f32 = 36.0 / 22.0;
const LABEL_END: f32 = 0.5;
const LABEL_ROUND: f32 = 0.4;
const RIM: f32 = 3.0;
const RIM_SHADE: f32 = 0.45;
const CARET: f32 = 2.0;
const CARET_HIGH: f32 = 1.1;
const FRAME: f32 = 2.0;
const DASH: f32 = 7.0;
const TILE: f32 = 10.0;
const MIST: [f32; 3] = [118.0, 110.0, 104.0];
const SHADES: u64 = 48;
const SLIPS: f32 = 8.0;

pub type Spot = (f32, f32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Arrow,
    Line,
    Box,
    Oval,
    Pen,
    Text,
    Blur,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ink {
    Red,
    Yellow,
    Green,
    White,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wide {
    Thin,
    Medium,
    Thick,
    Thickest,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    Arrow(Spot, Spot),
    Line(Spot, Spot),
    Box(Spot, Spot),
    Oval(Spot, Spot),
    Pen(Vec<Spot>),
    Text(Spot, String),
    Blur(Spot, Spot),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub shape: Shape,
    pub ink: Ink,
    pub size: f32,
    pub plate: bool,
}

#[derive(Clone, Copy)]
pub struct Look<'a> {
    pub faces: &'a Faces,
    pub unit: f32,
}

impl Tool {
    pub const ALL: [Self; 7] = [
        Self::Arrow,
        Self::Line,
        Self::Box,
        Self::Oval,
        Self::Pen,
        Self::Text,
        Self::Blur,
    ];

    pub fn key(self) -> char {
        match self {
            Self::Arrow => 'a',
            Self::Line => 'l',
            Self::Box => 'b',
            Self::Oval => 'e',
            Self::Pen => 'p',
            Self::Text => 't',
            Self::Blur => 'x',
        }
    }
}

impl Ink {
    pub const ALL: [Self; 4] = [Self::Red, Self::Yellow, Self::Green, Self::White];

    pub fn key(self) -> char {
        match self {
            Self::Red => '1',
            Self::Yellow => '2',
            Self::Green => '3',
            Self::White => '4',
        }
    }

    pub fn colour(self) -> [u8; 3] {
        match self {
            Self::Red => [0xff, 0x4d, 0x5e],
            Self::Yellow => [0xff, 0xd2, 0x3f],
            Self::Green => [0x1c, 0xe0, 0xb8],
            Self::White => WHITE,
        }
    }

    fn written_on(self) -> [u8; 3] {
        if self == Self::Red { WHITE } else { DARK }
    }
}

impl Wide {
    pub const ALL: [Self; 4] = [Self::Thin, Self::Medium, Self::Thick, Self::Thickest];

    pub fn line(self) -> f32 {
        match self {
            Self::Thin => 2.5,
            Self::Medium => 5.0,
            Self::Thick => 9.0,
            Self::Thickest => 15.0,
        }
    }

    pub fn letters(self) -> f32 {
        match self {
            Self::Thin => 16.0,
            Self::Medium => 22.0,
            Self::Thick => 32.0,
            Self::Thickest => 46.0,
        }
    }

    pub fn thinner(self) -> Self {
        match self {
            Self::Thin | Self::Medium => Self::Thin,
            Self::Thick => Self::Medium,
            Self::Thickest => Self::Thick,
        }
    }

    pub fn wider(self) -> Self {
        match self {
            Self::Thin => Self::Medium,
            Self::Medium => Self::Thick,
            Self::Thick | Self::Thickest => Self::Thickest,
        }
    }
}

fn as_kept([red, green, blue]: [u8; 3]) -> Paint<'static> {
    flat([blue, green, red])
}

fn shade(share: f32) -> Paint<'static> {
    let mut paint = flat([0, 0, 0]);
    paint.shader.apply_opacity(share);
    paint
}

pub fn between(from: Spot, to: Spot) -> [f32; 4] {
    let (x, y) = (from.0.min(to.0), from.1.min(to.1));
    [x, y, (from.0 - to.0).abs(), (from.1 - to.1).abs()]
}

fn wider([x, y, width, height]: [f32; 4], by: f32) -> [f32; 4] {
    [x - by, y - by, width + 2.0 * by, height + 2.0 * by]
}

fn joined(points: &[Spot], closed: bool) -> Option<Path> {
    let (first, rest) = points.split_first()?;
    let mut path = PathBuilder::new();
    path.move_to(first.0, first.1);
    for point in rest {
        path.line_to(point.0, point.1);
    }
    if closed {
        path.close();
    }
    path.finish()
}

pub(crate) fn head(size: f32) -> f32 {
    HEAD + HEAD_WIDER * size
}

pub(crate) fn arrow(from: Spot, to: Spot, high: f32) -> (Spot, [Spot; 3]) {
    let long = (to.0 - from.0).hypot(to.1 - from.1).max(0.1);
    let along = ((to.0 - from.0) / long, (to.1 - from.1) / long);
    let head = high.min(long * 0.6);
    let at = |back: f32, side: f32| {
        let x = to.0 - along.0 * back - along.1 * side;
        (x, to.1 - along.1 * back + along.0 * side)
    };
    let sides = [at(head, head * 0.5), to, at(head, -head * 0.5)];
    (at(head, 0.0), sides)
}

pub(crate) fn bends(points: &[Spot]) -> impl Iterator<Item = [Spot; 3]> {
    let mut from = points.first().copied().unwrap_or_default();
    let nexts = points.iter().skip(1).chain(points.last());
    points.iter().zip(nexts).map(move |(by, next)| {
        let to = (by.0.midpoint(next.0), by.1.midpoint(next.1));
        [std::mem::replace(&mut from, to), *by, to]
    })
}

fn curve(points: &[Spot]) -> Option<Path> {
    let (first, last) = points.first().zip(points.last())?;
    let mut path = PathBuilder::new();
    path.move_to(first.0, first.1);
    for [_, by, to] in bends(points) {
        path.quad_to(by.0, by.1, to.0, to.1);
    }
    path.line_to(last.0 + 0.01, last.1);
    path.finish()
}

fn oval([x, y, width, height]: [f32; 4]) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.push_oval(Rect::from_xywh(x, y, width, height)?);
    path.finish()
}

fn whole([x, y, width, height]: [f32; 4], (across, down): (u32, u32)) -> Option<Dots> {
    let side = |from: f32, long: f32, whole: u32| {
        let begins = from.floor().max(0.0) as u32;
        let ends = ((from + long).ceil().max(0.0) as u32).min(whole);
        ends.checked_sub(begins)
            .filter(|long| *long > 0)
            .map(|long| (begins, long))
    };
    let (x, width) = side(x, width, across)?;
    let (y, height) = side(y, height, down)?;
    Some(Dots {
        x,
        y,
        width,
        height,
    })
}

impl Look<'_> {
    pub fn label(&self, text: &str, size: f32) -> (f32, f32) {
        let size = size * self.unit;
        let wide = self.faces.medium.width(text, size) + 2.0 * LABEL_END * size;
        (wide, LABEL_HIGH * size)
    }
}

impl Piece {
    pub fn is_nothing(&self, unit: f32) -> bool {
        match &self.shape {
            Shape::Pen(points) => points.is_empty(),
            Shape::Text(_, text) => text.trim().is_empty(),
            Shape::Arrow(from, to)
            | Shape::Line(from, to)
            | Shape::Box(from, to)
            | Shape::Oval(from, to)
            | Shape::Blur(from, to) => {
                let [.., width, height] = between(*from, *to);
                let needs_both = matches!(self.shape, Shape::Blur(..) | Shape::Oval(..));
                let is_flat = needs_both && width.min(height) < 1.0;
                is_flat || width + height < SLIPS * unit
            }
        }
    }

    pub fn bounds(&self, look: Look<'_>) -> [f32; 4] {
        match &self.shape {
            Shape::Arrow(from, to)
            | Shape::Line(from, to)
            | Shape::Box(from, to)
            | Shape::Oval(from, to)
            | Shape::Blur(from, to) => between(*from, *to),
            Shape::Pen(points) => {
                let first = points.first().copied().unwrap_or_default();
                let low = |one: Spot, other: &Spot| (one.0.min(other.0), one.1.min(other.1));
                let high = |one: Spot, other: &Spot| (one.0.max(other.0), one.1.max(other.1));
                let from = points.iter().fold(first, low);
                between(from, points.iter().fold(first, high))
            }
            Shape::Text(at, text) => {
                let (wide, high) = look.label(text, self.size);
                [at.0, at.1, wide, high]
            }
        }
    }

    pub fn covers(&self, look: Look<'_>, size: (u32, u32)) -> Option<Dots> {
        let beside = match &self.shape {
            Shape::Arrow(..) => head(self.size),
            Shape::Text(..) => SHADE_WIDER,
            Shape::Blur(..) => FRAME,
            _ => self.size + SHADE_WIDER,
        };
        whole(wider(self.bounds(look), beside * look.unit), size)
    }

    fn strokes(&self, onto: &mut Pixmap, path: &Path, unit: f32, moved: Transform) {
        let line = |width: f32| Stroke {
            width: width * unit,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        let below = moved.pre_translate(0.0, unit);
        let wider = line(self.size + SHADE_WIDER);
        onto.stroke_path(path, &shade(SHADE), &wider, below, None);
        onto.stroke_path(
            path,
            &as_kept(self.ink.colour()),
            &line(self.size),
            moved,
            None,
        );
    }

    pub fn paint(&self, onto: &mut Pixmap, (left, top): (u32, u32), look: Look<'_>, live: bool) {
        let unit = look.unit;
        let corner = (left as f32, top as f32);
        let moved = Transform::from_translate(-corner.0, -corner.1);
        let line = match &self.shape {
            Shape::Arrow(from, to) => {
                let (neck, sides) = arrow(*from, *to, head(self.size) * unit);
                let shaft = joined(&[*from, neck], false);
                let head = joined(&sides, true);
                for path in [&shaft, &head].into_iter().flatten() {
                    self.strokes(onto, path, unit, moved);
                }
                let paint = as_kept(self.ink.colour());
                if let Some(head) = &head {
                    onto.fill_path(head, &paint, FillRule::Winding, moved, None);
                }
                if let Some(shaft) = &shaft {
                    let line = Stroke {
                        width: self.size * unit,
                        line_cap: LineCap::Round,
                        ..Stroke::default()
                    };
                    onto.stroke_path(shaft, &paint, &line, moved, None);
                }
                return;
            }
            Shape::Text(at, text) => {
                let at = (at.0 - corner.0, at.1 - corner.1);
                self.writes(onto, at, text, look, live);
                return;
            }
            Shape::Blur(from, to) => {
                let [x, y, width, height] = between(*from, *to);
                hides(onto, [x, y, width, height], (left, top), unit);
                if live {
                    frames(onto, [x - corner.0, y - corner.1, width, height], unit);
                }
                return;
            }
            Shape::Line(from, to) => joined(&[*from, *to], false),
            Shape::Box(from, to) => {
                let [x, y, width, height] = between(*from, *to);
                rounded(x, y, width, height, ROUND * unit)
            }
            Shape::Oval(from, to) => oval(between(*from, *to)),
            Shape::Pen(points) => curve(points),
        };
        if let Some(path) = line {
            self.strokes(onto, &path, unit, moved);
        }
    }

    fn writes(&self, onto: &mut Pixmap, (x, y): Spot, text: &str, look: Look<'_>, live: bool) {
        let unit = look.unit;
        let size = self.size * unit;
        let (wide, high) = look.label(text, self.size);
        let nowhere = Transform::identity();
        let label = rounded(x, y, wide, high, LABEL_ROUND * size);
        if let Some(path) = label.filter(|_| self.plate) {
            let below = Transform::from_translate(0.0, 1.5 * unit);
            onto.fill_path(&path, &shade(SHADE), FillRule::Winding, below, None);
            let paint = as_kept(self.ink.colour());
            onto.fill_path(&path, &paint, FillRule::Winding, nowhere, None);
        }
        let face = &look.faces.medium;
        let ink = as_kept(if self.plate {
            self.ink.written_on()
        } else {
            self.ink.colour()
        });
        let left = x + LABEL_END * size;
        if let Some(path) = face.line(text, size, 0.0).path {
            let at = Transform::from_translate(left, y + face.baseline(size, high));
            if !self.plate {
                let rim = Stroke {
                    width: RIM * unit,
                    line_join: LineJoin::Round,
                    ..Stroke::default()
                };
                onto.stroke_path(&path, &shade(RIM_SHADE), &rim, at, None);
            }
            onto.fill_path(&path, &ink, FillRule::Winding, at, None);
        }
        if live {
            let at = left + face.caret(text, size, text.len());
            let caret = CARET_HIGH * size;
            let top = y + (high - caret) / 2.0;
            if let Some(path) = rounded(at, top, CARET * unit, caret, 0.0) {
                onto.fill_path(&path, &ink, FillRule::Winding, nowhere, None);
            }
        }
    }
}

fn frames(onto: &mut Pixmap, [x, y, width, height]: [f32; 4], unit: f32) {
    if let Some(path) = rounded(x, y, width, height, 0.0) {
        let dash = |from| Stroke {
            width: FRAME * unit,
            dash: StrokeDash::new(vec![DASH * unit, DASH * unit], from),
            ..Stroke::default()
        };
        let nowhere = Transform::identity();
        for (ink, from) in [(WHITE, 0.0), (DARK, DASH * unit)] {
            onto.stroke_path(&path, &flat(ink), &dash(from), nowhere, None);
        }
    }
}

fn hides(onto: &mut Pixmap, [x, y, width, height]: [f32; 4], (left, top): (u32, u32), unit: f32) {
    let size = (onto.width(), onto.height());
    let place = [x - left as f32, y - top as f32, width, height];
    let Some(place) = whole(place, size) else {
        return;
    };
    let tile = (TILE * unit).round().max(4.0) as u32;
    let off = |part: u32, corner: u32, begins: f32| {
        (part + corner).saturating_sub(begins.floor().max(0.0) as u32)
    };
    let (right, down) = (off(place.x, left, x), off(place.y, top, y));
    let columns = (right + place.width).div_ceil(tile);
    let rows = (down + place.height).div_ceil(tile);
    let row_long = onto.width() as usize;
    let dots = onto.data_mut().as_chunks_mut::<DOT>().0;
    let fixed = BuildHasherDefault::<DefaultHasher>::default();
    let drawn = |column: u32, row: u32| {
        let shade = fixed.hash_one((column, row)) % SHADES;
        MIST.map(|part| part + shade as f32)
    };
    let tiles: Vec<Vec<[f32; 3]>> = (0..=rows)
        .map(|row| (0..=columns).map(|column| drawn(column, row)).collect())
        .collect();
    let mixed = |one: [f32; 3], other: [f32; 3], share: f32| {
        let mut mixed = one;
        for (part, other) in mixed.iter_mut().zip(other) {
            *part += (other - *part) * share;
        }
        mixed
    };
    let part = |at: u32| ((at / tile) as usize, (at % tile) as f32 / tile as f32);
    for y in 0..place.height {
        let (row, share) = part(down + y);
        let (Some(above), Some(below)) = (tiles.get(row), tiles.get(row + 1)) else {
            return;
        };
        let line: Vec<[f32; 3]> = above
            .iter()
            .zip(below)
            .map(|(above, below)| mixed(*above, *below, share))
            .collect();
        let from = (place.y + y) as usize * row_long + place.x as usize;
        let there = dots.get_mut(from..from + place.width as usize);
        for (x, dot) in (0..).zip(there.unwrap_or_default()) {
            let (column, share) = part(right + x);
            if let (Some(one), Some(other)) = (line.get(column), line.get(column + 1)) {
                let [blue, green, red] = mixed(*one, *other, share).map(|part| part as u8);
                *dot = [blue, green, red, u8::MAX];
            }
        }
    }
}

#[cfg(test)]
mod tests;
