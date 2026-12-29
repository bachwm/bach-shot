use crate::keys::Keys;
use wayland_client::QueueHandle;
use wayland_client::protocol::wl_keyboard::WlKeyboard;
use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;

use crate::pane::Place;
use crate::program::Program;

#[derive(Default)]
pub struct Hands {
    keyboard: Option<WlKeyboard>,
    pub keys: Option<Keys>,
    pointer: Option<(WlPointer, Option<WpCursorShapeDeviceV1>)>,
    pub entered: u32,
    pub over: Option<Place>,
    pub at: (f64, f64),
    shown: Option<Shape>,
}

impl Hands {
    pub fn have(
        &mut self,
        seat: &WlSeat,
        (types, points): (bool, bool),
        shapes: Option<&WpCursorShapeManagerV1>,
        handle: &QueueHandle<Program>,
    ) {
        if types && self.keyboard.is_none() {
            self.keyboard = Some(seat.get_keyboard(handle, ()));
        } else if !types {
            self.keyboard = None;
        }
        if points && self.pointer.is_none() {
            let pointer = seat.get_pointer(handle, ());
            let shape = shapes.map(|shapes| shapes.get_pointer(&pointer, handle, ()));
            self.pointer = Some((pointer, shape));
        } else if !points {
            self.pointer = None;
            self.over = None;
        }
    }

    pub fn come_over(&mut self, place: Option<Place>, serial: u32, at: (f64, f64)) {
        self.over = place;
        self.entered = serial;
        self.at = at;
        self.shown = None;
    }

    pub fn lets_all_go(&mut self) {
        self.over = None;
    }

    pub fn points(&mut self, wanted: Shape) {
        let shape = self.pointer.as_ref().and_then(|(_, shape)| shape.as_ref());
        if let Some(shape) = shape.filter(|_| self.over.is_some() && self.shown != Some(wanted)) {
            shape.set_shape(self.entered, wanted);
            self.shown = Some(wanted);
        }
    }
}
