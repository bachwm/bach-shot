use std::os::unix::fs::PermissionsExt;
use std::time::Duration;

use super::*;

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Self {
        let name = format!("bach-shot-{name}-{}", std::process::id());
        let home = std::env::temp_dir().join(name);
        fs::create_dir_all(home.join(".config")).unwrap();
        Self(home)
    }

    fn named(&self, asked: &str) -> Option<OsString> {
        (asked == "HOME").then(|| self.0.clone().into())
    }

    fn folder(&self, dirs: &str) -> PathBuf {
        fs::write(self.0.join(".config/user-dirs.dirs"), dirs).unwrap();
        folder(&|asked| self.named(asked)).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn the_folder_is_where_the_person_keeps_pictures() {
    let home = Home::new("folder");
    let own = home.0.join("Pictures/Screenshots");
    assert_eq!(folder(&|asked| home.named(asked)), Some(own.clone()));
    assert_eq!(folder(&|_| None), None);
    assert_eq!(home.folder("# nothing\n"), own);
    assert_eq!(home.folder("XDG_PICTURES_DIR=\"$HOME/\"\n"), own);
    assert_eq!(home.folder("XDG_PICTURES_DIR=\"pictures\"\n"), own);
    let told = "XDG_MUSIC_DIR=\"$HOME/m\"\nXDG_PICTURES_DIR=\"$HOME/Bilder\"\n";
    assert_eq!(home.folder(told), home.0.join("Bilder/Screenshots"));
    let told = "XDG_PICTURES_DIR=\"$HOME/Photos \\$2026 \\\"a\\\"\"\n";
    assert_eq!(
        home.folder(told),
        home.0.join("Photos $2026 \"a\"/Screenshots")
    );
    for wrong in ["$HOMELY/a", "\\$HOME/a", "/a\\"] {
        let told = format!("XDG_PICTURES_DIR=\"{wrong}\"\n");
        assert_eq!(home.folder(&told), own, "{wrong}");
    }
    let elsewhere = home.folder("XDG_PICTURES_DIR=\"/data/p\"\n");
    assert_eq!(elsewhere, Path::new("/data/p/Screenshots"));
}

#[test]
fn each_picture_gets_a_file_of_its_own_with_the_local_time() {
    let home = Home::new("saved");
    let zone = zone(&|asked| (asked == "TZ").then(|| "XXX-2".into()));
    let now = UNIX_EPOCH + Duration::from_secs(1_798_233_242);
    let folder = home.0.join("a/b");
    let save = |bytes: &[u8]| saved(&folder, &named(now, &zone), bytes).unwrap();
    let (one, two) = (save(b"one"), save(b"two"));
    assert_eq!(one, folder.join("screenshot_20261225_231402.png"));
    assert_eq!(two, folder.join("screenshot_20261225_231402_2.png"));
    assert_eq!(fs::read(&one).unwrap(), b"one");
    assert_eq!(fs::read(&two).unwrap(), b"two");
    let drawn = |on: &Path| {
        let drawn = saved(&folder, &drawn_on(on), b"three").unwrap();
        drawn.file_stem().unwrap().to_str().unwrap().to_owned()
    };
    assert_eq!(drawn(&two), "screenshot_20261225_231402_2_drawn");
    assert_eq!(drawn(&one), "screenshot_20261225_231402_drawn");
    assert_eq!(drawn(&one), "screenshot_20261225_231402_drawn_2");
    let mode = fs::metadata(&one).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, OWN);
    let short = for_people(&one, &|asked| home.named(asked));
    assert_eq!(short, "~/a/b/screenshot_20261225_231402.png");
}

#[test]
fn a_folder_that_cannot_be_made_is_named() {
    let home = Home::new("refused");
    let file = home.0.join("file");
    fs::write(&file, "").unwrap();
    let why = saved(&file.join("x"), "a", b"").unwrap_err();
    assert!(why.contains("file/x"), "{why}");
}
