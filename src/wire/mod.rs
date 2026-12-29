pub mod picture;
mod session;
mod sheets;
mod shot;

pub use session::{flushed, listens, lost};
pub use sheets::{Sheet, Sheets};
pub use shot::{Camera, Shot};

pub const DOT: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dots {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Dots {
    pub fn whole((width, height): (u32, u32)) -> Self {
        Self {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    pub fn with(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let right = (self.x + self.width).max(other.x + other.width);
        let bottom = (self.y + self.height).max(other.y + other.height);
        Self {
            x,
            y,
            width: right - x,
            height: bottom - y,
        }
    }
}

pub fn signed(side: u32) -> i32 {
    i32::try_from(side).unwrap_or(i32::MAX)
}
