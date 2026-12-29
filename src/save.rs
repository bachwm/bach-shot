use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tz::{DateTime, TimeZone};

const FOLDER: &str = "Screenshots";
const PICTURES: &str = "Pictures";
const NAMED: &str = "XDG_PICTURES_DIR=";
const MOST_OF_A_NAME: u32 = 100;
const OWN: u32 = 0o600;

type Named<'a> = &'a dyn Fn(&str) -> Option<OsString>;

fn home(named: Named<'_>) -> Option<PathBuf> {
    let home = PathBuf::from(named("HOME")?);
    home.is_absolute().then_some(home)
}

fn told(dirs: &str, home: &Path) -> Option<PathBuf> {
    let mut lines = dirs.lines().map(str::trim);
    let path = lines.rfind(|line| line.starts_with(NAMED))?;
    let path = path.strip_prefix(NAMED)?.strip_prefix('"')?;
    let at_home = path.strip_prefix("$HOME");
    match at_home.filter(|rest| rest.starts_with(['/', '"'])) {
        Some(rest) => Some(home.join(unquoted(rest)?.trim_start_matches('/'))),
        None => Some(PathBuf::from(unquoted(path)?)).filter(|path| path.is_absolute()),
    }
}

fn unquoted(text: &str) -> Option<String> {
    let mut whole = String::new();
    let mut letters = text.chars();
    loop {
        match letters.next()? {
            '"' => return Some(whole),
            '\\' => whole.push(letters.next()?),
            letter => whole.push(letter),
        }
    }
}

pub fn folder(named: Named<'_>) -> Option<PathBuf> {
    let home = home(named)?;
    let settings = named("XDG_CONFIG_HOME").map(PathBuf::from);
    let settings = settings.filter(|path| path.is_absolute());
    let settings = settings.unwrap_or_else(|| home.join(".config"));
    let dirs = fs::read_to_string(settings.join("user-dirs.dirs")).unwrap_or_default();
    let pictures = told(&dirs, &home).filter(|path| *path != home);
    Some(pictures.unwrap_or_else(|| home.join(PICTURES)).join(FOLDER))
}

pub fn zone(named: Named<'_>) -> TimeZone {
    let zone = match named("TZ").as_deref().map(|zone| zone.to_str()) {
        Some(Some("")) | Some(None) => return TimeZone::utc(),
        Some(Some(zone)) => TimeZone::from_posix_tz(zone),
        None => TimeZone::local(),
    };
    zone.unwrap_or_else(|_| TimeZone::utc())
}

fn stamp(now: SystemTime, zone: &TimeZone) -> String {
    let seconds = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let seconds = i64::try_from(seconds).unwrap_or_default();
    let told = DateTime::from_timespec(seconds, 0, zone.as_ref());
    told.map_or_else(
        |_| seconds.to_string(),
        |at| {
            format!(
                "{:04}{:02}{:02}_{:02}{:02}{:02}",
                at.year(),
                at.month(),
                at.month_day(),
                at.hour(),
                at.minute(),
                at.second()
            )
        },
    )
}

pub fn named(now: SystemTime, zone: &TimeZone) -> String {
    format!("screenshot_{}", stamp(now, zone))
}

pub fn drawn_on(first: &Path) -> String {
    let first = first.file_stem().unwrap_or_default();
    format!("{}_drawn", first.display())
}

pub fn saved(folder: &Path, name: &str, file: &[u8]) -> Result<PathBuf, String> {
    let failed = |path: &Path, error| format!("{}: {error}", path.display());
    fs::create_dir_all(folder).map_err(|error| failed(folder, error))?;
    for number in 1..=MOST_OF_A_NAME {
        let more = if number == 1 {
            String::new()
        } else {
            format!("_{number}")
        };
        let path = folder.join(format!("{name}{more}.png"));
        let new = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(OWN)
            .open(&path);
        let mut new = match new {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            new => new.map_err(|error| failed(&path, error))?,
        };
        if let Err(error) = new.write_all(file) {
            let _ = fs::remove_file(&path);
            return Err(failed(&path, error));
        }
        return Ok(path);
    }
    Err(failed(folder, ErrorKind::AlreadyExists.into()))
}

pub fn for_people(path: &Path, named: Named<'_>) -> String {
    let short = home(named).and_then(|home| Some(path.strip_prefix(home).ok()?.to_owned()));
    short.map_or_else(
        || path.display().to_string(),
        |short| format!("~/{}", short.display()),
    )
}

#[cfg(test)]
mod tests;
