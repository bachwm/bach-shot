use bach_kit::window::Dots;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    pub area: Area,
    pub active: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub screen: usize,
    pub area: Area,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    screen: usize,
    from: (f64, f64),
    to: (f64, f64),
}

const SLIPS: f64 = 4.0;

pub struct Pick {
    screens: Vec<Area>,
    windows: Vec<Window>,
    under: Option<usize>,
    mark: Option<Mark>,
    drag: Option<Drag>,
}

impl Area {
    pub fn is_about(self, (width, height): (u32, u32)) -> bool {
        let near = |one: f64, other: u32| (one - f64::from(other)).abs() <= 1.0;
        near(self.width, width) && near(self.height, height)
    }

    fn holds(self, (x, y): (f64, f64)) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.width && y < self.y + self.height
    }

    fn within(self, other: Self) -> Option<Self> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let width = (self.x + self.width).min(other.x + other.width) - x;
        let height = (self.y + self.height).min(other.y + other.height) - y;
        (width > 0.0 && height > 0.0).then_some(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn dots(self, screen: Self, (width, height): (u32, u32)) -> Dots {
        let side = |from: f64, long: f64, whole: f64, dots: u32| {
            let unit = f64::from(dots) / whole.max(1.0);
            let at = |place: f64| (place * unit).round().clamp(0.0, dots.into()) as u32;
            let (from, to) = (at(from), at(from + long));
            let from = from.min(dots.saturating_sub(1));
            (from, to.saturating_sub(from).max(1))
        };
        let (x, across) = side(self.x - screen.x, self.width, screen.width, width);
        let (y, down) = side(self.y - screen.y, self.height, screen.height, height);
        Dots {
            x,
            y,
            width: across,
            height: down,
        }
    }
}

impl Drag {
    fn area(self, screen: Area) -> Option<Area> {
        let ((x, y), (to_x, to_y)) = (self.from, self.to);
        let area = Area {
            x: x.min(to_x),
            y: y.min(to_y),
            width: (x - to_x).abs(),
            height: (y - to_y).abs(),
        };
        let slipped = area.width < SLIPS && area.height < SLIPS;
        area.within(screen).filter(|_| !slipped)
    }
}

impl Pick {
    pub fn new(screens: Vec<Area>, windows: Vec<Window>) -> Self {
        let mut pick = Self {
            screens,
            windows,
            under: None,
            mark: None,
            drag: None,
        };
        let active = pick.windows.iter().find(|window| window.active);
        pick.mark = active.and_then(|window| {
            let share = |screen: &Area| {
                let seen = window.area.within(*screen);
                seen.map_or(0.0, |seen| seen.width * seen.height)
            };
            let screens = pick.screens.iter().enumerate();
            let (screen, area) =
                screens.max_by(|(_, one), (_, other)| share(one).total_cmp(&share(other)))?;
            Some(Mark {
                screen,
                area: window.area.within(*area)?,
            })
        });
        pick
    }

    pub fn screen(&self, index: usize) -> Option<Area> {
        self.screens.get(index).copied()
    }

    pub fn standing(&self) -> usize {
        let marked = self.mark.map_or(0, |mark| mark.screen);
        self.under.unwrap_or(marked)
    }

    fn whole(&self, screen: usize) -> Option<Mark> {
        Some(Mark {
            screen,
            area: self.screen(screen)?,
        })
    }

    fn at(&self, screen: usize, (x, y): (f64, f64)) -> Option<(f64, f64)> {
        let area = self.screen(screen)?;
        Some((area.x + x, area.y + y))
    }

    fn window_at(&self, screen: usize, at: (f64, f64)) -> Option<Mark> {
        let area = self.screen(screen)?;
        let mut there = self
            .windows
            .iter()
            .filter_map(|window| window.area.within(area));
        there
            .find(|window| window.holds(at))
            .map(|area| Mark { screen, area })
            .or_else(|| self.whole(screen))
    }

    pub fn comes_to(&mut self, screen: usize) {
        self.under = Some(screen);
    }

    pub fn moves(&mut self, screen: usize, to: (f64, f64)) {
        self.under = Some(screen);
        let Some(at) = self.at(screen, to) else {
            return;
        };
        match &mut self.drag {
            Some(drag) => drag.to = at,
            None => self.mark = self.window_at(screen, at),
        }
    }

    pub fn presses(&mut self, screen: usize, at: (f64, f64)) {
        self.moves(screen, at);
        self.drag = self.at(screen, at).map(|at| Drag {
            screen,
            from: at,
            to: at,
        });
    }

    pub fn lets_go(&mut self) -> Option<Mark> {
        let taken = self.dragged();
        self.drag.take()?;
        taken.or(self.mark)
    }

    pub fn forgets_the_drag(&mut self) {
        self.drag = None;
    }

    fn dragged(&self) -> Option<Mark> {
        let drag = self.drag?;
        let area = drag.area(self.screen(drag.screen)?)?;
        Some(Mark {
            screen: drag.screen,
            area,
        })
    }

    pub fn marked(&self) -> Option<Mark> {
        self.dragged().or(self.mark)
    }

    pub fn monitor(&self) -> Option<Mark> {
        self.whole(self.standing())
    }
}

#[cfg(test)]
mod tests;
