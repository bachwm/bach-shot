use std::os::fd::{AsFd, OwnedFd};

use rustix::fs::{MemfdFlags, SealFlags, fcntl_add_seals, ftruncate, memfd_create};
use rustix::io::Errno;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Dispatch, QueueHandle};
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;

use super::{DOT, Dots, signed};

const MOST: usize = 2;

pub struct Sheet<T> {
    memory: OwnedFd,
    buffer: WlBuffer,
    size: (u32, u32),
    given: bool,
    pub holds: Option<T>,
}

pub struct Sheets<T> {
    all: Vec<Sheet<T>>,
}

impl<T> Default for Sheets<T> {
    fn default() -> Self {
        Self { all: Vec::new() }
    }
}

impl<T> Sheets<T> {
    pub fn all(&mut self) -> impl Iterator<Item = &mut Sheet<T>> {
        self.all.iter_mut()
    }

    pub fn is_free_again(&mut self, buffer: &WlBuffer) {
        if let Some(sheet) = self.all().find(|sheet| sheet.buffer == *buffer) {
            sheet.given = false;
        }
    }

    pub fn free<P>(
        &mut self,
        size: (u32, u32),
        format: Format,
        shm: &WlShm,
        handle: &QueueHandle<P>,
    ) -> Result<Option<&mut Sheet<T>>, String>
    where
        P: Dispatch<WlShmPool, ()> + Dispatch<WlBuffer, ()> + 'static,
    {
        self.all.retain(|sheet| sheet.given || sheet.size == size);
        if self.all.iter().all(|sheet| sheet.given) && self.all.len() < MOST {
            self.all.push(Sheet::new(size, format, shm, handle)?);
        }
        Ok(self.all().find(|sheet| !sheet.given))
    }
}

impl<T> Sheet<T> {
    pub fn new<P>(
        (width, height): (u32, u32),
        format: Format,
        shm: &WlShm,
        handle: &QueueHandle<P>,
    ) -> Result<Self, String>
    where
        P: Dispatch<WlShmPool, ()> + Dispatch<WlBuffer, ()> + 'static,
    {
        let failed = |error: Errno| format!("no memory for a picture: {error}");
        let told =
            |number: u64| i32::try_from(number).map_err(|_| "this picture is too large".to_owned());
        let row = u64::from(width) * DOT as u64;
        let bytes = row.saturating_mul(height.into());
        let [whole, across, down, along] = [
            told(bytes)?,
            told(width.into())?,
            told(height.into())?,
            told(row)?,
        ];
        let flags = MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING;
        let memory = memfd_create("bach-shot", flags).map_err(failed)?;
        ftruncate(&memory, bytes).map_err(failed)?;
        let seals = SealFlags::SHRINK | SealFlags::GROW | SealFlags::SEAL;
        fcntl_add_seals(&memory, seals).map_err(failed)?;
        let pool = shm.create_pool(memory.as_fd(), whole, handle, ());
        let buffer = pool.create_buffer(0, across, down, along, format, handle, ());
        pool.destroy();
        Ok(Self {
            memory,
            buffer,
            size: (width, height),
            given: false,
            holds: None,
        })
    }

    pub fn buffer(&self) -> &WlBuffer {
        &self.buffer
    }

    pub fn writes(&self, part: Dots, bytes: &[u8]) -> Result<(), String> {
        let across = u64::from(self.size.0);
        let row = if part.width == self.size.0 {
            bytes.len()
        } else {
            part.width as usize * DOT
        };
        for (number, row) in bytes.chunks_exact(row.max(1)).enumerate() {
            let from = (u64::from(part.y) + number as u64) * across + u64::from(part.x);
            written(&self.memory, row, from * DOT as u64)
                .map_err(|error| format!("cannot write a picture: {error}"))?;
        }
        Ok(())
    }

    pub fn read(&self) -> Result<Vec<u8>, String> {
        let mut bytes = vec![0; self.size.0 as usize * self.size.1 as usize * DOT];
        let mut filled = 0;
        while let Some(room) = bytes.get_mut(filled..).filter(|room| !room.is_empty()) {
            match rustix::io::pread(&self.memory, room, filled as u64) {
                Ok(0) => return Err("cannot read a picture".to_owned()),
                Ok(count) => filled += count,
                Err(Errno::INTR) => {}
                Err(error) => return Err(format!("cannot read a picture: {error}")),
            }
        }
        Ok(bytes)
    }

    pub fn goes_to(
        &mut self,
        surface: &WlSurface,
        changed: impl IntoIterator<Item = Dots>,
        fits: Option<(&WpViewport, (u32, u32))>,
        holds: T,
    ) {
        self.given = true;
        self.holds = Some(holds);
        surface.attach(Some(&self.buffer), 0, 0);
        for part in changed {
            let [x, y, across, down] = [part.x, part.y, part.width, part.height].map(signed);
            surface.damage_buffer(x, y, across, down);
        }
        if let Some((viewport, (width, height))) = fits {
            viewport.set_destination(signed(width), signed(height));
        }
    }
}

impl<T> Drop for Sheet<T> {
    fn drop(&mut self) {
        self.buffer.destroy();
    }
}

fn written(memory: &OwnedFd, mut bytes: &[u8], mut at: u64) -> Result<(), Errno> {
    while !bytes.is_empty() {
        match rustix::io::pwrite(memory, bytes, at) {
            Ok(0) => return Err(Errno::IO),
            Ok(count) => {
                bytes = bytes.get(count..).unwrap_or_default();
                at += count as u64;
            }
            Err(Errno::INTR) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}
