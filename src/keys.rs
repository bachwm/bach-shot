use std::ffi::OsStr;
use std::os::fd::OwnedFd;

use rustix::io::Errno;
use xkbcommon::xkb::compose::{self, Status, Table};
use xkbcommon::xkb::{self, Keycode, Keymap, Keysym, State, keysyms};

const LARGEST: usize = 4 << 20;
const EVDEV: u32 = 8;

pub struct Keys {
    state: State,
    compose: Option<compose::State>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    Enter,
    Escape,
    Backspace,
    Letters,
    Nothing,
}

pub fn handed(from: &OwnedFd, size: u32) -> Option<String> {
    let size = usize::try_from(size).ok().filter(|size| *size <= LARGEST)?;
    let mut bytes = vec![0; size];
    let mut filled = 0;
    while let Some(room) = bytes.get_mut(filled..).filter(|room| !room.is_empty()) {
        match rustix::io::pread(from, room, filled as u64) {
            Ok(0) => break,
            Ok(read) => filled += read,
            Err(Errno::INTR) => {}
            Err(_) => return None,
        }
    }
    let end = bytes.iter().position(|byte| *byte == 0);
    bytes.truncate(end.unwrap_or(filled));
    String::from_utf8(bytes).ok()
}

impl Keys {
    pub fn read(keymap: String, locale: &OsStr) -> Option<Self> {
        Self::with(keymap, |context| {
            Table::new_from_locale(context, locale, compose::COMPILE_NO_FLAGS).ok()
        })
    }

    fn with(keymap: String, table: impl FnOnce(&xkb::Context) -> Option<Table>) -> Option<Self> {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap = Keymap::new_from_string(
            &context,
            keymap,
            xkb::KEYMAP_FORMAT_TEXT_V1,
            xkb::KEYMAP_COMPILE_NO_FLAGS,
        )?;
        let compose =
            table(&context).map(|table| compose::State::new(&table, compose::STATE_NO_FLAGS));
        Some(Self {
            compose,
            state: State::new(&keymap),
        })
    }

    pub fn stand(&mut self, [depressed, latched, locked, layout]: [u32; 4]) {
        self.state
            .update_mask(depressed, latched, locked, 0, 0, layout);
    }

    fn starts_anew(&mut self) {
        if let Some(compose) = &mut self.compose {
            compose.reset();
        }
    }

    fn is_composing(&self) -> bool {
        self.compose
            .as_ref()
            .is_some_and(|compose| compose.status() == Status::Composing)
    }

    pub fn pressed(&mut self, code: u32, mut takes: impl FnMut(char)) -> Pressed {
        let code = Keycode::new(code.saturating_add(EVDEV));
        let key = self.state.key_get_one_sym(code);
        let pressed = match key.raw() {
            keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_ISO_Enter => {
                return Pressed::Enter;
            }
            keysyms::KEY_Escape => Pressed::Escape,
            keysyms::KEY_BackSpace => Pressed::Backspace,
            _ => return self.typed(code, key, &mut takes),
        };
        let stopped = self.is_composing();
        self.starts_anew();
        if stopped && pressed == Pressed::Backspace {
            return Pressed::Nothing;
        }
        pressed
    }

    pub fn latin(&self, code: u32) -> Option<char> {
        let code = Keycode::new(code.saturating_add(EVDEV));
        let keymap = self.state.get_keymap();
        (0..keymap.num_layouts()).find_map(|layout| {
            let keys = keymap.key_get_syms_by_level(code, layout, 0);
            let letter = keys.first()?.key_char()?;
            letter.is_ascii_graphic().then_some(letter)
        })
    }

    pub fn is_with_ctrl(&self, code: u32) -> bool {
        let code = Keycode::new(code.saturating_add(EVDEV));
        self.commands(code, xkb::MOD_NAME_CTRL)
    }

    pub fn is_with_shift(&self) -> bool {
        self.is_on(xkb::MOD_NAME_SHIFT)
    }

    pub fn is_delete(&self, code: u32) -> bool {
        let code = Keycode::new(code.saturating_add(EVDEV));
        let key = self.state.key_get_one_sym(code).raw();
        matches!(key, keysyms::KEY_Delete | keysyms::KEY_KP_Delete)
    }

    fn typed(&mut self, code: Keycode, key: Keysym, takes: &mut impl FnMut(char)) -> Pressed {
        let commands = [xkb::MOD_NAME_CTRL, xkb::MOD_NAME_ALT, xkb::MOD_NAME_LOGO];
        if commands.iter().any(|name| self.commands(code, name)) {
            return Pressed::Nothing;
        }
        if let Some(compose) = &mut self.compose
            && key != Keysym::NoSymbol
            && !key.is_modifier_key()
        {
            compose.feed(key);
            match compose.status() {
                Status::Nothing => {}
                Status::Composing | Status::Cancelled => return Pressed::Nothing,
                Status::Composed => {
                    let composed = compose.utf8().unwrap_or_default();
                    let typed = taken(composed.chars(), takes);
                    compose.reset();
                    return typed;
                }
            }
        }
        let single = char::from_u32(self.state.key_get_utf32(code));
        let single = single.filter(|letter| *letter != '\0');
        match single {
            Some(letter) => taken([letter].into_iter(), takes),
            None => {
                let several = self.state.key_get_syms(code);
                taken(several.iter().filter_map(|key| key.key_char()), takes)
            }
        }
    }

    fn commands(&self, code: Keycode, name: &str) -> bool {
        let index = self.state.get_keymap().mod_get_index(name);
        index != xkb::MOD_INVALID
            && self.is_on(name)
            && !self.state.mod_index_is_consumed(code, index)
    }

    fn is_on(&self, name: &str) -> bool {
        self.state
            .mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE)
    }
}

fn taken(letters: impl Iterator<Item = char>, takes: &mut impl FnMut(char)) -> Pressed {
    let mut pressed = Pressed::Nothing;
    for letter in letters.filter(|letter| !letter.is_control()) {
        takes(letter);
        pressed = Pressed::Letters;
    }
    pressed
}

#[cfg(test)]
mod tests {
    use rustix::fs::{MemfdFlags, memfd_create};

    use super::*;

    const SHIFT: u32 = 1;
    const CAPS: u32 = 2;
    const CTRL: u32 = 4;
    const ALT: u32 = 8;
    const NUM: u32 = 16;
    const SUPER: u32 = 64;
    const LEVEL_THREE: u32 = 128;
    const KEY_ESCAPE: u32 = 1;
    const KEY_TAB: u32 = 15;
    const KEY_SPACE: u32 = 57;
    const KEY_F1: u32 = 59;
    const KEYPAD_DOT: u32 = 83;
    const KEYPAD_ENTER: u32 = 96;
    const KEY_LEFT: u32 = 105;
    const KEY_DELETE: u32 = 111;

    const KEY_BACKSPACE: u32 = 14;
    const KEY_E: u32 = 18;
    const KEY_ENTER: u32 = 28;
    const KEY_A: u32 = 30;
    const KEY_QUOTE: u32 = 40;
    const KEY_SHIFT: u32 = 42;

    fn keymap(layouts: &str, variants: &str) -> String {
        let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let flags = xkb::KEYMAP_COMPILE_NO_FLAGS;
        Keymap::new_from_names(&context, "", "", layouts, variants, None, flags)
            .unwrap()
            .get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1)
    }

    fn keys(layouts: &str, variants: &str) -> Keys {
        let sequences = "<dead_acute> <e> : \"é\" eacute\n<dead_acute> <space> : \"'\"\n";
        let text = compose::FORMAT_TEXT_V1;
        let flags = compose::COMPILE_NO_FLAGS;
        Keys::with(keymap(layouts, variants), |context| {
            Table::new_from_buffer(context, sequences, "C", text, flags).ok()
        })
        .unwrap()
    }

    fn types(keys: &mut Keys, codes: &[u32]) -> (String, Pressed) {
        let mut typed = String::new();
        let mut last = Pressed::Nothing;
        for code in codes {
            last = keys.pressed(*code, |letter| typed.push(letter));
        }
        (typed, last)
    }

    #[test]
    fn a_key_types_the_letter_of_the_layout_that_is_on() {
        let mut keys = keys("us,ru,il,de", ",,,");
        for (number, letter) in (0..).zip(["a", "ф", "ש", "a"]) {
            keys.stand([0, 0, 0, number]);
            assert_eq!(
                types(&mut keys, &[KEY_A]),
                (letter.to_string(), Pressed::Letters)
            );
        }
        keys.stand([SHIFT, 0, 0, 1]);
        assert_eq!(types(&mut keys, &[KEY_A]).0, "Ф");
        keys.stand([0, 0, CAPS, 0]);
        assert_eq!(types(&mut keys, &[KEY_A]).0, "A");
        keys.stand([LEVEL_THREE, 0, 0, 3]);
        assert_eq!(types(&mut keys, &[KEY_E]).0, "€");
    }

    #[test]
    fn a_key_with_ctrl_is_told_from_one_without_in_every_layout() {
        let mut keys = keys("us,ru", ",");
        for layout in 0..2 {
            for (held, with) in [(0, false), (CTRL, true), (CTRL | SHIFT, true), (ALT, false)] {
                keys.stand([held, 0, 0, layout]);
                assert_eq!(keys.is_with_ctrl(KEY_A), with, "{held} {layout}");
            }
        }
    }

    #[test]
    fn shift_and_the_keys_that_delete_are_known_in_every_layout() {
        let mut keys = keys("us,ru", ",");
        for layout in 0..2 {
            for (held, with) in [(0, false), (SHIFT, true), (CTRL, false)] {
                keys.stand([held, 0, 0, layout]);
                assert_eq!(keys.is_with_shift(), with, "{layout} {held}");
                assert!(keys.is_delete(KEY_DELETE));
                assert!(!keys.is_delete(KEY_A) && !keys.is_delete(u32::MAX));
            }
            keys.stand([0, 0, 0, layout]);
            assert!(keys.is_delete(KEYPAD_DOT));
        }
        keys.stand([0, 0, NUM, 0]);
        assert!(!keys.is_delete(KEYPAD_DOT));
    }

    #[test]
    fn a_key_has_the_latin_letter_of_the_first_layout_with_one_whichever_is_on() {
        let mut keys = keys("ru,il,us", ",,");
        for layout in 0..3 {
            keys.stand([SHIFT, 0, 0, layout]);
            assert_eq!(keys.latin(KEY_A), Some('a'));
            assert_eq!(keys.latin(KEY_F1), None);
            assert_eq!(keys.latin(u32::MAX), None);
        }
        assert_eq!(super::tests::keys("ru", "").latin(KEY_A), None);
    }

    #[test]
    fn a_key_that_only_changes_something_or_is_a_command_types_nothing() {
        let mut keys = keys("us", "");
        let nothing = (String::new(), Pressed::Nothing);
        for code in [KEY_SHIFT, KEY_F1, KEY_LEFT, KEY_TAB, 0, 700, u32::MAX] {
            assert_eq!(types(&mut keys, &[code]), nothing, "{code}");
        }
        for held in [CTRL, ALT, SUPER, CTRL | SHIFT] {
            keys.stand([held, 0, 0, 0]);
            assert_eq!(types(&mut keys, &[KEY_A]), nothing, "{held}");
        }
        for held in [0, SHIFT, CTRL] {
            keys.stand([held, 0, 0, 0]);
            for (code, key) in [
                (KEY_ENTER, Pressed::Enter),
                (KEYPAD_ENTER, Pressed::Enter),
                (KEY_ESCAPE, Pressed::Escape),
                (KEY_BACKSPACE, Pressed::Backspace),
            ] {
                assert_eq!(types(&mut keys, &[code]), (String::new(), key), "{held}");
            }
        }
    }

    #[test]
    fn letters_are_put_together_as_in_the_apps() {
        let mut keys = keys("us", "intl");
        let dead = KEY_QUOTE;
        assert_eq!(types(&mut keys, &[dead, KEY_E]).0, "é");
        assert_eq!(types(&mut keys, &[dead, KEY_SPACE]).0, "'");
        assert_eq!(types(&mut keys, &[KEY_E]).0, "e");
        let (typed, last) = types(&mut keys, &[dead, KEY_BACKSPACE]);
        assert_eq!((typed.as_str(), last), ("", Pressed::Nothing));
        assert_eq!(types(&mut keys, &[KEY_E]).0, "e");
        let (typed, last) = types(&mut keys, &[dead, KEY_ENTER]);
        assert_eq!((typed.as_str(), last), ("", Pressed::Enter));
        assert_eq!(types(&mut keys, &[KEY_E]).0, "é");
        types(&mut keys, &[dead]);
        keys.starts_anew();
        assert_eq!(types(&mut keys, &[KEY_E]).0, "e");
    }

    #[test]
    fn a_keymap_is_taken_as_far_as_it_goes_and_a_broken_one_is_none() {
        let handle = |text: &[u8]| {
            let memory = memfd_create("keymap", MemfdFlags::CLOEXEC).unwrap();
            rustix::io::write(&memory, text).unwrap();
            memory
        };
        let text = |bytes: &[u8], size| handed(&handle(bytes), size);
        assert_eq!(text(b"abc\0\0xyz", 8), Some("abc".to_string()));
        assert_eq!(text(b"abc", 2), Some("ab".to_string()));
        assert_eq!(text(b"abc", 4096), Some("abc".to_string()));
        assert_eq!(text(b"abc", u32::MAX), None);
        assert_eq!(text(b"\xff\xfe", 2), None);
        let read = |keymap: &str| Keys::read(keymap.to_string(), OsStr::new("C"));
        assert!(read("xkb_keymap {").is_none());
        assert!(read("").is_none());
        assert!(read(&keymap("us", "")).is_some());
    }
}
