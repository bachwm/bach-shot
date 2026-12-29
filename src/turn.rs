use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustix::fs::{FlockOperation, flock};

const GONE_WITHIN: Duration = Duration::from_secs(2);

pub struct Turn {
    lock: Option<PathBuf>,
    own: Option<File>,
    hears: Option<UnixListener>,
}

fn held(lock: &Path) -> Result<Option<File>, String> {
    let failed = |error| format!("{}: {error}", lock.display());
    let own = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(lock)
        .map_err(failed)?;
    let ours = flock(&own, FlockOperation::NonBlockingLockExclusive).is_ok();
    Ok(ours.then_some(own))
}

fn is_gone(mut before: UnixStream) -> bool {
    if before.set_read_timeout(Some(GONE_WITHIN)).is_err() {
        return false;
    }
    match before.read(&mut [0]) {
        Ok(read) => read == 0,
        Err(error) => error.kind() == ErrorKind::ConnectionReset,
    }
}

impl Turn {
    pub fn taken(named: Option<&Path>) -> Result<Option<Self>, String> {
        let Some(named) = named else {
            return Ok(Some(Self {
                lock: None,
                own: None,
                hears: None,
            }));
        };
        let ending = |ending: &str| {
            let mut path = named.as_os_str().to_owned();
            path.push(ending);
            PathBuf::from(path)
        };
        let (lock, socket) = (ending(".lock"), ending(".sock"));
        let Some(own) = held(&lock)? else {
            return Ok(None);
        };
        if let Ok(before) = UnixStream::connect(&socket)
            && !is_gone(before)
        {
            return Err("the card of the picture before does not go away".to_owned());
        }
        let _ = fs::remove_file(&socket);
        let hears = UnixListener::bind(&socket).ok();
        let hears = hears.filter(|hears| hears.set_nonblocking(true).is_ok());
        Ok(Some(Self {
            lock: Some(lock),
            own: Some(own),
            hears,
        }))
    }

    pub fn lets_the_next_begin(&mut self) {
        self.own = None;
    }

    pub fn is_taken_again(&mut self) -> bool {
        let Some(lock) = &self.lock else {
            return true;
        };
        self.own = held(lock).ok().flatten();
        self.own.is_some()
    }

    pub fn line(&self) -> Option<&UnixListener> {
        self.hears.as_ref()
    }

    pub fn next(&self) -> Option<UnixStream> {
        let (next, _) = self.hears.as_ref()?.accept().ok()?;
        Some(next)
    }

    pub fn has_no_card(&mut self) {
        self.hears = None;
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[test]
    fn a_card_that_does_not_answer_keeps_the_next_one_from_beginning() {
        let name = format!("bach-shot-stuck-{}", std::process::id());
        let named = std::env::temp_dir().join(name);
        let mut first = Turn::taken(Some(&named)).unwrap().unwrap();
        first.lets_the_next_begin();
        thread::scope(|scope| {
            let second = scope.spawn(|| Turn::taken(Some(&named)).is_err());
            let asks = loop {
                if let Some(asks) = first.next() {
                    break asks;
                }
                assert!(!second.is_finished(), "the second one asked nobody");
                thread::sleep(Duration::from_millis(1));
            };
            assert!(second.join().unwrap());
            assert!(Turn::taken(Some(&named)).is_err());
            first.has_no_card();
            drop(asks);
        });
        assert!(Turn::taken(Some(&named)).unwrap().is_some());
        for ending in ["lock", "sock"] {
            fs::remove_file(format!("{}.{ending}", named.display())).unwrap();
        }
    }

    #[test]
    fn one_picks_at_a_time_and_the_next_waits_until_the_card_before_is_gone() {
        let name = format!("bach-shot-turn-{}", std::process::id());
        let named = std::env::temp_dir().join(name);
        let taken = || Turn::taken(Some(&named)).unwrap();
        let mut first = taken().unwrap();
        assert!(taken().is_none());
        assert!(first.next().is_none());
        first.lets_the_next_begin();
        thread::scope(|scope| {
            let next = scope.spawn(|| taken().is_some());
            let asks = loop {
                if let Some(asks) = first.next() {
                    break asks;
                }
                assert!(!next.is_finished(), "the next one asked nobody");
                thread::sleep(Duration::from_millis(1));
            };
            assert!(!next.is_finished());
            first.has_no_card();
            drop(asks);
            assert!(next.join().unwrap());
        });
        assert!(first.line().is_none());
        assert!(taken().is_some());
        for ending in ["lock", "sock"] {
            fs::remove_file(format!("{}.{ending}", named.display())).unwrap();
        }
    }
}
