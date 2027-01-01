use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

pub type Colour = [u8; 3];

const FILE: &str = "bach-theme/colours.json";
const VERSION: u64 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    pub background: Colour,
    pub text: Colour,
    pub quiet_text: Colour,
    pub accent: Colour,
    pub accent_end: Colour,
    pub accent_text: Colour,
    pub on_accent: Colour,
    pub glow: Colour,
    pub error: Colour,
}

pub const AURORA: Colours = Colours {
    background: [0x0b, 0x0f, 0x16],
    text: [0xff, 0xff, 0xff],
    quiet_text: [0xd5, 0xda, 0xea],
    accent: [0x2f, 0xf0, 0xa8],
    accent_end: [0x9a, 0x86, 0xff],
    accent_text: [0xa8, 0xf0, 0xd2],
    on_accent: [0x05, 0x13, 0x0f],
    glow: [0x58, 0xd8, 0xc0],
    error: [0xff, 0xa0, 0x8f],
};

impl Colours {
    pub fn named(named: impl Fn(&str) -> Option<OsString>) -> Self {
        let of_the_theme = || {
            let folder = PathBuf::from(named("XDG_RUNTIME_DIR")?);
            let file = folder.is_absolute().then(|| folder.join(FILE))?;
            Self::read(&fs::read(file).ok()?)
        };
        of_the_theme().unwrap_or(AURORA)
    }

    fn read(file: &[u8]) -> Option<Self> {
        let told: Value = serde_json::from_slice(file).ok()?;
        let version = told.get("version")?.as_u64()?;
        let colour = |name: &str| {
            let digits = told.get(name)?.as_str()?.strip_prefix('#')?;
            let is_right = digits.len() == 6 && !digits.starts_with('+');
            let colour = is_right.then(|| u32::from_str_radix(digits, 16))?.ok()?;
            let [_, red, green, blue] = colour.to_be_bytes();
            Some([red, green, blue])
        };
        (version == VERSION).then_some(Self {
            background: colour("background")?,
            text: colour("text")?,
            quiet_text: colour("quiet_text")?,
            accent: colour("accent")?,
            accent_end: colour("accent_end")?,
            accent_text: colour("accent_text")?,
            on_accent: colour("on_accent")?,
            glow: colour("glow")?,
            error: colour("error")?,
        })
    }

    pub fn faint_text(&self) -> Colour {
        let [red, green, blue] = self.background;
        let [to_red, to_green, to_blue] = self.quiet_text;
        [(red, to_red), (green, to_green), (blue, to_blue)]
            .map(|(from, to)| ((u16::from(from) * 5 + u16::from(to) * 3 + 4) / 8) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIGHT: &str = r##"{
  "version": 1,
  "shade": "light",
  "background": "#eff2f7",
  "card": "#ffffff",
  "text": "#16202b",
  "quiet_text": "#3d4a59",
  "accent": "#ff8800",
  "accent_end": "#6a55d9",
  "accent_text": "#00674a",
  "on_accent": "#ffffff",
  "glow": "#3aa08d",
  "error": "#b3261e"
}
"##;

    #[test]
    fn the_colours_of_the_theme_are_taken_when_there_are_any() {
        let folder = std::env::temp_dir().join(format!("bach-shot-colours-{}", std::process::id()));
        let named = |name: &str| (name == "XDG_RUNTIME_DIR").then(|| folder.clone().into());
        fs::create_dir(&folder).unwrap();
        assert_eq!(Colours::named(named), AURORA);
        fs::create_dir(folder.join("bach-theme")).unwrap();
        fs::write(folder.join(FILE), LIGHT).unwrap();
        let light = Colours {
            background: [0xef, 0xf2, 0xf7],
            text: [0x16, 0x20, 0x2b],
            quiet_text: [0x3d, 0x4a, 0x59],
            accent: [0xff, 0x88, 0x00],
            accent_end: [0x6a, 0x55, 0xd9],
            accent_text: [0x00, 0x67, 0x4a],
            on_accent: [0xff, 0xff, 0xff],
            glow: [0x3a, 0xa0, 0x8d],
            error: [0xb3, 0x26, 0x1e],
        };
        let taken = Colours::named(named);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(taken, light);
        assert_eq!(light.faint_text(), [0xac, 0xb3, 0xbc]);
        assert_eq!(Colours::named(|_| None), AURORA);
    }

    #[test]
    fn a_file_that_cannot_be_read_gives_no_colours() {
        assert!(Colours::read(LIGHT.as_bytes()).is_some());
        for (right, wrong) in [
            ("\"version\": 1", "\"version\": 2"),
            ("\"version\": 1,", ""),
            ("\"#ff8800\"", "\"#ff880\""),
            ("\"#ff8800\"", "\"#00ff8800\""),
            ("\"#ff8800\"", "\"#ffé80\""),
            ("\"#ff8800\"", "\"#+f8800\""),
            ("\"#ff8800\"", "\"orange\""),
            ("\"glow\"", "\"gleam\""),
            ("}", ""),
        ] {
            let file = LIGHT.replace(right, wrong);
            assert_eq!(Colours::read(file.as_bytes()), None, "{wrong}");
        }
    }

    #[test]
    fn faint_text_lies_between_the_ground_and_the_quiet_text() {
        assert_eq!(AURORA.faint_text(), [0x57, 0x5b, 0x66]);
    }
}
