use wayland_client::globals::{BindError, GlobalList};
use wayland_client::protocol::wl_output::{Transform, WlOutput};
use wayland_client::protocol::wl_shm::{Format, WlShm};
use wayland_client::{QueueHandle, WEnum};
use wayland_protocols::ext::image_capture_source::v1::client::ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::{self as frame, ExtImageCopyCaptureFrameV1};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::{
    ExtImageCopyCaptureManagerV1, Options,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::{self as session, ExtImageCopyCaptureSessionV1};
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_frame_v1::{self as older, ZwlrScreencopyFrameV1};
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1;
use bach_kit::window::picture::{Picture, Turned};
use bach_kit::window::{DOT, Sheet, signed};

use crate::program::Program;

type Handle = QueueHandle<Program>;

pub enum Camera {
    Newer(
        ExtOutputImageCaptureSourceManagerV1,
        ExtImageCopyCaptureManagerV1,
    ),
    Older(ZwlrScreencopyManagerV1),
}

enum By {
    Newer(
        ExtImageCopyCaptureSessionV1,
        Option<ExtImageCopyCaptureFrameV1>,
    ),
    Older(ZwlrScreencopyFrameV1),
}

pub struct Shot {
    by: By,
    size: (u32, u32),
    format: Option<Format>,
    sheet: Option<Sheet<()>>,
    transform: Option<Transform>,
    ended: Option<bool>,
}

fn turned(transform: Transform) -> Turned {
    let (quarters, flipped) = match transform {
        Transform::_90 => (3, false),
        Transform::_180 => (2, false),
        Transform::_270 => (1, false),
        Transform::Flipped => (0, true),
        Transform::Flipped90 => (3, true),
        Transform::Flipped180 => (2, true),
        Transform::Flipped270 => (1, true),
        _ => (0, false),
    };
    Turned { quarters, flipped }
}

impl Camera {
    pub fn bound(globals: &GlobalList, handle: &Handle) -> Result<Self, BindError> {
        let sources = globals.bind(handle, 1..=1, ());
        let copies = globals.bind(handle, 1..=1, ());
        match (sources, copies) {
            (Ok(sources), Ok(copies)) => Ok(Self::Newer(sources, copies)),
            _ => Ok(Self::Older(globals.bind(handle, 3..=3, ())?)),
        }
    }

    pub fn takes(&self, screen: usize, output: &WlOutput, handle: &Handle) -> Shot {
        let by = match self {
            Self::Newer(sources, copies) => {
                let source = sources.create_source(output, handle, ());
                let session = copies.create_session(&source, Options::empty(), handle, screen);
                source.destroy();
                By::Newer(session, None)
            }
            Self::Older(copies) => By::Older(copies.capture_output(0, output, handle, screen)),
        };
        Shot {
            by,
            size: (0, 0),
            format: None,
            sheet: None,
            transform: None,
            ended: None,
        }
    }
}

impl Shot {
    pub fn has_ended(&self) -> bool {
        self.ended.is_some()
    }

    pub fn hears(&mut self, event: session::Event, screen: usize, shm: &WlShm, handle: &Handle) {
        match event {
            session::Event::BufferSize { width, height } => self.size = (width, height),
            session::Event::ShmFormat {
                format: WEnum::Value(format),
            } => self.can_be(format),
            session::Event::Done => self.begins(screen, shm, handle),
            session::Event::Stopped => self.ends(false),
            _ => {}
        }
    }

    pub fn hears_of_its_frame(&mut self, event: frame::Event) {
        match event {
            frame::Event::Transform {
                transform: WEnum::Value(transform),
            } => self.transform = Some(transform),
            frame::Event::Ready => self.ends(true),
            frame::Event::Failed { .. } => self.ends(false),
            _ => {}
        }
    }

    pub fn hears_the_older_way(
        &mut self,
        event: older::Event,
        screen: usize,
        shm: &WlShm,
        handle: &Handle,
    ) {
        match event {
            older::Event::Buffer {
                format: WEnum::Value(format),
                width,
                height,
                stride,
            } if u64::from(stride) == u64::from(width) * DOT as u64 => {
                self.size = (width, height);
                self.can_be(format);
            }
            older::Event::BufferDone => self.begins(screen, shm, handle),
            older::Event::Ready { .. } => self.ends(true),
            older::Event::Failed => self.ends(false),
            _ => {}
        }
    }

    fn ends(&mut self, well: bool) {
        self.ended.get_or_insert(well);
    }

    fn can_be(&mut self, format: Format) {
        let fits = matches!(format, Format::Xrgb8888 | Format::Argb8888);
        if fits && self.format != Some(Format::Xrgb8888) {
            self.format = Some(format);
        }
    }

    fn begins(&mut self, screen: usize, shm: &WlShm, handle: &Handle) {
        if self.sheet.is_some() {
            return;
        }
        let sheet = self
            .format
            .and_then(|format| Sheet::new(self.size, format, shm, handle).ok());
        let Some(sheet) = sheet else {
            self.ends(false);
            return;
        };
        match &mut self.by {
            By::Newer(session, frame) => {
                let frame = frame.insert(session.create_frame(handle, screen));
                frame.attach_buffer(sheet.buffer());
                frame.damage_buffer(0, 0, signed(self.size.0), signed(self.size.1));
                frame.capture();
            }
            By::Older(frame) => frame.copy(sheet.buffer()),
        }
        self.sheet = Some(sheet);
    }

    pub fn picture(self, of_the_monitor: Transform) -> Option<Picture> {
        let sheet = self.sheet.as_ref().filter(|_| self.ended == Some(true))?;
        let picture = Picture::new(self.size.0, self.size.1, sheet.read().ok()?)?;
        let transform = match self.by {
            By::Newer(..) => self.transform.unwrap_or(Transform::Normal),
            By::Older(_) => of_the_monitor,
        };
        Some(picture.upright(turned(transform)))
    }
}

impl Drop for Shot {
    fn drop(&mut self) {
        match &self.by {
            By::Newer(session, frame) => {
                if let Some(frame) = frame {
                    frame.destroy();
                }
                session.destroy();
            }
            By::Older(frame) => frame.destroy(),
        }
    }
}
