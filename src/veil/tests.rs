use std::rc::Rc;

use tiny_skia::{Color, Pixmap};

use crate::colours::AURORA;

use super::*;

const WIDE: u32 = 90;
const HIGH: u32 = 70;
const MARK: Dots = Dots {
    x: 30,
    y: 25,
    width: 20,
    height: 16,
};

fn veil() -> Veil {
    let dots = (0..WIDE * HIGH).flat_map(|at| [(at % 251) as u8, (at / WIDE) as u8, 200, 0]);
    Veil::new(
        Picture::new(WIDE, HIGH, dots.collect()).unwrap(),
        1.0,
        AURORA,
    )
}

fn at(rows: &[u8], x: u32, y: u32) -> [u8; 3] {
    let at = (y * WIDE + x) as usize * DOT;
    rows[at..at + 3].try_into().unwrap()
}

fn stamp(x: i32, y: i32, alpha: u8) -> Stamp {
    let mut picture = Pixmap::new(4, 4).unwrap();
    picture.fill(Color::from_rgba8(255, 255, 255, alpha));
    Stamp {
        picture: Rc::new(picture),
        x,
        y,
    }
}

#[test]
fn only_what_is_marked_keeps_its_brightness_behind_a_bright_edge() {
    let veil = veil();
    let shows = Shows {
        mark: Some(MARK),
        ..Shows::default()
    };
    let rows = veil.rows(&shows, 0..HIGH);
    let bright = |x, y| at(veil.bright.row(y), x, 0);
    let dark = |x, y| at(veil.dark.row(y), x, 0);
    for y in 0..HIGH {
        for x in 0..WIDE {
            let inside = (30..50).contains(&x) && (25..41).contains(&y);
            let deep = (32..48).contains(&x) && (27..39).contains(&y);
            let seen = at(&rows, x, y);
            if deep {
                assert_eq!(seen, bright(x, y), "{x} {y}");
            } else if inside {
                let [blue, green, red] = seen;
                let is_the_edge = blue >= 0xa8 && green >= 0x86 && red <= 0x9a;
                assert!(is_the_edge, "{x} {y} {seen:?}");
            }
        }
    }
    assert_eq!(at(&rows, 0, 0), dark(0, 0));
    assert_eq!(at(&rows, 80, 30), dark(80, 30));
    assert!(at(&rows, 51, 30)[1] > dark(51, 30)[1] + 60);
    assert_eq!(at(&rows, 40, 2), dark(40, 2));
}

#[test]
fn what_changed_covers_every_dot_that_differs() {
    let veil = veil();
    let none = Shows::default();
    let marked = |x, y, width, height| Shows {
        mark: Some(Dots {
            x,
            y,
            width,
            height,
        }),
        stamps: vec![stamp(x as i32 - 2, y as i32 - 2, 128)],
        drawn: 0,
    };
    let all = [
        none,
        marked(30, 25, 20, 16),
        marked(31, 25, 1, 1),
        marked(0, 0, WIDE, HIGH),
        marked(80, 60, 10, 10),
    ];
    for before in &all {
        for now in &all {
            let (old, new) = (veil.rows(before, 0..HIGH), veil.rows(now, 0..HIGH));
            let part = veil.changed(Some(before), now);
            for (x, y) in (0..WIDE).flat_map(|x| (0..HIGH).map(move |y| (x, y))) {
                let covered = part.is_some_and(|part| {
                    (part.x..part.x + part.width).contains(&x)
                        && (part.y..part.y + part.height).contains(&y)
                });
                assert!(covered || at(&old, x, y) == at(&new, x, y), "{x} {y}");
            }
            assert_eq!(part.is_none(), before == now);
        }
    }
    assert_eq!(veil.changed(None, &Shows::default()), Some(veil.whole()));
}

#[test]
fn a_stamp_lies_over_the_rows_it_reaches_and_ends_at_the_edges() {
    let veil = veil();
    let shows = Shows {
        stamps: vec![stamp(-2, -3, 255), stamp(88, 10, 255), stamp(20, 20, 0)],
        ..Shows::default()
    };
    let rows = veil.rows(&shows, 0..HIGH);
    let white = [255; 3];
    assert_eq!(at(&rows, 1, 0), white);
    assert_ne!(at(&rows, 2, 0), white);
    assert_ne!(at(&rows, 1, 1), white);
    assert_eq!(at(&rows, 89, 13), white);
    assert_ne!(at(&rows, 0, 11), white);
    assert_eq!(at(&rows, 21, 21), at(veil.dark.row(21), 21, 0));
}

#[test]
fn what_was_drawn_since_a_sheet_was_filled_is_what_is_filled_again() {
    let mut veil = veil();
    let shows = |veil: &Veil| Shows {
        mark: Some(MARK),
        drawn: veil.drawn(),
        ..Shows::default()
    };
    let white = |width: u32, height: u32| {
        let dots = vec![255; (width * height) as usize * DOT];
        Picture::new(width, height, dots).unwrap()
    };
    let there = |x, y| Dots {
        x,
        y,
        width: 3,
        height: 2,
    };
    let first = shows(&veil);
    veil.takes(there(34, 30), &white(3, 2));
    let second = shows(&veil);
    veil.takes(there(40, 32), &white(3, 2));
    let third = shows(&veil);
    assert_eq!(veil.changed(Some(&second), &third), Some(there(40, 32)));
    let both = Dots::with(there(34, 30), there(40, 32));
    assert_eq!(veil.changed(Some(&first), &third), Some(both));
    assert_eq!(veil.changed(Some(&third), &third), None);
    let rows = veil.rows(&third, 0..HIGH);
    assert_eq!(at(&rows, 36, 31), [255; 3]);
    assert_eq!(at(&rows, 42, 33), [255; 3]);
    assert_ne!(at(&rows, 37, 31), [255; 3]);
    for _ in 0..=REMEMBERS {
        veil.takes(there(34, 30), &white(3, 2));
    }
    let last = shows(&veil);
    assert_eq!(veil.changed(Some(&first), &last), Some(veil.whole()));
}
