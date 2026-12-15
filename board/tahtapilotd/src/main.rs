//! `TahtaPilot` board service (system service, user `tahtapilot`): enrolment,
//! signed long-poll transport, material vault, lab, self-test and status.
//! Built up to parity with the Go `cmd/tahtapilotd` in ROADMAP Step 5.4;
//! until then it only reports its version and is not packaged.

use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some_and(|a| a == "--version") {
        println!("tahtapilotd {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    eprintln!("tahtapilotd: Faz 5.4 ile gelecek; şimdilik yalnız --version");
    ExitCode::from(2)
}
