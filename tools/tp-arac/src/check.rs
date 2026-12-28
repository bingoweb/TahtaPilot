//! `cargo arac check`: the Definition of Done gate (AGENTS.md §7). Same
//! behaviour on Windows and Linux. `--fast` skips cargo clippy.
//!
//! Steps of one lane run one after the other; the lanes run at the same time.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    thread,
    time::Instant,
};

use crate::{Done, Failure, contracts, crates, guards};

struct Tool {
    program: PathBuf,
    args: Vec<String>,
    /// Show what it says also when it passes; anything on standard output is
    /// a finding and fails, as `.githooks/pre-push` would.
    summary: bool,
    /// Without the global `CC`: a MinGW one on a Windows development machine
    /// builds objects of the bundled C (SQLite, aws-lc) the MSVC linker cannot
    /// use; without it the cc crate finds MSVC itself.
    no_cc: bool,
}

enum Work {
    Own(fn(&Path) -> Done),
    Tool(Tool),
    Skipped(&'static str),
}

struct Step {
    name: String,
    work: Work,
}

type Lane = Vec<Step>;

fn own(name: &str, work: fn(&Path) -> Done) -> Step {
    Step {
        name: name.into(),
        work: Work::Own(work),
    }
}

fn tool(name: &str, program: impl Into<PathBuf>, args: &str, no_cc: bool) -> Step {
    let args = args.split(' ').map(str::to_owned).collect();
    Step {
        name: name.into(),
        work: Work::Tool(Tool {
            program: program.into(),
            args,
            summary: false,
            no_cc,
        }),
    }
}

/// fmt, clippy and the tests of one Cargo workspace.
fn cargo(label: &str, folder: &str, no_cc: bool, fast: bool) -> Lane {
    let manifest = format!("--manifest-path {folder}/Cargo.toml");
    let step =
        |what: &str, args: String| tool(&format!("cargo {what} ({label})"), "cargo", &args, no_cc);
    let mut clippy = step(
        "clippy",
        format!("clippy --workspace --all-targets --locked {manifest} -- -D warnings"),
    );
    if fast {
        clippy.work = Work::Skipped("atlandı (--fast)");
    }
    vec![
        step("fmt", format!("fmt --all --check {manifest}")),
        clippy,
        step("test", format!("test --workspace --locked {manifest}")),
    ]
}

fn on_path(program: &str) -> Option<PathBuf> {
    env::split_paths(&env::var_os("PATH")?)
        .map(|dir| dir.join(program))
        .find(|p| p.is_file())
}

fn modern_tara() -> PathBuf {
    let program = format!("modern-tara{}", env::consts::EXE_SUFFIX);
    let given = env::var_os("MODERN_TARA")
        .map(PathBuf::from)
        .filter(|p| p.is_file());
    let installed = || {
        let path = PathBuf::from(env::var_os("LOCALAPPDATA")?)
            .join("Programs/modern-tara")
            .join(&program);
        path.is_file().then_some(path)
    };
    given
        .or_else(|| on_path(&program))
        .or_else(installed)
        .unwrap_or_else(|| program.clone().into())
}

fn lanes(root: &Path, fast: bool, in_ci: bool) -> Vec<Lane> {
    let scan = if in_ci {
        Work::Skipped("CI eylemi denetledi, atlandı")
    } else {
        let mut args: Vec<String> = ["scan", "--gate", "--repo"].map(str::to_owned).into();
        args.extend([
            root.display().to_string(),
            "--json".into(),
            "var/modern-tara.json".into(),
            "--format".into(),
            "github".into(),
        ]);
        Work::Tool(Tool {
            program: modern_tara(),
            args,
            summary: true,
            no_cc: false,
        })
    };
    let windows = cfg!(windows);
    let rules = vec![
        own("guards (AGENTS.md rules)", guards::run),
        own("contracts (JSON Schema)", contracts::run),
        own("shared crates match board/", crates::run),
        Step {
            name: "modern-tara (değişen satırlar)".into(),
            work: scan,
        },
    ];
    let pages = vec![
        tool(
            "tsc (all packages)",
            "pnpm",
            "-r --if-present typecheck",
            false,
        ),
        tool(
            "vitest (all packages)",
            "pnpm",
            "-r --if-present test",
            false,
        ),
    ];
    let mut computer = vec![tool(
        "management screen (tahta-ekran/ui)",
        "pnpm",
        "--filter @tahtapilot/yonetim build",
        false,
    )];
    computer.extend(cargo("tahta-ekran", "computer/tahta-ekran", windows, fast));
    computer.extend(cargo("kurulum", "computer/kurulum", windows, fast));
    let mut small = cargo("fly-edge", "infra/fly-edge", false, fast);
    small.extend(cargo("tp-arac", "tools/tp-arac", false, fast));
    let board = cargo("board", "board", false, fast);
    let server = cargo("server", "server", windows, fast);
    if in_ci {
        // A small machine: one Cargo build at a time.
        let builds = [computer, small, board, server]
            .into_iter()
            .flatten()
            .collect();
        vec![rules, pages, builds]
    } else {
        vec![rules, pages, computer, small, board, server]
    }
}

fn start(root: &Path, tool: &Tool) -> io::Result<Output> {
    // pnpm is a script on Windows, which only its shell starts.
    let mut command = if cfg!(windows) && tool.program.as_os_str() == "pnpm" {
        let mut shell = Command::new("cmd");
        shell.args(["/d", "/c", "pnpm"]);
        shell
    } else {
        Command::new(&tool.program)
    };
    command
        .args(&tool.args)
        .current_dir(root)
        .stdin(Stdio::null());
    // What `cargo run` set for this program is not for the workspaces it checks.
    for (name, _) in env::vars_os() {
        if name
            .to_str()
            .is_some_and(|n| n.starts_with("CARGO_PKG_") || n.starts_with("CARGO_MANIFEST_"))
        {
            command.env_remove(name);
        }
    }
    if tool.no_cc {
        command.env_remove("CC");
    }
    command.output()
}

/// Did it pass, and what is there to show?
fn work(root: &Path, step: &Step) -> (bool, String) {
    match &step.work {
        Work::Skipped(_) => (true, String::new()),
        Work::Own(run) => match run(root) {
            Ok(()) => (true, String::new()),
            Err(failure) => (false, failure.text),
        },
        Work::Tool(tool) => match start(root, tool) {
            Err(error) => (false, format!("{}: {error}", tool.program.display())),
            Ok(output) => {
                let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
                let found = tool.summary && !text.trim().is_empty();
                text.push_str(&String::from_utf8_lossy(&output.stderr));
                let passed = output.status.success() && !found;
                if tool.summary && !passed {
                    text.push_str("\nRapor: var/modern-tara.json");
                }
                (
                    passed,
                    if passed && !tool.summary {
                        String::new()
                    } else {
                        text
                    },
                )
            }
        },
    }
}

/// Runs the steps in order and returns how many failed.
fn run_lane(root: &Path, lane: &Lane) -> usize {
    let mut failed = 0;
    for step in lane {
        if let Work::Skipped(why) = step.work {
            println!("- {}: {why}", step.name);
            continue;
        }
        let started = Instant::now();
        let (passed, text) = work(root, step);
        let mark = if passed { '✓' } else { '✗' };
        failed += usize::from(!passed);
        // One print per step: the lanes must not cut into each other.
        let mut report = format!(
            "{mark} {} ({:.1}s)\n",
            step.name,
            started.elapsed().as_secs_f64()
        );
        for line in text.trim().lines() {
            report.extend(["  ", line, "\n"]);
        }
        print!("{report}");
    }
    failed
}

pub fn run(root: &Path, fast: bool) -> Done {
    let in_ci = env::var_os("GITHUB_ACTIONS").is_some_and(|v| v == "true");
    if !in_ci {
        // The scan before every push (docs/AUDIT.md 1a) is on wherever the gate runs.
        Command::new("git")
            .args(["config", "core.hooksPath", ".githooks"])
            .current_dir(root)
            .status()?;
    }
    fs::create_dir_all(root.join("var"))?;
    run_lanes(root, &lanes(root, fast, in_ci))
}

/// Runs the lanes at the same time; one failed step fails the gate. The verdict
/// is the last line of the same output as the steps.
fn run_lanes(root: &Path, lanes: &[Lane]) -> Done {
    let failed: usize = thread::scope(|scope| {
        let running: Vec<_> = lanes
            .iter()
            .map(|lane| scope.spawn(|| run_lane(root, lane)))
            .collect();
        // A lane that broke down counts as a failure, never as a pass.
        running
            .into_iter()
            .map(|lane| lane.join().unwrap_or(1))
            .sum()
    });
    if failed > 0 {
        println!("\n{failed} adım başarısız.");
        return Err(Failure::new(""));
    }
    println!("\nHepsi geçti.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(fast: bool, in_ci: bool) -> Vec<String> {
        let mut names: Vec<String> = lanes(Path::new("."), fast, in_ci)
            .into_iter()
            .flatten()
            .map(|s| s.name)
            .collect();
        names.sort();
        names
    }

    #[test]
    fn ci_and_the_fast_round_have_the_same_steps_as_the_full_gate() {
        assert_eq!(names(false, false).len(), 25);
        assert_eq!(names(false, false), names(false, true));
        assert_eq!(names(false, false), names(true, false));
    }

    #[test]
    fn only_clippy_and_the_scan_are_ever_skipped() {
        for (fast, in_ci) in [(false, false), (true, false), (false, true)] {
            for step in lanes(Path::new("."), fast, in_ci).into_iter().flatten() {
                let may = (fast && step.name.starts_with("cargo clippy"))
                    || (in_ci && step.name.starts_with("modern-tara"));
                assert_eq!(matches!(step.work, Work::Skipped(_)), may, "{}", step.name);
            }
        }
    }

    #[test]
    fn a_finding_fails_the_scan_also_when_it_is_only_a_warning() {
        let git = |args: &str, summary| {
            let mut step = tool("tarama", "git", args, false);
            if let Work::Tool(tool) = &mut step.work {
                tool.summary = summary;
            }
            work(Path::new("."), &step).0
        };
        assert!(git("--version", false));
        assert!(!git("--version", true));
        // Silent, and well.
        assert!(git("diff --no-index --quiet Cargo.toml Cargo.toml", true));
    }

    #[test]
    fn one_failed_or_broken_down_lane_fails_the_gate() {
        let good = || vec![own("a", |_| Ok(()))];
        let root = Path::new(".");
        assert!(run_lanes(root, &[good(), good()]).is_ok());
        let failing = vec![own("b", |_| Err(Failure::new("bozuk")))];
        assert!(run_lanes(root, &[good(), failing]).is_err_and(|f| f.code == 1));
        let panicking = vec![own("c", |_| panic!("bilerek"))];
        assert!(run_lanes(root, &[good(), panicking]).is_err_and(|f| f.code == 1));
    }

    #[test]
    fn a_failing_step_is_counted_and_the_lane_goes_on() {
        let lane = vec![
            own("a", |_| Err(Failure::new("bozuk"))),
            tool("b", "boyle-bir-program-yok", "x", false),
            own("c", |_| Ok(())),
            tool("d", "git", "boyle-bir-komut-yok", false),
        ];
        assert_eq!(run_lane(Path::new("."), &lane), 3);
    }
}
