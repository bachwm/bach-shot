use std::env;

use crate::keys::Keys;
use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::wl_buffer::{self, WlBuffer};
use wayland_client::protocol::wl_callback::{self, WlCallback};
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_keyboard::{self, WlKeyboard};
use wayland_client::protocol::wl_output::{self, WlOutput};
use wayland_client::protocol::wl_pointer::{self, WlPointer};
use wayland_client::protocol::wl_region::WlRegion;
use wayland_client::protocol::wl_registry::{self, WlRegistry};
use wayland_client::protocol::wl_seat::{self, WlSeat};
use wayland_client::protocol::wl_shm::WlShm;
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum, delegate_noop, event_created_child,
};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_device_v1::{
    self, ExtDataControlDeviceV1,
};
use wayland_protocols::ext::data_control::v1::client::ext_data_control_manager_v1::ExtDataControlManagerV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_offer_v1::ExtDataControlOfferV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_source_v1::{
    self, ExtDataControlSourceV1,
};
use wayland_protocols::ext::image_capture_source::v1::client::ext_image_capture_source_v1::ExtImageCaptureSourceV1;
use wayland_protocols::ext::image_capture_source::v1::client::ext_output_image_capture_source_manager_v1::ExtOutputImageCaptureSourceManagerV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::{
    self, ExtImageCopyCaptureFrameV1,
};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::{
    self, ExtImageCopyCaptureSessionV1,
};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::WpCursorShapeDeviceV1;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::{self, ZxdgOutputV1};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1};
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    self, ZwlrLayerSurfaceV1,
};

use crate::pane::{Answer, Place};
use crate::program::Program;

const LEFT_BUTTON: u32 = 0x110;
const RIGHT_BUTTON: u32 = 0x111;

delegate_noop!(Program: WlCompositor);
delegate_noop!(Program: WlRegion);
delegate_noop!(Program: WlShmPool);
delegate_noop!(Program: WpViewporter);
delegate_noop!(Program: WpViewport);
delegate_noop!(Program: WpCursorShapeManagerV1);
delegate_noop!(Program: WpCursorShapeDeviceV1);
delegate_noop!(Program: ZxdgOutputManagerV1);
delegate_noop!(Program: ZwlrLayerShellV1);
delegate_noop!(Program: ExtImageCaptureSourceV1);
delegate_noop!(Program: ExtOutputImageCaptureSourceManagerV1);
delegate_noop!(Program: ExtImageCopyCaptureManagerV1);
delegate_noop!(Program: ZwlrScreencopyManagerV1);
delegate_noop!(Program: ExtDataControlManagerV1);
delegate_noop!(Program: ignore WlShm);
delegate_noop!(Program: ignore ExtDataControlOfferV1);

macro_rules! hears {
    ($object:ty, $data:ty, $event:ty, $heard:expr) => {
        impl Dispatch<$object, $data> for Program {
            fn event(
                program: &mut Self,
                object: &$object,
                event: $event,
                data: &$data,
                _: &Connection,
                handle: &QueueHandle<Self>,
            ) {
                let heard: fn(&mut Self, &$object, $event, &$data, &QueueHandle<Self>) = $heard;
                heard(program, object, event, data, handle);
            }
        }
    };
}

hears!(
    WlRegistry,
    GlobalListContents,
    wl_registry::Event,
    |_, _, _, _, _| {}
);
hears!(
    WlSurface,
    Place,
    wayland_client::protocol::wl_surface::Event,
    |_, _, _, _, _| {}
);
hears!(
    WlCallback,
    Place,
    wl_callback::Event,
    |program, _, _, place, _| program.is_answered(*place, Answer::Frame)
);
hears!(
    WlBuffer,
    (),
    wl_buffer::Event,
    |program, buffer, _, (), _| program.is_free_again(buffer)
);
hears!(
    ZwlrLayerSurfaceV1,
    Place,
    zwlr_layer_surface_v1::Event,
    |program, _, event, place, _| match event {
        zwlr_layer_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } => program.is_answered(*place, Answer::Size(serial, (width, height))),
        zwlr_layer_surface_v1::Event::Closed => program.is_closed(*place),
        _ => {}
    }
);
hears!(
    ZxdgOutputV1,
    usize,
    zxdg_output_v1::Event,
    |program, _, event, screen, _| {
        let Some(screen) = program.screens.get_mut(*screen) else {
            return;
        };
        match event {
            zxdg_output_v1::Event::LogicalPosition { x, y } => {
                (screen.area.x, screen.area.y) = (x.into(), y.into());
            }
            zxdg_output_v1::Event::LogicalSize { width, height } => {
                (screen.area.width, screen.area.height) = (width.into(), height.into());
            }
            _ => {}
        }
    }
);
hears!(
    WlOutput,
    usize,
    wl_output::Event,
    |program, _, event, screen, _| {
        let screen = program.screens.get_mut(*screen);
        if let (Some(screen), wl_output::Event::Geometry { transform, .. }) = (screen, event) {
            screen.transform = transform.into_result().ok();
        }
    }
);
hears!(
    ZwlrScreencopyFrameV1,
    usize,
    zwlr_screencopy_frame_v1::Event,
    |program, _, event, screen, handle| {
        let shm = program.shm();
        let there = program.screens.get_mut(*screen);
        if let Some(shot) = there.and_then(|there| there.shot.as_mut()) {
            shot.hears_the_older_way(event, *screen, &shm, handle);
        }
    }
);
hears!(
    ExtImageCopyCaptureSessionV1,
    usize,
    ext_image_copy_capture_session_v1::Event,
    |program, _, event, screen, handle| {
        let shm = program.shm();
        let there = program.screens.get_mut(*screen);
        if let Some(shot) = there.and_then(|there| there.shot.as_mut()) {
            shot.hears(event, *screen, &shm, handle);
        }
    }
);
hears!(
    ExtImageCopyCaptureFrameV1,
    usize,
    ext_image_copy_capture_frame_v1::Event,
    |program, _, event, screen, _| {
        let there = program.screens.get_mut(*screen);
        if let Some(shot) = there.and_then(|there| there.shot.as_mut()) {
            shot.hears_of_its_frame(event);
        }
    }
);
hears!(
    ExtDataControlSourceV1,
    (),
    ext_data_control_source_v1::Event,
    |program, source, event, (), _| {
        let Some(clip) = &mut program.clip else {
            return;
        };
        match event {
            ext_data_control_source_v1::Event::Send { fd, .. } => clip.is_asked(source, fd),
            ext_data_control_source_v1::Event::Cancelled => clip.is_gone(source),
            _ => {}
        }
    }
);

impl Dispatch<ExtDataControlDeviceV1, ()> for Program {
    fn event(
        _: &mut Self,
        _: &ExtDataControlDeviceV1,
        event: ext_data_control_device_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_data_control_device_v1::Event::Selection { id: Some(offer) }
        | ext_data_control_device_v1::Event::PrimarySelection { id: Some(offer) } = event
        {
            offer.destroy();
        }
    }

    event_created_child!(Program, ExtDataControlDeviceV1, [
        ext_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ExtDataControlOfferV1, ()),
    ]);
}

hears!(
    WlSeat,
    (),
    wl_seat::Event,
    |program, seat, event, (), handle| {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(has),
        } = event
        {
            let types = has.contains(wl_seat::Capability::Keyboard);
            let points = has.contains(wl_seat::Capability::Pointer);
            let shapes = program.shapes.as_ref();
            program.hands.have(seat, (types, points), shapes, handle);
            if !points {
                program.loses_the_pointer();
            }
        }
    }
);
hears!(
    WlKeyboard,
    (),
    wl_keyboard::Event,
    |program, _, event, (), _| match event {
        wl_keyboard::Event::Keymap {
            format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
            fd,
            size,
        } => {
            let locale = crate::texts::locale("LC_CTYPE", |name| env::var_os(name));
            let keymap = crate::keys::handed(&fd, size);
            program.hands.keys = keymap.and_then(|keymap| Keys::read(keymap, &locale));
        }
        wl_keyboard::Event::Key {
            key,
            state: WEnum::Value(wl_keyboard::KeyState::Pressed),
            ..
        } => program.is_hit(key),
        wl_keyboard::Event::Modifiers {
            mods_depressed,
            mods_latched,
            mods_locked,
            group,
            ..
        } => {
            if let Some(keys) = &mut program.hands.keys {
                keys.stand([mods_depressed, mods_latched, mods_locked, group]);
            }
        }
        _ => {}
    }
);
hears!(
    WlPointer,
    (),
    wl_pointer::Event,
    |program, _, event, (), handle| match event {
        wl_pointer::Event::Enter {
            serial,
            surface,
            surface_x,
            surface_y,
        } => {
            let place = surface.data::<Place>().copied();
            let at = (surface_x, surface_y);
            program.hands.come_over(place, serial, at);
            program.has_the_pointer(false);
        }
        wl_pointer::Event::Leave { .. } => {
            program.hands.lets_all_go();
            program.loses_the_pointer();
        }
        wl_pointer::Event::Motion {
            surface_x,
            surface_y,
            ..
        } => {
            program.hands.at = (surface_x, surface_y);
            program.has_the_pointer(true);
        }
        wl_pointer::Event::Button {
            time,
            button,
            state: WEnum::Value(state),
            ..
        } => match (button, state) {
            (LEFT_BUTTON, wl_pointer::ButtonState::Pressed) => program.presses(time),
            (LEFT_BUTTON, _) => program.lets_go(handle),
            (RIGHT_BUTTON, wl_pointer::ButtonState::Pressed) => program.gives_up(),
            _ => {}
        },
        _ => {}
    }
);
