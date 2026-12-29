//! Mechanical enforcement of AGENTS.md rules that are easy to break silently.
//! If a guard fires, fix the code, not the guard. Changing a guard needs an ADR.

use std::{collections::BTreeSet, fs, path::Path};

use regex::Regex;
use serde_json::Value;

use crate::{Done, Failure, repo};

const LOCKS: [&str; 4] = [
    "package-lock.json",
    "yarn.lock",
    "bun.lockb",
    "npm-shrinkwrap.json",
];
/// The two files that have to spell out what they look for.
const RULE_FILES: [&str; 2] = ["tools/tp-arac/src/guards.rs", "tools/tp-arac/src/audit.rs"];
/// Icon, animation, style and state libraries, by the start of their names.
const BANNED: &str = "lucide heroicons react-icons @mui/ @chakra-ui tailwindcss gsap lottie framer-motion motion \
    react-spring redux zustand mobx jotai axios socket.io";

fn re(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a fixed pattern")
}

struct Files<'a> {
    root: &'a Path,
    all: Vec<String>,
    code: Vec<String>,
}

impl<'a> Files<'a> {
    fn new(root: &'a Path) -> Result<Self, Failure> {
        let all = repo::files(root)?;
        let code = re(r"\.(ts|tsx|mjs|js|rs|css|json)$");
        let code = all
            .iter()
            .filter(|f| code.is_match(f) && !f.starts_with("docs/"))
            .cloned()
            .collect();
        Ok(Self { root, all, code })
    }

    fn read(&self, file: &str) -> Result<String, Failure> {
        repo::read(self.root, file)
    }

    /// The code files that satisfy `wanted` and contain `pattern`.
    fn with(&self, pattern: &str, wanted: impl Fn(&str) -> bool) -> Result<Vec<&str>, Failure> {
        let pattern = re(pattern);
        let mut out = Vec::new();
        for f in self.code.iter().filter(|f| wanted(f)) {
            if pattern.is_match(&self.read(f)?) {
                out.push(f.as_str());
            }
        }
        Ok(out)
    }
}

/// The broken rules collected so far.
struct Problems(Vec<String>);

impl Problems {
    fn add(&mut self, rule: &str, message: impl std::fmt::Display) {
        self.0.push(format!("[{rule}] {message}"));
    }
}

/// AGENTS.md §3: pnpm only; D10: no icon or animation libraries.
fn dependencies(files: &Files, problems: &mut Problems) -> Done {
    for lock in LOCKS {
        for f in files.all.iter().filter(|f| f.ends_with(lock)) {
            problems.add("§3 pnpm", format_args!("{f} yasak; yalnız pnpm-lock.yaml"));
        }
    }
    for f in files.all.iter().filter(|f| f.ends_with("package.json")) {
        let package: Value =
            serde_json::from_str(&files.read(f)?).map_err(|e| Failure::new(format!("{f}: {e}")))?;
        let mut names = Vec::new();
        for section in ["dependencies", "devDependencies", "peerDependencies"] {
            for name in package[section]
                .as_object()
                .into_iter()
                .flat_map(|deps| deps.keys())
            {
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        for d in names
            .into_iter()
            .filter(|d| BANNED.split_whitespace().any(|b| d.starts_with(b)))
        {
            problems.add("D10/§3 bağımlılık", format_args!("{f}: {d} izinli değil"));
        }
    }
    Ok(())
}

/// Words that may not stand in the code of a given folder.
fn words(files: &Files, problems: &mut Problems) -> Done {
    // AGENTS.md §6.4: no school/teacher identity in code (themes and docs are the only place).
    let identity = "(?i)Şahin Sevin|Sahin Sevin|Taylan Öğretmen";
    let elsewhere = |f: &str| {
        !f.starts_with("packages/theme/themes/")
            && !f.starts_with("contracts/fixtures/")
            && !RULE_FILES.contains(&f)
            && !f.ends_with(".test.ts")
    };
    for f in files.with(identity, elsewhere)? {
        problems.add(
            "§6.4 tema",
            format_args!("{f}: okul/öğretmen adı koda gömülmüş; tema paketine taşı"),
        );
    }

    // AGENTS.md §6.5: never hand content to the system viewer.
    let viewer = r"xdg-open|shell\.open\(|open::that|UseShellExecute";
    for f in files.with(viewer, |f| {
        f.starts_with("apps/") || f.starts_with("server/")
    })? {
        problems.add(
            "§6.5 xdg-open",
            format_args!("{f}: içerik kabukta açılır, sistem görüntüleyicisine devredilmez"),
        );
    }

    // AGENTS.md §6.6 / docs/PROTOCOL.md: no string commands like "blue:+1".
    let string_command = r"send\(\s*'[a-z]+'\s*,\s*'[^']*:[^']*'\s*\)";
    let phone = |f: &str| f.starts_with("apps/") && (f.ends_with(".ts") || f.ends_with(".tsx"));
    for f in files.with(string_command, phone)? {
        problems.add(
            "ADR 0003",
            format_args!("{f}: dize komut kullanımı; niyet + args nesnesi kullan"),
        );
    }

    // AGENTS.md §6.13: no TLS pinning / custom roots.
    let tls = "danger_accept_invalid|ServerCertVerifier|tls_certs_only|add_root_certificate";
    for f in files.with(tls, |f| f.ends_with(".rs") && !RULE_FILES.contains(&f))? {
        problems.add(
            "§6.13 TLS",
            format_args!("{f}: TLS doğrulamasına dokunma; sistem güven deposu kullanılır"),
        );
    }
    Ok(())
}

/// What the board and the pages it shares may reach.
fn network(files: &Files, problems: &mut Problems) -> Done {
    // AGENTS.md §6.12: shared UI code must not reach any host but the product's own; everything is bundled.
    let url = re(r#"https?://[^\s'"`)]+"#);
    let own_url = re(r"^https?://(localhost|127\.0\.0\.1|ipc\.localhost|www\.w3\.org)");
    let shared =
        |f: &&String| f.starts_with("packages/scenes/src/") || f.starts_with("packages/assets/");
    for f in files.code.iter().filter(shared) {
        for u in url
            .find_iter(&files.read(f)?)
            .map(|m| m.as_str())
            .filter(|u| !own_url.is_match(u))
        {
            problems.add(
                "§6.12 dış kaynak",
                format_args!(
                    "{f}: {u} — tahta yalnız kendi sunucusuna çıkabilir, varlığı pakete göm"
                ),
            );
        }
    }

    // AGENTS.md §6.2: no network listener on the board (Rust, Faz 5); test modules may run one.
    let board = re(r"^board/(tahtapilot[^/]*|crates/[^/]+)/src/.*\.rs$");
    // Cut at the test module (a column-0 `#[cfg(test)]` + `mod`), not at the first test-only item.
    let test_module = re(r"(?m)^#\[cfg\(test\)\]\s*\n\s*(?:pub(?:\([^)]*\))? )?mod\s");
    let listener = re("TcpListener|TcpSocket|UdpSocket|socket2|axum::serve|hyper::server");
    for f in files
        .all
        .iter()
        .filter(|f| board.is_match(f) && !f.ends_with("/tests.rs"))
    {
        let text = files.read(f)?;
        if listener.is_match(test_module.split(&text).next().unwrap_or_default()) {
            problems.add(
                "§6.2 loopback",
                format_args!("{f}: tahta yazılımı ağdan dinleyemez; Unix soket kullan"),
            );
        }
    }
    Ok(())
}

fn assets(files: &Files, problems: &mut Problems) -> Done {
    // D10: every icon used in code must exist.
    let icon = re(r#"<Icon\s+name="([a-z-]+)""#);
    let mut used = BTreeSet::new();
    for f in files.code.iter().filter(|f| f.ends_with(".tsx")) {
        used.extend(icon.captures_iter(&files.read(f)?).map(|c| c[1].to_owned()));
    }
    for name in used {
        let file = files.root.join(format!("packages/assets/icons/{name}.svg"));
        if !fs::exists(file)? {
            problems.add(
                "D10 varlık",
                format_args!("\"{name}\" adlı ikon yok (packages/assets/ASSETS.md)"),
            );
        }
    }

    // ADR 0015: image assets carry no embedded C2PA provenance manifest.
    let image = re(r"(?i)\.(svg|png|gif|webp|jpe?g)$");
    for f in files.all.iter().filter(|f| image.is_match(f)) {
        if repo::contains_c2pa(&fs::read(files.root.join(f))?) {
            problems.add(
                "ADR 0015 varlık etiketi",
                format_args!("{f}: gömülü C2PA etiketi var; cargo arac strip-c2pa {f}"),
            );
        }
    }
    Ok(())
}

/// The broken rules and the number of files looked at.
fn problems(root: &Path) -> Result<(Vec<String>, usize), Failure> {
    let files = Files::new(root)?;
    let mut problems = Problems(Vec::new());
    for rule in [dependencies, words, network, assets] {
        rule(&files, &mut problems)?;
    }
    Ok((problems.0, files.all.len()))
}

pub fn run(root: &Path) -> Done {
    let (problems, files) = problems(root)?;
    if !problems.is_empty() {
        return Err(Failure::new(problems.join("\n")));
    }
    println!("guards: {files} dosya, kural ihlali yok");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository(files: &[(&str, &str)]) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        problems(dir.path()).ok().expect("readable").0
    }

    #[test]
    fn every_rule_fires_on_its_own_violation() {
        for (path, text, rule) in [
            ("apps/a/yarn.lock", "", "§3 pnpm"),
            ("server/a.rs", "// şahin sevin", "§6.4"),
            (
                "packages/assets/src/a.ts",
                "'https://example.org/a.js'",
                "§6.12",
            ),
            (
                "apps/a/package.json",
                r#"{"devDependencies":{"lucide-react":"1"}}"#,
                "D10/§3",
            ),
            ("server/a.rs", "UseShellExecute", "§6.5"),
            ("apps/a/a.ts", "send('blue', 'score:+1')", "ADR 0003"),
            (
                "board/tahtapilotd/src/a.rs",
                "use tokio::net::TcpListener;",
                "§6.2",
            ),
            ("computer/a.rs", "danger_accept_invalid_certs", "§6.13"),
            ("apps/a/a.tsx", r#"<Icon name="yok-boyle" />"#, "D10 varlık"),
            ("packages/assets/icons/a.svg", "<c2PA:manifest>", "ADR 0015"),
        ] {
            let found = repository(&[(path, text)]);
            assert_eq!(found.len(), 1, "{path}: {found:?}");
            assert!(found[0].starts_with(&format!("[{rule}")), "{found:?}");
        }
    }

    #[test]
    fn what_a_rule_allows_stays_quiet() {
        let found = repository(&[
            ("packages/theme/themes/a.ts", "Şahin Sevin"),
            ("docs/a.ts", "Şahin Sevin"),
            ("node_modules/a/yarn.lock", ""),
            ("packages/assets/src/a.ts", "http://www.w3.org/2000/svg"),
            (
                "board/tahtapilotd/src/a.rs",
                "fn a() {}\n#[cfg(test)]\nmod tests { use std::net::TcpListener; }",
            ),
            ("packages/assets/icons/kapat.svg", "<svg/>"),
            ("apps/a/a.tsx", r#"<Icon name="kapat" />"#),
        ]);
        assert!(found.is_empty(), "{found:?}");
    }
}
