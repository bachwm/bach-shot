use bach_kit::look::Faces;

use super::*;
use crate::piece::{Ink, Wide};

fn piece(shape: Shape) -> Piece {
    Piece {
        shape,
        ink: Ink::Red,
        size: 5.0,
        plate: true,
    }
}

#[test]
fn a_figure_is_met_on_its_line_and_not_inside_it() {
    let faces = Faces::built_in().unwrap();
    let look = Look {
        faces: &faces,
        unit: 1.0,
    };
    let (from, to) = ((100.0, 100.0), (300.0, 200.0));
    let bent = vec![from, (300.0, 100.0), to];
    for (shape, on, off) in [
        (Shape::Line(from, to), (200.0, 152.0), (200.0, 180.0)),
        (Shape::Arrow(to, from), (102.0, 100.0), (80.0, 90.0)),
        (Shape::Box(to, from), (200.0, 104.0), (200.0, 150.0)),
        (Shape::Oval(from, to), (200.0, 196.0), (200.0, 150.0)),
        (Shape::Oval(from, to), (98.0, 150.0), (103.0, 103.0)),
        (Shape::Pen(bent.clone()), (275.0, 113.0), (299.0, 101.0)),
        (Shape::Pen(bent), (296.0, 190.0), (200.0, 150.0)),
        (Shape::Pen(vec![from]), (104.0, 100.0), (120.0, 100.0)),
        (Shape::Blur(from, to), (200.0, 150.0), (200.0, 204.0)),
    ] {
        let piece = piece(shape);
        assert!(piece.meets(on, look), "{piece:?}");
        assert!(!piece.meets(off, look), "{piece:?}");
    }
}

#[test]
fn the_whole_head_of_a_thick_arrow_can_be_hit() {
    let faces = Faces::built_in().unwrap();
    let look = Look {
        faces: &faces,
        unit: 1.0,
    };
    let arrow = Piece {
        size: Wide::Thickest.line(),
        ..piece(Shape::Arrow((20.0, 60.0), (180.0, 60.0)))
    };
    for at in [(140.0, 78.0), (140.0, 42.0), (150.0, 60.0), (30.0, 70.0)] {
        assert!(arrow.meets(at, look), "{at:?}");
    }
    for at in [(120.0, 85.0), (100.0, 78.0), (175.0, 85.0)] {
        assert!(!arrow.meets(at, look), "{at:?}");
    }
    let collapsed = piece(Shape::Arrow((20.0, 60.0), (20.0, 60.0)));
    assert!(collapsed.meets((22.0, 60.0), look) && !collapsed.meets((300.0, 200.0), look));
}

#[test]
fn a_large_bend_is_hit_all_along() {
    let faces = Faces::built_in().unwrap();
    let look = Look {
        faces: &faces,
        unit: 1.0,
    };
    let stroke = piece(Shape::Pen(vec![
        (20.0, 20.0),
        (1620.0, 20.0),
        (1620.0, 1620.0),
    ]));
    for part in 0..=64_u8 {
        let share = f32::from(part) / 64.0;
        let (x, y) = (1.0 - (1.0 - share) * (1.0 - share), share * share);
        let at = (820.0 + 800.0 * x, 20.0 + 800.0 * y);
        assert!(stroke.meets(at, look), "{at:?}");
        assert!(!stroke.meets((at.0 - 12.0, at.1 + 12.0), look), "{at:?}");
    }
}

#[test]
fn shift_keeps_a_line_straight_and_a_box_square_and_both_on_the_picture() {
    let most = (400.0, 300.0);
    let near = |one: Spot, other: Spot| far(one, other) < 0.01;
    for (to, wanted) in [
        ((200.0, 110.0), (200.0, 100.0)),
        ((90.0, 250.0), (100.0, 250.0)),
        ((180.0, 160.0), (170.0, 170.0)),
        ((400.0, 299.0), (300.0, 300.0)),
        ((0.0, 20.0), (10.0, 10.0)),
    ] {
        let seen = evened((100.0, 100.0), to, true, most);
        assert!(near(seen, wanted), "{to:?} {seen:?}");
    }
    let seen = evened((390.0, 100.0), (400.0, 80.0), true, most);
    assert!(
        near(seen, (400.0, 90.0)) || near(seen, (390.0, 80.0)),
        "{seen:?}"
    );
    for (to, wanted) in [
        ((200.0, 110.0), (110.0, 110.0)),
        ((20.0, 150.0), (50.0, 150.0)),
        ((60.0, 0.0), (60.0, 60.0)),
    ] {
        let seen = evened((100.0, 100.0), to, false, most);
        assert!(near(seen, wanted), "{to:?} {seen:?}");
    }
}

#[test]
fn every_knob_pulls_the_side_it_stands_on_and_no_other() {
    let faces = Faces::built_in().unwrap();
    for (unit, knobs) in [(1.0, 8), (2.0, 6)] {
        let look = Look {
            faces: &faces,
            unit,
        };
        let piece = piece(Shape::Box((100.0, 100.0), (300.0, 200.0)));
        let pulls = piece.pulls(look);
        assert_eq!(pulls.len(), knobs);
        for pull in pulls {
            let knob = piece.knob(pull, look);
            assert_eq!(piece.pull_at(knob, look), Some(pull));
            let to = (knob.0 + 7.0, knob.1 + 9.0);
            let pulled = piece.pulled(pull, to, false, (900.0, 900.0), look);
            let ends = [(pull.across, 7.0), (pull.down, 9.0)];
            let [left, top, width, height] = pulled.bounds(look);
            let [across, down] = ends.map(|(side, by)| match side {
                Side::First => (by, -by),
                Side::Middle => (0.0, 0.0),
                Side::Last => (0.0, by),
            });
            assert_eq!((left, width), (100.0 + across.0, 200.0 + across.1));
            assert_eq!((top, height), (100.0 + down.0, 100.0 + down.1));
        }
    }
    let look = Look {
        faces: &faces,
        unit: 1.0,
    };
    let small = piece(Shape::Oval((0.0, 0.0), (20.0, 100.0)));
    assert_eq!(small.pulls(look).len(), 6);
}

#[test]
fn a_flat_stroke_can_be_pulled_without_losing_its_place() {
    let faces = Faces::built_in().unwrap();
    let look = Look {
        faces: &faces,
        unit: 1.0,
    };
    let flat = piece(Shape::Pen(vec![(10.0, 50.0), (60.0, 50.0)]));
    let pulls = |piece: &Piece, to: Spot| piece.pulled(Pull::END, to, false, (200.0, 200.0), look);
    assert_eq!(
        pulls(&flat, (110.0, 80.0)).bounds(look),
        [10.0, 50.0, 100.0, 0.0]
    );
    let bent = piece(Shape::Pen(vec![(20.0, 20.0), (70.0, 100.0), (120.0, 20.0)]));
    let small = pulls(&bent, (20.0, 20.0));
    assert_eq!(small.bounds(look), [20.0, 20.0, 1.0, 1.0]);
    let large = pulls(&small, (120.0, 100.0));
    assert_eq!(large.bounds(look), bent.bounds(look));
}

#[test]
fn the_knobs_stand_in_the_middle_of_their_spots() {
    let hold = Hold {
        knobs: vec![(50.0, 60.0)],
        frame: Some([50.0, 60.0, 100.0, 40.0]),
    };
    let stamps = hold.stamps((1000, 500), 1.0);
    assert_eq!(stamps.len(), 5);
    let knob = stamps.last().unwrap();
    let half = knob.picture.width().cast_signed() / 2;
    assert!((knob.x + half - 1050).abs() <= 1 && (knob.y + half - 560).abs() <= 1);
    let middle = knob.picture.pixel(half as u32, half as u32).unwrap();
    assert_eq!((middle.red(), middle.alpha()), (255, 255));
}

#[test]
fn a_knob_is_as_easy_to_hit_on_a_fine_screen_and_a_text_stays_readable() {
    let faces = Faces::built_in().unwrap();
    let look = Look {
        faces: &faces,
        unit: 2.0,
    };
    let line = piece(Shape::Line((100.0, 100.0), (300.0, 100.0)));
    assert_eq!(line.pull_at((80.0, 100.0), look), Some(Pull::BEGIN));
    let text = piece(Shape::Text((50.0, 50.0), "word".into()));
    let least = text.pulled(Pull::END, (51.0, 51.0), false, (900.0, 900.0), look);
    assert_eq!(least.size, SMALLEST);
    let corners = ((10.0, 10.0), (200.0, 200.0));
    for (shape, framed) in [
        (Shape::Oval(corners.0, corners.1), true),
        (Shape::Text(corners.0, "word".into()), true),
        (Shape::Box(corners.0, corners.1), false),
        (Shape::Arrow(corners.0, corners.1), false),
    ] {
        assert_eq!(piece(shape).hold(look).frame.is_some(), framed);
    }
}
