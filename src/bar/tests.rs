use crate::colours::AURORA;

use super::*;

fn bar(leftwards: bool, picture: Area, screen: (f32, f32)) -> Bar {
    let faces = Faces::built_in().unwrap();
    Bar::new(&faces, "Done".to_owned(), leftwards, picture, screen)
}

fn area(x: f64, y: f64, width: f64, height: f64) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

fn is_on(bar: &Bar, (across, down): (f32, f32)) -> bool {
    let (x, y) = bar.at;
    x >= 0.0 && y >= 0.0 && x + bar.wide * bar.fit <= across && y + HIGH * bar.fit <= down
}

#[test]
fn the_bar_stands_below_the_picture_and_never_beside_the_screen() {
    let small = area(700.0, 200.0, 400.0, 300.0);
    let below = bar(false, small, (1920.0, 1080.0));
    assert_eq!(below.at.1, 516.0);
    assert!((below.at.0 + below.wide / 2.0 - 900.0).abs() < 1.0);
    for screen in [(1920.0, 1080.0), (640.0, 480.0), (300.0, 900.0)] {
        for picture in [
            area(0.0, 0.0, 1.0, 1.0),
            area(
                f64::from(screen.0) - 1.0,
                f64::from(screen.1) - 1.0,
                1.0,
                1.0,
            ),
            area(0.0, 0.0, screen.0.into(), screen.1.into()),
        ] {
            assert!(is_on(&bar(false, picture, screen), screen), "{screen:?}");
        }
    }
}

#[test]
fn the_bar_never_covers_a_small_picture_when_there_is_room_above() {
    let screen = (1920.0, 1080.0);
    for y in 0..=1050 {
        let bar = bar(false, area(860.0, f64::from(y), 200.0, 30.0), screen);
        let near = f64::from(NEAR);
        let (top, bottom) = (f64::from(y) - near, f64::from(y) + 30.0 + near - 0.1);
        assert!(
            !bar.holds((960.0, top)) && !bar.holds((960.0, bottom)),
            "{y}"
        );
        assert!(!bar.holds((960.0, f64::from(y) + 15.0)), "{y}");
        assert!(is_on(&bar, screen), "{y}");
    }
}

#[test]
fn every_button_is_where_it_is_drawn_in_both_directions_and_none_covers_another() {
    let screen = (640.0, 480.0);
    let picture = area(10.0, 10.0, 200.0, 100.0);
    for leftwards in [false, true] {
        let bar = bar(leftwards, picture, screen);
        assert_eq!(
            bar.spots.len(),
            Tool::ALL.len() + Wide::ALL.len() + Ink::ALL.len() + 5
        );
        let mut ends = Vec::new();
        for (press, [x, y, wide, high]) in &bar.spots {
            let middle = (x + wide / 2.0, y + high / 2.0);
            let at = (
                f64::from(bar.at.0 + middle.0 * bar.fit),
                f64::from(bar.at.1 + middle.1 * bar.fit),
            );
            assert_eq!(bar.at(at), Some(*press));
            assert!(bar.holds(at));
            assert!(*x >= 0.0 && x + wide <= bar.wide);
            ends.push((*x, x + wide));
        }
        ends.sort_by(|one, other| one.0.total_cmp(&other.0));
        assert!(ends.windows(2).all(|pair| pair[0].1 <= pair[1].0));
        let (press, _) = bar.spots.first().unwrap();
        assert_eq!(*press, Press::Grip);
    }
    assert_eq!(bar(false, picture, screen).at((0.0, 0.0)), None);
}

#[test]
fn the_bar_is_drawn_anew_only_when_it_looks_different() {
    let look = Look::new(AURORA).unwrap();
    let mut bar = bar(false, area(0.0, 0.0, 100.0, 100.0), (1920.0, 1080.0));
    let stands = Stands {
        tool: Tool::Arrow,
        ink: Ink::Red,
        wide: Wide::Medium,
        has_a_line: true,
        writes: false,
        plate: true,
        can_undo: false,
        under: None,
    };
    let first = bar.paint(&look, stands, 1.0).unwrap();
    assert!(Rc::ptr_eq(&first, &bar.paint(&look, stands, 1.0).unwrap()));
    for other in [
        Stands {
            tool: Tool::Blur,
            ..stands
        },
        Stands {
            ink: Ink::White,
            ..stands
        },
        Stands {
            can_undo: true,
            ..stands
        },
        Stands {
            wide: Wide::Thick,
            ..stands
        },
        Stands {
            has_a_line: false,
            ..stands
        },
        Stands {
            writes: true,
            ..stands
        },
        Stands {
            under: Some(Press::Drop),
            ..stands
        },
    ] {
        assert!(first != bar.paint(&look, other, 1.0).unwrap(), "{other:?}");
    }
}

#[test]
fn the_bar_goes_where_it_is_dragged_stays_on_the_screen_and_finds_back() {
    let screen = (1920.0, 1080.0);
    let mut bar = bar(false, area(700.0, 200.0, 400.0, 300.0), screen);
    let home = bar.at;
    let from = (f64::from(home.0) + 20.0, f64::from(home.1) + 30.0);
    assert_eq!(bar.at(from), Some(Press::Grip));
    let grip = bar.grip(from);
    bar.goes((from.0 - 100.0, from.1 + 50.0), grip);
    assert_eq!(bar.at, (home.0 - 100.0, home.1 + 50.0));
    assert_eq!(bar.at((from.0 - 100.0, from.1 + 50.0)), Some(Press::Grip));
    for to in [(-500.0, -500.0), (5000.0, 5000.0), (5000.0, -10.0)] {
        bar.goes(to, grip);
        assert!(is_on(&bar, (screen.0 + 0.01, screen.1 + 0.01)), "{to:?}");
    }
    bar.goes_home();
    assert_eq!(bar.at, home);
}
