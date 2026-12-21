//! `tp-lab`: the board laboratory from the command line (ADR 0014,
//! tools/lab/README.md). Exit codes: 0 done, 1 failed, 2 no token, 3 no board
//! online; `root` ends with the command's own code.

mod client;
mod fixture;
mod scenario;

use std::{
    io::Write,
    path::PathBuf,
    process::ExitCode,
    thread::sleep,
    time::{Duration, Instant},
};

use clap::{Parser, Subcommand, value_parser};
use jiff::Timestamp;
use serde::Deserialize;
use serde_json::{Map, Value, json, value::RawValue};

use client::{Answer, Board, Done, Lab, local, parse, save};

#[derive(Parser)]
#[command(about = "Looks at a TahtaPilot board and drives it, through the server")]
struct Cli {
    /// The board's full id or its first eight characters; else the online one seen last
    #[arg(long, global = true)]
    board: Option<String>,
    /// Prints the server's answer as it is
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Lists the boards
    Boards,
    /// Windows boards' startup failure reports
    Reports,
    /// The board's version, system and tools
    Info,
    /// Runs the board's self-test
    Selftest,
    /// The board's own measurements
    Probe,
    /// The board service's log
    Logs {
        #[arg(long, default_value_t = 200, value_parser = value_parser!(u32).range(1..=500))]
        lines: u32,
    },
    /// The system journal of the board's services
    Journal {
        #[arg(long, default_value_t = 200, value_parser = value_parser!(u32).range(1..=500))]
        lines: u32,
    },
    /// Delays, disconnections and self-tests the server measured
    Field {
        #[arg(long, default_value_t = 24, value_parser = value_parser!(u32).range(1..=168))]
        hours: u32,
    },
    /// The state a phone would see
    State,
    /// Does what a phone's button does: a type and its arguments as JSON
    Intent {
        r#type: String,
        #[arg(value_parser = object, default_value = "{}")]
        args: Map<String, Value>,
    },
    /// Sends a file to the board
    Send { file: PathBuf },
    /// Takes a picture of the screen
    Shot {
        #[arg(short, value_name = "FILE")]
        out: Option<PathBuf>,
    },
    /// Saves the live pictures for a while; 0 seconds only stops them
    Live {
        #[arg(long, default_value_t = 60, value_parser = value_parser!(u32).range(0..=600))]
        seconds: u32,
        #[arg(short, value_name = "FOLDER")]
        out: Option<PathBuf>,
    },
    /// Runs a scenario file and writes its report
    Run {
        file: PathBuf,
        #[arg(short, value_name = "FOLDER")]
        out: Option<PathBuf>,
    },
    /// Runs a shell command as root on the board
    Root {
        /// Seconds the command may take
        #[arg(long, default_value_t = 60, value_parser = value_parser!(u32).range(1..=300))]
        timeout: u32,
        #[arg(required = true, trailing_var_arg = true, allow_hyphen_values = true)]
        command: Vec<String>,
    },
}

fn object(text: &str) -> Result<Map<String, Value>, serde_json::Error> {
    serde_json::from_str(text)
}

/// A reader that stopped listening (`| head`) is no failure.
fn line(out: &mut dyn Write, text: &str) {
    let _ = writeln!(out, "{text}");
}

fn line_raw(out: &mut dyn Write, raw: &[u8]) {
    line(out, String::from_utf8_lossy(raw).trim());
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return ExitCode::from(u8::from(e.use_stderr()));
        }
    };
    let env = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
    let done = client::token(env("TP_LAB_TOKEN"), std::env::home_dir()).and_then(|token| {
        let server = env("TP_LAB_URL").unwrap_or_else(|| client::DEFAULT_SERVER.to_owned());
        let lab = Lab::new(&server, token, client::project_root())?;
        execute(&lab, cli, &mut std::io::stdout())
    });
    match done {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(e.exit_code())
        }
    }
}

fn execute(lab: &Lab, cli: Cli, out: &mut dyn Write) -> Done<u8> {
    let as_json = cli.json;
    if matches!(cli.command, Command::Boards) {
        let raw = lab.boards()?;
        if as_json {
            line_raw(out, &raw);
            return Ok(0);
        }
        for b in parse::<Vec<Board>>(&raw)? {
            let (online, version, polls) = (b.online, b.version, b.polls);
            line(
                out,
                &format!(
                    "{} {} online={online} version={version} polls={polls}",
                    b.short, b.name
                ),
            );
        }
        return Ok(0);
    }
    if matches!(cli.command, Command::Reports) {
        let raw = lab.reports()?;
        if as_json {
            line_raw(out, &raw);
            return Ok(0);
        }
        let entries: Vec<ReportEntry> = parse(&raw)?;
        print_reports(out, &entries);
        return Ok(0);
    }
    let board = lab.choose(cli.board.as_deref())?;
    let id = board.id.as_str();
    let mut tell = |kind: &str, args: Value| {
        lab.command(id, kind, &args)
            .map(|answer| print_answer(out, &answer, as_json))
    };
    match cli.command {
        Command::Boards | Command::Reports => {}
        Command::Info => tell("info", json!({}))?,
        Command::Selftest => tell("selftest", json!({}))?,
        Command::Probe => tell("probe", json!({}))?,
        Command::Logs { lines } => tell("logs", json!({ "lines": lines }))?,
        Command::Journal { lines } => tell("journal", json!({ "lines": lines }))?,
        Command::Intent { r#type, args } => {
            tell("intent", json!({ "type": r#type, "args": args }))?;
        }
        Command::Field { hours } => {
            let raw = lab.field(id, hours)?;
            if as_json {
                line_raw(out, &raw);
            } else {
                print_field(out, &parse(&raw)?);
            }
        }
        Command::State => line_raw(out, &lab.state(id)?),
        Command::Send { file } => {
            let (material, raw) = lab.upload_file(id, &file)?;
            if as_json {
                line_raw(out, &raw);
            } else {
                line(out, &material);
            }
        }
        Command::Shot { out: file } => {
            let (file, answer) = lab.shot(id, file.as_deref())?;
            if as_json {
                line(out, &answer.raw);
            } else {
                line(out, &file.display().to_string());
            }
        }
        Command::Live {
            seconds,
            out: folder,
        } => live(lab, id, seconds, folder, out)?,
        Command::Run { file, out: folder } => {
            scenario::run(lab, &board, &file, folder.as_deref(), out)?;
        }
        Command::Root { timeout, command } => {
            return root(lab, id, timeout, &command.join(" "), as_json, out);
        }
    }
    Ok(0)
}

fn print_reports(out: &mut dyn Write, entries: &[ReportEntry]) {
    if entries.is_empty() {
        line(out, "Rapor yok.");
        return;
    }
    for entry in entries {
        let at = Timestamp::from_millisecond(entry.received_at).unwrap_or_default();
        let report = &entry.report;
        line(
            out,
            &format!(
                "{} {} {}/{} settingsFile={} identityFile={} receiptFile={} packagedDefaults={}",
                local(at, "%d.%m.%Y %H:%M:%S"),
                report.version,
                report.stage,
                report.code,
                report.settings_file,
                report.identity_file,
                report.receipt_file,
                report.packaged_defaults,
            ),
        );
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReportEntry {
    received_at: i64,
    report: ReportBody,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the report contract fixes four presence flags"
)]
struct ReportBody {
    version: String,
    stage: String,
    code: String,
    settings_file: bool,
    identity_file: bool,
    receipt_file: bool,
    packaged_defaults: bool,
}

fn print_answer(out: &mut dyn Write, answer: &Answer, as_json: bool) {
    #[derive(Deserialize)]
    struct Lines {
        lines: Vec<Box<RawValue>>,
    }
    if as_json {
        return line(out, &answer.raw);
    }
    let Some(data) = &answer.data else {
        return line(out, "ok");
    };
    match answer.kind.as_str() {
        "logs" | "journal" if let Some(Lines { lines }) = answer.data() => {
            for raw in lines {
                // The journal's lines are text, the service's are objects.
                match serde_json::from_str::<String>(raw.get()) {
                    Ok(text) => line(out, &text),
                    Err(_) => line(out, raw.get()),
                }
            }
        }
        "probe" if let Some(data) = answer.data::<Value>() => line(out, &format!("{data:#}")),
        _ => line(out, data.get()),
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Field {
    acks: Delays,
    board_gaps: Gaps,
    phone_ready: Delays,
    selftests: Vec<Selftest>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Delays {
    count: i64,
    p50: i64,
    p95: i64,
    max: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Gaps {
    count: i64,
    longest_s: i64,
    last: Vec<Gap>,
}

#[derive(Deserialize)]
struct Gap {
    at: i64,
    s: i64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Selftest {
    ok: bool,
    failed: Vec<String>,
}

fn print_field(out: &mut dyn Write, field: &Field) {
    let Delays {
        count,
        p50,
        p95,
        max,
    } = field.acks;
    line(
        out,
        &format!("Onay: {count} adet, p50 {p50} ms, p95 {p95} ms, en çok {max} ms"),
    );
    let gaps = &field.board_gaps;
    line(
        out,
        &format!("Kopma: {} kez, en uzun {} sn", gaps.count, gaps.longest_s),
    );
    line(
        out,
        &format!("Telefon hazır: p95 {} ms", field.phone_ready.p95),
    );
    let last = match field.selftests.first() {
        None => String::new(),
        Some(t) if t.ok => ", son: geçti".to_owned(),
        Some(t) => format!(", son: kaldı ({})", t.failed.join(",")),
    };
    line(
        out,
        &format!("Öz sınama: {} kez{last}", field.selftests.len()),
    );
    for gap in gaps.last.iter().take(10) {
        let at = Timestamp::from_millisecond(gap.at).unwrap_or_default();
        let at = local(at, "%Y-%m-%d %H:%M");
        line(out, &format!("{at} TRT  {} sn", gap.s));
    }
}

/// What `tahtapilot-root` answers (board/tahtapilot-root).
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct RootAnswer {
    exit: Option<i32>,
    signal: Option<i32>,
    timed_out: bool,
    stdout: String,
    stderr: String,
    truncated: bool,
    pipe_open: bool,
    error: String,
}

/// Runs `command` as root (owner decision 2026-12-17); its own exit code.
fn root(
    lab: &Lab,
    board: &str,
    timeout: u32,
    command: &str,
    as_json: bool,
    out: &mut dyn Write,
) -> Done<u8> {
    if command.trim().is_empty() {
        return Err("root requires a command".into());
    }
    let id = lab.begin(
        board,
        "root",
        &json!({ "cmd": command, "timeoutS": timeout }),
    )?;
    let limit = Duration::from_secs(u64::from(timeout) + 60);
    let answer = lab
        .wait(&id, limit)
        .map_err(|e| format!("{e}; the command may have run, see journal"))?;
    if as_json {
        line(out, &answer.raw);
        return Ok(0);
    }
    let said: RootAnswer = answer.data().ok_or("invalid root answer")?;
    if !said.error.is_empty() {
        return Err(said.error.into());
    }
    let _ = write!(out, "{}{}", said.stdout, said.stderr);
    if said.timed_out {
        line(out, "[süre doldu, komut durduruldu]");
    }
    if said.truncated {
        line(out, "[çıktı kısaltıldı]");
    }
    if said.pipe_open && !said.timed_out {
        line(
            out,
            "[arka planda süren bir süreç çıktıyı açık tuttu; gelen kadarı yazıldı]",
        );
    }
    if let Some(exit) = said.exit {
        return Ok(u8::try_from(exit).unwrap_or(1));
    }
    if let Some(signal) = said.signal {
        line(out, &format!("[komut {signal} sinyaliyle bitti]"));
    }
    Ok(1)
}

/// Saves every new live picture for `seconds`, then stops the board sending.
fn live(
    lab: &Lab,
    board: &str,
    seconds: u32,
    folder: Option<PathBuf>,
    out: &mut dyn Write,
) -> Done<()> {
    lab.command(board, "live", &json!({ "seconds": seconds }))?;
    if seconds == 0 {
        line(out, "ok");
        return Ok(());
    }
    let folder = folder.unwrap_or_else(|| {
        let mut name = lab.shots(board).into_os_string();
        name.push("-live");
        name.into()
    });
    let deadline = Instant::now() + Duration::from_secs(u64::from(seconds));
    let saved = (|| {
        let (mut last, mut count) = (String::new(), 0);
        loop {
            if let Some((taken, jpeg)) = lab.frame(board)?
                && taken != last
            {
                count += 1;
                let file = folder.join(format!("{count:03}.jpg"));
                save(&file, &jpeg)?;
                line(out, &file.display().to_string());
                last = taken;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            sleep(left.min(Duration::from_secs(3)));
        }
    })();
    let _ = lab.begin(board, "live", &json!({ "seconds": 0 }));
    saved
}

#[cfg(test)]
mod tests;
