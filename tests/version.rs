use std::process::Command;

#[test]
fn it_tells_its_version_and_how_it_is_used_and_takes_nothing_else() {
    let told = |asked: &str| {
        let program = env!("CARGO_BIN_EXE_bach-shot");
        let told = Command::new(program).arg(asked).output().unwrap();
        let text = String::from_utf8(told.stdout).unwrap();
        (told.status.success(), text)
    };
    let named = concat!("bach-shot ", env!("CARGO_PKG_VERSION"), "\n");
    assert_eq!(told("--version"), (true, named.to_owned()));
    let (well, help) = told("--help");
    assert!(well && help.starts_with(named) && help.contains("Esc"));
    assert_eq!(told("--window"), (false, String::new()));
}
