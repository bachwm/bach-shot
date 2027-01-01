use std::collections::VecDeque;
use std::ops::Range;

use bach_kit::window::Dots;
use bach_kit::window::picture::{DOT, Picture};

use crate::colours::Colours;
use crate::draw::Stamp;

const DARKER: u8 = 140;
const EDGE: f32 = 2.0;
const GLOW: f32 = 22.0;
const SHINES: f32 = 0.6;
const REMEMBERS: usize = 64;

pub struct Veil {
    bright: Picture,
    dark: Picture,
    unit: f32,
    colours: Colours,
    drawn: VecDeque<Dots>,
    count: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shows {
    pub mark: Option<Dots>,
    pub stamps: Vec<Stamp>,
    pub drawn: u64,
}

fn mixed(onto: &mut [u8; DOT], [red, green, blue]: [u8; 3], strength: f32) {
    let share = (strength.clamp(0.0, 1.0) * 256.0) as u32;
    for (part, colour) in onto.iter_mut().zip([blue, green, red]) {
        let sum = u32::from(*part) * (256 - share) + u32::from(colour) * share;
        *part = (sum >> 8) as u8;
    }
}

fn edge(at: (u32, u32), mark: Dots, [first, last]: [[u8; 3]; 2]) -> [u8; 3] {
    let along = |at: u32, from: u32, long: u32| at.saturating_sub(from) as f32 / long.max(1) as f32;
    let way = along(at.0, mark.x, mark.width) * 0.85 + along(at.1, mark.y, mark.height) * 0.15;
    let mut colour = first;
    for (part, last) in colour.iter_mut().zip(last) {
        let from = f32::from(*part);
        *part = (from + (f32::from(last) - from) * way.clamp(0.0, 1.0)) as u8;
    }
    colour
}

impl Veil {
    pub fn new(bright: Picture, unit: f32, colours: Colours) -> Self {
        let dark = bright.darker(DARKER);
        Self {
            bright,
            dark,
            unit,
            colours,
            drawn: VecDeque::new(),
            count: 0,
        }
    }

    pub fn bright(self) -> Picture {
        self.bright
    }

    pub fn takes(&mut self, there: Dots, piece: &Picture) {
        self.bright.takes((there.x, there.y), piece);
        self.drawn.push_front(there);
        self.drawn.truncate(REMEMBERS);
        self.count += 1;
    }

    pub fn drawn(&self) -> u64 {
        self.count
    }

    fn drawn_between(&self, before: u64, now: u64) -> Option<Dots> {
        let count = usize::try_from(now.saturating_sub(before)).unwrap_or(usize::MAX);
        if count > self.drawn.len() {
            return Some(self.whole());
        }
        self.drawn.iter().take(count).copied().reduce(Dots::with)
    }

    pub fn size(&self) -> (u32, u32) {
        self.bright.size()
    }

    pub fn whole(&self) -> Dots {
        Dots::whole(self.size())
    }

    fn reach(&self) -> u32 {
        (GLOW * self.unit).ceil() as u32
    }

    fn around(&self, mark: Dots) -> Dots {
        let (width, height) = self.size();
        let reach = self.reach();
        let (x, y) = (mark.x.saturating_sub(reach), mark.y.saturating_sub(reach));
        Dots {
            x,
            y,
            width: (mark.x + mark.width + reach).min(width) - x,
            height: (mark.y + mark.height + reach).min(height) - y,
        }
    }

    pub fn changed(&self, before: Option<&Shows>, now: &Shows) -> Option<Dots> {
        let Some(before) = before else {
            return Some(self.whole());
        };
        let marks = [before, now].into_iter().filter_map(|shows| shows.mark);
        let marks = marks.filter(|_| before.mark != now.mark);
        let gone = before.stamps.iter();
        let gone = gone.filter(|stamp| !now.stamps.contains(stamp));
        let new = now.stamps.iter();
        let new = new.filter(|stamp| !before.stamps.contains(stamp));
        marks
            .map(|mark| self.around(mark))
            .chain(gone.chain(new).filter_map(|stamp| stamp.on(self.size())))
            .chain(self.drawn_between(before.drawn, now.drawn))
            .reduce(Dots::with)
    }

    pub fn rows(&self, shows: &Shows, rows: Range<u32>) -> Vec<u8> {
        let long = self.size().0 as usize * DOT;
        let mut all = Vec::with_capacity(rows.len() * long);
        for y in rows {
            let begins = all.len();
            all.extend_from_slice(self.dark.row(y));
            let row = all.get_mut(begins..).unwrap_or_default();
            if let Some(mark) = shows.mark {
                self.marks(row, y, mark);
            }
            for stamp in &shows.stamps {
                stamp.falls_on(row, y);
            }
        }
        all
    }

    fn marks(&self, row: &mut [u8], y: u32, mark: Dots) {
        let near = self.around(mark);
        if y < near.y || y >= near.y + near.height {
            return;
        }
        let edge_wide = (EDGE * self.unit).round().max(1.0) as u32;
        let (right, bottom) = (mark.x + mark.width, mark.y + mark.height);
        let inside = y >= mark.y && y < bottom;
        if inside {
            let part = mark.x as usize * DOT..right as usize * DOT;
            let bright = self.bright.row(y).get(part.clone());
            if let (Some(row), Some(bright)) = (row.get_mut(part), bright) {
                row.copy_from_slice(bright);
            }
        }
        let dots = row.as_chunks_mut::<DOT>().0;
        let mut each = |columns: Range<u32>, paints: &dyn Fn(u32, &mut [u8; DOT])| {
            let there = dots.get_mut(columns.start as usize..columns.end as usize);
            for (x, dot) in columns.zip(there.unwrap_or_default()) {
                paints(x, dot);
            }
        };
        let off = |at: u32, from: u32, to: u32| {
            from.saturating_sub(at).max((at + 1).saturating_sub(to)) as f32
        };
        let down = off(y, mark.y, bottom);
        let reach = self.reach() as f32;
        let glows = |x: u32, dot: &mut [u8; DOT]| {
            let far = off(x, mark.x, right).hypot(down) / reach;
            let light = (1.0 - far).max(0.0);
            mixed(dot, self.colours.glow, SHINES * light * light);
        };
        let ends = [self.colours.accent, self.colours.accent_end];
        let paints = |x: u32, dot: &mut [u8; DOT]| mixed(dot, edge((x, y), mark, ends), 1.0);
        if !inside {
            each(near.x..near.x + near.width, &glows);
            return;
        }
        each(near.x..mark.x, &glows);
        each(right..near.x + near.width, &glows);
        if y < mark.y + edge_wide || y + edge_wide >= bottom {
            each(mark.x..right, &paints);
        } else {
            each(mark.x..(mark.x + edge_wide).min(right), &paints);
            each(right.saturating_sub(edge_wide).max(mark.x)..right, &paints);
        }
    }
}

#[cfg(test)]
mod tests;
