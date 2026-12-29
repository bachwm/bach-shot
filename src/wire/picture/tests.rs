use super::*;

fn numbered(width: u32, numbers: &[u8]) -> Picture {
    let dots = numbers.iter().flat_map(|number| [*number, 0, 100, 0]);
    let height = numbers.len() as u32 / width;
    Picture::new(width, height, dots.collect()).unwrap()
}

fn numbers(picture: &Picture) -> (u32, Vec<u8>) {
    let numbers = picture.dots.chunks_exact(DOT).map(|dot| dot[0]);
    (picture.width, numbers.collect())
}

#[test]
fn a_turned_picture_is_set_upright() {
    let turned = |quarters, flipped| {
        let picture = numbered(3, &[1, 2, 3, 4, 5, 6]);
        numbers(&picture.upright(Turned { quarters, flipped }))
    };
    assert_eq!(turned(0, false), (3, vec![1, 2, 3, 4, 5, 6]));
    assert_eq!(turned(1, false), (2, vec![3, 6, 2, 5, 1, 4]));
    assert_eq!(turned(2, false), (3, vec![6, 5, 4, 3, 2, 1]));
    assert_eq!(turned(3, false), (2, vec![4, 1, 5, 2, 6, 3]));
    assert_eq!(turned(0, true), (3, vec![3, 2, 1, 6, 5, 4]));
    assert_eq!(turned(1, true), (2, vec![6, 3, 5, 2, 4, 1]));
}

#[test]
fn a_part_holds_the_dots_of_its_place_and_nothing_comes_from_outside() {
    let picture = numbered(3, &[1, 2, 3, 4, 5, 6]);
    let part = |x, y, width, height| {
        picture.part(Dots {
            x,
            y,
            width,
            height,
        })
    };
    assert_eq!(numbers(&part(1, 0, 2, 2).unwrap()), (2, vec![2, 3, 5, 6]));
    assert!(part(2, 0, 2, 1).is_none());
    assert!(part(0, 1, 1, 2).is_none());
    assert!(part(0, 0, 0, 1).is_none());
}

#[test]
fn the_file_holds_the_same_dots() {
    let file = numbered(2, &[7, 8, 9, 10]).png().unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(file))
        .read_info()
        .unwrap();
    let mut dots = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut dots).unwrap();
    assert_eq!((info.width, info.height), (2, 2));
    assert_eq!(dots, [100, 0, 7, 100, 0, 8, 100, 0, 9, 100, 0, 10]);
}

#[test]
fn a_small_picture_has_the_mean_of_the_dots_and_never_grows() {
    let small = numbered(4, &[0, 10, 20, 40, 10, 20, 40, 60]);
    let half = small.shrunk((2, 1)).unwrap();
    assert_eq!(half.data(), [100, 0, 10, 255, 100, 0, 40, 255]);
    let same = small.shrunk((400, 100)).unwrap();
    assert_eq!((same.width(), same.height()), (4, 2));
}
