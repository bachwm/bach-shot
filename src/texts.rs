use std::ffi::OsString;

const TO_THE_LEFT: char = '\u{200f}';
const ENGLISH: Language = Language {
    name: "en",
    leftwards: false,
    lines: include_str!("../texts/en.txt"),
};
const LANGUAGES: [Language; 3] = [
    ENGLISH,
    Language {
        name: "ru",
        leftwards: false,
        lines: include_str!("../texts/ru.txt"),
    },
    Language {
        name: "he",
        leftwards: true,
        lines: include_str!("../texts/he.txt"),
    },
];

struct Language {
    name: &'static str,
    leftwards: bool,
    lines: &'static str,
}

pub struct Texts(&'static Language);

pub fn locale(kind: &str, named: impl Fn(&str) -> Option<OsString>) -> OsString {
    let mut set = ["LC_ALL", kind, "LANG"].into_iter().filter_map(named);
    let first = set.find(|value| !value.is_empty());
    first.unwrap_or_else(|| OsString::from("C"))
}

impl Texts {
    pub fn named(named: impl Fn(&str) -> Option<OsString>) -> Self {
        let locale = locale("LC_MESSAGES", named);
        let locale = locale.to_str().unwrap_or_default();
        let language = locale.split(['_', '.', '@']).next();
        let mut known = LANGUAGES.iter();
        let own = known.find(|known| Some(known.name) == language);
        Self(own.unwrap_or(&ENGLISH))
    }

    pub fn run_leftwards(&self) -> bool {
        self.0.leftwards
    }

    pub fn text(&self, name: &str) -> String {
        let mut lines = self
            .0
            .lines
            .lines()
            .filter_map(|line| line.split_once(" = "));
        let text = lines.find(|(known, _)| *known == name);
        let text = text.map_or(name, |(_, text)| text);
        if self.0.leftwards {
            format!("{TO_THE_LEFT}{text}")
        } else {
            text.to_owned()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(lang: &'static str) -> String {
        Texts::named(move |name| (name == "LANG").then(|| lang.into())).text("done")
    }

    #[test]
    fn the_first_language_that_is_set_counts_and_an_unknown_one_is_english() {
        assert_eq!(told("ru_RU.UTF-8"), "Готово");
        assert_eq!(told("he"), "\u{200f}סיום");
        for lang in ["C", "", "de_DE.UTF-8", "en_US@latin"] {
            assert_eq!(told(lang), "Done");
        }
        let both = |name: &str| match name {
            "LC_ALL" => Some(OsString::new()),
            "LC_MESSAGES" => Some("ru".into()),
            _ => Some("he".into()),
        };
        assert_eq!(Texts::named(both).text("done"), "Готово");
        assert_eq!(locale("LC_CTYPE", |_| None), "C");
    }

    #[test]
    fn every_language_has_every_text() {
        let names = |language: &Language| -> Vec<&str> {
            let lines = language.lines.lines();
            lines
                .map(|line| line.split_once(" = ").unwrap().0)
                .collect()
        };
        for language in &LANGUAGES {
            assert_eq!(names(language), names(&ENGLISH), "{}", language.name);
        }
    }
}
