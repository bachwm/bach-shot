use super::*;

const fn area(x: f64, y: f64, width: f64, height: f64) -> Area {
    Area {
        x,
        y,
        width,
        height,
    }
}

const LEFT: Area = area(0.0, 0.0, 1000.0, 800.0);
const RIGHT: Area = area(1000.0, 0.0, 500.0, 400.0);
const NOTES: Area = area(100.0, 50.0, 300.0, 200.0);
const MAIL: Area = area(1100.0, 100.0, 200.0, 100.0);

fn picking() -> Pick {
    let window = |area, active| Window { area, active };
    let below = area(0.0, 0.0, 600.0, 600.0);
    let windows = vec![
        window(NOTES, false),
        window(below, false),
        window(MAIL, true),
    ];
    Pick::new(vec![LEFT, RIGHT], windows)
}

const fn mark(screen: usize, area: Area) -> Option<Mark> {
    Some(Mark { screen, area })
}

#[test]
fn the_active_window_is_marked_until_the_pointer_moves() {
    let mut pick = picking();
    assert_eq!(pick.standing(), 1);
    pick.comes_to(0);
    assert_eq!(pick.marked(), mark(1, MAIL));
    pick.moves(0, (110.0, 60.0));
    assert_eq!(pick.marked(), mark(0, NOTES));
    pick.moves(0, (900.0, 700.0));
    assert_eq!(pick.marked(), mark(0, LEFT));
}

#[test]
fn a_click_takes_the_topmost_window_under_it_and_a_slip_is_a_click() {
    let mut pick = picking();
    pick.presses(0, (110.0, 60.0));
    pick.moves(0, (113.0, 57.0));
    assert_eq!(pick.lets_go(), mark(0, NOTES));
    assert_eq!(pick.lets_go(), None);
}

#[test]
fn a_drag_takes_a_part_of_the_screen_it_began_on_whichever_way_it_goes() {
    let mut pick = picking();
    pick.presses(1, (50.0, 40.0));
    pick.moves(1, (10.0, 90.0));
    let dragged = area(1010.0, 40.0, 40.0, 50.0);
    assert_eq!(pick.marked(), mark(1, dragged));
    pick.moves(0, (-200.0, 900.0));
    let to_the_corner = area(1000.0, 40.0, 50.0, 360.0);
    assert_eq!(pick.lets_go(), mark(1, to_the_corner));
    assert_eq!(pick.marked(), mark(1, area(1000.0, 0.0, 500.0, 400.0)));
}

#[test]
fn a_drag_that_is_forgotten_takes_nothing() {
    let mut pick = picking();
    pick.presses(0, (10.0, 10.0));
    pick.moves(0, (400.0, 400.0));
    pick.forgets_the_drag();
    assert_eq!(pick.lets_go(), None);
}

#[test]
fn the_monitor_is_the_one_under_the_pointer_or_else_that_of_the_active_window() {
    let mut pick = picking();
    assert_eq!(pick.monitor(), mark(1, RIGHT));
    pick.comes_to(0);
    assert_eq!(pick.monitor(), mark(0, LEFT));
    assert_eq!(Pick::new(vec![LEFT], Vec::new()).monitor(), mark(0, LEFT));
}

#[test]
fn a_window_that_hangs_over_an_edge_is_taken_as_far_as_its_screen_shows_it() {
    let hangs = Window {
        area: area(900.0, -20.0, 400.0, 100.0),
        active: true,
    };
    let mut pick = Pick::new(vec![LEFT, RIGHT], vec![hangs]);
    let on_the_right = area(1000.0, 0.0, 300.0, 80.0);
    assert_eq!(pick.marked(), mark(1, on_the_right));
    pick.moves(0, (950.0, 10.0));
    assert_eq!(pick.marked(), mark(0, area(900.0, 0.0, 100.0, 80.0)));
}

#[test]
fn an_area_becomes_the_dots_of_its_screen_and_never_none() {
    let dots = |x, y, width, height| Dots {
        x,
        y,
        width,
        height,
    };
    let of = |area: Area| area.dots(RIGHT, (750, 600));
    assert_eq!(of(RIGHT), dots(0, 0, 750, 600));
    assert_eq!(of(MAIL), dots(150, 150, 300, 150));
    assert_eq!(of(area(1499.9, 399.9, 0.1, 0.1)), dots(749, 599, 1, 1));
    assert_eq!(of(area(900.0, -9.0, 9000.0, 9000.0)), dots(0, 0, 750, 600));
}
