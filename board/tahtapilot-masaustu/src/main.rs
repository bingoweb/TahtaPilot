//! `TahtaPilot` desktop agent (the teacher's X11 session, XDG autostart): opens
//! files in Pardus's default programs and controls programs, windows, audio,
//! lock, power and screenshots. Built in ROADMAP Step 5.5 from the facts
//! measured in Step 5.1; until then it only reports its version.

use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        println!("tahtapilot-masaustu {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    eprintln!("tahtapilot-masaustu: Faz 5.5 ile gelecek; şimdilik yalnız --version");
    ExitCode::from(2)
}
