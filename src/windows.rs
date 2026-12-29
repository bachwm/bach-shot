use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::pick::{Area, Window};

const ANSWERS_WITHIN: Duration = Duration::from_secs(1);
const LONGEST: u64 = 16 << 20;
const TREE: u32 = 4;

pub fn seen(named: impl Fn(&str) -> Option<OsString>) -> Option<Vec<Window>> {
    let set = |name: &str| named(name).filter(|value| !value.is_empty());
    let of_bach = || of_bach(set("BACH_SOCKET")?.as_ref());
    let of_hyprland = || {
        let folder = PathBuf::from(set("XDG_RUNTIME_DIR")?).join("hypr");
        let own = folder.join(set("HYPRLAND_INSTANCE_SIGNATURE")?);
        of_hyprland(&own.join(".socket.sock"))
    };
    let of_sway = || of_sway(set("SWAYSOCK")?.as_ref());
    of_bach().or_else(of_hyprland).or_else(of_sway)
}

fn line_to(socket: &Path) -> Option<UnixStream> {
    let line = UnixStream::connect(socket).ok()?;
    line.set_read_timeout(Some(ANSWERS_WITHIN)).ok()?;
    line.set_write_timeout(Some(ANSWERS_WITHIN)).ok()?;
    Some(line)
}

fn area(value: &Value) -> Option<Area> {
    let side = |name: &str| value.get(name)?.as_f64();
    Some(Area {
        x: side("x")?,
        y: side("y")?,
        width: side("width")?,
        height: side("height")?,
    })
}

fn is(value: &Value, name: &str) -> bool {
    value.get(name).and_then(Value::as_bool) == Some(true)
}

fn all<'a>(value: &'a Value, name: &str) -> impl DoubleEndedIterator<Item = &'a Value> {
    let list = value.get(name).and_then(Value::as_array);
    list.map(Vec::as_slice).unwrap_or_default().iter()
}

fn of_bach(socket: &Path) -> Option<Vec<Window>> {
    let mut line = line_to(socket)?;
    let mut answers = BufReader::new(line.try_clone().ok()?);
    let mut says = |asked: &[u8]| {
        line.write_all(asked).ok()?;
        let mut answer = Vec::new();
        let mut one = answers.by_ref().take(LONGEST);
        one.read_until(b'\n', &mut answer).ok()?;
        serde_json::from_slice::<Value>(&answer).ok()
    };
    says(b"bach-control 1\n")?;
    let told = says(b"windows\n")?;
    told.get("windows")?;
    let windows = all(&told, "windows").filter_map(|window| {
        Some(Window {
            area: area(window.get("seen")?)?,
            active: is(window, "active"),
        })
    });
    Some(windows.collect())
}

fn of_hyprland(socket: &Path) -> Option<Vec<Window>> {
    let says = |asked: &[u8]| {
        let mut line = line_to(socket)?;
        line.write_all(asked).ok()?;
        let mut answer = Vec::new();
        line.take(LONGEST).read_to_end(&mut answer).ok()?;
        serde_json::from_slice::<Value>(&answer).ok()
    };
    in_hyprland(&says(b"j/monitors")?, &says(b"j/clients")?)
}

fn in_hyprland(monitors: &Value, clients: &Value) -> Option<Vec<Window>> {
    let shown = |kind: &str| -> Vec<&str> {
        let monitors = monitors.as_array().into_iter().flatten();
        let names = monitors.filter_map(|monitor| monitor.get(kind)?.get("name")?.as_str());
        names.filter(|name| !name.is_empty()).collect()
    };
    let (usual, special) = (shown("activeWorkspace"), shown("specialWorkspace"));
    let windows = clients.as_array()?.iter().filter_map(|window| {
        let workspace = window.get("workspace")?.get("name")?.as_str()?;
        let is_above = special.contains(&workspace);
        let is_shown = is_above || usual.contains(&workspace);
        let is_covered = window.get("visible").and_then(Value::as_bool) == Some(false);
        if !is_shown || is_covered || !is(window, "mapped") || is(window, "hidden") {
            return None;
        }
        let pair = |name: &str| {
            let pair = window.get(name)?.as_array()?.as_slice();
            let [one, other] = pair else { return None };
            Some((one.as_f64()?, other.as_f64()?))
        };
        let ((x, y), (width, height)) = (pair("at")?, pair("size")?);
        let used = window.get("focusHistoryID")?.as_i64()?;
        let full = window.get("fullscreen").and_then(Value::as_i64) > Some(0);
        let order = (
            !is(window, "pinned"),
            !is_above,
            !is(window, "floating"),
            !full,
            used,
        );
        let area = Area {
            x,
            y,
            width,
            height,
        };
        let active = used == 0;
        Some((order, Window { area, active }))
    });
    let mut windows: Vec<_> = windows.collect();
    windows.sort_by_key(|(order, _)| *order);
    Some(windows.into_iter().map(|(_, window)| window).collect())
}

fn of_sway(socket: &Path) -> Option<Vec<Window>> {
    let mut line = line_to(socket)?;
    let asks = [b"i3-ipc".as_slice(), &[0; 4], &TREE.to_ne_bytes()];
    line.write_all(&asks.concat()).ok()?;
    let mut head = [0; 14];
    line.read_exact(&mut head).ok()?;
    let long = u32::from_ne_bytes(*head.get(6..)?.first_chunk()?);
    let mut answer = Vec::new();
    let mut rest = line.take(LONGEST.min(long.into()));
    rest.read_to_end(&mut answer).ok()?;
    let (mut floating, mut tiled) = (Vec::new(), Vec::new());
    in_sway(
        &serde_json::from_slice(&answer).ok()?,
        &mut tiled,
        &mut floating,
    );
    floating.append(&mut tiled);
    Some(floating)
}

fn in_sway(node: &Value, own: &mut Vec<Window>, floating: &mut Vec<Window>) {
    if is(node, "visible")
        && let Some(area) = node.get("rect").and_then(area)
    {
        let active = is(node, "focused");
        own.push(Window { area, active });
    }
    for inner in all(node, "floating_nodes").rev() {
        let mut above = Vec::new();
        in_sway(inner, &mut above, floating);
        floating.append(&mut above);
    }
    for inner in all(node, "nodes") {
        in_sway(inner, own, floating);
    }
}

#[cfg(test)]
mod tests;
