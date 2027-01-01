use super::*;
use bach_kit::window::picture::DOT;

const SIZE: (u32, u32) = (200, 120);
const ROUNDING: u8 = 48;

fn paper() -> Picture {
    let dots = (0..SIZE.0 * SIZE.1).flat_map(|at| {
        let (x, y) = (at % SIZE.0, at / SIZE.0);
        [x as u8, y as u8, (x + y) as u8, 0]
    });
    Picture::new(SIZE.0, SIZE.1, dots.collect()).unwrap()
}

fn board(faces: &Faces) -> Board {
    Board::new(paper(), Past::default(), 1.0, faces)
}

fn draws(board: &mut Board, tool: Tool, faces: &Faces) {
    board.takes_the_tool(tool, faces);
    let left = if tool == Tool::Text { 5.0 } else { 40.0 };
    board.presses((left, 60.0), false, faces);
    board.moves((90.0, 30.0), false, faces);
    board.moves((150.0, 90.0), false, faces);
    board.lets_go(faces);
    if tool == Tool::Text {
        for letter in "Hey".chars() {
            board.types(letter, faces);
        }
        board.ends_the_text(faces);
    }
}

fn dots(picture: &Picture) -> Vec<u8> {
    (0..picture.size().1)
        .flat_map(|y| picture.row(y).to_vec())
        .collect()
}

fn seen(board: &mut Board, faces: &Faces) -> Vec<u8> {
    board.changes(faces);
    dots(&board.kept)
}

fn near(one: &[u8], other: &[u8]) -> bool {
    let apart = one
        .iter()
        .zip(other)
        .map(|(one, other)| one.abs_diff(*other));
    let edges: Vec<u8> = apart.filter(|apart| *apart > 20).collect();
    one.len() == other.len() && edges.len() <= 8 && edges.iter().all(|apart| *apart <= ROUNDING)
}

#[test]
fn only_a_few_edges_may_differ_a_little_more() {
    let dots = vec![100; 4000];
    let off = |many: usize, by: u8| {
        let mut other = dots.clone();
        other[..many].fill(100 + by);
        near(&dots, &other)
    };
    assert!(off(4000, 20) && off(8, 30));
    assert!(!off(9, 30) && !off(1, 60) && !near(&dots, &dots[1..]));
}

fn can_undo(board: &Board) -> bool {
    board.stands().can_undo
}

#[test]
fn undo_takes_back_one_piece_after_the_other_until_the_picture_is_as_it_was() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    let mut before = vec![seen(&mut board, &faces)];
    for tool in Tool::ALL {
        draws(&mut board, tool, &faces);
        let now = seen(&mut board, &faces);
        assert!(before.last() != Some(&now), "{tool:?}");
        before.push(now);
    }
    while before.pop().is_some() {
        assert_eq!(can_undo(&board), !before.is_empty());
        board.undoes(&faces);
        if let Some(there) = before.last() {
            assert!(near(&seen(&mut board, &faces), there), "{}", before.len());
        }
    }
}

#[test]
fn what_is_told_to_change_is_all_that_changes_on_the_screen() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    let mut screen = paper().solid();
    let mut follows = |board: &mut Board| {
        let told = board.changes(&faces);
        let changed = told.is_some();
        if let Some((there, picture)) = told {
            screen.takes((there.x, there.y), &picture);
        }
        assert!(board.changes(&faces).is_none());
        let whole = board.whole();
        let look = board.look(&faces);
        let mut wanted = Pixmap::from_vec(
            board.painted(whole, &faces).unwrap().dots(),
            IntSize::from_wh(SIZE.0, SIZE.1).unwrap(),
        )
        .unwrap();
        if let Some(live) = &board.live {
            live.paint(&mut wanted, (0, 0), look, true);
        }
        let wanted = Picture::new(SIZE.0, SIZE.1, wanted.take()).unwrap();
        let (seen, wanted) = (dots(&screen), dots(&wanted));
        let mut pairs = seen.iter().zip(&wanted);
        let far = pairs.position(|(one, other)| one.abs_diff(*other) > 20);
        let far = far.filter(|_| !near(&seen, &wanted));
        let place = |at: usize| (at / DOT % SIZE.0 as usize, at / DOT / SIZE.0 as usize);
        assert_eq!(far.map(place), None, "{:?}", board.live);
        changed
    };
    follows(&mut board);
    for tool in Tool::ALL {
        board.takes_the_tool(tool, &faces);
        let blank = (10.0, 100.0);
        let at = if tool == Tool::Text {
            blank
        } else {
            (40.0, 60.0)
        };
        board.presses(at, false, &faces);
        assert!(follows(&mut board));
        for to in [(90.0, 30.0), (190.0, 110.0), (60.0, 70.0)] {
            board.moves(to, false, &faces);
            follows(&mut board);
        }
        board.takes_the_ink(Ink::Green, &faces);
        follows(&mut board);
        board.types('A', &faces);
        follows(&mut board);
        board.types('B', &faces);
        board.takes_a_letter_back();
        follows(&mut board);
        board.lets_go(&faces);
        follows(&mut board);
    }
    board.undoes(&faces);
    assert!(follows(&mut board));
    board.moves((3.0, 3.0), false, &faces);
    assert!(!follows(&mut board));
}

#[test]
fn a_click_without_a_drag_and_an_empty_text_draw_nothing() {
    let faces = Faces::built_in().unwrap();
    for tool in [Tool::Arrow, Tool::Box, Tool::Text, Tool::Blur] {
        let mut board = board(&faces);
        board.takes_the_tool(tool, &faces);
        board.presses((40.0, 60.0), false, &faces);
        board.moves((42.0, 61.0), false, &faces);
        board.types(' ', &faces);
        board.ends_the_text(&faces);
        assert!(!can_undo(&board), "{tool:?}");
        assert!(board.ends(&faces).1.is_none());
    }
}

#[test]
fn text_stays_on_the_picture_and_ends_where_there_is_no_room() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    board.takes_the_tool(Tool::Text, &faces);
    board.presses((195.0, 118.0), false, &faces);
    for _ in 0..100 {
        board.types('w', &faces);
    }
    board.types('\n', &faces);
    let look = board.look(&faces);
    let Some(Piece {
        shape: Shape::Text((x, y), text),
        size,
        ..
    }) = &board.live
    else {
        panic!("no text");
    };
    assert!(text.len() > 3 && !text.contains('\n'), "{text}");
    let (wide, high) = look.label(text, *size);
    assert!(*x >= 0.0 && x + wide <= SIZE.0 as f32);
    assert!(*y >= 0.0 && y + high <= SIZE.1 as f32);
    assert!(board.is_writing());
    assert!(board.steps_back(&faces));
    assert!(!board.is_writing() && !can_undo(&board));
}

#[test]
fn a_blur_hides_what_was_drawn_below_it_too() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    draws(&mut board, Tool::Text, &faces);
    board.changes(&faces);
    let under = board.kept.clone();
    board.takes_the_tool(Tool::Blur, &faces);
    board.presses((0.0, 0.0), false, &faces);
    board.moves((200.0, 120.0), false, &faces);
    board.lets_go(&faces);
    let row = |picture: &Picture| {
        let row = picture.row(60).to_vec();
        let dots = row.as_chunks::<DOT>().0;
        dots.windows(2)
            .map(|two| two[0][1].abs_diff(two[1][1]))
            .max()
    };
    board.changes(&faces);
    assert!(row(&under) > Some(60));
    assert!(row(&board.kept) < Some(25));
}

#[test]
fn the_pieces_can_be_drawn_on_the_clean_picture_again_and_undone_there() {
    let faces = Faces::built_in().unwrap();
    let mut first = board(&faces);
    assert!(board(&faces).ends(&faces).1.is_none());
    draws(&mut first, Tool::Box, &faces);
    draws(&mut first, Tool::Blur, &faces);
    let (clean, kept, past) = first.ends(&faces);
    let kept = kept.unwrap();
    assert!(dots(&clean) == dots(&paper().solid()));
    let again = Board::new(clean.clone(), past.clone(), 1.0, &faces);
    assert!(dots(&again.kept) == dots(&kept));
    assert!(again.ends(&faces).1.is_none());
    let mut again = Board::new(clean, past, 1.0, &faces);
    again.undoes(&faces);
    again.undoes(&faces);
    let (_, drawn, _) = again.ends(&faces);
    assert!(dots(&drawn.unwrap()) == dots(&paper().solid()));
    let mut none = board(&faces);
    draws(&mut none, Tool::Box, &faces);
    none.undoes(&faces);
    assert!(none.ends(&faces).1.is_none());
}

#[test]
fn a_full_board_begins_nothing_that_it_could_not_keep() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    draws(&mut board, Tool::Pen, &faces);
    let piece = board.pieces[0].clone();
    board.pieces.resize(MOST_PIECES - 1, piece);
    draws(&mut board, Tool::Box, &faces);
    assert!(board.is_full());
    let before = seen(&mut board, &faces);
    for tool in Tool::ALL {
        board.takes_the_tool(tool, &faces);
        board.presses((180.0, 20.0), false, &faces);
        board.moves((190.0, 40.0), false, &faces);
        board.types('A', &faces);
        assert!(board.live.is_none() && board.changes(&faces).is_none());
    }
    assert!(dots(&board.kept) == before);
    board.undoes(&faces);
    assert!(!board.is_full());
    draws(&mut board, Tool::Box, &faces);
    assert_eq!(board.pieces.len(), MOST_PIECES);
}

#[test]
fn a_blur_without_a_side_is_nothing_but_a_level_arrow_is_one() {
    let faces = Faces::built_in().unwrap();
    for to in [(120.0, 40.0), (20.0, 110.0)] {
        for (tool, is_there) in [(Tool::Blur, false), (Tool::Arrow, true)] {
            let mut board = board(&faces);
            board.takes_the_tool(tool, &faces);
            board.presses((20.0, 40.0), false, &faces);
            board.moves(to, false, &faces);
            board.lets_go(&faces);
            assert_eq!(can_undo(&board), is_there, "{tool:?} {to:?}");
            assert_eq!(board.ends(&faces).1.is_some(), is_there);
        }
    }
}

fn drags(board: &mut Board, from: Spot, to: Spot, even: bool, faces: &Faces) {
    board.presses(from, false, faces);
    let middle = (from.0.midpoint(to.0), from.1.midpoint(to.1));
    board.moves(middle, even, faces);
    board.moves(to, even, faces);
    board.lets_go(faces);
}

fn clicks(board: &mut Board, at: Spot, faces: &Faces) {
    board.presses(at, false, faces);
    board.lets_go(faces);
}

fn placed(board: &Board, index: usize, faces: &Faces) -> [i32; 4] {
    let bounds = board.pieces[index].bounds(board.look(faces));
    bounds.map(|side| side.round() as i32)
}

#[test]
fn a_figure_is_chosen_with_a_click_then_pulled_moved_coloured_and_dropped() {
    let faces = Faces::built_in().unwrap();
    for (tool, on_it) in [
        (Tool::Box, (80.0, 30.0)),
        (Tool::Oval, (95.0, 30.0)),
        (Tool::Blur, (60.0, 50.0)),
    ] {
        let mut board = board(&faces);
        board.takes_the_tool(tool, &faces);
        drags(&mut board, (40.0, 30.0), (150.0, 90.0), false, &faces);
        board.takes_the_tool(Tool::Arrow, &faces);
        assert!(board.hold(&faces).is_none());
        let before = seen(&mut board, &faces);
        clicks(&mut board, on_it, &faces);
        assert_eq!((board.pieces.len(), board.chosen), (1, Some(0)), "{tool:?}");
        drags(&mut board, (150.0, 90.0), (180.0, 110.0), false, &faces);
        assert_eq!(placed(&board, 0, &faces), [40, 30, 140, 80], "{tool:?}");
        drags(&mut board, (40.0, 70.0), (20.0, 5.0), false, &faces);
        assert_eq!(placed(&board, 0, &faces), [20, 30, 160, 80], "{tool:?}");
        drags(&mut board, (180.0, 110.0), (120.0, 80.0), true, &faces);
        assert_eq!(placed(&board, 0, &faces), [20, 30, 50, 50], "{tool:?}");
        let edge = (45.0, 30.0);
        if tool == Tool::Box {
            drags(&mut board, edge, (75.0, 10.0), false, &faces);
            assert_eq!(placed(&board, 0, &faces), [50, 10, 50, 50]);
            drags(&mut board, (75.0, 10.0), (0.0, 0.0), false, &faces);
            assert_eq!(placed(&board, 0, &faces), [0, 0, 50, 50]);
            board.undoes(&faces);
            board.undoes(&faces);
        }
        assert_eq!(placed(&board, 0, &faces), [20, 30, 50, 50], "{tool:?}");
        board.chosen = Some(0);
        board.drops_the_chosen_one(&faces);
        assert!(board.pieces.is_empty());
        for _ in 0..4 {
            assert!(can_undo(&board));
            board.undoes(&faces);
        }
        assert!(near(&seen(&mut board, &faces), &before), "{tool:?}");
    }
}

#[test]
fn an_arrow_has_two_ends_and_with_shift_it_goes_straight() {
    let faces = Faces::built_in().unwrap();
    for tool in [Tool::Arrow, Tool::Line] {
        let mut board = board(&faces);
        board.takes_the_tool(tool, &faces);
        drags(&mut board, (40.0, 60.0), (150.0, 70.0), true, &faces);
        assert_eq!(placed(&board, 0, &faces), [40, 60, 110, 0]);
        drags(&mut board, (40.0, 60.0), (100.0, 112.0), false, &faces);
        assert_eq!(placed(&board, 0, &faces), [100, 60, 50, 52]);
        drags(&mut board, (150.0, 60.0), (200.0, 0.0), true, &faces);
        assert_eq!(placed(&board, 0, &faces), [100, 12, 100, 100]);
        assert_eq!(board.pieces.len(), 1);
    }
}

#[test]
fn a_stroke_and_a_text_grow_with_their_corner_and_never_beyond_the_picture() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    draws(&mut board, Tool::Pen, &faces);
    assert_eq!(placed(&board, 0, &faces), [40, 30, 110, 60]);
    drags(&mut board, (150.0, 90.0), (95.0, 60.0), false, &faces);
    assert_eq!(placed(&board, 0, &faces), [40, 30, 55, 30]);
    drags(&mut board, (95.0, 60.0), (10.0, 10.0), false, &faces);
    assert_eq!(placed(&board, 0, &faces), [10, 10, 30, 20]);
    board.takes_the_tool(Tool::Text, &faces);
    board.presses((60.0, 60.0), false, &faces);
    board.lets_go(&faces);
    board.types('A', &faces);
    board.ends_the_text(&faces);
    let [x, y, width, height] = placed(&board, 1, &faces);
    let corner = ((x + width) as f32, (y + height) as f32);
    drags(
        &mut board,
        corner,
        (corner.0 + 10.0, corner.1 + 14.0),
        false,
        &faces,
    );
    let grown = placed(&board, 1, &faces);
    assert_eq!((grown[0], grown[1]), (x, y));
    assert!(grown[2] > width + 5 && grown[3] > height + 12, "{grown:?}");
    let corner = ((x + grown[2]) as f32, (y + grown[3]) as f32);
    drags(&mut board, corner, (200.0, 120.0), false, &faces);
    let [x, y, width, height] = placed(&board, 1, &faces);
    assert!(
        x + width <= 200 && y + height == 120,
        "{x} {y} {width} {height}"
    );
    let size = board.pieces[1].size;
    board.takes_the_width(Wide::Thin, &faces);
    assert_eq!(board.pieces[1].size, Wide::Thin.letters());
    board.undoes(&faces);
    assert_eq!(board.pieces[1].size, size);
}

#[test]
fn what_the_bar_says_is_about_the_chosen_figure_and_changes_only_that_one() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    board.takes_the_width(Wide::Thick, &faces);
    draws(&mut board, Tool::Box, &faces);
    board.takes_the_tool(Tool::Text, &faces);
    board.takes_the_width(Wide::Thin, &faces);
    let stands = board.stands();
    assert!(stands.writes && stands.has_a_line && stands.plate);
    board.turns_the_plate(&faces);
    draws(&mut board, Tool::Text, &faces);
    let text = board.pieces[1].clone();
    assert_eq!((text.size, text.plate), (Wide::Thin.letters(), false));
    board.takes_the_tool(Tool::Blur, &faces);
    assert!(!board.stands().has_a_line);
    let steps = board.steps.len();
    drags(&mut board, (5.0, 100.0), (30.0, 115.0), false, &faces);
    board.takes_the_ink(Ink::White, &faces);
    board.takes_the_width(Wide::Medium, &faces);
    board.turns_the_plate(&faces);
    assert_eq!(board.steps.len(), steps + 1);
    clicks(&mut board, (150.0, 75.0), &faces);
    let stands = board.stands();
    assert_eq!((stands.wide, stands.ink), (Wide::Thick, Ink::Red));
    assert!(!stands.writes);
    board.takes_the_ink(Ink::Green, &faces);
    board.takes_the_width(Wide::Thickest, &faces);
    let changed = &board.pieces[0];
    assert_eq!((changed.size, changed.ink), (15.0, Ink::Green));
    assert!(board.pieces[1] == text);
}

#[test]
fn a_text_is_written_on_with_a_double_click_and_emptied_it_is_gone() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    draws(&mut board, Tool::Text, &faces);
    draws(&mut board, Tool::Line, &faces);
    let before = seen(&mut board, &faces);
    board.takes_the_tool(Tool::Arrow, &faces);
    let at = (20.0, 50.0);
    let opens = |board: &mut Board| {
        clicks(board, at, &faces);
        assert_eq!(board.chosen, Some(0));
        board.presses(at, true, &faces);
        board.lets_go(&faces);
        assert!(board.is_writing());
    };
    opens(&mut board);
    board.types('!', &faces);
    assert!(!near(&seen(&mut board, &faces), &before));
    assert!(board.steps_back(&faces));
    assert!(near(&seen(&mut board, &faces), &before));
    opens(&mut board);
    board.types('!', &faces);
    board.ends_the_text(&faces);
    let Shape::Text(_, text) = &board.pieces[0].shape else {
        panic!("no text");
    };
    assert_eq!((text.as_str(), board.pieces.len()), ("Hey!", 2));
    opens(&mut board);
    for _ in 0..4 {
        board.takes_a_letter_back();
    }
    board.ends_the_text(&faces);
    assert_eq!(board.pieces.len(), 1);
    board.undoes(&faces);
    board.undoes(&faces);
    assert!(near(&seen(&mut board, &faces), &before));
}

#[test]
fn a_click_chooses_what_lies_on_top_and_a_drag_inside_a_box_draws() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    board.takes_the_tool(Tool::Blur, &faces);
    drags(&mut board, (10.0, 10.0), (190.0, 110.0), false, &faces);
    board.takes_the_tool(Tool::Box, &faces);
    drags(&mut board, (30.0, 30.0), (170.0, 90.0), false, &faces);
    board.takes_the_tool(Tool::Line, &faces);
    drags(&mut board, (60.0, 60.0), (120.0, 60.0), false, &faces);
    assert_eq!(board.pieces.len(), 3);
    for (at, wanted) in [
        ((15.0, 100.0), Some(0)),
        ((90.0, 61.0), Some(2)),
        ((60.0, 30.0), Some(1)),
        ((100.0, 77.0), Some(0)),
        ((198.0, 85.0), None),
    ] {
        clicks(&mut board, at, &faces);
        assert_eq!(board.chosen, wanted, "{at:?}");
        assert_eq!(board.pieces.len(), 3);
    }
    assert_eq!(board.over((90.0, 60.0), &faces), Over::Piece);
    clicks(&mut board, (90.0, 60.0), &faces);
    assert_eq!(board.over((90.0, 60.0), &faces), Over::Chosen);
    assert_eq!(board.over((60.0, 60.0), &faces), Over::End);
    assert!(board.lets_it_be(&faces) && !board.lets_it_be(&faces));
}

#[test]
fn a_drag_that_is_called_off_or_cut_short_leaves_no_half_of_it() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    draws(&mut board, Tool::Box, &faces);
    let before = seen(&mut board, &faces);
    board.presses((150.0, 90.0), false, &faces);
    board.moves((190.0, 110.0), false, &faces);
    board.drops_the_chosen_one(&faces);
    board.takes_the_ink(Ink::White, &faces);
    assert!(board.steps_back(&faces));
    board.lets_go(&faces);
    assert!(near(&seen(&mut board, &faces), &before));
    assert_eq!(board.steps.len(), 1);
    let (clean, _, past) = board.ends(&faces);
    let mut again = Board::new(clean, past, 1.0, &faces);
    clicks(&mut again, (90.0, 90.0), &faces);
    again.presses((150.0, 90.0), false, &faces);
    again.moves((190.0, 110.0), false, &faces);
    let kept = again.ends(&faces).1.unwrap();
    assert!(!near(&dots(&kept), &before));
}

#[test]
fn whatever_one_does_the_screen_shows_the_pieces_and_undo_leads_back_to_nothing() {
    let faces = Faces::built_in().unwrap();
    for seed in 1..=12_u32 {
        let mut state = seed;
        let mut next = |most: u32| {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (state >> 16) % most
        };
        let mut board = board(&faces);
        let mut screen = paper().solid();
        for _ in 0..150 {
            let mut spot = || (next(220) as f32 - 10.0, next(140) as f32 - 10.0);
            let (at, even) = (spot(), next(4) == 0);
            match next(16) {
                0 => board.takes_the_tool(Tool::ALL[next(7) as usize], &faces),
                1 => board.takes_the_ink(Ink::ALL[next(4) as usize], &faces),
                2 => board.takes_the_width(Wide::ALL[next(4) as usize], &faces),
                3 => board.turns_the_plate(&faces),
                4 => board.drops_the_chosen_one(&faces),
                5 => board.undoes(&faces),
                6 => board.ends_the_text(&faces),
                7 => {
                    board.steps_back(&faces);
                }
                8 => board.types('g', &faces),
                9 => board.takes_a_letter_back(),
                10 | 11 => board.presses(at, next(3) == 0, &faces),
                12 => board.lets_go(&faces),
                _ => board.moves(at, even, &faces),
            }
            if let Some((there, picture)) = board.changes(&faces) {
                screen.takes((there.x, there.y), &picture);
            }
            if board.live.is_none() {
                let wanted = board.painted(board.whole(), &faces).unwrap();
                assert!(near(&dots(&screen), &dots(&wanted)), "{seed}");
            }
            assert!(
                board
                    .chosen
                    .is_none_or(|chosen| chosen < board.pieces.len())
            );
        }
        while can_undo(&board) {
            board.undoes(&faces);
        }
        assert!(board.pieces.is_empty(), "{seed}");
        assert!(seen(&mut board, &faces) == dots(&paper().solid()), "{seed}");
        assert!(board.ends(&faces).1.is_none(), "{seed}");
    }
}

#[test]
fn small_slips_change_nothing_and_a_text_never_leaves_the_picture() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    draws(&mut board, Tool::Line, &faces);
    let at = (95.0, 75.0);
    drags(&mut board, at, (97.0, 77.0), false, &faces);
    assert_eq!(board.steps.len(), 1);
    board.takes_the_tool(Tool::Text, &faces);
    board.turns_the_plate(&faces);
    for (x, y) in [(150.0, 110.0), (20.0, 15.0)] {
        board.presses((x, y), false, &faces);
        board.lets_go(&faces);
        for letter in "word".chars() {
            board.types(letter, &faces);
        }
        board.ends_the_text(&faces);
        board.takes_the_width(Wide::Thickest, &faces);
        let [left, top, width, height] = board.pieces.last().unwrap().bounds(board.look(&faces));
        assert!(left >= 0.0 && left + width <= 200.1, "{left} {width}");
        assert!(top >= 0.0 && top + height <= 120.1, "{top} {height}");
        board.lets_it_be(&faces);
        board.turns_the_plate(&faces);
    }
    assert!(!board.stands().plate);
    clicks(&mut board, (40.0, 20.0), &faces);
    assert_eq!(board.chosen, Some(2));
    assert!(board.stands().plate);
}

#[test]
fn only_so_many_steps_are_remembered() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    draws(&mut board, Tool::Line, &faces);
    for _ in 0..=MOST_STEPS / 2 {
        board.takes_the_ink(Ink::Green, &faces);
        board.takes_the_ink(Ink::White, &faces);
    }
    assert_eq!(board.steps.len(), MOST_STEPS);
}

#[test]
fn with_the_text_tool_a_figure_is_chosen_and_a_word_stands_on_the_mist() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    board.takes_the_tool(Tool::Box, &faces);
    drags(&mut board, (20.0, 20.0), (120.0, 60.0), false, &faces);
    board.takes_the_tool(Tool::Blur, &faces);
    drags(&mut board, (100.0, 30.0), (190.0, 110.0), false, &faces);
    board.takes_the_tool(Tool::Text, &faces);
    assert_eq!(board.over((50.0, 20.0), &faces), Over::Piece);
    clicks(&mut board, (50.0, 20.0), &faces);
    assert_eq!((board.chosen, board.is_writing()), (Some(0), false));
    board.drops_the_chosen_one(&faces);
    assert_eq!(board.pieces.len(), 1);
    board.undoes(&faces);
    for at in [(150.0, 80.0), (120.0, 40.0), (60.0, 40.0)] {
        assert_eq!(board.over(at, &faces), Over::Nothing, "{at:?}");
        clicks(&mut board, at, &faces);
        assert!(board.is_writing(), "{at:?}");
    }
}

#[test]
fn what_the_bar_shows_as_of_no_use_changes_nothing() {
    let faces = Faces::built_in().unwrap();
    let mut board = board(&faces);
    let before = board.stands();
    board.turns_the_plate(&faces);
    assert_eq!(board.stands(), before);
    board.takes_the_tool(Tool::Blur, &faces);
    board.takes_the_width(Wide::Thickest, &faces);
    board.takes_the_tool(Tool::Arrow, &faces);
    assert_eq!(board.stands(), before);
}

#[test]
fn a_drawing_that_goes_on_can_still_take_back_a_move_and_a_removal() {
    let faces = Faces::built_in().unwrap();
    let mut first = board(&faces);
    draws(&mut first, Tool::Box, &faces);
    let alone = seen(&mut first, &faces);
    draws(&mut first, Tool::Line, &faces);
    let both = seen(&mut first, &faces);
    clicks(&mut first, (50.0, 60.0), &faces);
    drags(&mut first, (60.0, 60.0), (70.0, 40.0), false, &faces);
    first.takes_the_tool(Tool::Line, &faces);
    clicks(&mut first, (130.0, 85.0), &faces);
    first.drops_the_chosen_one(&faces);
    assert_eq!(first.pieces.len(), 1);
    let (clean, _, past) = first.ends(&faces);
    let mut again = Board::new(clean, past, 1.0, &faces);
    again.undoes(&faces);
    assert_eq!(again.pieces.len(), 2);
    again.undoes(&faces);
    assert!(near(&seen(&mut again, &faces), &both));
    again.undoes(&faces);
    assert!(near(&seen(&mut again, &faces), &alone));
    again.undoes(&faces);
    assert!(!can_undo(&again));
}

#[test]
fn an_empty_drawing_that_goes_on_knows_what_was_undone_since() {
    let faces = Faces::built_in().unwrap();
    let mut first = board(&faces);
    draws(&mut first, Tool::Box, &faces);
    first.drops_the_chosen_one(&faces);
    let (clean, kept, past) = first.ends(&faces);
    assert!(kept.is_none());
    let mut again = Board::new(clean, past, 1.0, &faces);
    again.undoes(&faces);
    assert_eq!(again.pieces.len(), 1);
    again.undoes(&faces);
    let (clean, kept, past) = again.ends(&faces);
    assert!(kept.is_none());
    assert!(!can_undo(&Board::new(clean, past, 1.0, &faces)));
}

#[test]
fn no_figure_can_be_pulled_until_nothing_is_left() {
    let faces = Faces::built_in().unwrap();
    for tool in [Tool::Arrow, Tool::Line, Tool::Box, Tool::Oval, Tool::Blur] {
        let mut board = board(&faces);
        board.takes_the_tool(tool, &faces);
        drags(&mut board, (40.0, 30.0), (150.0, 90.0), false, &faces);
        board.presses((150.0, 90.0), false, &faces);
        for to in [(80.0, 60.0), (40.0, 30.0)] {
            board.moves(to, false, &faces);
        }
        board.lets_go(&faces);
        assert_eq!(placed(&board, 0, &faces), [40, 30, 40, 30], "{tool:?}");
    }
}
