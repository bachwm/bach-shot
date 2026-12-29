use std::fs;
use std::os::unix::net::UnixListener;
use std::thread;

use serde_json::json;

use super::*;

fn window([x, y, width, height]: [f64; 4], active: bool) -> Window {
    let area = Area {
        x,
        y,
        width,
        height,
    };
    Window { area, active }
}

fn answered(
    name: &str,
    ways: usize,
    serves: impl Fn(&mut UnixStream) + Send + 'static,
    asks: impl Fn(&Path) -> Option<Vec<Window>>,
) -> Option<Vec<Window>> {
    let name = format!("bach-shot-{name}-{}", std::process::id());
    let path = std::env::temp_dir().join(name);
    let listener = UnixListener::bind(&path).unwrap();
    let desktop = thread::spawn(move || {
        for _ in 0..ways {
            serves(&mut listener.accept().unwrap().0);
        }
    });
    let told = asks(&path);
    fs::remove_file(path).unwrap();
    desktop.join().unwrap();
    told
}

fn hears(line: &mut UnixStream, asked: &[u8]) {
    let mut heard = vec![0; asked.len()];
    line.read_exact(&mut heard).unwrap();
    assert_eq!(heard, asked);
}

#[test]
fn bach_tells_what_is_seen_of_each_window() {
    let serves = |line: &mut UnixStream| {
        hears(line, b"bach-control 1\n");
        line.write_all(b"{\"bach-control\":1}\n").unwrap();
        hears(line, b"windows\n");
        let seen = json!({"x": 0, "y": 24, "width": 960, "height": 1056});
        let windows = json!({"windows": [{"seen": seen, "active": true}, {"seen": null}]});
        line.write_all(format!("{windows}\n").as_bytes()).unwrap();
    };
    let told = answered("bach", 1, serves, of_bach);
    let there = window([0.0, 24.0, 960.0, 1056.0], true);
    assert_eq!(told, Some(vec![there]));
}

#[test]
fn hyprland_tells_the_windows_of_the_workspaces_in_sight_with_the_upper_ones_first() {
    let client = |x: i32, workspace: &str, used: i64, more: Value| {
        let mut client = json!({
            "at": [x, 10], "size": [300, 200], "workspace": {"name": workspace},
            "mapped": true, "hidden": false, "floating": false,
            "fullscreen": 0, "focusHistoryID": used,
        });
        let own = client.as_object_mut().unwrap();
        own.extend(more.as_object().unwrap().clone());
        client
    };
    let floats = json!({"floating": true});
    let clients = json!([
        client(1, "mail", 0, json!({})),
        client(2, "2", 3, floats.clone()),
        client(3, "mail", 2, floats.clone()),
        client(10, "mail", 10, floats),
        client(4, "mail", 1, json!({"fullscreen": 2})),
        client(5, "mail", 4, json!({"hidden": true})),
        client(6, "mail", 5, json!({"mapped": false})),
        client(7, "special:notes", 6, json!({})),
        client(8, "special:music", 7, json!({})),
        client(0, "mail", 9, json!({"pinned": true, "floating": true})),
        client(9, "mail", 8, json!({"visible": false, "floating": true})),
    ]);
    let monitors = json!([
        {"activeWorkspace": {"name": "mail"}, "specialWorkspace": {"name": "special:notes"}},
        {"activeWorkspace": {"name": "4"}, "specialWorkspace": {"name": ""}},
    ]);
    let serves = move |line: &mut UnixStream| {
        hears(line, b"j/");
        let mut first = [0];
        line.read_exact(&mut first).unwrap();
        let answer = if first == *b"m" { &monitors } else { &clients };
        line.write_all(answer.to_string().as_bytes()).unwrap();
        let _ = line.read(&mut [0; 16]);
    };
    let told = answered("hyprland", 2, serves, of_hyprland).unwrap();
    let there = told.iter().map(|window| (window.area.x, window.active));
    assert_eq!(
        there.collect::<Vec<_>>(),
        [
            (0.0, false),
            (7.0, false),
            (10.0, false),
            (3.0, false),
            (4.0, false),
            (1.0, true)
        ]
    );
    assert_eq!(told[1], window([7.0, 10.0, 300.0, 200.0], false));
}

#[test]
fn sway_tells_the_windows_that_can_be_seen_with_the_upper_ones_first() {
    let view = |x: i32, seen: bool, focused: bool| {
        let rect = json!({"x": x, "y": 0, "width": 640, "height": 480});
        json!({"rect": rect, "visible": seen, "focused": focused, "nodes": []})
    };
    let tabs = json!({"nodes": [view(3, false, false), view(4, true, true)]});
    let workspace = json!({
        "nodes": [view(5, true, false), tabs],
        "floating_nodes": [view(1, true, false), view(2, true, false)],
    });
    let beside = json!({"nodes": [], "floating_nodes": [view(6, true, false)]});
    let tree = json!({"nodes": [{"nodes": [workspace]}, {"nodes": [beside]}]}).to_string();
    let serves = move |line: &mut UnixStream| {
        hears(line, b"i3-ipc\0\0\0\0");
        hears(line, &TREE.to_ne_bytes());
        let long = u32::try_from(tree.len()).unwrap().to_ne_bytes();
        let head = [b"i3-ipc".as_slice(), &long, &TREE.to_ne_bytes()];
        line.write_all(&head.concat()).unwrap();
        line.write_all(tree.as_bytes()).unwrap();
        let _ = line.read(&mut [0]);
    };
    let told = answered("sway", 1, serves, of_sway).unwrap();
    let there = told.iter().map(|window| (window.area.x, window.active));
    assert_eq!(
        there.collect::<Vec<_>>(),
        [
            (2.0, false),
            (1.0, false),
            (6.0, false),
            (5.0, false),
            (4.0, true)
        ]
    );
}

#[test]
fn nonsense_or_no_desktop_that_is_known_tells_nothing() {
    let serves = |line: &mut UnixStream| line.write_all(b"nonsense that is long\n").unwrap();
    assert_eq!(answered("nonsense-bach", 1, serves, of_bach), None);
    assert_eq!(answered("nonsense-sway", 1, serves, of_sway), None);
    assert_eq!(answered("nonsense-hypr", 1, serves, of_hyprland), None);
    assert_eq!(seen(|_| None), None);
    assert_eq!(seen(|_| Some("/nowhere".into())), None);
}
