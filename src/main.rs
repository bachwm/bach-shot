use std::env;
use std::io::{self, Write};
use std::process::ExitCode;

const HELP: &str = concat!(
    "bach-shot ",
    env!("CARGO_PKG_VERSION"),
    "

Freezes the screens and lets you pick a part of them:
  click          the window under the pointer
  Enter          the active window
  drag           a region
  M              the whole monitor
  Esc            nothing

The picture is saved in Pictures/Screenshots and copied. Edit on the card
that appears lets you draw on it.
"
);

fn main() -> ExitCode {
    let asked = env::args_os().nth(1);
    let told = match asked.as_ref().map(|asked| asked.to_str()) {
        None => return takes(),
        Some(Some("--version" | "-V")) => concat!("bach-shot ", env!("CARGO_PKG_VERSION"), "\n"),
        Some(Some("--help" | "-h")) => HELP,
        Some(_) => {
            let _ = io::stderr().write_all(b"bach-shot takes only --help and --version\n");
            return ExitCode::FAILURE;
        }
    };
    let _ = io::stdout().write_all(told.as_bytes());
    ExitCode::SUCCESS
}

fn takes() -> ExitCode {
    match bach_shot::run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            let _ = writeln!(io::stderr(), "bach-shot: {why}");
            ExitCode::FAILURE
        }
    }
}
