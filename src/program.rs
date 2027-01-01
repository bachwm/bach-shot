use std::env;
use std::ffi::OsString;
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use bach_kit::hands::Hands;
use bach_kit::keyboard::Keyboard;
use bach_kit::keys::{Keys, Pressed};
use bach_kit::window::picture::Picture;
use bach_kit::window::{flushed, listens, lost, signed};
use rustix::event::PollFlags;
use wayland_client::globals::{BindError, GlobalList, registry_queue_init};
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_output::{Transform, WlOutput};
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_shm::WlShm;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, EventQueue, QueueHandle};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_manager_v1::ExtDataControlManagerV1;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::{
    Layer, ZwlrLayerShellV1,
};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    Anchor, KeyboardInteractivity, ZwlrLayerSurfaceV1,
};

use crate::bar::Bar;
use crate::board::{Board, Past};
use crate::card::{Card, Does, Stay, Title, in_two_lines};
use crate::clip::Clip;
use crate::colours::Colours;
use crate::draw::{AROUND, Icon, Look, Stamp, label, pill};
use crate::edit::{Drawing, Ends};
use crate::pane::{Answer, Answered, Curtain, Pane, Place, Shown};
use crate::pick::{Area, Mark, Pick};
use crate::save;
use crate::shot::{Camera, Shot};
use crate::texts::Texts;
use crate::turn::Turn;
use crate::veil::{Shows, Veil};
use crate::windows;

const NAME: &str = "bach-shot";
const FREEZES_WITHIN: Duration = Duration::from_secs(5);
const MONITOR_KEY: char = 'm';
const PILL_OFF: f64 = 48.0;
const LABEL_OFF: f64 = 8.0;

type Named = Rc<dyn Fn(&str) -> Option<OsString>>;

enum Goes {
    On,
    Until(Instant),
    Over,
}

#[derive(Default)]
pub struct Screen {
    pub output: Option<WlOutput>,
    pub area: Area,
    pub transform: Option<Transform>,
    pub shot: Option<Shot>,
}

struct Taken {
    png: Arc<[u8]>,
    file: Option<PathBuf>,
    name: String,
    first: Option<(Arc<[u8]>, PathBuf)>,
    mark: Mark,
    whole: Option<Picture>,
    past: Past,
}

struct Bound {
    compositor: WlCompositor,
    shell: ZwlrLayerShellV1,
    viewporter: WpViewporter,
    shm: WlShm,
}

pub struct Program {
    bound: Bound,
    named: Named,
    texts: Texts,
    look: Look,
    pub(crate) shapes: Option<WpCursorShapeManagerV1>,
    pub(crate) screens: Vec<Screen>,
    pub(crate) curtains: Vec<Curtain>,
    pub(crate) shown: Option<Shown>,
    pub(crate) keyboard: Keyboard,
    pub(crate) hands: Hands<Place>,
    pub(crate) clip: Option<Clip>,
    pub(crate) chosen: Option<Option<Mark>>,
    pub(crate) drawing: Option<Drawing>,
    pick: Pick,
    knows_windows: bool,
    taken: Option<Taken>,
    card: Option<Card>,
    wants_to_draw: bool,
}

pub fn run() -> Result<(), String> {
    let wayland = Connection::connect_to_env()
        .map_err(|error| format!("there is no session to take a picture of: {error}"))?;
    shoots(&wayland, Rc::new(|name: &str| env::var_os(name)))
}

fn shoots(wayland: &Connection, named: Named) -> Result<(), String> {
    let Some(mut turn) = Turn::taken(turns_at(&named).as_deref())? else {
        return Ok(());
    };
    let (mut queue, mut program) = begins(wayland, named)?;
    let handle = queue.handle();
    let late = Instant::now() + FREEZES_WITHIN;
    runs(wayland, &mut queue, &mut program, None, |program, now| {
        let settled = |screen: &Screen| screen.shot.as_ref().is_none_or(Shot::has_ended);
        if now >= late || program.screens.iter().all(settled) {
            Goes::Over
        } else {
            Goes::Until(late)
        }
    })?;
    program.hangs_the_curtains(&handle)?;
    runs(wayland, &mut queue, &mut program, None, |program, _| {
        if program.is_picking() {
            Goes::On
        } else {
            Goes::Over
        }
    })?;
    let picture = program.takes();
    flushed(wayland)?;
    let Some(picture) = picture else {
        return Ok(());
    };
    program.keeps(&picture, &handle)?;
    drop(picture);
    flushed(wayland)?;
    turn.lets_the_next_begin();
    loop {
        let goes_on = Program::stays;
        if let Some(next) = runs(wayland, &mut queue, &mut program, Some(&turn), goes_on)? {
            program.shown = None;
            queue.roundtrip(&mut program).map_err(lost)?;
            turn.has_no_card();
            drop(next);
        } else if std::mem::take(&mut program.wants_to_draw) {
            if turn.is_taken_again() {
                program.opens_the_board(&handle);
                runs(wayland, &mut queue, &mut program, None, |program, _| {
                    if program.is_drawing() {
                        Goes::On
                    } else {
                        Goes::Over
                    }
                })?;
                program.closes_the_board(&handle)?;
                flushed(wayland)?;
                turn.lets_the_next_begin();
            }
        } else if matches!(program.stays(Instant::now()), Goes::Over) {
            queue.roundtrip(&mut program).map_err(lost)?;
            drop(turn);
            if let Some(clip) = program.clip.take() {
                clip.ends_once_all_is_written();
            }
            return Ok(());
        }
    }
}

fn turns_at(named: &Named) -> Option<PathBuf> {
    let folder = PathBuf::from(named("XDG_RUNTIME_DIR")?);
    let display = named("WAYLAND_DISPLAY").map(PathBuf::from);
    let display = display.as_ref().and_then(|display| display.file_name());
    let mut name = OsString::from(NAME);
    name.push("-");
    name.push(display.unwrap_or("wayland-0".as_ref()));
    folder.is_absolute().then(|| folder.join(name))
}

fn runs(
    wayland: &Connection,
    queue: &mut EventQueue<Program>,
    program: &mut Program,
    turn: Option<&Turn>,
    mut goes_on: impl FnMut(&mut Program, Instant) -> Goes,
) -> Result<Option<UnixStream>, String> {
    let handle = queue.handle();
    loop {
        queue.dispatch_pending(program).map_err(lost)?;
        program.shows(&handle)?;
        let now = Instant::now();
        let until = match goes_on(program, now) {
            Goes::Over => return Ok(None),
            Goes::On => None,
            Goes::Until(until) => Some(until),
        };
        let line = turn.and_then(Turn::line).map(AsFd::as_fd);
        let line = line.map(|line| (line, PollFlags::IN));
        listens(wayland, queue, line, until)?;
        if let Some(next) = turn.and_then(Turn::next) {
            return Ok(Some(next));
        }
    }
}

fn begins(wayland: &Connection, named: Named) -> Result<(EventQueue<Program>, Program), String> {
    let (globals, mut queue) = registry_queue_init(wayland).map_err(lost)?;
    let handle = queue.handle();
    let missing =
        |error: BindError| format!("the session does not offer what a picture needs: {error}");
    let camera = Camera::bound(&globals, &handle).map_err(missing)?;
    let places: ZxdgOutputManagerV1 = globals.bind(&handle, 1..=3, ()).map_err(missing)?;
    let seat: WlSeat = globals.bind(&handle, 1..=9, ()).map_err(missing)?;
    let clip = globals.bind::<ExtDataControlManagerV1, _, _>(&handle, 1..=1, ());
    let mut program = Program {
        bound: Bound {
            compositor: globals.bind(&handle, 4..=5, ()).map_err(missing)?,
            shell: globals.bind(&handle, 1..=4, ()).map_err(missing)?,
            viewporter: globals.bind(&handle, 1..=1, ()).map_err(missing)?,
            shm: globals.bind(&handle, 1..=1, ()).map_err(missing)?,
        },
        texts: Texts::named(&*named),
        look: Look::new(Colours::named(&*named)).ok_or("the built-in font cannot be read")?,
        shapes: globals.bind(&handle, 1..=1, ()).ok(),
        screens: outputs(&globals, &handle),
        curtains: Vec::new(),
        shown: None,
        keyboard: Keyboard::default(),
        hands: Hands::default(),
        clip: clip.ok().map(|manager| {
            let device = manager.get_data_device(&seat, &handle, ());
            Clip::new(manager, device)
        }),
        chosen: None,
        pick: Pick::new(Vec::new(), Vec::new()),
        knows_windows: false,
        taken: None,
        card: None,
        drawing: None,
        wants_to_draw: false,
        named,
    };
    for (index, screen) in program.screens.iter_mut().enumerate() {
        if let Some(output) = &screen.output {
            places.get_xdg_output(output, &handle, index);
            screen.shot = Some(camera.takes(index, output, &handle));
        }
    }
    flushed(wayland)?;
    let windows = windows::seen(&*program.named);
    queue.roundtrip(&mut program).map_err(lost)?;
    let areas = program.screens.iter().map(|screen| screen.area).collect();
    program.knows_windows = windows.is_some();
    program.pick = Pick::new(areas, windows.unwrap_or_default());
    Ok((queue, program))
}

fn outputs(globals: &GlobalList, handle: &QueueHandle<Program>) -> Vec<Screen> {
    let all = globals.contents().clone_list().into_iter();
    all.filter(|global| global.interface == "wl_output")
        .enumerate()
        .map(|(index, global)| Screen {
            output: Some(globals.registry().bind(global.name, 2, handle, index)),
            ..Screen::default()
        })
        .collect()
}

impl Program {
    pub(crate) fn shm(&self) -> WlShm {
        self.bound.shm.clone()
    }

    fn opens<T>(
        &self,
        place: Place,
        screen: usize,
        handle: &QueueHandle<Self>,
        asks: impl FnOnce(&ZwlrLayerSurfaceV1, &WlSurface),
    ) -> Pane<T> {
        let bound = &self.bound;
        let surface = bound.compositor.create_surface(handle, place);
        let output = self.screens.get(screen);
        let output = output.and_then(|screen| screen.output.as_ref());
        let name = NAME.to_owned();
        let shell = &bound.shell;
        let layer = shell.get_layer_surface(&surface, output, Layer::Overlay, name, handle, place);
        let viewport = bound.viewporter.get_viewport(&surface, handle, ());
        asks(&layer, &surface);
        surface.commit();
        Pane::new(surface, layer, viewport)
    }

    fn hangs(
        &self,
        place: Place,
        screen: usize,
        keys: KeyboardInteractivity,
        handle: &QueueHandle<Self>,
    ) -> Pane<Shows> {
        self.opens(place, screen, handle, |layer, _| {
            layer.set_anchor(Anchor::all());
            layer.set_exclusive_zone(-1);
            layer.set_keyboard_interactivity(keys);
        })
    }

    fn hangs_the_curtains(&mut self, handle: &QueueHandle<Self>) -> Result<(), String> {
        let hint = |icon, text: &str| (icon, self.texts.text(text));
        let hints = [
            hint(Some(Icon::Window), "click-a-window"),
            hint(Some(Icon::Region), "drag-a-region"),
            hint(Some(Icon::Monitor), "take-the-monitor"),
            hint(None, "esc"),
        ];
        let known = usize::from(!self.knows_windows);
        let pictures = self.screens.iter_mut().map(|screen| {
            let transform = screen.transform.unwrap_or(Transform::Normal);
            screen.shot.take()?.picture(transform)
        });
        let there = pictures.enumerate().filter_map(|(index, picture)| {
            let area = self.pick.screen(index)?;
            let there = area.width >= 1.0 && area.height >= 1.0;
            there.then(|| Some((index, area, picture?)))
        });
        let missing = || "the session did not give a picture of every monitor".to_owned();
        let pictures: Vec<_> = there.collect::<Option<_>>().ok_or_else(missing)?;
        let (lowest, ..) = pictures.first().ok_or("there is no monitor")?;
        let first = self.pick.standing();
        let first_is_there = pictures.iter().any(|(index, ..)| *index == first);
        let first = if first_is_there { first } else { *lowest };
        for (index, area, picture) in pictures {
            let unit = (f64::from(picture.size().0) / area.width) as f32;
            let keys = if index == first {
                KeyboardInteractivity::Exclusive
            } else {
                KeyboardInteractivity::None
            };
            let pane = self.hangs(Place::Curtain(index), index, keys, handle);
            let mut fitting = (known..hints.len()).filter_map(|left_out| {
                let hung = pill(&self.look, hints.get(left_out..)?, unit)?;
                (hung.width() <= picture.size().0).then_some(Rc::new(hung))
            });
            let pill = fitting.next();
            self.curtains.push(Curtain {
                pane,
                screen: index,
                veil: Veil::new(picture, unit, self.look.colours),
                pill,
                unit,
            });
        }
        Ok(())
    }

    fn wanted(&self, curtain: &Curtain) -> Shows {
        let mark = self.pick.marked();
        let mark = mark.filter(|mark| mark.screen == curtain.screen);
        let (width, height) = curtain.veil.size();
        let area = self.pick.screen(curtain.screen).unwrap_or_default();
        let unit = f64::from(curtain.unit);
        let dots = mark.map(|mark| mark.area.dots(area, (width, height)));
        let mut stamps = Vec::new();
        if let Some(dots) = dots {
            let text = format!("{} × {}", dots.width, dots.height);
            if let Some(picture) = label(&self.look, &text, curtain.unit) {
                let off = (LABEL_OFF * unit).round() as u32;
                let above = picture.height() + off;
                let (x, y) = if dots.y >= above {
                    (dots.x, dots.y - above)
                } else {
                    (dots.x + off, dots.y + off)
                };
                let x = x.min(width.saturating_sub(picture.width() + off));
                stamps.push(Stamp {
                    picture: Rc::new(picture),
                    x: signed(x),
                    y: signed(y),
                });
            }
        }
        let here = self.pick.standing() == curtain.screen;
        if let Some(pill) = curtain.pill.as_ref().filter(|_| here) {
            let bottom = ((PILL_OFF - f64::from(AROUND)) * unit).round() as i32;
            stamps.push(Stamp {
                picture: Rc::clone(pill),
                x: (signed(width) - signed(pill.width())) / 2,
                y: signed(height) - signed(pill.height()) - bottom,
            });
        }
        Shows {
            mark: dots,
            stamps,
            drawn: 0,
        }
    }

    fn shows(&mut self, handle: &QueueHandle<Self>) -> Result<(), String> {
        let shm = &self.bound.shm;
        for at in 0..self.curtains.len() {
            let wanted = self.curtains.get(at).filter(|there| there.pane.is_ready());
            let wanted = wanted.map(|curtain| self.wanted(curtain));
            if let Some((curtain, wanted)) = self.curtains.get_mut(at).zip(wanted) {
                curtain.shows(wanted, shm, handle)?;
            }
        }
        if let Some(drawing) = &mut self.drawing {
            drawing.shows(&self.look, shm, handle)?;
        }
        if let Some(shown) = self.shown.as_mut().filter(|shown| shown.pane.is_ready()) {
            shown.shows(&self.look, &self.texts, shm, handle)?;
        }
        Ok(())
    }

    fn takes(&mut self) -> Option<Picture> {
        let curtains = std::mem::take(&mut self.curtains);
        self.hands.lets_all_go();
        let mark = self.chosen.take()??;
        let mut there = curtains.into_iter();
        let curtain = there.find(|curtain| curtain.screen == mark.screen)?;
        let area = self.pick.screen(mark.screen)?;
        let whole = curtain.veil.bright();
        let part = whole.part(mark.area.dots(area, whole.size()))?;
        self.taken = Some(Taken {
            png: Arc::default(),
            file: None,
            name: save::named(SystemTime::now(), &save::zone(&*self.named)),
            first: None,
            mark,
            whole: Some(whole),
            past: Past::default(),
        });
        Some(part)
    }

    fn keeps(&mut self, picture: &Picture, handle: &QueueHandle<Self>) -> Result<(), String> {
        let Some(taken) = &mut self.taken else {
            return Ok(());
        };
        let named = &*self.named;
        let is_clean = taken.past.is_empty();
        let (png, saved) = match taken.first.clone().filter(|_| is_clean) {
            Some((png, file)) => (png, Ok(file)),
            None => {
                let png: Arc<[u8]> = picture.png()?.into();
                let folder = save::folder(named).ok_or_else(|| "HOME is not set".to_owned());
                let name = if is_clean {
                    taken.name.clone()
                } else {
                    let first = taken.first.as_ref().map(|(_, file)| file.as_path());
                    save::drawn_on(first.unwrap_or(taken.name.as_ref()))
                };
                let saved = folder.and_then(|folder| save::saved(&folder, &name, &png));
                (png, saved)
            }
        };
        if let (true, Ok(file)) = (is_clean, &saved) {
            taken.first = Some((Arc::clone(&png), file.clone()));
        }
        let copied = self.clip.is_some();
        if let Some(clip) = &mut self.clip {
            clip.takes_the_picture(Arc::clone(&png), handle);
        }
        let title = match (&saved, copied) {
            (Ok(_), true) => Title::SavedAndCopied,
            (Ok(_), false) => Title::Saved,
            (Err(_), true) => Title::OnlyCopied,
            (Err(_), false) => Title::Lost,
        };
        let lines = match &saved {
            Ok(path) => in_two_lines(&save::for_people(path, named)),
            Err(why) => [why.clone(), String::new()],
        };
        let can = [
            (Does::Picture, copied),
            (Does::Link, copied && saved.is_ok()),
            (Does::Edit, true),
        ];
        let can = can
            .into_iter()
            .filter_map(|(does, can)| can.then_some(does));
        taken.png = png;
        taken.file = saved.ok();
        let mark = taken.mark;
        let area = self.pick.screen(mark.screen).unwrap_or_default();
        let dots = mark.area.width.max(1.0);
        let unit = (f64::from(picture.size().0) / dots) as f32;
        let leftwards = self.texts.run_leftwards();
        let room = (area.width as f32, area.height as f32);
        let look = (unit, leftwards);
        let card = Card::new(title, picture, lines, can.collect(), look, room);
        self.lays(card, mark.screen, handle);
        Ok(())
    }

    fn lays(&mut self, card: Card, screen: usize, handle: &QueueHandle<Self>) {
        let (width, height) = card.size();
        let sides = (width.ceil() as u32, height.ceil() as u32);
        let compositor = &self.bound.compositor;
        let pane = self.opens(Place::Card, screen, handle, |layer, surface| {
            layer.set_size(sides.0, sides.1);
            layer.set_anchor(Anchor::Top | Anchor::Right);
            layer.set_keyboard_interactivity(KeyboardInteractivity::None);
            let region = compositor.create_region(handle, ());
            let off = AROUND as i32;
            let inner = |side: u32| signed(side) - 2 * off;
            region.add(off, off, inner(sides.0), inner(sides.1));
            surface.set_input_region(Some(&region));
            region.destroy();
        });
        self.shown = Some(Shown {
            pane,
            card,
            stay: Stay::from(Instant::now()),
            held: None,
        });
    }

    fn opens_the_board(&mut self, handle: &QueueHandle<Self>) {
        let Some(taken) = &mut self.taken else {
            return;
        };
        let mark = taken.mark;
        let past = taken.past.clone();
        let Some((area, whole)) = self.pick.screen(mark.screen).zip(taken.whole.take()) else {
            return;
        };
        let unit = (f64::from(whole.size().0) / area.width.max(1.0)) as f32;
        let dots = mark.area.dots(area, whole.size());
        let Some(part) = whole.part(dots) else {
            return;
        };
        let place = Area {
            x: mark.area.x - area.x,
            y: mark.area.y - area.y,
            ..mark.area
        };
        let room = (area.width as f32, area.height as f32);
        let done = self.texts.text("done");
        let bar = Bar::new(
            &self.look.faces,
            done,
            self.texts.run_leftwards(),
            place,
            room,
        );
        let board = Board::new(part, past, unit, &self.look.faces);
        let keys = KeyboardInteractivity::Exclusive;
        let pane = self.hangs(Place::Board, mark.screen, keys, handle);
        let curtain = Curtain {
            pane,
            screen: mark.screen,
            veil: Veil::new(whole, unit, self.look.colours),
            pill: None,
            unit,
        };
        self.card = self.shown.take().map(|shown| shown.card);
        self.drawing = Some(Drawing::new(curtain, board, bar, dots));
    }

    fn is_drawing(&self) -> bool {
        let drawing = self.drawing.as_ref();
        drawing.is_some_and(|drawing| !drawing.has_ended())
    }

    fn closes_the_board(&mut self, handle: &QueueHandle<Self>) -> Result<(), String> {
        let (Some(drawing), Some(taken)) = (self.drawing.take(), &mut self.taken) else {
            return Ok(());
        };
        self.hands.lets_all_go();
        let screen = taken.mark.screen;
        let drawn = drawing.ended(&self.look.faces);
        taken.whole = Some(drawn.whole);
        let card = self.card.take();
        if let Some(past) = drawn.past {
            taken.past = past;
        }
        if let Some(picture) = drawn.kept {
            self.keeps(&picture, handle)?;
        } else if let Some(mut card) = card {
            card.under = None;
            self.lays(card, screen, handle);
        }
        Ok(())
    }

    fn stays(&mut self, now: Instant) -> Goes {
        if self.wants_to_draw {
            return Goes::Over;
        }
        if let Some(shown) = &mut self.shown {
            let looked_at = self.hands.over == Some(Place::Card);
            if let Some(until) = shown.stay.until(now, looked_at) {
                return Goes::Until(until);
            }
            self.shown = None;
        }
        self.taken = None;
        if self.clip.as_ref().is_some_and(Clip::is_held) {
            Goes::On
        } else {
            Goes::Over
        }
    }

    pub(crate) fn is_answered(&mut self, place: Place, answer: Answer) {
        if let (Place::Curtain(screen), Answer::Size(_, size)) = (place, &answer) {
            let area = self.pick.screen(screen).unwrap_or_default();
            if !area.is_about(*size) {
                self.gives_up();
            }
        }
        if let (Place::Board, Answer::Size(_, size)) = (place, &answer) {
            let screen = self.taken.as_ref().map(|taken| taken.mark.screen);
            let area = screen.and_then(|screen| self.pick.screen(screen));
            if !area.unwrap_or_default().is_about(*size) {
                self.ends_the_drawing();
            }
        }
        let pane: Option<&mut dyn Answered> = match place {
            Place::Board => {
                let drawing = self.drawing.as_mut();
                drawing.map(|drawing| &mut drawing.curtain().pane as _)
            }
            Place::Card => self.shown.as_mut().map(|shown| &mut shown.pane as _),
            Place::Curtain(screen) => {
                let mut curtains = self.curtains.iter_mut();
                let there = curtains.find(|curtain| curtain.screen == screen);
                there.map(|curtain| &mut curtain.pane as _)
            }
        };
        if let Some(pane) = pane {
            pane.hears(answer);
        }
    }

    pub(crate) fn is_closed(&mut self, place: Place) {
        match place {
            Place::Card => self.shown = None,
            Place::Board => self.ends_the_drawing(),
            Place::Curtain(_) => self.chosen = Some(None),
        }
    }

    pub(crate) fn is_free_again(&mut self, buffer: &WlBuffer) {
        for curtain in &mut self.curtains {
            curtain.pane.is_free_again(buffer);
        }
        if let Some(drawing) = &mut self.drawing {
            drawing.curtain().pane.is_free_again(buffer);
        }
        if let Some(shown) = &mut self.shown {
            shown.pane.is_free_again(buffer);
        }
    }

    fn ends_the_drawing(&mut self) {
        if let Some(drawing) = &mut self.drawing {
            drawing.ends(Ends::Kept);
        }
    }

    fn is_picking(&self) -> bool {
        !self.curtains.is_empty() && self.chosen.is_none()
    }

    pub(crate) fn is_hit(&mut self, code: u32) {
        if let (Some(drawing), Some(keys)) = (&mut self.drawing, &mut self.keyboard.keys) {
            drawing.is_hit(keys, code, &self.look.faces);
            return;
        }
        if !self.is_picking() {
            return;
        }
        let Some(keys) = &mut self.keyboard.keys else {
            return;
        };
        let chosen = match keys.pressed(code, |_| {}) {
            Pressed::Escape => None,
            Pressed::Enter => self.pick.marked().or_else(|| self.pick.monitor()),
            _ if keys.latin(code) == Some(MONITOR_KEY) => self.pick.monitor(),
            _ => return,
        };
        self.chosen = Some(chosen);
    }

    pub(crate) fn has_the_pointer(&mut self, moved: bool) {
        let at = self.hands.at;
        match self.hands.over {
            Some(Place::Curtain(screen)) if moved => self.pick.moves(screen, at),
            Some(Place::Curtain(screen)) => self.pick.comes_to(screen),
            _ => {}
        }
        if let Some(drawing) = &mut self.drawing {
            if self.hands.over == Some(Place::Board) {
                let keys = self.keyboard.keys.as_ref();
                let even = keys.is_some_and(Keys::is_with_shift);
                let shape = drawing.moves(at, even, &self.look.faces);
                self.hands.points(shape);
            } else {
                drawing.loses_the_pointer(&self.look.faces);
            }
            return;
        }
        let mut under = None;
        if let Some(shown) = &mut self.shown {
            let here = self.hands.over == Some(Place::Card);
            under = shown.card.at(at).filter(|_| here);
            if shown.card.under != under {
                shown.card.under = under;
                shown.pane.is_out_of_date();
            }
        }
        self.hands.points(match self.hands.over {
            Some(Place::Curtain(_)) => Shape::Crosshair,
            _ if under.is_some() => Shape::Pointer,
            _ => Shape::Default,
        });
    }

    pub(crate) fn presses(&mut self, time: u32) {
        match self.hands.over {
            Some(Place::Curtain(screen)) if self.is_picking() => {
                self.pick.presses(screen, self.hands.at);
            }
            Some(Place::Board) => {
                if let Some(drawing) = &mut self.drawing {
                    drawing.presses(self.hands.at, time, &self.look.faces);
                }
            }
            Some(Place::Card) => {
                if let Some(shown) = &mut self.shown {
                    shown.held = shown.card.under;
                }
            }
            _ => {}
        }
    }

    pub(crate) fn lets_go(&mut self, handle: &QueueHandle<Self>) {
        if self.is_picking() {
            self.chosen = self.pick.lets_go().map(Some);
        }
        if let Some(drawing) = &mut self.drawing {
            drawing.lets_go(&self.look.faces);
        }
        if let Some(shown) = &mut self.shown
            && let Some(does) = shown.held.take()
            && shown.card.under == Some(does)
        {
            self.does(does, handle);
        }
    }

    pub(crate) fn gives_up(&mut self) {
        if let Some(drawing) = &mut self.drawing {
            drawing.steps_back(&self.look.faces);
        }
        if self.is_picking() {
            self.chosen = Some(None);
        }
    }

    pub(crate) fn loses_the_pointer(&mut self) {
        self.pick.forgets_the_drag();
        self.has_the_pointer(false);
    }

    fn does(&mut self, does: Does, handle: &QueueHandle<Self>) {
        let Some(taken) = &self.taken else {
            return;
        };
        let title = match (does, &taken.file, &mut self.clip) {
            (Does::Picture, _, Some(clip)) => {
                clip.takes_the_picture(Arc::clone(&taken.png), handle);
                Title::PictureCopied
            }
            (Does::Link, Some(file), Some(clip)) => {
                clip.takes_the_link(file.as_os_str().as_bytes(), handle);
                Title::LinkCopied
            }
            (Does::Edit, ..) => {
                self.wants_to_draw = true;
                return;
            }
            _ => {
                self.shown = None;
                return;
            }
        };
        if let Some(shown) = &mut self.shown {
            shown.card.title = title;
            shown.stay = Stay::from(Instant::now());
            shown.pane.is_out_of_date();
        }
    }
}
