use std::fs::File;
use std::io::Write;
use std::os::fd::OwnedFd;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::Duration;

use wayland_client::QueueHandle;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_device_v1::ExtDataControlDeviceV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_manager_v1::ExtDataControlManagerV1;
use wayland_protocols::ext::data_control::v1::client::ext_data_control_source_v1::ExtDataControlSourceV1;

use crate::program::Program;

const PICTURE: [&str; 1] = ["image/png"];
const TEXT: [&str; 5] = [
    "text/plain;charset=utf-8",
    "text/plain",
    "UTF8_STRING",
    "STRING",
    "TEXT",
];
const AT_ONCE: usize = 16;
const LAST_PASTE_WITHIN: Duration = Duration::from_secs(30);

pub struct Clip {
    pub manager: ExtDataControlManagerV1,
    pub device: ExtDataControlDeviceV1,
    held: Option<(ExtDataControlSourceV1, Arc<[u8]>)>,
    writing: Sender<()>,
    written: Receiver<()>,
}

impl Clip {
    pub fn new(manager: ExtDataControlManagerV1, device: ExtDataControlDeviceV1) -> Self {
        let (writing, written) = channel();
        Self {
            manager,
            device,
            held: None,
            writing,
            written,
        }
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    pub fn takes_the_picture(&mut self, file: Arc<[u8]>, handle: &QueueHandle<Program>) {
        self.takes(file, &PICTURE, handle);
    }

    pub fn takes_the_link(&mut self, link: &[u8], handle: &QueueHandle<Program>) {
        self.takes(link.into(), &TEXT, handle);
    }

    fn takes(&mut self, bytes: Arc<[u8]>, kinds: &[&str], handle: &QueueHandle<Program>) {
        let source = self.manager.create_data_source(handle, ());
        for kind in kinds {
            source.offer((*kind).to_owned());
        }
        self.device.set_selection(Some(&source));
        if let Some((before, _)) = self.held.replace((source, bytes)) {
            before.destroy();
        }
    }

    pub fn is_gone(&mut self, source: &ExtDataControlSourceV1) {
        if let Some((own, _)) = self.held.take_if(|(own, _)| own == source) {
            own.destroy();
        }
    }

    pub fn ends_once_all_is_written(self) {
        drop(self.writing);
        let _ = self.written.recv_timeout(LAST_PASTE_WITHIN);
    }

    pub fn is_asked(&self, source: &ExtDataControlSourceV1, by: OwnedFd) {
        let held = self.held.as_ref().filter(|(own, _)| own == source);
        let Some((_, bytes)) = held.filter(|(_, bytes)| Arc::strong_count(bytes) < AT_ONCE) else {
            return;
        };
        let bytes = Arc::clone(bytes);
        let writing = self.writing.clone();
        let writes = move || {
            let _ = File::from(by).write_all(&bytes);
            drop(writing);
        };
        let _ = thread::Builder::new().spawn(writes);
    }
}
