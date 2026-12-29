use super::*;

const WIDE: u32 = 240;
const HIGH: u32 = 160;

fn paper(colour: [u8; 4]) -> Pixmap {
    let mut paper = Pixmap::new(WIDE, HIGH).unwrap();
    for dot in paper.data_mut().as_chunks_mut::<DOT>().0 {
        *dot = colour;
    }
    paper
}

fn piece(shape: Shape, ink: Ink) -> Piece {
    let size = match shape {
        Shape::Text(..) => Wide::Medium.letters(),
        _ => Wide::Medium.line(),
    };
    Piece {
        shape,
        ink,
        size,
        plate: true,
    }
}

fn shapes() -> Vec<Shape> {
    let (from, to) = ((60.0, 50.0), (150.0, 100.0));
    vec![
        Shape::Arrow(from, to),
        Shape::Arrow(to, from),
        Shape::Line(from, to),
        Shape::Box(from, to),
        Shape::Oval(from, to),
        Shape::Pen(vec![from, (100.0, 20.0), (70.0, 120.0), to]),
        Shape::Pen(vec![from]),
        Shape::Text(from, "Words שלום".to_owned()),
        Shape::Blur(from, to),
    ]
}

#[test]
fn a_piece_changes_nothing_beside_what_it_covers_and_is_the_same_drawn_in_part() {
    let faces = Faces::built_in().unwrap();
    for unit in [1.0, 1.5] {
        let look = Look {
            faces: &faces,
            unit,
        };
        let all = shapes().into_iter().map(|shape| piece(shape, Ink::Red));
        let sized = all.flat_map(|piece| {
            Wide::ALL.map(|wide| {
                let size = match piece.shape {
                    Shape::Text(..) => wide.letters() / 2.0,
                    _ => wide.line(),
                };
                Piece {
                    size,
                    plate: wide != Wide::Thick,
                    ..piece.clone()
                }
            })
        });
        for (piece, live) in sized.flat_map(|one| [(one.clone(), true), (one, false)]) {
            let mut whole = paper([10, 20, 30, 255]);
            piece.paint(&mut whole, (0, 0), look, live);
            let there = piece.covers(look, (WIDE, HIGH)).unwrap();
            let mut part = Pixmap::new(there.width, there.height).unwrap();
            for dot in part.data_mut().as_chunks_mut::<DOT>().0 {
                *dot = [10, 20, 30, 255];
            }
            piece.paint(&mut part, (there.x, there.y), look, live);
            let mut changed = 0;
            for (index, dot) in whole.data().as_chunks::<DOT>().0.iter().enumerate() {
                let (x, y) = (index as u32 % WIDE, index as u32 / WIDE);
                let inside = (there.x..there.x + there.width).contains(&x)
                    && (there.y..there.y + there.height).contains(&y);
                if inside {
                    let at = (y - there.y) * there.width + x - there.x;
                    let seen = part.data().as_chunks::<DOT>().0[at as usize];
                    let near = |one: u8, other: u8| one.abs_diff(other) <= 20;
                    let same = seen.iter().zip(dot).all(|(one, other)| near(*one, *other));
                    assert!(same, "{piece:?} {x} {y} {seen:?} {dot:?}");
                }
                if *dot != [10, 20, 30, 255] {
                    assert!(inside, "{piece:?} {x} {y}");
                    changed += 1;
                }
            }
            assert!(changed > 0, "{piece:?}");
        }
    }
}

#[test]
fn what_is_drawn_has_the_colour_that_was_chosen() {
    let faces = Faces::built_in().unwrap();
    let look = Look {
        faces: &faces,
        unit: 1.0,
    };
    for ink in Ink::ALL {
        let piece = piece(Shape::Box((50.0, 50.0), (150.0, 100.0)), ink);
        let mut paper = paper([0, 0, 0, 255]);
        piece.paint(&mut paper, (0, 0), look, false);
        let [red, green, blue] = ink.colour();
        let at = (75 * WIDE + 50) as usize;
        let seen = paper.data().as_chunks::<DOT>().0[at];
        assert_eq!(seen, [blue, green, red, 255], "{ink:?}");
    }
}

#[test]
fn what_is_blurred_leaves_nothing_of_itself_however_large_it_was() {
    let faces = Faces::built_in().unwrap();
    let look = Look {
        faces: &faces,
        unit: 1.0,
    };
    let blurred = |under: Pixmap| {
        let mut paper = under;
        let piece = piece(Shape::Blur((10.0, 20.0), (230.0, 140.0)), Ink::Red);
        piece.paint(&mut paper, (0, 0), look, false);
        let dots = paper.data().as_chunks::<DOT>().0;
        let rows = (20..140).flat_map(|row| {
            let from = row * WIDE as usize;
            dots[from + 10..from + 230].to_vec()
        });
        rows.collect::<Vec<_>>()
    };
    let mut words = paper([255; 4]);
    let shape = Shape::Text((20.0, 50.0), "secret 1234".to_owned());
    piece(shape, Ink::Yellow).paint(&mut words, (0, 0), look, false);
    let mut stroke = paper([255; 4]);
    for (index, dot) in (0..WIDE)
        .cycle()
        .zip(stroke.data_mut().as_chunks_mut::<DOT>().0)
    {
        if (60..160).contains(&index) {
            *dot = [0, 0, 0, 255];
        }
    }
    let nothing = blurred(paper([0, 0, 0, 255]));
    assert!(blurred(words) == nothing);
    assert!(blurred(stroke) == nothing);
    let row = nothing[220 * 30..220 * 31].windows(2);
    let steps = row.map(|two| two[0][1].abs_diff(two[1][1]));
    assert!((1..30).contains(&steps.max().unwrap()));
}

#[test]
fn a_piece_drawn_in_any_part_of_the_picture_is_the_same_there() {
    let faces = Faces::built_in().unwrap();
    let look = Look {
        faces: &faces,
        unit: 1.0,
    };
    let there = Dots {
        x: 83,
        y: 57,
        width: 71,
        height: 60,
    };
    for shape in shapes() {
        let piece = piece(shape, Ink::Green);
        let mut whole = paper([10, 20, 30, 255]);
        piece.paint(&mut whole, (0, 0), look, false);
        let mut part = Pixmap::new(there.width, there.height).unwrap();
        for dot in part.data_mut().as_chunks_mut::<DOT>().0 {
            *dot = [10, 20, 30, 255];
        }
        piece.paint(&mut part, (there.x, there.y), look, false);
        for (index, seen) in (0..).zip(part.data().as_chunks::<DOT>().0) {
            let (x, y) = (there.x + index % there.width, there.y + index / there.width);
            let wanted = whole.data().as_chunks::<DOT>().0[(y * WIDE + x) as usize];
            let mut both = seen.iter().zip(&wanted);
            let same = both.all(|(one, other)| one.abs_diff(*other) <= 48);
            assert!(same, "{piece:?} {x} {y} {seen:?} {wanted:?}");
        }
    }
}

#[test]
fn text_without_its_background_shows_the_picture_around_the_letters() {
    let faces = Faces::built_in().unwrap();
    let look = Look {
        faces: &faces,
        unit: 1.0,
    };
    let with = piece(Shape::Text((40.0, 40.0), "Word".to_owned()), Ink::White);
    let without = Piece {
        plate: false,
        ..with.clone()
    };
    let count = |piece: &Piece, colour: [u8; 4]| {
        let mut paper = paper([200, 200, 200, 255]);
        piece.paint(&mut paper, (0, 0), look, false);
        let dots = paper.data().as_chunks::<DOT>().0.iter();
        dots.filter(|dot| **dot == colour).count()
    };
    let paper = [200, 200, 200, 255];
    assert_eq!(
        with.covers(look, (WIDE, HIGH)),
        without.covers(look, (WIDE, HIGH))
    );
    assert!(count(&without, paper) > count(&with, paper) + 1000);
    let letters = count(&without, [255; 4]);
    assert!(
        letters > 50 && letters < count(&with, [255; 4]) / 2,
        "{letters}"
    );
}

#[test]
fn each_width_is_wider_than_the_one_before_and_the_steps_end() {
    for pair in Wide::ALL.windows(2) {
        assert!(pair[0].line() < pair[1].line() && pair[0].letters() < pair[1].letters());
        assert_eq!((pair[0].wider(), pair[1].thinner()), (pair[1], pair[0]));
    }
    assert_eq!(Wide::Thin.thinner(), Wide::Thin);
    assert_eq!(Wide::Thickest.wider(), Wide::Thickest);
}
