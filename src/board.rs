use bach_kit::look::Faces;
use bach_kit::window::Dots;
use bach_kit::window::picture::Picture;
use tiny_skia::{IntSize, Pixmap};

use crate::bar::Stands;
use crate::hold::{Hold, Pull, evened};
use crate::piece::{Ink, Look, Piece, Shape, Spot, Tool, Wide};

const MOST_PIECES: usize = 1000;
const MOST_POINTS: usize = 20_000;
const MOST_LETTERS: usize = 200;
const MOST_STEPS: usize = 2000;
const STILL: f32 = 4.0;

#[derive(Clone)]
enum Step {
    Added,
    Changed(usize, Piece),
    Removed(usize, Piece),
}

#[derive(Clone, Default)]
pub struct Past {
    pieces: Vec<Piece>,
    steps: Vec<Step>,
}

struct Drag {
    before: Piece,
    from: Spot,
    pull: Option<Pull>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Side(Pull),
    End,
    Chosen,
    Piece,
    Nothing,
}

pub struct Board {
    pub tool: Tool,
    ink: Ink,
    wide: Wide,
    plate: bool,
    clean: Picture,
    kept: Picture,
    pieces: Vec<Piece>,
    steps: Vec<Step>,
    chosen: Option<usize>,
    drag: Option<Drag>,
    clicked: Option<Spot>,
    live: Option<Piece>,
    rewritten: Option<usize>,
    stale: Option<Dots>,
    seen: Option<Dots>,
    changed: Option<Dots>,
    touched: bool,
    was_empty: bool,
    was_changed: bool,
    unit: f32,
}

impl Past {
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }
}

fn grown(all: &mut Option<Dots>, by: Option<Dots>) {
    *all = all.iter().copied().chain(by).reduce(Dots::with);
}

fn meet(one: Dots, other: Dots) -> bool {
    let along = |from: u32, long: u32, other: u32, others: u32| {
        from < other + others && other < from + long
    };
    along(one.x, one.width, other.x, other.width) && along(one.y, one.height, other.y, other.height)
}

fn is_blur(piece: &Piece) -> bool {
    matches!(piece.shape, Shape::Blur(..))
}

fn is_text(piece: &Piece) -> bool {
    matches!(piece.shape, Shape::Text(..))
}

impl Board {
    pub fn new(clean: Picture, past: Past, unit: f32, faces: &Faces) -> Self {
        let Past { pieces, steps } = past;
        let clean = clean.solid();
        let mut board = Self {
            tool: Tool::Arrow,
            ink: Ink::Red,
            wide: Wide::Medium,
            plate: true,
            kept: clean.clone(),
            clean,
            steps,
            chosen: None,
            drag: None,
            clicked: None,
            live: None,
            rewritten: None,
            stale: None,
            seen: None,
            changed: None,
            touched: true,
            was_empty: pieces.is_empty(),
            was_changed: false,
            pieces,
            unit,
        };
        board.stale = Some(board.whole());
        board.draws_what_is_stale(faces);
        board
    }

    pub fn whole(&self) -> Dots {
        let (width, height) = self.clean.size();
        Dots {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    pub fn is_full(&self) -> bool {
        self.pieces.len() >= MOST_PIECES
    }

    pub fn is_writing(&self) -> bool {
        self.live.as_ref().is_some_and(is_text)
    }

    pub fn stands(&self) -> Stands {
        let about = self.live.as_ref().or_else(|| self.chosen_one());
        let is_blur = about.map_or(self.tool == Tool::Blur, is_blur);
        let writes = about.map_or(self.tool == Tool::Text, is_text);
        let nearest = |piece: &Piece| {
            let away = |wide: &Wide| {
                let own = if writes { wide.letters() } else { wide.line() };
                (own - piece.size).abs()
            };
            let all = Wide::ALL.into_iter();
            all.min_by(|one, other| away(one).total_cmp(&away(other)))
        };
        let coloured = about.filter(|_| !is_blur);
        Stands {
            tool: self.tool,
            ink: coloured.map_or(self.ink, |piece| piece.ink),
            wide: coloured.and_then(nearest).unwrap_or(self.wide),
            has_a_line: !is_blur,
            writes,
            plate: about
                .filter(|piece| is_text(piece))
                .map_or(self.plate, |piece| piece.plate),
            can_undo: self.live.is_some() || !self.steps.is_empty(),
            under: None,
        }
    }

    pub fn ends(mut self, faces: &Faces) -> (Picture, Option<Picture>, Past) {
        self.ends_the_drag();
        self.keeps_the_live_one(faces);
        let is_as_before = self.was_empty && self.pieces.is_empty();
        let is_new = self.was_changed && !is_as_before;
        let painted = is_new.then(|| self.painted(self.whole(), faces)).flatten();
        let kept = is_new.then(|| painted.unwrap_or(self.kept));
        let past = Past {
            pieces: self.pieces,
            steps: self.steps,
        };
        (self.clean, kept, past)
    }

    fn look<'a>(&self, faces: &'a Faces) -> Look<'a> {
        Look {
            faces,
            unit: self.unit,
        }
    }

    fn most(&self) -> Spot {
        let (width, height) = self.clean.size();
        (width as f32, height as f32)
    }

    fn held(&self, (x, y): Spot) -> Spot {
        let (width, height) = self.most();
        (x.clamp(0.0, width), y.clamp(0.0, height))
    }

    fn chosen_one(&self) -> Option<&Piece> {
        self.pieces.get(self.chosen?)
    }

    fn under(&self, at: Spot, faces: &Faces) -> Option<usize> {
        let look = self.look(faces);
        let there = self
            .pieces
            .iter()
            .rposition(|piece| piece.meets(at, look))?;
        let writes_on_it = self.tool == Tool::Text && self.pieces.get(there).is_some_and(is_blur);
        (!writes_on_it).then_some(there)
    }

    pub fn over(&self, at: Spot, faces: &Faces) -> Over {
        let look = self.look(faces);
        let chosen = self.chosen_one().filter(|_| self.live.is_none());
        if let Some(chosen) = chosen {
            match chosen.pull_at(at, look) {
                Some(_) if chosen.is_line() => return Over::End,
                Some(pull) => return Over::Side(pull),
                None if chosen.meets(at, look) => return Over::Chosen,
                None => {}
            }
        }
        match self.under(at, faces) {
            Some(_) => Over::Piece,
            None => Over::Nothing,
        }
    }

    pub fn hold(&self, faces: &Faces) -> Option<Hold> {
        let chosen = self.chosen_one().filter(|_| self.live.is_none())?;
        Some(chosen.hold(self.look(faces)))
    }

    fn painted(&self, there: Dots, faces: &Faces) -> Option<Picture> {
        let look = self.look(faces);
        let size = IntSize::from_wh(there.width, there.height)?;
        let mut onto = Pixmap::from_vec(self.clean.part(there)?.dots(), size)?;
        for (index, piece) in self.pieces.iter().enumerate() {
            let covers = piece.covers(look, self.clean.size());
            let is_there = covers.is_some_and(|covers| meet(covers, there));
            if is_there && self.rewritten != Some(index) {
                piece.paint(&mut onto, (there.x, there.y), look, false);
            }
        }
        Picture::new(there.width, there.height, onto.take())
    }

    fn draws_what_is_stale(&mut self, faces: &Faces) {
        if let Some(there) = self.stale.take()
            && let Some(painted) = self.painted(there, faces)
        {
            self.kept.takes((there.x, there.y), &painted);
            grown(&mut self.changed, Some(there));
        }
    }

    fn draws_anew(&mut self, piece: &Piece, faces: &Faces) {
        let covers = piece.covers(self.look(faces), self.clean.size());
        grown(&mut self.stale, covers);
        self.touched = true;
    }

    fn remembers(&mut self, step: Step) {
        if self.steps.len() >= MOST_STEPS {
            self.steps.remove(0);
        }
        self.steps.push(step);
        self.was_changed = true;
    }

    fn swaps(&mut self, index: usize, new: Piece, faces: &Faces) -> Option<Piece> {
        self.draws_anew(&new, faces);
        let there = self.pieces.get_mut(index)?;
        let old = std::mem::replace(there, new);
        self.draws_anew(&old, faces);
        Some(old)
    }

    fn removes(&mut self, index: usize, faces: &Faces) -> Option<Piece> {
        let is_there = index < self.pieces.len();
        let old = is_there.then(|| self.pieces.remove(index))?;
        self.draws_anew(&old, faces);
        Some(old)
    }

    fn keeps_the_live_one(&mut self, faces: &Faces) {
        let Some(piece) = self.live.take() else {
            return;
        };
        self.touched = true;
        let is_nothing = piece.is_nothing(self.unit);
        match self.rewritten.take() {
            Some(index) if is_nothing => {
                if let Some(old) = self.removes(index, faces) {
                    self.remembers(Step::Removed(index, old));
                }
            }
            Some(index) => {
                self.chosen = Some(index);
                let is_new = self.pieces.get(index) != Some(&piece);
                if let Some(old) = self.swaps(index, piece, faces).filter(|_| is_new) {
                    self.remembers(Step::Changed(index, old));
                }
            }
            None if is_nothing => {}
            None => {
                self.draws_anew(&piece, faces);
                self.chosen = Some(self.pieces.len());
                self.pieces.push(piece);
                self.remembers(Step::Added);
            }
        }
    }

    pub fn presses(&mut self, at: Spot, twice: bool, faces: &Faces) {
        let was_writing = self.is_writing();
        self.keeps_the_live_one(faces);
        self.touched = true;
        let look = self.look(faces);
        let writes = self.tool == Tool::Text;
        let chosen = self.chosen_one().filter(|_| !was_writing);
        let pull = chosen.and_then(|chosen| chosen.pull_at(at, look));
        let is_on_it = chosen.is_some_and(|chosen| chosen.meets(at, look));
        if pull.is_none() && !is_on_it {
            self.chosen = self.under(at, faces).filter(|_| writes);
        }
        let from = self.held(at);
        self.clicked = pull.is_none().then_some(from);
        if let Some(before) = self.chosen_one().cloned() {
            if twice && is_text(&before) && pull.is_none() {
                self.clicked = None;
                self.draws_anew(&before, faces);
                self.rewritten = self.chosen.take();
                self.live = Some(before);
            } else {
                self.drag = Some(Drag { before, from, pull });
            }
        } else if !self.is_full() {
            self.begins(from, faces);
        }
    }

    fn begins(&mut self, at: Spot, faces: &Faces) {
        let shape = match self.tool {
            Tool::Arrow => Shape::Arrow(at, at),
            Tool::Line => Shape::Line(at, at),
            Tool::Box => Shape::Box(at, at),
            Tool::Oval => Shape::Oval(at, at),
            Tool::Pen => Shape::Pen(vec![at]),
            Tool::Text => Shape::Text(at, String::new()),
            Tool::Blur => Shape::Blur(at, at),
        };
        let writes = self.tool == Tool::Text;
        let mut piece = Piece {
            shape,
            ink: self.ink,
            size: if writes {
                self.wide.letters()
            } else {
                self.wide.line()
            },
            plate: self.plate,
        };
        if writes {
            self.clicked = None;
            let (_, high) = self.look(faces).label("", piece.size);
            piece = self.fitted(piece.moved((0.0, -high / 2.0)), faces);
        }
        self.live = Some(piece);
    }

    fn fitted(&self, mut piece: Piece, faces: &Faces) -> Piece {
        let look = self.look(faces);
        let (width, height) = self.most();
        if let Shape::Text(at, text) = &mut piece.shape {
            let (wide, high) = look.label(text, piece.size);
            piece.size *= (width / wide).min(height / high).min(1.0);
            let (wide, high) = look.label(text, piece.size);
            let right = (width - wide).max(0.0);
            let bottom = (height - high).max(0.0);
            *at = (at.0.clamp(0.0, right), at.1.clamp(0.0, bottom));
        }
        piece
    }

    pub fn moves(&mut self, at: Spot, even: bool, faces: &Faces) {
        let to = self.held(at);
        let most = self.most();
        if let Some(from) = self.clicked {
            if (to.0 - from.0).hypot(to.1 - from.1) < STILL * self.unit {
                return;
            }
            self.clicked = None;
        }
        if let (Some(drag), Some(index)) = (&self.drag, self.chosen) {
            let look = self.look(faces);
            let (x, y) = (to.0 - drag.from.0, to.1 - drag.from.1);
            let moved = if let Some(pull) = drag.pull {
                let knob = drag.before.knob(pull, look);
                let to = self.held((knob.0 + x, knob.1 + y));
                drag.before.pulled(pull, to, even, most, look)
            } else {
                let [left, top, width, height] = drag.before.bounds(look);
                let within = |by: f32, from: f32, long: f32, most: f32| {
                    by.clamp((-from).min(0.0), (most - from - long).max(0.0))
                };
                let x = within(x, left, width, most.0);
                drag.before.moved((x, within(y, top, height, most.1)))
            };
            if !moved.is_nothing(self.unit) {
                self.swaps(index, moved, faces);
            }
            return;
        }
        self.touched |= self.live.is_some();
        let is_line = self.live.as_ref().is_some_and(Piece::is_line);
        match self.live.as_mut().map(|piece| &mut piece.shape) {
            Some(
                Shape::Arrow(from, end)
                | Shape::Line(from, end)
                | Shape::Box(from, end)
                | Shape::Oval(from, end)
                | Shape::Blur(from, end),
            ) => {
                *end = if even {
                    evened(*from, to, is_line, most)
                } else {
                    to
                };
            }
            Some(Shape::Pen(points)) if points.len() < MOST_POINTS => points.push(to),
            _ => {}
        }
    }

    fn ends_the_drag(&mut self) {
        let drag = self.drag.take().zip(self.chosen);
        if let Some((Drag { before, .. }, index)) = drag
            && self.pieces.get(index) != Some(&before)
        {
            self.remembers(Step::Changed(index, before));
        }
    }

    pub fn lets_go(&mut self, faces: &Faces) {
        self.ends_the_drag();
        let under = self.clicked.take();
        let under = under.and_then(|at| self.under(at, faces));
        if under.is_some() {
            self.live = None;
            self.chosen = under;
            self.touched = true;
        } else if !self.is_writing() {
            self.keeps_the_live_one(faces);
        }
    }

    pub fn takes_the_tool(&mut self, tool: Tool, faces: &Faces) {
        self.lets_it_be(faces);
        self.tool = tool;
    }

    pub fn lets_it_be(&mut self, faces: &Faces) -> bool {
        self.ends_the_drag();
        self.keeps_the_live_one(faces);
        self.touched = true;
        self.chosen.take().is_some()
    }

    fn alters(&mut self, alter: impl FnOnce(&mut Piece), faces: &Faces) {
        self.touched = true;
        if let Some(mut live) = self.live.take() {
            alter(&mut live);
            self.live = Some(self.fitted(live, faces));
            return;
        }
        let chosen = self.chosen.filter(|_| self.drag.is_none());
        let Some((index, old)) = chosen.zip(self.chosen_one().cloned()) else {
            return;
        };
        let mut new = old.clone();
        alter(&mut new);
        let new = self.fitted(new, faces);
        if new != old {
            self.swaps(index, new, faces);
            self.remembers(Step::Changed(index, old));
        }
    }

    pub fn takes_the_ink(&mut self, ink: Ink, faces: &Faces) {
        self.ink = ink;
        if self.stands().has_a_line {
            self.alters(|piece| piece.ink = ink, faces);
        }
    }

    pub fn takes_the_width(&mut self, wide: Wide, faces: &Faces) {
        if !self.stands().has_a_line {
            return;
        }
        self.wide = wide;
        let sizes = |piece: &mut Piece| {
            piece.size = if is_text(piece) {
                wide.letters()
            } else {
                wide.line()
            };
        };
        self.alters(sizes, faces);
    }

    pub fn turns_the_plate(&mut self, faces: &Faces) {
        let stands = self.stands();
        if stands.writes {
            let plate = !stands.plate;
            self.plate = plate;
            self.alters(|piece| piece.plate = plate, faces);
        }
    }

    pub fn drops_the_chosen_one(&mut self, faces: &Faces) {
        if self.live.is_some() || self.drag.is_some() {
            return;
        }
        if let Some(index) = self.chosen.take()
            && let Some(old) = self.removes(index, faces)
        {
            self.remembers(Step::Removed(index, old));
        }
    }

    pub fn types(&mut self, letter: char, faces: &Faces) {
        let look = self.look(faces);
        let most = self.most().0;
        let Some(mut live) = self.live.take_if(|live| is_text(live)) else {
            return;
        };
        if let Shape::Text(_, text) = &mut live.shape
            && !letter.is_control()
            && text.chars().count() < MOST_LETTERS
        {
            text.push(letter);
            if look.label(text, live.size).0 > most {
                text.pop();
            }
        }
        self.live = Some(self.fitted(live, faces));
        self.touched = true;
    }

    pub fn takes_a_letter_back(&mut self) {
        if let Some(Piece {
            shape: Shape::Text(_, text),
            ..
        }) = &mut self.live
        {
            text.pop();
            self.touched = true;
        }
    }

    pub fn ends_the_text(&mut self, faces: &Faces) {
        self.keeps_the_live_one(faces);
    }

    pub fn steps_back(&mut self, faces: &Faces) -> bool {
        self.clicked = None;
        if let Some((drag, index)) = self.drag.take().zip(self.chosen) {
            self.swaps(index, drag.before, faces);
            return true;
        }
        let there = self.live.take().is_some();
        self.touched |= there;
        let old = self.rewritten.take();
        if let Some(old) = old.and_then(|index| self.pieces.get(index)).cloned() {
            self.draws_anew(&old, faces);
        }
        there
    }

    pub fn undoes(&mut self, faces: &Faces) {
        if self.steps_back(faces) {
            return;
        }
        let Some(step) = self.steps.pop() else {
            return;
        };
        self.was_changed = true;
        self.chosen = None;
        match step {
            Step::Added => {
                let last = self.pieces.len().saturating_sub(1);
                self.removes(last, faces);
            }
            Step::Changed(index, old) => {
                self.swaps(index, old, faces);
            }
            Step::Removed(index, old) => {
                self.draws_anew(&old, faces);
                self.pieces.insert(index.min(self.pieces.len()), old);
            }
        }
    }

    pub fn changes(&mut self, faces: &Faces) -> Option<(Dots, Picture)> {
        if !std::mem::take(&mut self.touched) {
            return None;
        }
        self.draws_what_is_stale(faces);
        let look = self.look(faces);
        let live = self.live.as_ref();
        let now = live.and_then(|piece| piece.covers(look, self.kept.size()));
        grown(&mut self.changed, self.seen.take());
        grown(&mut self.changed, now);
        self.seen = now;
        let there = self.changed.take()?;
        let kept = self.kept.part(there)?;
        let picture = match live {
            Some(live) => {
                let size = IntSize::from_wh(there.width, there.height)?;
                let mut onto = Pixmap::from_vec(kept.dots(), size)?;
                live.paint(&mut onto, (there.x, there.y), look, true);
                Picture::new(there.width, there.height, onto.take())?
            }
            None => kept,
        };
        Some((there, picture))
    }
}

#[cfg(test)]
mod tests;
