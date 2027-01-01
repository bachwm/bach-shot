use std::rc::Rc;

use bach_kit::look::Faces;
use tiny_skia::Pixmap;

use crate::draw::{AROUND, Canvas, Icon, Look};
use crate::pick::Area;
use crate::piece::{Ink, Tool, Wide};

pub const HIGH: f32 = 66.0;
const ROUND: f32 = 20.0;
const PAD: f32 = 8.0;
const GAP: f32 = 8.0;
const BUTTON_HIGH: f32 = 50.0;
const TOOL: f32 = 48.0;
const GRIP: f32 = 30.0;
const WIDE: f32 = 36.0;
const WIDE_LONG: f32 = 14.0;
const WIDE_HIGH: f32 = 12.0;
const INK: f32 = 36.0;
const INK_DOT: f32 = 20.0;
const RING: f32 = 4.5;
const CLOSE: f32 = 46.0;
const BUTTON_ROUND: f32 = 12.0;
const ICON: f32 = 22.0;
pub const PLATE_KEY: char = 'f';
pub const THINNER: char = '[';
pub const WIDER: char = ']';
const LETTER: f32 = 0.6;
const STROKE: f32 = 0.65;
const KEY_TEXT: f32 = 11.0;
const KEY_OFF: f32 = 5.0;
const INK_UP: f32 = 5.0;
const DONE_TEXT: f32 = 16.0;
const DONE_PAD: f32 = 18.0;
const LINE_HIGH: f32 = 30.0;
const PALE: f32 = 0.14;
const LIT: f32 = 0.12;
const PICKED: f32 = 0.18;
const OFF: f32 = 16.0;
const SIDE: f32 = 14.0;
pub const NEAR: f32 = 6.0;
const SEEN: f32 = 0.3;

type Boxed = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Grip,
    Tool(Tool),
    Wide(Wide),
    Ink(Ink),
    Plate,
    Undo,
    Done,
    Drop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stands {
    pub tool: Tool,
    pub ink: Ink,
    pub wide: Wide,
    pub has_a_line: bool,
    pub writes: bool,
    pub plate: bool,
    pub can_undo: bool,
    pub under: Option<Press>,
}

pub struct Bar {
    done: String,
    leftwards: bool,
    spots: Vec<(Press, Boxed)>,
    lines: Vec<f32>,
    wide: f32,
    fit: f32,
    room: (f32, f32),
    home: (f32, f32),
    at: (f32, f32),
    glass: Option<Pixmap>,
    drawn: Option<(Stands, Rc<Pixmap>)>,
}

impl Tool {
    fn icon(self) -> Icon {
        match self {
            Self::Arrow => Icon::Arrow,
            Self::Line => Icon::Line,
            Self::Box => Icon::Box,
            Self::Oval => Icon::Oval,
            Self::Pen => Icon::Wave,
            Self::Text => Icon::Text,
            Self::Blur => Icon::Blur,
        }
    }
}

impl Bar {
    pub fn new(
        faces: &Faces,
        done: String,
        leftwards: bool,
        picture: Area,
        screen: (f32, f32),
    ) -> Self {
        let mut spots = Vec::new();
        let mut lines = Vec::new();
        let mut x = PAD;
        let mut puts = |press, wide: f32, x: &mut f32| {
            spots.push((press, [*x, (HIGH - BUTTON_HIGH) / 2.0, wide, BUTTON_HIGH]));
            *x += wide;
        };
        let ruled = |lines: &mut Vec<f32>, x: &mut f32| {
            lines.push(*x + GAP);
            *x += 2.0 * GAP + 1.0;
        };
        puts(Press::Grip, GRIP, &mut x);
        x += GAP;
        for tool in Tool::ALL {
            puts(Press::Tool(tool), TOOL, &mut x);
        }
        ruled(&mut lines, &mut x);
        for wide in Wide::ALL {
            puts(Press::Wide(wide), WIDE, &mut x);
        }
        ruled(&mut lines, &mut x);
        for ink in Ink::ALL {
            puts(Press::Ink(ink), INK, &mut x);
        }
        ruled(&mut lines, &mut x);
        puts(Press::Plate, TOOL, &mut x);
        puts(Press::Undo, BUTTON_HIGH, &mut x);
        x += GAP;
        let written = faces.medium.width(&done, DONE_TEXT);
        puts(Press::Done, written + ICON + GAP + 2.0 * DONE_PAD, &mut x);
        x += GAP;
        puts(Press::Drop, CLOSE, &mut x);
        let wide = x + PAD;
        if leftwards {
            for (_, [x, _, long, _]) in &mut spots {
                *x = wide - *x - *long;
            }
            for line in &mut lines {
                *line = wide - *line - 1.0;
            }
        }
        let fit = ((screen.0 - 2.0 * SIDE) / wide).clamp(0.1, 1.0);
        let (long, high) = (wide * fit, HIGH * fit);
        let middle = (picture.x + picture.width / 2.0) as f32;
        let most = (screen.0 - SIDE - long).max(SIDE);
        let ends = (picture.y + picture.height) as f32;
        let lowest = screen.1 - high - OFF;
        let above = picture.y as f32 - high - OFF;
        let top = if lowest < ends + NEAR && above >= 0.0 {
            above
        } else {
            lowest.min(ends + OFF)
        };
        let home = ((middle - long / 2.0).clamp(SIDE, most), top);
        Self {
            done,
            leftwards,
            spots,
            lines,
            wide,
            fit,
            room: (screen.0 - long, screen.1 - high),
            home,
            at: home,
            glass: None,
            drawn: None,
        }
    }

    pub fn grip(&self, (x, y): (f64, f64)) -> (f32, f32) {
        (x as f32 - self.at.0, y as f32 - self.at.1)
    }

    pub fn goes(&mut self, (x, y): (f64, f64), grip: (f32, f32)) {
        let within = |at: f32, room: f32| at.min(room).max(0.0);
        self.at = (
            within(x as f32 - grip.0, self.room.0),
            within(y as f32 - grip.1, self.room.1),
        );
    }

    pub fn goes_home(&mut self) {
        self.at = self.home;
    }

    pub fn holds(&self, (x, y): (f64, f64)) -> bool {
        let (x, y) = (x as f32 - self.at.0, y as f32 - self.at.1);
        (0.0..self.wide * self.fit).contains(&x) && (0.0..HIGH * self.fit).contains(&y)
    }

    pub fn at(&self, (x, y): (f64, f64)) -> Option<Press> {
        let (x, y) = (x as f32 - self.at.0, y as f32 - self.at.1);
        let (x, y) = (x / self.fit, y / self.fit);
        let mut spots = self.spots.iter();
        let there = spots.find(|(_, [left, top, wide, high])| {
            (*left..left + wide).contains(&x) && (*top..top + high).contains(&y)
        });
        there.map(|(press, _)| *press)
    }

    pub fn corner(&self) -> (f32, f32) {
        let around = AROUND * self.fit;
        (self.at.0 - around, self.at.1 - around)
    }

    pub fn paint(&mut self, look: &Look, stands: Stands, unit: f32) -> Option<Rc<Pixmap>> {
        if let Some((before, drawn)) = &self.drawn
            && *before == stands
        {
            return Some(Rc::clone(drawn));
        }
        let unit = unit * self.fit;
        let (wide, high) = (self.wide + 2.0 * AROUND, HIGH + 2.0 * AROUND);
        if self.glass.is_none() {
            let mut canvas = Canvas::new(wide, high, unit, look.colours)?;
            canvas.glass([AROUND, AROUND, self.wide, HIGH], ROUND);
            for x in &self.lines {
                let y = AROUND + (HIGH - LINE_HIGH) / 2.0;
                canvas.boxed([AROUND + x, y, 1.0, LINE_HIGH], 0.0, PALE);
            }
            self.glass = Some(canvas.done());
        }
        let mut canvas = Canvas::new(wide, high, unit, look.colours)?;
        canvas.lays(self.glass.as_ref()?);
        for (press, [x, y, long, high]) in &self.spots {
            let place = [x + AROUND, y + AROUND, *long, *high];
            self.button(&mut canvas, look, stands, *press, place);
        }
        let drawn = Rc::new(canvas.done());
        self.drawn = Some((stands, Rc::clone(&drawn)));
        Some(drawn)
    }

    fn button(&self, canvas: &mut Canvas, look: &Look, stands: Stands, press: Press, place: Boxed) {
        let [x, y, wide, high] = place;
        let (face, colours) = (&look.faces.medium, look.colours);
        let lit = stands.under == Some(press);
        let middle = |side: f32| (x + (wide - side) / 2.0, y + (high - side) / 2.0);
        let round = |side: f32| [middle(side).0, middle(side).1, side, side];
        let used = press == Press::Tool(stands.tool) || press == Press::Done;
        let is_of_use = match press {
            Press::Undo => stands.can_undo,
            Press::Plate => stands.writes,
            Press::Wide(_) => stands.has_a_line,
            _ => true,
        };
        let picked = match press {
            Press::Plate => stands.plate,
            Press::Wide(wide) => stands.wide == wide,
            _ => false,
        };
        let picked = picked && is_of_use;
        if used {
            canvas.bright(place, BUTTON_ROUND);
        } else if picked {
            canvas.boxed(place, BUTTON_ROUND, PICKED);
        } else if lit && is_of_use {
            canvas.boxed(place, BUTTON_ROUND, LIT);
        }
        let faint = colours.faint_text();
        let quiet = match (is_of_use, picked) {
            (false, _) => faint,
            (true, true) => colours.accent_text,
            (true, false) => colours.text,
        };
        let calls = |canvas: &mut Canvas, key: char, ink: [u8; 3]| {
            let key = key.to_ascii_uppercase().to_string();
            let left = x + wide - face.width(&key, KEY_TEXT) - KEY_OFF;
            canvas.writes(face, &key, KEY_TEXT, (left, y + high - KEY_OFF), ink);
        };
        let ink = if used {
            colours.on_accent
        } else {
            colours.text
        };
        let hint = if is_of_use { colours.quiet_text } else { faint };
        match press {
            Press::Wide(Wide::Thin) => calls(canvas, THINNER, hint),
            Press::Wide(Wide::Thickest) => calls(canvas, WIDER, hint),
            _ => {}
        }
        match press {
            Press::Tool(tool) => {
                canvas.sign_of(tool.icon(), middle(ICON), ICON, ink);
                let key = if used {
                    colours.on_accent
                } else {
                    colours.quiet_text
                };
                calls(canvas, tool.key(), key);
            }
            Press::Grip => canvas.sign_of(Icon::Grip, middle(ICON), ICON, colours.quiet_text),
            Press::Plate => {
                canvas.sign_of(Icon::Plate, middle(ICON), ICON, quiet);
                calls(canvas, PLATE_KEY, hint);
            }
            Press::Wide(own) if stands.writes => {
                let size = own.letters() * LETTER;
                let left = x + (wide - face.width("A", size)) / 2.0;
                canvas.writes(
                    face,
                    "A",
                    size,
                    (left, y + face.baseline(size, high)),
                    quiet,
                );
            }
            Press::Wide(own) => {
                let (left, down) = (x + (wide - WIDE_LONG) / 2.0, y + (high + WIDE_HIGH) / 2.0);
                let to = (left + WIDE_LONG, down - WIDE_HIGH);
                canvas.stroke((left, down), to, own.line() * STROKE, quiet);
            }
            Press::Ink(own) => {
                let round = |side: f32| {
                    let [x, y, wide, high] = round(side);
                    [x, y - INK_UP, wide, high]
                };
                if own == stands.ink {
                    let side = INK_DOT + 2.0 * RING;
                    canvas.coloured(round(side), side / 2.0, colours.text);
                    canvas.coloured(round(side - 4.0), side / 2.0, colours.background);
                }
                canvas.boxed(round(INK_DOT + 2.0), INK_DOT / 2.0 + 1.0, SEEN);
                canvas.coloured(round(INK_DOT), INK_DOT / 2.0, own.colour());
                let key = own.key().to_string();
                let left = x + (wide - face.width(&key, KEY_TEXT)) / 2.0;
                canvas.writes(
                    face,
                    &key,
                    KEY_TEXT,
                    (left, y + high - KEY_OFF),
                    colours.quiet_text,
                );
            }
            Press::Undo => {
                canvas.sign_of(Icon::Undo, middle(ICON), ICON, quiet);
            }
            Press::Done => {
                let long = face.width(&self.done, DONE_TEXT);
                let (sign, words) = if self.leftwards {
                    (long + GAP, 0.0)
                } else {
                    (0.0, ICON + GAP)
                };
                let left = x + DONE_PAD;
                let top = middle(ICON).1;
                canvas.sign_of(Icon::Tick, (left + sign, top), ICON, ink);
                let at = (left + words, y + face.baseline(DONE_TEXT, high));
                canvas.writes(face, &self.done, DONE_TEXT, at, ink);
            }
            Press::Drop => canvas.sign_of(Icon::Cross, middle(ICON), ICON, colours.quiet_text),
        }
    }
}

#[cfg(test)]
mod tests;
