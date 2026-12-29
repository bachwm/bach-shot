use tiny_skia::Pixmap;

use super::Dots;

pub use super::DOT;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Turned {
    pub quarters: u8,
    pub flipped: bool,
}

#[derive(Clone)]
pub struct Picture {
    width: u32,
    height: u32,
    dots: Vec<u8>,
}

impl Picture {
    pub fn new(width: u32, height: u32, dots: Vec<u8>) -> Option<Self> {
        let long = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(DOT)?;
        (long > 0 && dots.len() == long).then_some(Self {
            width,
            height,
            dots,
        })
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn row(&self, y: u32) -> &[u8] {
        let long = self.width as usize * DOT;
        let from = y as usize * long;
        self.dots.get(from..from + long).unwrap_or_default()
    }

    pub fn dots(self) -> Vec<u8> {
        self.dots
    }

    pub fn solid(mut self) -> Self {
        for [.., last] in self.dots.as_chunks_mut::<DOT>().0 {
            *last = u8::MAX;
        }
        self
    }

    pub fn takes(&mut self, (left, top): (u32, u32), piece: &Self) {
        let long = self.width as usize * DOT;
        let rows = self.dots.chunks_exact_mut(long).skip(top as usize);
        for (y, row) in (0..piece.height).zip(rows) {
            let there = row.as_chunks_mut::<DOT>().0.iter_mut().skip(left as usize);
            for (dot, new) in there.zip(piece.row(y).as_chunks::<DOT>().0) {
                *dot = *new;
            }
        }
    }

    pub fn upright(self, turned: Turned) -> Self {
        if turned == Turned::default() {
            return self;
        }
        let (width, height) = (self.width, self.height);
        let sides = if turned.quarters % 2 == 1 {
            (height, width)
        } else {
            (width, height)
        };
        let (right, bottom) = (width - 1, height - 1);
        let mut dots = Vec::with_capacity(self.dots.len());
        for y in 0..sides.1 {
            for x in 0..sides.0 {
                let x = if turned.flipped { sides.0 - 1 - x } else { x };
                let (from_x, from_y) = match turned.quarters % 4 {
                    0 => (x, y),
                    1 => (right - y, x),
                    2 => (right - x, bottom - y),
                    _ => (y, bottom - x),
                };
                let at = (from_y as usize * width as usize + from_x as usize) * DOT;
                dots.extend_from_slice(self.dots.get(at..at + DOT).unwrap_or_default());
            }
        }
        Self {
            width: sides.0,
            height: sides.1,
            dots,
        }
    }

    pub fn part(&self, part: Dots) -> Option<Self> {
        let left = part.x as usize * DOT;
        let long = part.width as usize * DOT;
        let rows = (part.y..part.y.checked_add(part.height)?).map(|y| self.row(y));
        let rows: Option<Vec<&[u8]>> = rows.map(|row| row.get(left..left + long)).collect();
        Self::new(part.width, part.height, rows?.concat())
    }

    pub fn darker(&self, by: u8) -> Self {
        let kept = u16::from(u8::MAX - by);
        let dark = |part: &u8| (u16::from(*part) * kept / 255) as u8;
        Self {
            dots: self.dots.iter().map(dark).collect(),
            ..*self
        }
    }

    pub fn png(&self) -> Result<Vec<u8>, String> {
        let failed = |error: png::EncodingError| format!("cannot write the picture: {error}");
        let mut file = Vec::new();
        let mut encoder = png::Encoder::new(&mut file, self.width, self.height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(failed)?;
        let dots = self.dots.as_chunks::<DOT>().0.iter();
        let colours: Vec<u8> = dots
            .flat_map(|&[blue, green, red, _]| [red, green, blue])
            .collect();
        writer.write_image_data(&colours).map_err(failed)?;
        writer.finish().map_err(failed)?;
        Ok(file)
    }

    pub fn shrunk(&self, (width, height): (u32, u32)) -> Option<Pixmap> {
        let (width, height) = (width.clamp(1, self.width), height.clamp(1, self.height));
        let share = |at: u32, long: u32, whole: u32| {
            let side = |at: u32| (u64::from(at) * u64::from(whole) / u64::from(long)) as u32;
            side(at)..side(at + 1).max(side(at) + 1)
        };
        let mut small = Pixmap::new(width, height)?;
        let columns: Vec<_> = (0..width).map(|x| share(x, width, self.width)).collect();
        let rows = small.data_mut().chunks_exact_mut(width as usize * DOT);
        for (y, row) in (0..).zip(rows) {
            let from = share(y, height, self.height);
            let mut sums = vec![[0_u64; 3]; width as usize];
            for y in from.clone() {
                let dots = self.row(y).as_chunks::<DOT>().0;
                for (sum, columns) in sums.iter_mut().zip(&columns) {
                    let near = dots.get(columns.start as usize..columns.end as usize);
                    for [blue, green, red, _] in near.unwrap_or_default() {
                        for (sum, part) in sum.iter_mut().zip([red, green, blue]) {
                            *sum += u64::from(*part);
                        }
                    }
                }
            }
            let dots = row.as_chunks_mut::<DOT>().0.iter_mut();
            for ((dot, sum), columns) in dots.zip(sums).zip(&columns) {
                let count = (from.len() * columns.len()).max(1) as u64;
                let [red, green, blue] = sum.map(|sum| (sum / count) as u8);
                *dot = [red, green, blue, u8::MAX];
            }
        }
        Some(small)
    }
}

#[cfg(test)]
mod tests;
