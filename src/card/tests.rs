use crate::colours::AURORA;

use super::*;

const ALL: [Does; 3] = [Does::Picture, Does::Link, Does::Edit];

fn texts(language: &'static str) -> Texts {
    Texts::named(move |_| Some(language.into()))
}

fn card(size: (u32, u32), leftwards: bool) -> Card {
    card_on((1920.0, 1080.0), size, leftwards)
}

fn card_on(room: (f32, f32), size: (u32, u32), leftwards: bool) -> Card {
    let dots = vec![200; (size.0 * size.1) as usize * 4];
    let picture = Picture::new(size.0, size.1, dots).unwrap();
    let path = "~/Pictures/Screenshots/screenshot_20261225_231402.png";
    let lines = in_two_lines(path);
    let title = Title::SavedAndCopied;
    Card::new(title, &picture, lines, ALL.to_vec(), (1.0, leftwards), room)
}

#[test]
fn a_path_stands_in_two_lines() {
    let lines = in_two_lines("~/Pictures/Screenshots/a.png");
    assert_eq!(lines, ["~/Pictures/Screenshots", "a.png"]);
}

#[test]
fn a_long_text_keeps_its_end() {
    let look = Look::new(AURORA).unwrap();
    let face = &look.faces.medium;
    let whole = "/a/very/long/path/that/goes/on/and/on/until/it/does/not/fit";
    assert_eq!(shortened(face, whole, 14.0, 2000.0), whole);
    let short = shortened(face, whole, 14.0, 200.0);
    let end = short.strip_prefix(CUT).unwrap();
    assert!(whole.ends_with(end) && end.len() > 10);
    assert!(face.width(&short, 14.0) <= 200.0);
    assert_eq!(shortened(face, whole, 14.0, 1.0), CUT);
}

#[test]
fn every_text_finds_room_in_each_language_and_the_font_has_its_letters() {
    let look = Look::new(AURORA).unwrap();
    let face = &look.faces.medium;
    let titles = [
        Title::SavedAndCopied,
        Title::Saved,
        Title::OnlyCopied,
        Title::Lost,
        Title::PictureCopied,
        Title::LinkCopied,
    ];
    let spots = card((400, 300), false).spots();
    let wide = spots[0].1[2] - ICON_SIDE - 3.0 * SIGN_GAP;
    for language in ["en_US.UTF-8", "ru_RU.UTF-8", "he_IL.UTF-8"] {
        let texts = texts(language);
        let across = WIDE - 2.0 * PAD - TITLE_HIGH - GAP;
        let titles = titles.map(|title| (texts.text(title.is_told()), TITLE_TEXT, across));
        let buttons = ALL.map(|does| (texts.text(does.face().1), BUTTON_TEXT, wide));
        for (text, size, room) in titles.into_iter().chain(buttons) {
            assert!(text.chars().all(|letter| face.has(letter)), "{text}");
            assert!(face.width(&text, size) <= room, "{text}");
        }
    }
}

#[test]
fn a_click_finds_the_button_that_is_seen_there() {
    for (leftwards, far) in [
        (false, AROUND + WIDE - PAD - 5.0),
        (true, AROUND + PAD + 5.0),
    ] {
        let card = card((400, 300), leftwards);
        let bottom = f64::from(card.size().1 - AROUND - PAD - 5.0);
        let top = f64::from(AROUND + PAD + 5.0);
        let middle = f64::from(card.size().0 / 2.0);
        assert_eq!(card.at((far.into(), top)), Some(Does::Close));
        assert_eq!(card.at((far.into(), bottom)), Some(Does::Edit));
        assert_eq!(card.at((middle, bottom)), Some(Does::Link));
        assert_eq!(card.at((middle, top)), None);
    }
}

#[test]
fn any_picture_fits_and_what_is_lit_looks_different() {
    let look = Look::new(AURORA).unwrap();
    let texts = texts("C");
    for size in [(1, 1), (3840, 20), (20, 2160), (3840, 2160)] {
        let mut card = card(size, false);
        let calm = card.paint(&look, &texts).unwrap();
        let (width, height) = card.size();
        assert!(height < 480.0, "{size:?}");
        assert_eq!(calm.width(), width.round() as u32);
        assert_eq!(calm.height(), height.round() as u32);
        card.under = Some(Does::Link);
        assert_ne!(card.paint(&look, &texts).unwrap(), calm);
        card.under = None;
        assert_eq!(card.paint(&look, &texts).unwrap(), calm);
    }
}

#[test]
fn a_small_screen_gets_a_card_with_every_button() {
    let look = Look::new(AURORA).unwrap();
    let texts = texts("C");
    for room in [(640.0, 360.0), (400.0, 300.0), (300.0, 260.0)] {
        for leftwards in [false, true] {
            let mut card = card_on(room, (1280, 720), leftwards);
            let (width, height) = card.size();
            assert!(width <= room.0 && height <= room.1, "{room:?}");
            assert!(card.paint(&look, &texts).is_some());
            for (does, [x, y, wide, high]) in card.spots() {
                let middle = (f64::from(x + wide / 2.0), f64::from(y + high / 2.0));
                assert_eq!(card.at(middle), Some(does));
                assert!(x > 0.0 && x + wide < width && y > 0.0 && y + high < height);
            }
        }
    }
}

#[test]
fn a_card_goes_eight_seconds_after_the_mouse_left_it() {
    let begin = Instant::now();
    let at = |seconds: f64| begin + Duration::from_secs_f64(seconds);
    let mut stay = Stay::from(begin);
    assert_eq!(stay.until(at(1.0), false), Some(at(8.0)));
    assert_eq!(stay.until(at(2.0), true), Some(at(10.0)));
    assert_eq!(stay.until(at(9.9), false), Some(at(17.9)));
    assert_eq!(stay.until(at(12.0), false), Some(at(17.9)));
    assert_eq!(stay.until(at(17.9), false), None);
}
