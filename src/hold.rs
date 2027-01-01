use std::rc::Rc;

use bach_kit::look::{DARK, WHITE, flat, rounded};
use tiny_skia::{FillRule, Pixmap, Rect, Transform};

use crate::draw::Stamp;
use crate::piece::{Look, Piece, Shape, Spot, arrow, bends, head};

const NEAR: f32 = 8.0;
const KNOB_NEAR: f32 = 13.0;
const KNOB: f32 = 14.0;
const KNOB_RIM: f32 = 2.5;
const FEWER: f32 = 80.0;
const SMALLEST: f32 = 12.0;
const LARGEST: f32 = 120.0;
const FRAME: f32 = 1.5;
const DASH: f32 = 4.0;
const MOST_PARTS: f32 = 64.0;
const BLUE: [u8; 3] = [0x15, 0x97, 0xc4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    First,
    Middle,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pull {
    pub across: Side,
    pub down: Side,
}

pub struct Hold {
    pub knobs: Vec<Spot>,
    pub frame: Option<[f32; 4]>,
}

impl Side {
    fn of(self, first: f32, last: f32) -> f32 {
        match self {
            Self::First => first,
            Self::Middle => first.midpoint(last),
            Self::Last => last,
        }
    }

    fn put(self, [first, last]: [f32; 2], at: f32) -> [f32; 2] {
        match self {
            Self::First => [at, last],
            Self::Middle => [first, last],
            Self::Last => [first, at],
        }
    }
}

impl Pull {
    const BEGIN: Self = Self::new(Side::First, Side::First);
    const END: Self = Self::new(Side::Last, Side::Last);
    const CORNERS: [Self; 4] = [
        Self::BEGIN,
        Self::new(Side::Last, Side::First),
        Self::new(Side::First, Side::Last),
        Self::END,
    ];
    const ABOVE_AND_BELOW: [Self; 2] = [
        Self::new(Side::Middle, Side::First),
        Self::new(Side::Middle, Side::Last),
    ];
    const BESIDE: [Self; 2] = [
        Self::new(Side::First, Side::Middle),
        Self::new(Side::Last, Side::Middle),
    ];

    const fn new(across: Side, down: Side) -> Self {
        Self { across, down }
    }
}

fn far(one: Spot, other: Spot) -> f32 {
    (one.0 - other.0).hypot(one.1 - other.1)
}

fn from_line(at: Spot, from: Spot, to: Spot) -> f32 {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    let long = x * x + y * y;
    let along = (at.0 - from.0) * x + (at.1 - from.1) * y;
    let share = if long > 0.0 { along / long } else { 0.0 };
    let share = share.clamp(0.0, 1.0);
    far(at, (from.0 + share * x, from.1 + share * y))
}

fn from_bend(at: Spot, [from, by, to]: [Spot; 3]) -> f32 {
    let bent = (from.0 - 2.0 * by.0 + to.0).hypot(from.1 - 2.0 * by.1 + to.1);
    let parts = (bent / 4.0).sqrt().ceil().clamp(1.0, MOST_PARTS) as u16;
    let mut before = from;
    let away = (1..=parts).map(|part| {
        let share = f32::from(part) / f32::from(parts);
        let along = |from: f32, by: f32, to: f32| {
            let rest = 1.0 - share;
            rest * rest * from + 2.0 * rest * share * by + share * share * to
        };
        let next = (along(from.0, by.0, to.0), along(from.1, by.1, to.1));
        from_line(at, std::mem::replace(&mut before, next), next)
    });
    away.fold(f32::INFINITY, f32::min)
}

fn from_triangle(at: Spot, [one, two, three]: [Spot; 3]) -> f32 {
    let sides = [(one, two), (two, three), (three, one)];
    let turns = |(from, to): (Spot, Spot)| {
        (to.0 - from.0) * (at.1 - from.1) - (to.1 - from.1) * (at.0 - from.0)
    };
    let turned = sides.map(turns);
    if turned.iter().all(|turn| *turn > 0.0) || turned.iter().all(|turn| *turn < 0.0) {
        return 0.0;
    }
    let away = sides.map(|(from, to)| from_line(at, from, to));
    away.into_iter().fold(f32::INFINITY, f32::min)
}

pub fn evened(from: Spot, to: Spot, is_line: bool, most: Spot) -> Spot {
    let (x, y) = (to.0 - from.0, to.1 - from.1);
    if !is_line {
        let side = x.abs().min(y.abs());
        return (from.0 + side.copysign(x), from.1 + side.copysign(y));
    }
    let eighth = std::f32::consts::FRAC_PI_4;
    let (sine, cosine) = ((y.atan2(x) / eighth).round() * eighth).sin_cos();
    let long = x * cosine + y * sine;
    let room = |from: f32, way: f32, most: f32| {
        if way > 0.001 {
            (most - from) / way
        } else if way < -0.001 {
            -from / way
        } else {
            f32::INFINITY
        }
    };
    let across = room(from.0, cosine, most.0);
    let long = long.min(across).min(room(from.1, sine, most.1));
    (from.0 + long * cosine, from.1 + long * sine)
}

impl Piece {
    pub fn is_line(&self) -> bool {
        matches!(self.shape, Shape::Arrow(..) | Shape::Line(..))
    }

    fn ends(&self, look: Look<'_>) -> (Spot, Spot) {
        if let Shape::Arrow(from, to) | Shape::Line(from, to) = &self.shape {
            return (*from, *to);
        }
        let [x, y, width, height] = self.bounds(look);
        ((x, y), (x + width, y + height))
    }

    pub fn pulls(&self, look: Look<'_>) -> Vec<Pull> {
        if self.is_line() {
            return vec![Pull::BEGIN, Pull::END];
        }
        if matches!(self.shape, Shape::Text(..)) {
            return vec![Pull::END];
        }
        let mut pulls = Pull::CORNERS.to_vec();
        if !matches!(self.shape, Shape::Pen(_)) {
            let [.., width, height] = self.bounds(look);
            let fewer = FEWER * look.unit;
            if width >= fewer {
                pulls.extend(Pull::ABOVE_AND_BELOW);
            }
            if height >= fewer {
                pulls.extend(Pull::BESIDE);
            }
        }
        pulls
    }

    pub fn knob(&self, pull: Pull, look: Look<'_>) -> Spot {
        let (from, to) = self.ends(look);
        (pull.across.of(from.0, to.0), pull.down.of(from.1, to.1))
    }

    pub fn pull_at(&self, at: Spot, look: Look<'_>) -> Option<Pull> {
        let away = |pull: &Pull| far(self.knob(*pull, look), at);
        let pulls = self.pulls(look).into_iter();
        let nearest = pulls.min_by(|one, other| away(one).total_cmp(&away(other)))?;
        (away(&nearest) < KNOB_NEAR * look.unit).then_some(nearest)
    }

    pub fn hold(&self, look: Look<'_>) -> Hold {
        let pulls = self.pulls(look).into_iter();
        let is_framed = !self.is_line() && !matches!(self.shape, Shape::Box(..));
        Hold {
            knobs: pulls.map(|pull| self.knob(pull, look)).collect(),
            frame: is_framed.then(|| self.bounds(look)),
        }
    }

    pub fn meets(&self, at: Spot, look: Look<'_>) -> bool {
        let near = (NEAR + self.size / 2.0) * look.unit;
        let [x, y, width, height] = self.bounds(look);
        let inside = |by: f32| {
            (x - by..=x + width + by).contains(&at.0) && (y - by..=y + height + by).contains(&at.1)
        };
        match &self.shape {
            Shape::Line(from, to) => from_line(at, *from, *to) < near,
            Shape::Arrow(from, to) => {
                let (neck, sides) = arrow(*from, *to, head(self.size) * look.unit);
                from_line(at, *from, neck).min(from_triangle(at, sides)) < near
            }
            Shape::Pen(points) if inside(near) => {
                bends(points).any(|bend| from_bend(at, bend) < near)
            }
            Shape::Pen(_) => false,
            Shape::Text(..) | Shape::Blur(..) => inside(0.0),
            Shape::Box(..) => inside(near) && !inside(-near),
            Shape::Oval(..) => {
                let (half, tall) = (width / 2.0, height / 2.0);
                let off = (at.0 - x - half, at.1 - y - tall);
                let round = |by: f32| (off.0 / (half + by)).hypot(off.1 / (tall + by));
                round(near) <= 1.0 && (half.min(tall) <= near || round(-near) >= 1.0)
            }
        }
    }

    pub fn moved(&self, (x, y): Spot) -> Self {
        let mut moved = self.clone();
        let each = |spot: &mut Spot| *spot = (spot.0 + x, spot.1 + y);
        match &mut moved.shape {
            Shape::Arrow(from, to)
            | Shape::Line(from, to)
            | Shape::Box(from, to)
            | Shape::Oval(from, to)
            | Shape::Blur(from, to) => {
                each(from);
                each(to);
            }
            Shape::Pen(points) => points.iter_mut().for_each(each),
            Shape::Text(at, _) => each(at),
        }
        moved
    }

    pub fn pulled(&self, pull: Pull, to: Spot, even: bool, most: Spot, look: Look<'_>) -> Self {
        let (first, last) = self.ends(look);
        let is_corner = pull.across != Side::Middle && pull.down != Side::Middle;
        let to = if even && is_corner {
            let fixed = |side: Side, first: f32, last: f32| match side {
                Side::First => last,
                _ => first,
            };
            let across = fixed(pull.across, first.0, last.0);
            let fixed = (across, fixed(pull.down, first.1, last.1));
            evened(fixed, to, self.is_line(), most)
        } else {
            to
        };
        let [left, right] = pull.across.put([first.0, last.0], to.0);
        let [top, bottom] = pull.down.put([first.1, last.1], to.1);
        let mut pulled = self.clone();
        match &mut pulled.shape {
            Shape::Arrow(from, to)
            | Shape::Line(from, to)
            | Shape::Box(from, to)
            | Shape::Oval(from, to)
            | Shape::Blur(from, to) => (*from, *to) = ((left, top), (right, bottom)),
            Shape::Pen(points) => {
                let along = |at: f32, [first, last]: [f32; 2], [from, to]: [f32; 2]| {
                    let long = last - first;
                    let share = if long > 0.0 { (at - first) / long } else { 0.0 };
                    let pulled = to - from;
                    from + share * pulled.abs().max(look.unit).copysign(pulled)
                };
                for (x, y) in points {
                    *x = along(*x, [first.0, last.0], [left, right]);
                    *y = along(*y, [first.1, last.1], [top, bottom]);
                }
            }
            Shape::Text(at, text) => {
                let (wide, high) = look.label(text, self.size);
                let share = ((to.0 - at.0) / wide).max((to.1 - at.1) / high);
                let room = ((most.0 - at.0) / wide).min((most.1 - at.1) / high);
                let size = (self.size * share).clamp(SMALLEST, LARGEST);
                pulled.size = size.min(self.size * room);
            }
        }
        pulled
    }
}

impl Hold {
    pub fn stamps(&self, (left, top): (u32, u32), unit: f32) -> Vec<Stamp> {
        let mut stamps = Vec::new();
        let mut puts = |picture: Rc<Pixmap>, (x, y): Spot| {
            stamps.push(Stamp {
                x: (left as f32 + x).round() as i32,
                y: (top as f32 + y).round() as i32,
                picture,
            });
        };
        if let Some([x, y, width, height]) = self.frame {
            let wide = (FRAME * unit).round().max(1.0);
            if let Some(line) = dashes(width, wide, unit) {
                puts(Rc::clone(&line), (x, y));
                puts(line, (x, y + height - wide));
            }
            if let Some(line) = dashes(wide, height, unit) {
                puts(Rc::clone(&line), (x, y));
                puts(line, (x + width - wide, y));
            }
        }
        if let Some(knob) = knob(unit) {
            let half = knob.width() as f32 / 2.0;
            for (x, y) in &self.knobs {
                puts(Rc::clone(&knob), (x - half, y - half));
            }
        }
        stamps
    }
}

fn dashes(width: f32, height: f32, unit: f32) -> Option<Rc<Pixmap>> {
    let side = |long: f32| long.round().max(1.0) as u32;
    let mut line = Pixmap::new(side(width), side(height))?;
    let dash = (DASH * unit).max(1.0);
    let long = width.max(height);
    let mut from = 0.0;
    while from < long {
        let place = if width > height {
            Rect::from_xywh(from, 0.0, dash, height)
        } else {
            Rect::from_xywh(0.0, from, width, dash)
        };
        if let Some(place) = place {
            line.fill_rect(place, &flat(BLUE), Transform::identity(), None);
        }
        from += 2.0 * dash;
    }
    Some(Rc::new(line))
}

fn knob(unit: f32) -> Option<Rc<Pixmap>> {
    let whole = (KNOB + 2.0 * FRAME) * unit;
    let side = whole.ceil() as u32;
    let mut knob = Pixmap::new(side, side)?;
    for (off, colour) in [(0.0, BLUE), (FRAME, DARK), (FRAME + KNOB_RIM, WHITE)] {
        let (off, long) = (off * unit, whole - 2.0 * off * unit);
        if let Some(path) = rounded(off, off, long, long, long / 2.0) {
            let nowhere = Transform::identity();
            knob.fill_path(&path, &flat(colour), FillRule::Winding, nowhere, None);
        }
    }
    Some(Rc::new(knob))
}

#[cfg(test)]
mod tests;
