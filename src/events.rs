use bach_kit::hands::{LEFT_BUTTON, Mouse, RIGHT_BUTTON};
use bach_kit::hears;
use wayland_client::globals::GlobalListContents;
use wayland_client::protocol::wl_buffer::WlBuffer;
use wayland_client::protocol::wl_callback::WlCallback;
use wayland_client::protocol::wl_compositor::WlCompositor;
use wayland_client::protocol::wl_keyboard::WlKeyboard;
use wayland_client::protocol::wl_output::{self, WlOutput};
use wayland_client::protocol::wl_pointer::WlPointer;
use wayland_client::protocol::wl_region::WlRegion;
use wayland_client::protocol::wl_registry::WlRegistry;
use wayland_client::protocol::wl_seat::WlSeat;
use wayland_client::protocol::wl_shm::WlShm;
use wayland_client::protocol::wl_shm_pool::WlShmPool;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop, event_created_child,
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
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::ExtImageCopyCaptureFrameV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_manager_v1::ExtImageCopyCaptureManagerV1;
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_session_v1::ExtImageCopyCaptureSessionV1;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::WpCursorShapeDeviceV1;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_manager_v1::WpCursorShapeManagerV1;
use wayland_protocols::wp::viewporter::client::wp_viewport::WpViewport;
use wayland_protocols::wp::viewporter::client::wp_viewporter::WpViewporter;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_manager_v1::ZxdgOutputManagerV1;
use wayland_protocols::xdg::xdg_output::zv1::client::zxdg_output_v1::{self, ZxdgOutputV1};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::ZwlrLayerShellV1;
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1;
use wayland_protocols_wlr::screencopy::v1::client::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    self, ZwlrLayerSurfaceV1,
};

use crate::pane::{Answer, Place};
use crate::program::Program;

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

hears!(Program, WlRegistry, GlobalListContents, |_, _, _, _, _| {});
hears!(Program, WlSurface, Place, |_, _, _, _, _| {});
hears!(Program, WlCallback, Place, |program, _, _, place, _| {
    program.is_answered(*place, Answer::Frame)
});
hears!(Program, WlBuffer, (), |program, buffer, _, (), _| program
    .is_free_again(buffer));
hears!(
    Program,
    ZwlrLayerSurfaceV1,
    Place,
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
    Program,
    ZxdgOutputV1,
    usize,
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
hears!(Program, WlOutput, usize, |program, _, event, screen, _| {
    let screen = program.screens.get_mut(*screen);
    if let (Some(screen), wl_output::Event::Geometry { transform, .. }) = (screen, event) {
        screen.transform = transform.into_result().ok();
    }
});
hears!(
    Program,
    ZwlrScreencopyFrameV1,
    usize,
    |program, _, event, screen, handle| {
        let shm = program.shm();
        let there = program.screens.get_mut(*screen);
        if let Some(shot) = there.and_then(|there| there.shot.as_mut()) {
            shot.hears_the_older_way(event, *screen, &shm, handle);
        }
    }
);
hears!(
    Program,
    ExtImageCopyCaptureSessionV1,
    usize,
    |program, _, event, screen, handle| {
        let shm = program.shm();
        let there = program.screens.get_mut(*screen);
        if let Some(shot) = there.and_then(|there| there.shot.as_mut()) {
            shot.hears(event, *screen, &shm, handle);
        }
    }
);
hears!(
    Program,
    ExtImageCopyCaptureFrameV1,
    usize,
    |program, _, event, screen, _| {
        let there = program.screens.get_mut(*screen);
        if let Some(shot) = there.and_then(|there| there.shot.as_mut()) {
            shot.hears_of_its_frame(event);
        }
    }
);
hears!(
    Program,
    ExtDataControlSourceV1,
    (),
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

hears!(Program, WlSeat, (), |program, seat, event, (), handle| {
    let shapes = program.shapes.as_ref();
    program.hands.hears_the_seat(seat, event, shapes, handle);
    if !program.hands.have_a_mouse() {
        program.loses_the_pointer();
    }
});
hears!(Program, WlKeyboard, (), |program, _, event, (), _| {
    if let Some(key) = program.keyboard.hears(event) {
        program.is_hit(key);
    }
});
hears!(Program, WlPointer, (), |program, _, event, (), handle| {
    match program.hands.hears_the_pointer(event) {
        Some(Mouse::Comes) => program.has_the_pointer(false),
        Some(Mouse::Moves) => program.has_the_pointer(true),
        Some(Mouse::Leaves) => program.loses_the_pointer(),
        Some(Mouse::Presses(LEFT_BUTTON, time)) => program.presses(time),
        Some(Mouse::Presses(RIGHT_BUTTON, _)) => program.gives_up(),
        Some(Mouse::LetsGo(LEFT_BUTTON)) => program.lets_go(handle),
        _ => {}
    }
});
