//! Scenario files (tools/lab/README.md) and the Turkish report of a run.

use std::{
    fmt::Write as _,
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
    thread::sleep,
    time::{Duration, Instant},
};

use jiff::Timestamp;
use serde::Deserialize;
use serde_json::{Map, Value, json, value::RawValue};

use crate::{
    client::{Board, Done, Lab, extension, local, parse, save},
    fixture, line,
};

const MAX_SCENARIO: usize = 1 << 20;
const STATE_POLL: Duration = Duration::from_millis(500);
const REPORTED_LINES: u32 = 50;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Scenario {
    name: String,
    steps: Vec<Step>,
}

#[derive(Deserialize)]
#[serde(
    tag = "do",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum Step {
    Info {},
    Selftest {},
    Shot {
        name: String,
    },
    Intent {
        r#type: String,
        #[serde(default)]
        args: Map<String, Value>,
    },
    Send {
        file: Option<PathBuf>,
        generate: Option<String>,
        #[serde(default)]
        unique: bool,
        #[serde(default)]
        pad_to_bytes: usize,
    },
    Wait {
        ms: u64,
    },
    /// Waits until the board's state holds a value; `"$sent"` is the
    /// material of the last `send`. `max_ms` fails a match that came late.
    Until {
        path: String,
        #[serde(deserialize_with = "present")]
        equals: Value,
        #[serde(default = "until_limit")]
        timeout_ms: u64,
        max_ms: Option<u64>,
    },
    Expect {
        path: String,
        #[serde(deserialize_with = "present")]
        equals: Value,
    },
    Logs {
        #[serde(default = "log_lines")]
        lines: u32,
    },
    Repeat {
        name: String,
        times: usize,
        min_pass: usize,
        steps: Vec<Step>,
    },
}

fn until_limit() -> u64 {
    30_000
}

fn log_lines() -> u32 {
    200
}

/// `"equals": null` is an expectation, a missing `equals` is a mistake.
fn present<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Value, D::Error> {
    Value::deserialize(from)
}

impl Step {
    fn name(&self) -> &'static str {
        match self {
            Self::Info {} => "info",
            Self::Selftest {} => "selftest",
            Self::Shot { .. } => "shot",
            Self::Intent { .. } => "intent",
            Self::Send { .. } => "send",
            Self::Wait { .. } => "wait",
            Self::Until { .. } => "until",
            Self::Expect { .. } => "expect",
            Self::Logs { .. } => "logs",
            Self::Repeat { .. } => "repeat",
        }
    }

    /// What can be wrong with a step is told before the first one runs.
    fn check(&self, inside: bool) -> Result<(), String> {
        let ok = match self {
            Self::Shot { name } => is_file_name(name),
            Self::Wait { ms } => *ms <= 60_000,
            Self::Until { path, .. } | Self::Expect { path, .. } => !path.is_empty(),
            Self::Logs { lines } => (1..=500).contains(lines),
            Self::Send { file, generate, .. } => match (file, generate) {
                (Some(file), None) => file.components().all(|c| matches!(c, Component::Normal(_))),
                (None, Some(_)) => true,
                _ => false,
            },
            Self::Repeat {
                times,
                min_pass,
                steps,
                ..
            } => {
                for step in steps {
                    step.check(true)?;
                }
                !inside && !steps.is_empty() && (1..=*times).contains(min_pass) && *times <= 50
            }
            Self::Info {} | Self::Selftest {} | Self::Intent { .. } => true,
        };
        ok.then_some(())
            .ok_or_else(|| format!("invalid {} step", self.name()))
    }
}

/// Letters (Turkish ones too), digits, `-` and `_`.
fn is_file_name(name: &str) -> bool {
    (1..=80).contains(&name.chars().count())
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
}

struct Outcome {
    action: &'static str,
    error: Option<String>,
    took: Duration,
}

struct Repeated {
    name: String,
    passed: usize,
    times: usize,
    min_pass: usize,
    /// How long each `until` took, shortest first.
    waits: Vec<Duration>,
}

impl Repeated {
    fn percentile(&self, p: usize) -> Duration {
        let rank = (self.waits.len() * p).div_ceil(100);
        self.waits
            .get(rank.saturating_sub(1))
            .copied()
            .unwrap_or_default()
    }
}

struct Report {
    name: String,
    board: String,
    version: String,
    started: Timestamp,
    steps: Vec<Outcome>,
    shots: Vec<String>,
    logs: Vec<String>,
    repeats: Vec<Repeated>,
}

fn cell(text: &str) -> String {
    text.replace('|', r"\|").replace(['\r', '\n'], " ")
}

/// To the millisecond: `75ms`, `1.234s`.
fn took(d: Duration) -> String {
    format!(
        "{:?}",
        Duration::from_millis(u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    )
}

impl Report {
    fn render(&self) -> String {
        let mut out = format!(
            "# Laboratuvar: {}\n\n- Tahta: {}\n- Sürüm: {}\n- Başlangıç (TRT): {}\n\n",
            cell(&self.name),
            self.board.get(..8).unwrap_or(&self.board),
            cell(&self.version),
            local(self.started, "%d.%m.%Y %H:%M:%S"),
        );
        let verdict = |ok| if ok { "geçti" } else { "kaldı" };
        if !self.repeats.is_empty() {
            out.push_str(
                "| Deneme | Başarı | minPass | p50 | p95 | Sonuç |\n|---|---|---|---|---|---|\n",
            );
            for r in &self.repeats {
                let _ = writeln!(
                    out,
                    "| {} | {}/{} | {} | {} | {} | {} |",
                    cell(&r.name),
                    r.passed,
                    r.times,
                    r.min_pass,
                    took(r.percentile(50)),
                    took(r.percentile(95)),
                    verdict(r.passed >= r.min_pass),
                );
            }
            out.push('\n');
        }
        out.push_str("| # | Adım | Sonuç | Süre |\n|---|---|---|---|\n");
        for (i, step) in self.steps.iter().enumerate() {
            let result = match &step.error {
                None => verdict(true).to_owned(),
                Some(e) => format!("{}: {}", verdict(false), cell(e)),
            };
            let (n, took) = (i + 1, took(step.took));
            let _ = writeln!(out, "| {n} | {} | {result} | {took} |", step.action);
        }
        for (title, lines) in [
            ("Görüntüler", &self.shots),
            ("Son 50 günlük satırı", &self.logs),
        ] {
            if !lines.is_empty() {
                let _ = write!(out, "\n## {title}\n\n");
                for line in lines {
                    let _ = writeln!(out, "- {}", line.replace('\n', " "));
                }
            }
        }
        out
    }
}

/// The value at a dotted path such as `scene.kind`.
fn at<'a>(state: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.')
        .try_fold(state, |value, key| value.as_object()?.get(key))
}

/// The board's log lines, each as the server wrote it.
fn logs(lab: &Lab, board: &str, lines: u32) -> Done<Vec<String>> {
    #[derive(Deserialize)]
    struct Logs {
        lines: Vec<Box<RawValue>>,
    }
    let answer = lab.command(board, "logs", &json!({ "lines": lines }))?;
    let Logs { lines } = answer.data().ok_or("invalid logs response")?;
    Ok(lines.iter().map(|l| l.get().to_owned()).collect())
}

struct Run<'a> {
    lab: &'a Lab,
    board: &'a str,
    folder: PathBuf,
    /// The material id of the last `send`.
    sent: Option<String>,
    report: Report,
}

impl Run<'_> {
    fn holds(&self, path: &str, wanted: &Value) -> Done<bool> {
        let state: Value = parse(&self.lab.state(self.board)?)?;
        Ok(at(&state, path) == Some(wanted))
    }

    fn until(&self, path: &str, wanted: &Value, limit: Duration) -> Done<()> {
        let deadline = Instant::now() + limit;
        loop {
            match self.holds(path, wanted) {
                Ok(true) => return Ok(()),
                // A board that has not told its state yet.
                Err(e) if e.to_string() != "no_state" => return Err(e),
                _ => {}
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err("timeout".into());
            }
            sleep(STATE_POLL.min(left));
        }
    }

    fn version(&mut self) -> Done<()> {
        #[derive(Deserialize)]
        struct Info {
            version: String,
        }
        let answer = self.lab.command(self.board, "info", &json!({}))?;
        if let Some(Info { version }) = answer.data()
            && !version.is_empty()
        {
            self.report.version = version;
        }
        Ok(())
    }

    /// Runs one step; `number` and `folder` name its picture.
    fn step(&mut self, step: &Step, number: usize, folder: &str) -> Done<()> {
        match step {
            Step::Info {} => self.version()?,
            Step::Selftest {} => {
                self.lab.command(self.board, "selftest", &json!({}))?;
            }
            Step::Shot { name } => {
                let file = format!("{folder}{number:02}-{name}.jpg");
                self.lab.shot(self.board, Some(&self.folder.join(&file)))?;
                self.report.shots.push(file);
            }
            Step::Intent { r#type, args } => {
                let intent = json!({ "type": r#type, "args": args });
                self.lab.command(self.board, "intent", &intent)?;
            }
            Step::Send {
                file,
                generate,
                unique,
                pad_to_bytes,
            } => {
                self.sent = None;
                let id = match (file, generate) {
                    (Some(file), _) => self.send(file, *unique, *pad_to_bytes)?,
                    (None, kind) => {
                        let kind = kind.as_deref().unwrap_or_default();
                        self.send_copy(&fixture::generate(kind)?, kind, *pad_to_bytes)?
                    }
                };
                self.sent = Some(id);
            }
            Step::Wait { ms } => sleep(Duration::from_millis(*ms)),
            Step::Until {
                path,
                equals,
                timeout_ms,
                max_ms,
            } => {
                let wanted = if equals == "$sent" {
                    self.sent.clone().ok_or("no sent material")?.into()
                } else {
                    equals.clone()
                };
                let begun = Instant::now();
                self.until(path, &wanted, Duration::from_millis(*timeout_ms))?;
                if max_ms.is_some_and(|max| begun.elapsed() > Duration::from_millis(max)) {
                    return Err("maxMs exceeded".into());
                }
            }
            Step::Expect { path, equals } => {
                if !self.holds(path, equals)? {
                    return Err("expect_failed".into());
                }
            }
            Step::Logs { lines } => {
                logs(self.lab, self.board, *lines)?;
            }
            Step::Repeat {
                name,
                times,
                min_pass,
                steps,
            } => {
                let (passed, waits) = self.attempts(*times, steps, number);
                self.report.repeats.push(Repeated {
                    name: name.clone(),
                    passed,
                    times: *times,
                    min_pass: *min_pass,
                    waits,
                });
                if passed < *min_pass {
                    return Err("repeat minPass not reached".into());
                }
            }
        }
        Ok(())
    }

    fn send(&self, file: &Path, unique: bool, size: usize) -> Done<String> {
        let path = self.lab.root.join(file);
        if !unique && size == 0 {
            return Ok(self.lab.upload_file(self.board, &path)?.0);
        }
        let source = fs::read(path).map_err(|e| format!("{}: {e}", file.display()))?;
        self.send_copy(&source, &extension(file), size)
    }

    fn send_copy(&self, source: &[u8], kind: &str, size: usize) -> Done<String> {
        let copy = fixture::unique(source, kind, size)?;
        Ok(self.lab.upload(self.board, kind, copy.into())?.0)
    }

    /// Runs `steps` `times` over: how many rounds went through, and how long
    /// each `until` took, shortest first.
    fn attempts(&mut self, times: usize, steps: &[Step], number: usize) -> (usize, Vec<Duration>) {
        let (mut passed, mut waits) = (0, Vec::new());
        for attempt in 1..=times {
            let folder = format!("{number:02}-{attempt:02}/");
            let good = steps.iter().enumerate().all(|(i, step)| {
                let begun = Instant::now();
                let good = self.step(step, i + 1, &folder).is_ok();
                if matches!(step, Step::Until { .. }) {
                    waits.push(begun.elapsed());
                }
                good
            });
            passed += usize::from(good);
        }
        waits.sort_unstable();
        (passed, waits)
    }
}

/// Runs the scenario in `file` and writes `report.md`. The first failed step
/// ends it, except a `repeat`, whose misses are counted.
pub fn run(
    lab: &Lab,
    board: &Board,
    file: &Path,
    folder: Option<&Path>,
    out: &mut dyn Write,
) -> Done<()> {
    let raw = fs::read(lab.root.join(file)).map_err(|e| format!("{}: {e}", file.display()))?;
    if raw.len() > MAX_SCENARIO {
        return Err("scenario file too large".into());
    }
    let scenario: Scenario =
        serde_json::from_slice(&raw).map_err(|e| format!("invalid scenario: {e}"))?;
    if !is_file_name(&scenario.name) || scenario.steps.is_empty() {
        return Err("invalid scenario: it needs a plain name and steps".into());
    }
    for (i, step) in scenario.steps.iter().enumerate() {
        step.check(false)
            .map_err(|e| format!("invalid scenario, step {}: {e}", i + 1))?;
    }
    let started = Timestamp::now();
    let folder = folder.map_or_else(
        || {
            let now = local(started, "%Y%m%d-%H%M%S");
            let name = format!("{now}-{}", scenario.name);
            lab.root.join("var/lab").join(name)
        },
        Path::to_owned,
    );
    let mut run = Run {
        lab,
        board: &board.id,
        folder,
        sent: None,
        report: Report {
            name: scenario.name,
            board: board.id.clone(),
            version: if board.version.is_empty() {
                "bilinmiyor".to_owned()
            } else {
                board.version.clone()
            },
            started,
            steps: Vec::new(),
            shots: Vec::new(),
            logs: Vec::new(),
            repeats: Vec::new(),
        },
    };
    // The report names the version a board really runs, when it tells.
    if !scenario.steps.iter().any(|s| matches!(s, Step::Info {})) {
        let _ = run.version();
    }
    let mut failed = None;
    for (i, step) in scenario.steps.iter().enumerate() {
        let begun = Instant::now();
        let result = run.step(step, i + 1, "");
        let error = result.as_ref().err().map(ToString::to_string);
        run.report.steps.push(Outcome {
            action: step.name(),
            error,
            took: begun.elapsed(),
        });
        let (number, name) = (i + 1, step.name());
        let Err(e) = result else {
            line(out, &format!("{number:02} {name} geçti"));
            continue;
        };
        line(out, &format!("{number:02} {name} kaldı: {e}"));
        failed = Some(e);
        // A later failure without an answer leaves the lines of the one before.
        if let Ok(lines) = logs(lab, run.board, REPORTED_LINES) {
            run.report.logs = lines;
        }
        if !matches!(step, Step::Repeat { .. }) {
            break;
        }
    }
    let report = run.folder.join("report.md");
    save(&report, run.report.render().as_bytes())?;
    line(out, &report.display().to_string());
    failed.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_report_reads_in_turkish() {
        let step = |action, error: Option<&str>, ms| Outcome {
            action,
            error: error.map(str::to_owned),
            took: Duration::from_millis(ms),
        };
        let report = Report {
            name: "smoke".to_owned(),
            board: "a".repeat(64),
            version: "0.031".to_owned(),
            started: "2026-11-02T12:00:00Z".parse().unwrap(),
            steps: vec![
                step("info", None, 75),
                step("intent", Some("not|found"), 1234),
            ],
            shots: vec!["02-onay.jpg".to_owned()],
            logs: vec!["last log line".to_owned()],
            repeats: vec![Repeated {
                name: "PDF".to_owned(),
                passed: 1,
                times: 3,
                min_pass: 2,
                waits: [10, 20, 30].map(Duration::from_millis).to_vec(),
            }],
        };
        let want = r"# Laboratuvar: smoke

- Tahta: aaaaaaaa
- Sürüm: 0.031
- Başlangıç (TRT): 02.11.2026 15:00:00

| Deneme | Başarı | minPass | p50 | p95 | Sonuç |
|---|---|---|---|---|---|
| PDF | 1/3 | 2 | 20ms | 30ms | kaldı |

| # | Adım | Sonuç | Süre |
|---|---|---|---|
| 1 | info | geçti | 75ms |
| 2 | intent | kaldı: not\|found | 1.234s |

## Görüntüler

- 02-onay.jpg

## Son 50 günlük satırı

- last log line
";
        assert_eq!(report.render(), want);
    }

    #[test]
    fn every_step_can_be_written() {
        for good in [
            r#"{"do":"info"}"#,
            r#"{"do":"selftest"}"#,
            r#"{"do":"shot","name":"açılış-1"}"#,
            r#"{"do":"intent","type":"program.act","args":{"action":"next"}}"#,
            r#"{"do":"intent","type":"system.mute"}"#,
            r#"{"do":"send","file":"tools/örnek.docx"}"#,
            r#"{"do":"send","generate":"pdf","unique":true,"padToBytes":5}"#,
            r#"{"do":"wait","ms":60000}"#,
            r#"{"do":"until","path":"focus","equals":null}"#,
            r#"{"do":"until","path":"a.b","equals":"$sent","timeoutMs":5,"maxMs":4}"#,
            r#"{"do":"expect","path":"model","equals":2}"#,
            r#"{"do":"logs","lines":100}"#,
            r#"{"do":"repeat","name":"x","times":2,"minPass":1,"steps":[{"do":"info"}]}"#,
        ] {
            let step: Step = serde_json::from_str(good).unwrap_or_else(|e| panic!("{good}: {e}"));
            assert_eq!(step.check(false), Ok(()), "{good}");
        }
    }

    #[test]
    fn mistakes_are_found_before_anything_runs() {
        for bad in [
            r#"{"do":"dance"}"#,
            r#"{"do":"expect","path":"scene.kind"}"#,
            r#"{"do":"until","path":"a","equals":1,"maxms":5}"#,
            r#"{"do":"shot","name":"../x"}"#,
            r#"{"do":"wait","ms":60001}"#,
            r#"{"do":"send"}"#,
            r#"{"do":"send","file":"a.pdf","generate":"pdf"}"#,
            r#"{"do":"send","file":"../a.pdf"}"#,
            r#"{"do":"repeat","name":"x","times":2,"minPass":3,"steps":[{"do":"info"}]}"#,
            r#"{"do":"repeat","name":"x","times":1,"minPass":1,"steps":[{"do":"repeat","name":"y","times":1,"minPass":1,"steps":[{"do":"info"}]}]}"#,
        ] {
            let step = serde_json::from_str::<Step>(bad).map_err(|e| e.to_string());
            assert!(step.and_then(|s| s.check(false)).is_err(), "{bad}");
        }
    }
}
