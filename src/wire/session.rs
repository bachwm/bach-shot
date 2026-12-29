use std::fmt::Display;
use std::io::ErrorKind;
use std::os::fd::BorrowedFd;
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::Errno;
use wayland_client::backend::WaylandError;
use wayland_client::{Connection, EventQueue};

pub fn lost(error: impl Display) -> String {
    format!("lost the session: {error}")
}

pub fn flushed(wayland: &Connection) -> Result<bool, String> {
    match wayland.flush() {
        Ok(()) => Ok(true),
        Err(WaylandError::Io(error)) if error.kind() == ErrorKind::WouldBlock => Ok(false),
        Err(error) => Err(lost(error)),
    }
}

fn waits(lines: &[(BorrowedFd<'_>, PollFlags)], longest: Option<Duration>) -> Result<(), String> {
    let mut polled: Vec<_> = lines
        .iter()
        .map(|(line, wanted)| PollFd::from_borrowed_fd(*line, *wanted))
        .collect();
    let longest = longest.and_then(|longest| Timespec::try_from(longest).ok());
    match poll(&mut polled, longest.as_ref()) {
        Ok(_) | Err(Errno::INTR) => Ok(()),
        Err(error) => Err(format!("cannot wait for a line: {error}")),
    }
}

pub fn listens<'a, P>(
    wayland: &Connection,
    queue: &EventQueue<P>,
    others: impl IntoIterator<Item = (BorrowedFd<'a>, PollFlags)>,
    until: Option<Instant>,
) -> Result<(), String> {
    let more = if flushed(wayland)? {
        PollFlags::empty()
    } else {
        PollFlags::OUT
    };
    let Some(read) = queue.prepare_read() else {
        return Ok(());
    };
    let mut lines = vec![(read.connection_fd(), PollFlags::IN | more)];
    for line in others {
        lines.push(line);
    }
    waits(
        &lines,
        until.map(|until| until.saturating_duration_since(Instant::now())),
    )?;
    match read.read() {
        Ok(_) => Ok(()),
        Err(WaylandError::Io(error)) if error.kind() == ErrorKind::WouldBlock => Ok(()),
        Err(error) => Err(lost(error)),
    }
}
