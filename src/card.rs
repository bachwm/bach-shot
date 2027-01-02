use std::path::Path;
use std::time::{Duration, Instant};

use bach_kit::look::Face;
use bach_kit::window::picture::Picture;
use tiny_skia::Pixmap;

use crate::draw::{AROUND, Canvas, ICON_SIDE, Icon, Look};
use crate::texts::Texts;

const WIDE: f32 = 420.0;
const ROUND: f32 = 20.0;
const PAD: f32 = 20.0;
const TITLE_HIGH: f32 = 28.0;
const TITLE_TEXT: f32 = 18.0;
const GAP: f32 = 14.0;
const THUMB_LEAST: f32 = 90.0;
const THUMB_MOST: f32 = 210.0;
const NARROWEST: f32 = 200.0;
const THUMB_ROUND: f32 = 12.0;
const LINE_HIGH: f32 = 20.0;
const LINE_TEXT: f32 = 13.5;
const BUTTON_HIGH: f32 = 42.0;
const BUTTON_TEXT: f32 = 14.0;
const BUTTON_GAP: f32 = 10.0;
const BUTTON_ROUND: f32 = 12.0;
const SIGN_GAP: f32 = 8.0;
const CUT: &str = "…";
const STAYS: Duration = Duration::from_secs(8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Does {
    Picture,
    Link,
    Edit,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Title {
    SavedAndCopied,
    Saved,
    OnlyCopied,
    Lost,
    PictureCopied,
    LinkCopied,
}

#[derive(Clone, Copy, Debug)]
pub struct Stay {
    until: Instant,
    looked_at: bool,
}

pub struct Card {
    pub title: Title,
    pub under: Option<Does>,
    leftwards: bool,
    lines: [String; 2],
    wide: f32,
    thumb: Option<Pixmap>,
    thumb_high: f32,
    unit: f32,
    does: Vec<Does>,
    glass: Option<Pixmap>,
}

type Boxed = [f32; 4];

impl Stay {
    pub fn from(now: Instant) -> Self {
        Self {
            until: now + STAYS,
            looked_at: false,
        }
    }

    pub fn until(&mut self, now: Instant, looked_at: bool) -> Option<Instant> {
        if looked_at || self.looked_at {
            self.until = now + STAYS;
        }
        self.looked_at = looked_at;
        (now < self.until).then_some(self.until)
    }
}

impl Title {
    fn is_told(self) -> &'static str {
        match self {
            Self::SavedAndCopied => "saved-and-copied",
            Self::Saved => "saved",
            Self::OnlyCopied => "only-copied",
            Self::Lost => "lost",
            Self::PictureCopied => "picture-copied",
            Self::LinkCopied => "link-copied",
        }
    }

    fn is_trouble(self) -> bool {
        matches!(self, Self::OnlyCopied | Self::Lost)
    }
}

impl Does {
    fn face(self) -> (Icon, &'static str) {
        match self {
            Self::Picture => (Icon::Copy, "copy-picture"),
            Self::Link => (Icon::Link, "copy-link"),
            Self::Edit => (Icon::Pen, "edit"),
            Self::Close => (Icon::Cross, "close"),
        }
    }
}

pub fn shortened(face: &Face, text: &str, size: f32, width: f32) -> String {
    let fits = |text: &str| face.width(text, size) <= width;
    if fits(text) {
        return text.to_owned();
    }
    let letters: Vec<char> = text.chars().collect();
    let most = letters.len().min(bach_kit::look::LONGEST);
    let ending = |count: usize| -> String {
        let end = letters.iter().skip(letters.len() - count);
        CUT.chars().chain(end.copied()).collect()
    };
    let (mut fitting, mut over) = (0, most);
    while fitting + 1 < over {
        let middle = (fitting + over) / 2;
        if fits(&ending(middle)) {
            fitting = middle;
        } else {
            over = middle;
        }
    }
    ending(fitting)
}

fn high(picture: f32) -> f32 {
    let content = TITLE_HIGH + picture + 2.0 * LINE_HIGH + BUTTON_HIGH;
    content + 2.0 * GAP + 2.0 * PAD + 2.0 * AROUND
}

impl Card {
    pub fn new(
        title: Title,
        picture: &Picture,
        lines: [String; 2],
        does: Vec<Does>,
        (unit, leftwards): (f32, bool),
        room: (f32, f32),
    ) -> Self {
        let (width, height) = picture.size();
        let (width, height) = (width as f32 / unit, height as f32 / unit);
        let wide = (room.0 - 2.0 * AROUND).clamp(NARROWEST, WIDE);
        let most = (room.1 - high(0.0) - GAP).min(THUMB_MOST);
        let fit = ((wide - 2.0 * PAD) / width).min(most / height).min(1.0);
        let seen = most >= THUMB_LEAST;
        let side = |side: f32| (side * fit * unit).round().max(1.0) as u32;
        Self {
            title,
            under: None,
            leftwards,
            lines,
            wide,
            thumb: seen
                .then(|| picture.shrunk((side(width), side(height))))
                .flatten(),
            thumb_high: if seen {
                (height * fit).ceil().max(THUMB_LEAST)
            } else {
                0.0
            },
            unit,
            does,
            glass: None,
        }
    }

    pub fn size(&self) -> (f32, f32) {
        let gap = if self.thumb_high > 0.0 { GAP } else { 0.0 };
        let height = high(self.thumb_high + gap);
        (self.wide + 2.0 * AROUND, height)
    }

    fn placed(&self, [x, y, width, height]: Boxed) -> Boxed {
        let x = if self.leftwards {
            self.size().0 - x - width
        } else {
            x
        };
        [x, y, width, height]
    }

    fn spots(&self) -> Vec<(Does, Boxed)> {
        let left = AROUND + PAD;
        let top = AROUND + PAD;
        let across = self.wide - 2.0 * PAD;
        let close = [left + across - TITLE_HIGH, top, TITLE_HIGH, TITLE_HIGH];
        let y = self.size().1 - AROUND - PAD - BUTTON_HIGH;
        let count = self.does.len().max(1) as f32;
        let width = (across - BUTTON_GAP * (count - 1.0)) / count;
        let buttons = self.does.iter().enumerate().map(|(number, does)| {
            let x = left + number as f32 * (width + BUTTON_GAP);
            (*does, [x, y, width, BUTTON_HIGH])
        });
        let all = buttons.chain([(Does::Close, close)]);
        all.map(|(does, place)| (does, self.placed(place)))
            .collect()
    }

    pub fn at(&self, (x, y): (f64, f64)) -> Option<Does> {
        let (x, y) = (x as f32, y as f32);
        let mut spots = self.spots().into_iter();
        let there = spots.find(|(_, [left, top, width, height])| {
            (*left..left + width).contains(&x) && (*top..top + height).contains(&y)
        });
        there.map(|(does, _)| does)
    }

    pub fn paint(&mut self, look: &Look, texts: &Texts) -> Option<Pixmap> {
        let (width, height) = self.size();
        let (unit, colours) = (self.unit, look.colours);
        if self.glass.is_none() {
            let mut canvas = Canvas::new(width, height, unit, colours)?;
            let inner = [AROUND, AROUND, self.wide, height - 2.0 * AROUND];
            canvas.glass(inner, ROUND);
            self.glass = Some(canvas.done());
        }
        let mut canvas = Canvas::new(width, height, unit, colours)?;
        canvas.lays(self.glass.as_ref()?);
        let face = &look.faces.medium;
        let (left, across) = (AROUND + PAD, self.wide - 2.0 * PAD);
        let first = AROUND + PAD;
        let picture = first + TITLE_HIGH + GAP;
        let path = height - high(0.0) + first + TITLE_HIGH + GAP;
        let ink = if self.title.is_trouble() {
            colours.error
        } else {
            colours.text
        };
        let title = texts.text(self.title.is_told());
        let room = across - TITLE_HIGH - GAP;
        let [folder, name] = &self.lines;
        let written = [
            (&title, first, TITLE_TEXT, TITLE_HIGH, room, ink),
            (
                folder,
                path,
                LINE_TEXT,
                LINE_HIGH,
                across,
                colours.quiet_text,
            ),
            (
                name,
                path + LINE_HIGH,
                LINE_TEXT,
                LINE_HIGH,
                across,
                colours.quiet_text,
            ),
        ];
        for (text, top, size, high, long, ink) in written {
            let text = shortened(face, text, size, long);
            let [x, ..] = self.placed([left, top, face.width(&text, size), high]);
            let y = top + face.baseline(size, high);
            canvas.writes(face, &text, size, (x, y), ink);
        }
        let place = [left, picture, across, self.thumb_high];
        if let Some(thumb) = &self.thumb {
            canvas.boxed(place, THUMB_ROUND, 0.06);
            canvas.shows(thumb, place, THUMB_ROUND);
        }
        for (does, place) in self.spots() {
            self.button(&mut canvas, look, texts, does, place);
        }
        Some(canvas.done())
    }

    fn button(&self, canvas: &mut Canvas, look: &Look, texts: &Texts, does: Does, place: Boxed) {
        let (face, colours) = (&look.faces.medium, look.colours);
        let [x, y, width, height] = place;
        let lit = self.under == Some(does);
        let (icon, text) = does.face();
        let sign_at = y + (height - ICON_SIDE) / 2.0;
        if does == Does::Close {
            if lit {
                canvas.boxed(place, height / 2.0, 0.16);
            }
            let sign = (x + (width - ICON_SIDE) / 2.0, sign_at);
            let ink = if lit {
                colours.text
            } else {
                colours.quiet_text
            };
            canvas.sign(icon, sign, ink);
            return;
        }
        canvas.boxed(place, BUTTON_ROUND, if lit { 0.18 } else { 0.09 });
        let room = width - ICON_SIDE - SIGN_GAP - 2.0 * SIGN_GAP;
        let text = shortened(face, &texts.text(text), BUTTON_TEXT, room);
        let long = face.width(&text, BUTTON_TEXT);
        let whole = ICON_SIDE + SIGN_GAP + long;
        let begins = x + (width - whole) / 2.0;
        let (sign, words) = if self.leftwards {
            (begins + long + SIGN_GAP, begins)
        } else {
            (begins, begins + ICON_SIDE + SIGN_GAP)
        };
        canvas.sign(icon, (sign, sign_at), colours.text);
        let y = y + face.baseline(BUTTON_TEXT, height);
        canvas.writes(face, &text, BUTTON_TEXT, (words, y), colours.text);
    }
}

pub fn in_two_lines(path: &str) -> [String; 2] {
    let path = Path::new(path);
    let part = |part: Option<&std::ffi::OsStr>| {
        let part = part.unwrap_or_default();
        part.to_string_lossy().into_owned()
    };
    let folder = part(path.parent().map(Path::as_os_str));
    [folder, part(path.file_name())]
}

#[cfg(test)]
mod tests;
