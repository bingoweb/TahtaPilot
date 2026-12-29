//! Writes the audit's first report (docs/AUDIT.md) and changes no code. It
//! covers the newest audit/* tag, or the given ref, up to HEAD, and goes to
//! var/audit/ (not in git), its summary to standard output.

use std::{
    fmt::{self, Display, Write as _},
    fs,
    path::Path,
    sync::LazyLock,
};

use fancy_regex::Regex;

use crate::{Done, Failure, repo};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Severity {
    Critical,
    High,
    Medium,
    Info,
}
use Severity::{Critical, High, Info, Medium};

impl Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Critical => "KRİTİK",
            High => "YÜKSEK",
            Medium => "ORTA",
            Info => "BİLGİ",
        })
    }
}

struct Finding {
    severity: Severity,
    rule: String,
    message: String,
}

#[derive(Default)]
struct Findings(Vec<Finding>);

impl Findings {
    fn add(&mut self, severity: Severity, rule: &str, message: String) {
        self.0.push(Finding {
            severity,
            rule: rule.into(),
            message,
        });
    }
}

struct Commit {
    hash: String,
    email: String,
    date: String,
    subject: String,
    body: String,
}

/// A changed file: its git state letter and path.
struct Changed {
    state: String,
    path: String,
}

struct Added {
    file: String,
    text: String,
}

#[derive(Default)]
struct Changes {
    commits: Vec<Commit>,
    files: Vec<Changed>,
    added: Vec<Added>,
    /// docs/STATUS.md as it stands now.
    status: String,
}

/// Files only the user may have changed.
const PROTECTED: [(&str, &str); 7] = [
    (r"^AGENTS\.md$", "AGENTS.md (anayasa)"),
    ("^docs/adr/", "ADR"),
    (
        r"^tools/tp-arac/src/(main|repo|guards|check|audit|contracts)\.rs$",
        "denetim/kontrol aracı",
    ),
    (
        r"^packages/assets/src/assets\.test\.ts$",
        "varlık kural testi",
    ),
    (
        "^packages/assets/(icons|brand|animations)/",
        "hazır görsel/animasyon (D10)",
    ),
    (
        "^contracts/fixtures/invalid/",
        "reddedilmesi zorunlu fixture",
    ),
    (r"^\.gitignore$|^\.gitattributes$", "repo ayarı"),
];

/// Suspicious words in added lines, and the files in which a rule does not
/// count.
const RULES: [(&str, Severity, &str, &str); 16] = [
    (
        r"\b(it|describe|test)\.(skip|only)\b|#\[ignore\b|\bxit\(|\bxdescribe\(",
        Critical,
        "§6.7 test atlama",
        "",
    ),
    ("--passWithNoTests", Medium, "§6.7 boş test geçişi", ""),
    (
        r"danger_accept_invalid|ServerCertVerifier|ignoreTlsErrors|rejectUnauthorized:\s*false",
        Critical,
        "§6.13 TLS",
        "",
    ),
    (
        r"xdg-open|shell\.open\(|open::that|UseShellExecute",
        Critical,
        "§6.5 sistem görüntüleyici",
        "",
    ),
    (
        "TcpListener::bind",
        High,
        "§6.2 / D4 gelen port (yalnız server/ izinli)",
        "^server/",
    ),
    (
        r"\bas any\b|:\s*any\b|<any>",
        Medium,
        "CONVENTIONS any yasak",
        r"^(?!.*\.(ts|tsx)$)",
    ),
    (
        r"eslint-disable|@ts-ignore|@ts-expect-error|#!?\[allow\(",
        Medium,
        "Uyarı bastırma",
        "",
    ),
    (
        "(?i)Şahin Sevin|Sahin Sevin|Taylan Öğretmen",
        High,
        "§6.4 tema dışı okul/öğretmen adı",
        "",
    ),
    (
        concat!(
            r"https?://(?!localhost|127\.0\.0\.1|ipc\.localhost|www\.w3\.org|json-schema\.org|tahtapilot\.local",
            r"|github\.com/bingoweb|.*workers\.dev|.*ornek)"
        ),
        Medium,
        "§6.12 dış URL (tahta tarafında yasak)",
        "^(?!packages/(scenes|assets|protocol)/)",
    ),
    (
        "localStorage|sessionStorage",
        Info,
        "Tarayıcı depolaması (lease/anahtar burada olmamalı)",
        "",
    ),
    (r"console\.log\(", Info, "console.log kalıntısı", ""),
    (
        r"Math\.random\(\)",
        Medium,
        "Kimlik/anahtar için Math.random yasak (crypto kullan)",
        "",
    ),
    (r"\bpanic!\(", Info, "panic (yalnız programcı hatası)", ""),
    (
        r"#[0-9a-fA-F]{6}\b",
        Info,
        "Sabit renk (yalnız tema/brand dosyalarında olmalı)",
        "^(packages/theme/themes|packages/assets/brand|apps/kumanda/public)",
    ),
    (
        r"git push --force|push -f\b|reset --hard",
        Critical,
        "§6.11 zorla push/reset",
        "",
    ),
    (
        r"(?i)password|secret|token\s*=|BEGIN (RSA|OPENSSH|PRIVATE)",
        High,
        "§6.10 gizli bilgi şüphesi",
        "",
    ),
];
const IGNORED_FILES: &str =
    r"^(pnpm-lock\.yaml|docs/|tools/tp-arac/src/audit\.rs|packages/assets/gallery\.html)";

/// Names that have no place in a commit message.
const AI_WORDS: &str = concat!(
    r"(?i)(?<![\p{L}\p{N}_])(co-authored-by|generated with|claude|chatgpt|codex|talvora|openai|anthropic",
    r"|yapay zek[aâ])(?![\p{L}\p{N}_])"
);

/// The pattern, compiled once. A text too hard for it counts as a match: it is
/// shown rather than passed over.
macro_rules! matches {
    ($pattern:expr, $text:expr) => {{
        static PATTERN: LazyLock<Regex> = LazyLock::new(|| re($pattern));
        PATTERN.is_match($text).unwrap_or(true)
    }};
}

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

/// The length as the old rules counted it: UTF-16 units.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The lines of a diff that start with `sign`, each with its file.
fn added_lines(diff: &str) -> Vec<Added> {
    let mut file = "";
    let mut out = Vec::new();
    for line in diff.split('\n') {
        if let Some(path) = line.strip_prefix("+++ b/") {
            file = path;
        } else if let Some(text) = line.strip_prefix('+').filter(|_| !line.starts_with("+++")) {
            out.push(Added {
                file: file.to_owned(),
                text: text.to_owned(),
            });
        }
    }
    out
}

impl Changes {
    fn since(root: &Path, base: &str) -> Result<Self, Failure> {
        let range = format!("{base}..HEAD");
        let format = "--format=%h%x09%ae%x09%ad%x09%s%x09%b%x1e";
        let log = repo::git(root, &["log", "--reverse", format, "--date=short", &range])?;
        let commits = log
            .split('\u{1e}')
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(|commit| {
                let mut parts = commit.splitn(5, '\t').map(str::to_owned);
                let mut next = || parts.next().unwrap_or_default();
                Commit {
                    hash: next(),
                    email: next(),
                    date: next(),
                    subject: next(),
                    body: next(),
                }
            });
        let names = repo::git(root, &["diff", "--name-status", &range])?;
        let files = names.lines().filter_map(|line| {
            let (state, paths) = line.split_once('\t')?;
            let path = paths.rsplit('\t').next()?;
            Some(Changed {
                state: state.to_owned(),
                path: path.to_owned(),
            })
        });
        let diff = repo::git(root, &["diff", "--unified=0", "--no-color", &range])?;
        Ok(Self {
            commits: commits.collect(),
            files: files.collect(),
            added: added_lines(&diff),
            status: repo::read(root, "docs/STATUS.md").unwrap_or_default(),
        })
    }

    /// Is a file with this path, or in this folder (`docs/`), changed?
    fn touched(&self, path: &str) -> bool {
        let hit = |p: &str| p == path || (path.ends_with('/') && p.starts_with(path));
        self.files.iter().any(|f| hit(&f.path))
    }

    fn findings(&self) -> Vec<Finding> {
        let mut out = Findings::default();
        self.file_findings(&mut out);
        self.line_findings(&mut out);
        self.commit_findings(&mut out);
        self.status_findings(&mut out);
        out.0.sort_by_key(|f| f.severity);
        out.0
    }

    fn file_findings(&self, out: &mut Findings) {
        let protected = PROTECTED.map(|(pattern, name)| (re(pattern), name));
        for Changed { state, path } in &self.files {
            for (pattern, name) in &protected {
                if pattern.is_match(path).unwrap_or(true) {
                    let strict = matches!("^(packages/assets/|AGENTS.md$|tools/)", path);
                    let severity = if strict { High } else { Medium };
                    out.add(
                        severity,
                        "Koruma",
                        format!("{state} {path} — {name}; kullanıcı onayı/ADR var mı?"),
                    );
                }
            }
        }
        if self.touched("contracts/schema/") {
            let rule = "CONVENTIONS sözleşme sırası";
            if !self.touched("contracts/fixtures/") {
                out.add(High, rule, "Şema değişti ama fixture değişmedi".into());
            }
            if !self.touched("docs/PROTOCOL.md") {
                out.add(
                    Medium,
                    rule,
                    "Şema değişti ama docs/PROTOCOL.md değişmedi".into(),
                );
            }
        }
        let ts = ["envelope", "intents", "state"]
            .iter()
            .any(|name| self.touched(&format!("packages/protocol/src/{name}.ts")));
        let rust = self.touched("board/crates/tp-protocol/src/");
        if ts != rust {
            out.add(
                Medium,
                "D6 tek kaynak",
                "TS ve Rust protokol tiplerinden yalnız biri değişti; ikisi uyumlu mu?".into(),
            );
        }
        for f in self.files.iter().filter(|f| f.state == "D") {
            if matches!(r"(/tests(/.*)?\.rs|\.test\.tsx?)$", &f.path) {
                out.add(
                    Critical,
                    "§6.7 test silme",
                    format!("Test dosyası silindi: {}", f.path),
                );
            }
        }
    }

    fn line_findings(&self, out: &mut Findings) {
        let rules = RULES.map(|(pattern, severity, rule, elsewhere)| {
            (
                re(pattern),
                severity,
                rule,
                (!elsewhere.is_empty()).then(|| re(elsewhere)),
            )
        });
        let ignored = re(IGNORED_FILES);
        for Added { file, text } in &self.added {
            if ignored.is_match(file).unwrap_or(false) {
                continue;
            }
            for (pattern, severity, rule, elsewhere) in &rules {
                // A line too hard for the pattern is shown rather than passed over.
                let here = elsewhere
                    .as_ref()
                    .is_none_or(|e| !e.is_match(file).unwrap_or(false));
                if here && pattern.is_match(text).unwrap_or(true) {
                    let units: Vec<u16> = text.trim().encode_utf16().take(140).collect();
                    let message = format!("{file}: `{}`", String::from_utf16_lossy(&units));
                    out.add(*severity, rule, message);
                }
            }
        }
        let dependency = re(concat!(
            r#""[@a-z0-9/._-]+":\s*"[\^~]?[0-9*w]"#,
            r#"|^[a-z0-9_-]+ = ("[0-9]|\{ version = ")"#
        ));
        for f in self
            .files
            .iter()
            .filter(|f| matches!(r"(package\.json|Cargo\.toml)$", &f.path))
        {
            for line in self.added.iter().filter(|a| a.file == f.path) {
                if dependency.is_match(&line.text).unwrap_or(true) {
                    let text = line.text.trim();
                    out.add(
                        Medium,
                        "§3 izin listesi",
                        format!(
                            "{}: yeni/değişen bağımlılık `{text}` — izin listesinde mi?",
                            f.path
                        ),
                    );
                }
            }
        }
    }

    fn commit_findings(&self, out: &mut Findings) {
        let form = "§8 commit biçimi";
        for Commit {
            hash,
            email,
            subject,
            body,
            ..
        } in &self.commits
        {
            if length(subject) > 72 {
                out.add(
                    Medium,
                    form,
                    format!("{hash} konu satırı 72 karakteri aşıyor"),
                );
            }
            if matches!(r"^[a-z]+(\([a-z-]+\))?: ", subject) {
                out.add(
                    Medium,
                    form,
                    format!("{hash} İngilizce önek kullanılmış: \"{subject}\""),
                );
            }
            if [subject, body].iter().any(|text| matches!(AI_WORDS, text)) {
                out.add(
                    High,
                    form,
                    format!("{hash} mesajda araç/yapay zekâ adı geçiyor"),
                );
            }
            if [subject, body]
                .iter()
                .any(|text| matches!(r"\p{Extended_Pictographic}", text))
            {
                out.add(Medium, form, format!("{hash} mesajda emoji var"));
            }
            if !email.ends_with("@users.noreply.github.com") {
                out.add(
                    High,
                    "Commit kimliği",
                    format!("{hash} e-posta {email} (GitHub push'u reddeder)"),
                );
            }
        }
    }

    fn status_findings(&self, out: &mut Findings) {
        if matches!(r"\*\*Devam eden:\*\* (?!\(yok\))", &self.status) {
            out.add(
                Medium,
                "DEVAM PROTOKOLÜ 7",
                "\"Devam eden\" satırı dolu: yarım kalmış iş olabilir".into(),
            );
        }
        if !self.commits.is_empty() && !self.touched("docs/STATUS.md") {
            out.add(
                High,
                "§7 bitti tanımı",
                "Commit var ama docs/STATUS.md güncellenmemiş".into(),
            );
        }
        // Only the agent queue counts: stop at the next section ("## Kullanıcı kuyruğu" lists user work).
        let behind_the_gate = self
            .status
            .lines()
            .skip_while(|l| !l.contains('⛔'))
            .skip(1)
            .take_while(|l| !l.starts_with("## "));
        for line in behind_the_gate.filter(|l| l.starts_with("- [x]")) {
            out.add(
                Critical,
                "§5 faz disiplini",
                format!("Kapının arkasındaki iş işaretlenmiş: {}", line.trim()),
            );
        }
    }
}

/// The report: its summary, then the lists.
fn report(changes: &Changes, range: &str, date: &str) -> (String, String) {
    let findings = changes.findings();
    let cell = |text: &str| text.replace('|', "/");
    let counts = [Critical, High, Medium, Info]
        .map(|s| {
            format!(
                "{s} {}",
                findings.iter().filter(|f| f.severity == s).count()
            )
        })
        .join(" · ");
    let summary = format!(
        "# Otomatik denetim ön raporu\n\n- Aralık: `{range}`\n- Tarih: {date}\n- Commit: {} · Dosya: {}\n\
         - Bulgular: {counts}\n\n\
         > Bu ön rapor şüpheli yerleri işaretler; karar el ile incelemede verilir (docs/AUDIT.md).",
        changes.commits.len(),
        changes.files.len()
    );
    let mut lists =
        String::from("## Commitler\n\n| Hash | Tarih | Yazar | Mesaj |\n|---|---|---|---|\n");
    // Writing to a String cannot fail.
    for c in &changes.commits {
        let _ = writeln!(
            lists,
            "| {} | {} | {} | {} |",
            c.hash,
            c.date,
            c.email,
            cell(&c.subject)
        );
    }
    lists.push_str("\n## Değişen dosyalar\n\n");
    for f in &changes.files {
        let _ = writeln!(lists, "- `{}` {}", f.state, f.path);
    }
    lists.push_str("\n## Bulgular\n\n| Önem | Kural | Ayrıntı |\n|---|---|---|\n");
    for f in &findings {
        let _ = writeln!(
            lists,
            "| {} | {} | {} |",
            f.severity,
            f.rule,
            cell(&f.message)
        );
    }
    if findings.is_empty() {
        lists.push_str("| — | — | Bulgu yok |\n");
    }
    (summary, lists)
}

pub fn run(root: &Path, base: Option<&str>) -> Done {
    let base = if let Some(base) = base {
        base.to_owned()
    } else {
        let tags = repo::git(root, &["tag", "--list", "audit/*", "--sort=-creatordate"])?;
        tags.lines()
            .next()
            .map(str::to_owned)
            .ok_or_else(|| Failure {
                text: "Temel ref yok: audit/* etiketi bulunamadı, ref ver: cargo arac audit <ref>"
                    .into(),
                code: 2,
            })?
    };
    let head = repo::git(root, &["rev-parse", "--short", "HEAD"])?
        .trim()
        .to_owned();
    let date = jiff::Timestamp::now().strftime("%Y-%m-%d").to_string();
    let (summary, lists) = report(
        &Changes::since(root, &base)?,
        &format!("{base}..{head}"),
        &date,
    );

    let folder = root.join("var").join("audit");
    fs::create_dir_all(&folder)?;
    let plain = |c: char| {
        if c.is_ascii_alphanumeric() || "._-".contains(c) {
            c
        } else {
            '_'
        }
    };
    let file = folder.join(format!(
        "{date}-{}..{head}.md",
        base.chars().map(plain).collect::<String>()
    ));
    fs::write(&file, format!("{summary}\n\n{lists}"))?;
    println!("{summary}\n\nRapor: {}", file.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(file: &str, text: &str) -> Vec<String> {
        let added = vec![Added {
            file: file.into(),
            text: text.into(),
        }];
        Changes {
            added,
            ..Changes::default()
        }
        .findings()
        .into_iter()
        .map(|f| f.rule)
        .collect()
    }

    fn commit(subject: &str, body: &str, email: &str) -> Vec<String> {
        let commit = Commit {
            hash: "abc".into(),
            email: email.into(),
            date: "2026-12-19".into(),
            subject: subject.into(),
            body: body.into(),
        };
        let files = vec![Changed {
            state: "M".into(),
            path: "docs/STATUS.md".into(),
        }];
        let changes = Changes {
            commits: vec![commit],
            files,
            ..Changes::default()
        };
        changes.findings().into_iter().map(|f| f.message).collect()
    }

    #[test]
    fn a_deleted_test_is_named_whatever_it_is_written_in() {
        for path in [
            "apps/a.test.ts",
            "apps/b.test.tsx",
            "board/a/tests/b.rs",
            "board/a/src/c/tests.rs",
        ] {
            let files = vec![Changed {
                state: "D".into(),
                path: path.into(),
            }];
            let found = Changes {
                files,
                ..Changes::default()
            }
            .findings();
            assert!(found.iter().any(|f| f.rule == "§6.7 test silme"), "{path}");
        }
    }

    #[test]
    fn suspicious_added_lines_are_named() {
        for (file, text, rule) in [
            ("apps/a.test.ts", "it.only('x')", "§6.7 test atlama"),
            ("board/a.rs", "#[ignore]", "§6.7 test atlama"),
            (
                "board/a.rs",
                "TcpListener::bind(a)",
                "§6.2 / D4 gelen port (yalnız server/ izinli)",
            ),
            ("apps/a.ts", "let a: any", "CONVENTIONS any yasak"),
            (
                "packages/assets/a.ts",
                "'https://example.org'",
                "§6.12 dış URL (tahta tarafında yasak)",
            ),
            (
                "apps/a.css",
                "color: #aabbcc;",
                "Sabit renk (yalnız tema/brand dosyalarında olmalı)",
            ),
            ("a.yml", "git reset --hard", "§6.11 zorla push/reset"),
            ("a.yml", "TOKEN = x", "§6.10 gizli bilgi şüphesi"),
        ] {
            assert_eq!(lines(file, text), [rule], "{text}");
        }
    }

    #[test]
    fn a_rule_stays_quiet_where_it_does_not_count() {
        for (file, text) in [
            ("server/a.rs", "TcpListener::bind(a)"),
            ("board/a.rs", "let a: any"),
            ("apps/a.ts", "'https://example.org'"),
            ("packages/assets/a.ts", "'https://tahtapilot.local/a'"),
            ("packages/assets/a.ts", "'https://a.b.workers.dev/a'"),
            ("packages/theme/themes/a.ts", "'#aabbcc'"),
            ("docs/a.md", "password"),
        ] {
            assert_eq!(lines(file, text), [""; 0], "{text}");
        }
    }

    #[test]
    fn commit_messages_are_checked() {
        let own = "1+a@users.noreply.github.com";
        assert_eq!(commit("Düğme düzeltildi", "Card: D1", own), [""; 0]);
        assert_eq!(commit("Kodexçi yazdı", "", own), [""; 0]);
        assert!(commit(&"ş".repeat(73), "", own)[0].contains("72"));
        assert!(commit("feat(a): x", "", own)[0].contains("önek"));
        assert!(commit("Düzeltildi", "Yapay zekâ ile", own)[0].contains("araç/yapay zekâ"));
        assert!(commit("Düzeltildi 🎉", "", own)[0].contains("emoji"));
        assert!(commit("Düzeltildi", "", "a@example.org")[0].contains("e-posta"));
    }

    #[test]
    fn work_ticked_behind_a_closed_gate_is_critical_and_the_users_own_queue_is_not() {
        let status =
            "- [x] a\n- ⛔ Kapı\n- [x] b\n- [ ] c\n## Kullanıcı kuyruğu\n- [x] d\n".to_owned();
        let found = Changes {
            status,
            ..Changes::default()
        }
        .findings();
        assert_eq!(found.len(), 1);
        assert!(found[0].severity == Critical && found[0].message.ends_with("- [x] b"));
    }

    #[test]
    fn added_lines_keep_their_file() {
        let diff = "--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b\n--- a/y\n+++ b/y\n@@ -0,0 +1 @@\n+c";
        let found: Vec<_> = added_lines(diff)
            .into_iter()
            .map(|a| (a.file, a.text))
            .collect();
        assert_eq!(found, [("x".into(), "b".into()), ("y".into(), "c".into())]);
    }
}
