use bach_kit::keys::{Keys, Pressed};
use bach_kit::look::Faces;
use bach_kit::window::Dots;
use bach_kit::window::picture::Picture;
use wayland_client::QueueHandle;
use wayland_client::protocol::wl_shm::WlShm;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;

use crate::bar::{Bar, NEAR, PLATE_KEY, Press, Stands, THINNER, WIDER};
use crate::board::{Board, Over, Past};
use crate::draw::{Look, Stamp};
use crate::hold::Side;
use crate::pane::Curtain;
use crate::piece::{Ink, Tool, Wide};
use crate::program::Program;
use crate::veil::Shows;

const UNDO: char = 'z';
const TWICE_WITHIN_MS: u32 = 400;
const TWICE_NEAR: f64 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    Kept,
    Dropped,
}

pub struct Drawing {
    curtain: Curtain,
    board: Board,
    bar: Bar,
    mark: Dots,
    under: Option<Press>,
    held: Option<Press>,
    grip: Option<(f32, f32)>,
    pressed: Option<(u32, (f64, f64))>,
    ends: Option<Ends>,
}

pub struct Drawn {
    pub whole: Picture,
    pub kept: Option<Picture>,
    pub past: Option<Past>,
}

impl Drawing {
    pub fn new(curtain: Curtain, board: Board, bar: Bar, mark: Dots) -> Self {
        Self {
            curtain,
            board,
            bar,
            mark,
            under: None,
            held: None,
            grip: None,
            pressed: None,
            ends: None,
        }
    }

    pub fn curtain(&mut self) -> &mut Curtain {
        &mut self.curtain
    }

    pub fn has_ended(&self) -> bool {
        self.ends.is_some()
    }

    pub fn ends(&mut self, ends: Ends) {
        self.ends.get_or_insert(ends);
    }

    pub fn ended(self, faces: &Faces) -> Drawn {
        let mut veil = self.curtain.veil;
        let mark = self.mark;
        let (clean, kept, past) = self.board.ends(faces);
        veil.takes(mark, &clean);
        let is_kept = self.ends == Some(Ends::Kept);
        Drawn {
            whole: veil.bright(),
            kept: kept.filter(|_| is_kept),
            past: is_kept.then_some(past),
        }
    }

    pub fn shows(
        &mut self,
        look: &Look,
        shm: &WlShm,
        handle: &QueueHandle<Program>,
    ) -> Result<(), String> {
        if !self.curtain.pane.is_ready() {
            return Ok(());
        }
        if let Some((there, picture)) = self.board.changes(&look.faces) {
            let there = Dots {
                x: self.mark.x + there.x,
                y: self.mark.y + there.y,
                ..there
            };
            self.curtain.veil.takes(there, &picture);
        }
        let unit = self.curtain.unit;
        let stands = Stands {
            under: self.under,
            ..self.board.stands()
        };
        let corner = (self.mark.x, self.mark.y);
        let hold = self.board.hold(&look.faces);
        let hold = hold.map(|hold| hold.stamps(corner, unit));
        let (left, top) = self.bar.corner();
        let bar = self.bar.paint(look, stands, unit).map(|picture| Stamp {
            picture,
            x: (left * unit).round() as i32,
            y: (top * unit).round() as i32,
        });
        let wanted = Shows {
            mark: Some(self.mark),
            stamps: hold.into_iter().flatten().chain(bar).collect(),
            drawn: self.curtain.veil.drawn(),
        };
        self.curtain.shows(wanted, shm, handle)
    }

    fn on_the_picture(&self, (x, y): (f64, f64)) -> (f32, f32) {
        let unit = self.curtain.unit;
        let (left, top) = (self.mark.x as f32, self.mark.y as f32);
        (x as f32 * unit - left, y as f32 * unit - top)
    }

    fn is_near_the_picture(&self, at: (f64, f64)) -> bool {
        let (x, y) = self.on_the_picture(at);
        let near = NEAR * self.curtain.unit;
        let along = |at: f32, long: u32| (-near..=long as f32 + near).contains(&at);
        along(x, self.mark.width) && along(y, self.mark.height)
    }

    pub fn moves(&mut self, at: (f64, f64), even: bool, faces: &Faces) -> Shape {
        if self.has_ended() {
            return Shape::Default;
        }
        if let Some(grip) = self.grip {
            self.bar.goes(at, grip);
            return Shape::Grabbing;
        }
        let there = self.on_the_picture(at);
        self.board.moves(there, even, faces);
        self.under = self.bar.at(at);
        match self.under {
            Some(Press::Grip) => return Shape::Grab,
            Some(_) => return Shape::Pointer,
            None if self.bar.holds(at) => return Shape::Default,
            None => {}
        }
        let over = self.board.over(there, faces);
        match over {
            Over::Side(pull) => match (pull.across, pull.down) {
                (Side::Middle, _) => Shape::NsResize,
                (_, Side::Middle) => Shape::EwResize,
                (across, down) if across == down => Shape::NwseResize,
                _ => Shape::NeswResize,
            },
            Over::End => Shape::Move,
            _ if !self.is_near_the_picture(at) => Shape::Default,
            Over::Chosen => Shape::Move,
            Over::Piece => Shape::Pointer,
            Over::Nothing if self.board.is_full() => Shape::NotAllowed,
            Over::Nothing if self.board.tool == Tool::Text => Shape::Text,
            Over::Nothing => Shape::Crosshair,
        }
    }

    fn is_pressed_twice(&mut self, at: (f64, f64), now: u32) -> bool {
        let twice = self.pressed.is_some_and(|(before, was)| {
            now.wrapping_sub(before) < TWICE_WITHIN_MS
                && (at.0 - was.0).hypot(at.1 - was.1) < TWICE_NEAR
        });
        self.pressed = (!twice).then_some((now, at));
        twice
    }

    pub fn presses(&mut self, at: (f64, f64), time: u32, faces: &Faces) {
        if self.has_ended() {
            return;
        }
        let twice = self.is_pressed_twice(at, time);
        self.held = self.bar.at(at);
        if self.held == Some(Press::Grip) {
            if twice {
                self.bar.goes_home();
            } else {
                self.grip = Some(self.bar.grip(at));
            }
            return;
        }
        if self.bar.holds(at) {
            return;
        }
        let there = self.on_the_picture(at);
        let is_on_a_knob = matches!(self.board.over(there, faces), Over::Side(_) | Over::End);
        if is_on_a_knob || self.is_near_the_picture(at) {
            self.board.presses(there, twice, faces);
        }
    }

    pub fn lets_go(&mut self, faces: &Faces) {
        if self.has_ended() {
            return;
        }
        self.grip = None;
        self.board.lets_go(faces);
        let held = self.held.take();
        if let Some(press) = held.filter(|_| held == self.under) {
            self.does(press, faces);
        }
    }

    pub fn loses_the_pointer(&mut self, faces: &Faces) {
        if self.has_ended() {
            return;
        }
        self.held = None;
        self.under = None;
        self.grip = None;
        self.board.lets_go(faces);
    }

    pub fn steps_back(&mut self, faces: &Faces) {
        if self.has_ended() {
            return;
        }
        self.board.steps_back(faces);
    }

    fn does(&mut self, press: Press, faces: &Faces) {
        match press {
            Press::Tool(tool) => self.board.takes_the_tool(tool, faces),
            Press::Ink(ink) => self.board.takes_the_ink(ink, faces),
            Press::Wide(wide) => self.board.takes_the_width(wide, faces),
            Press::Plate => self.board.turns_the_plate(faces),
            Press::Grip => {}
            Press::Undo => {
                self.board.undoes(faces);
            }
            Press::Done => self.ends(Ends::Kept),
            Press::Drop => self.ends(Ends::Dropped),
        }
    }

    pub fn is_hit(&mut self, keys: &mut Keys, code: u32, faces: &Faces) {
        if self.has_ended() {
            return;
        }
        self.pressed = None;
        let mut typed = Vec::new();
        let pressed = keys.pressed(code, |letter| typed.push(letter));
        let latin = keys.latin(code);
        let writes = self.board.is_writing();
        if !writes && (pressed == Pressed::Backspace || keys.is_delete(code)) {
            self.board.drops_the_chosen_one(faces);
            return;
        }
        match pressed {
            Pressed::Enter if writes => self.board.ends_the_text(faces),
            Pressed::Enter => self.does(Press::Done, faces),
            Pressed::Escape if writes => self.steps_back(faces),
            Pressed::Escape => {
                if !self.board.lets_it_be(faces) {
                    self.does(Press::Drop, faces);
                }
            }
            Pressed::Backspace => self.board.takes_a_letter_back(),
            Pressed::Letters if writes => {
                for letter in typed {
                    self.board.types(letter, faces);
                }
            }
            Pressed::Letters => {
                let wide = self.board.stands().wide;
                let mut letters = typed.into_iter().chain(latin);
                let known = letters.find_map(|letter| called(letter, wide));
                if let Some(press) = known {
                    self.does(press, faces);
                }
            }
            Pressed::Nothing if latin == Some(UNDO) && keys.is_with_ctrl(code) => {
                self.does(Press::Undo, faces);
            }
            Pressed::Nothing => {}
        }
    }
}

fn called(letter: char, wide: Wide) -> Option<Press> {
    let letter = letter.to_ascii_lowercase();
    let mut tools = Tool::ALL.into_iter();
    let tool = tools.find(|tool| tool.key() == letter).map(Press::Tool);
    let ink = Ink::ALL.into_iter().find(|ink| ink.key() == letter);
    tool.or(ink.map(Press::Ink)).or(match letter {
        THINNER => Some(Press::Wide(wide.thinner())),
        WIDER => Some(Press::Wide(wide.wider())),
        PLATE_KEY => Some(Press::Plate),
        _ => None,
    })
}
