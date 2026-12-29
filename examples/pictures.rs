use bach_shot::wire::Dots;
use std::error::Error;
use std::path::Path;
use std::rc::Rc;
use std::{env, fs};

use bach_shot::bar::{Bar, Press, Stands};
use bach_shot::board::{Board, Past};
use bach_shot::card::{Card, Does, Title, in_two_lines};
use bach_shot::colours::AURORA;
use bach_shot::draw::{Icon, Look, Stamp, label, pill};
use bach_shot::look::Faces;
use bach_shot::pick::Area;
use bach_shot::piece::{Ink, Tool, Wide};
use bach_shot::texts::Texts;
use bach_shot::veil::{Shows, Veil};
use bach_shot::wire::picture::Picture;

const SCREEN: (u32, u32) = (1920, 1080);
const WINDOW: Dots = Dots {
    x: 240,
    y: 130,
    width: 1050,
    height: 730,
};

fn desktop() -> Option<Picture> {
    let (width, height) = SCREEN;
    let dots = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    let dots = dots.flat_map(|(x, y)| {
        let inside = (WINDOW.x..WINDOW.x + WINDOW.width).contains(&x)
            && (WINDOW.y..WINDOW.y + WINDOW.height).contains(&y);
        let line = (y / 12) % 2 == 0 && x % 700 < 80 + (y / 24 * 97) % 460;
        match (inside, line) {
            (true, true) => [190, 200, 210, 0],
            (true, false) => [46, 34, 30, 0],
            _ => [
                (120 + y / 9) as u8,
                (60 + x / 16) as u8,
                (90 + x / 24) as u8,
                0,
            ],
        }
    });
    Picture::new(width, height, dots.collect())
}

fn draws(board: &mut Board, faces: &Faces) {
    let mut line = |tool, points: &[(f32, f32)]| {
        board.takes_the_tool(tool, faces);
        for (number, at) in points.iter().enumerate() {
            if number == 0 {
                board.presses(*at, false, faces);
            } else {
                board.moves(*at, false, faces);
            }
        }
        board.lets_go(faces);
    };
    line(Tool::Blur, &[(90.0, 40.0), (420.0, 130.0)]);
    line(Tool::Oval, &[(70.0, 200.0), (520.0, 290.0)]);
    line(Tool::Box, &[(90.0, 420.0), (240.0, 520.0)]);
    line(Tool::Line, &[(90.0, 600.0), (500.0, 600.0)]);
    line(Tool::Arrow, &[(640.0, 480.0), (500.0, 310.0)]);
    let wave = |x: u8| {
        (
            700.0 + 4.0 * f32::from(x),
            200.0 + (f32::from(x) / 6.0).sin() * 40.0,
        )
    };
    let wave: Vec<_> = (0..70).map(wave).collect();
    line(Tool::Pen, &wave);
    line(Tool::Text, &[(560.0, 510.0)]);
    for letter in "This is too big. גדול".chars() {
        board.types(letter, faces);
    }
    board.takes_the_tool(Tool::Text, faces);
    board.takes_the_ink(Ink::White, faces);
    board.takes_the_width(Wide::Thick, faces);
    board.turns_the_plate(faces);
    board.presses((560.0, 650.0), false, faces);
    board.lets_go(faces);
    for letter in "No background".chars() {
        board.types(letter, faces);
    }
    board.ends_the_text(faces);
    board.takes_the_tool(Tool::Arrow, faces);
    board.presses((295.0, 200.0), false, faces);
    board.lets_go(faces);
    board.takes_the_width(Wide::Thickest, faces);
}

fn main() -> Result<(), Box<dyn Error>> {
    let folder = env::args_os().nth(1).ok_or("name a folder")?;
    let folder = Path::new(&folder);
    fs::create_dir_all(folder)?;
    for name in ["en", "ru", "he"] {
        let look = Look::new(AURORA).ok_or("no font")?;
        let faces = &look.faces;
        let texts = Texts::named(|_| Some(name.into()));
        let picture = desktop().ok_or("no picture")?;
        let part = picture.part(WINDOW).ok_or("no window")?;
        let hints = [
            (Some(Icon::Window), texts.text("click-a-window")),
            (Some(Icon::Region), texts.text("drag-a-region")),
            (Some(Icon::Monitor), texts.text("take-the-monitor")),
            (None, texts.text("esc")),
        ];
        let pill = pill(&look, &hints, 1.0).ok_or("no pill")?;
        let size = label(&look, "1050 × 730", 1.0).ok_or("no label")?;
        let shows = Shows {
            mark: Some(WINDOW),
            stamps: vec![
                Stamp {
                    x: WINDOW.x.cast_signed(),
                    y: WINDOW.y.cast_signed() - 36,
                    picture: Rc::new(size),
                },
                Stamp {
                    x: (SCREEN.0 - pill.width()).cast_signed() / 2,
                    y: SCREEN.1.cast_signed() - pill.height().cast_signed() - 22,
                    picture: Rc::new(pill),
                },
            ],
            drawn: 0,
        };
        let mut veil = Veil::new(picture, 1.0, AURORA);
        let rows = veil.rows(&shows, 0..SCREEN.1);
        let seen = Picture::new(SCREEN.0, SCREEN.1, rows).ok_or("no rows")?;
        fs::write(folder.join(format!("picking-{name}.png")), seen.png()?)?;
        let mut board = Board::new(part.clone(), Past::default(), 1.0, faces);
        draws(&mut board, faces);
        let (there, drawing) = board.changes(faces).ok_or("nothing drawn")?;
        let place = Area {
            x: WINDOW.x.into(),
            y: WINDOW.y.into(),
            width: WINDOW.width.into(),
            height: WINDOW.height.into(),
        };
        let room = (SCREEN.0 as f32, SCREEN.1 as f32);
        let done = texts.text("done");
        let mut bar = Bar::new(faces, done, texts.run_leftwards(), place, room);
        let stands = Stands {
            under: Some(Press::Tool(Tool::Pen)),
            ..board.stands()
        };
        let (x, y) = bar.corner();
        let there = Dots {
            x: there.x + WINDOW.x,
            y: there.y + WINDOW.y,
            ..there
        };
        veil.takes(there, &drawing);
        let hold = board.hold(faces).ok_or("nothing chosen")?;
        let mut stamps = hold.stamps((WINDOW.x, WINDOW.y), 1.0);
        stamps.push(Stamp {
            picture: bar.paint(&look, stands, 1.0).ok_or("no bar")?,
            x: x as i32,
            y: y as i32,
        });
        let shows = Shows {
            mark: Some(WINDOW),
            stamps,
            drawn: veil.drawn(),
        };
        let rows = veil.rows(&shows, 0..SCREEN.1);
        let drawn = Picture::new(SCREEN.0, SCREEN.1, rows).ok_or("no rows")?;
        fs::write(folder.join(format!("drawing-{name}.png")), drawn.png()?)?;
        let lines = in_two_lines("~/Pictures/Screenshots/screenshot_20261225_231402.png");
        let does = vec![Does::Picture, Does::Link, Does::Edit];
        let title = Title::SavedAndCopied;
        let mut card = Card::new(
            title,
            &part,
            lines,
            does,
            (2.0, texts.run_leftwards()),
            (1920.0, 1080.0),
        );
        card.under = Some(Does::Link);
        let drawn = card.paint(&look, &texts).ok_or("no card")?;
        let size = (drawn.width(), drawn.height());
        let under = seen.shrunk(size).ok_or("no room")?;
        let mut rows = under.take();
        let stamp = Stamp {
            picture: Rc::new(drawn),
            x: 0,
            y: 0,
        };
        let long = size.0 as usize * 4;
        for (y, row) in (0..).zip(rows.chunks_exact_mut(long)) {
            stamp.falls_on(row, y);
        }
        let seen = Picture::new(size.0, size.1, rows).ok_or("no rows")?;
        fs::write(folder.join(format!("card-{name}.png")), seen.png()?)?;
    }
    Ok(())
}
