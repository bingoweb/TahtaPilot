//! Decides whether a push makes a release and writes that release's notes
//! (user rule, 2026-12-18: every release tells in detail what is new).
//!
//! `plan` prints `publish=true|false` and keeps the notes in a file; `render`
//! prints the release text made of them. The commit before is that of the
//! newest release, so nothing that came since is left out, a refused push
//! included. The notes are the files added to docs/surum-notlari/ since then
//! (AGENTS.md §8). A product change without a note, or with one that says
//! nothing, fails here; pushing the missing or corrected note is enough to
//! make the release.

use std::{cmp::Ordering, fs, path::Path};

use crate::{Done, Failure, repo};

const NOTES: &str = "docs/surum-notlari/";
/// Shorter than this, a note cannot tell what was done.
const SHORTEST: usize = 300;
const INSTALL: &str = "Tahtada yalnızca bu dosyayı indirip çift tıklaman yeterli; uygulama, arka plan hizmeti ve \
    otomatik güncelleme bu tek pakette. Yanındaki iki küçük imza dosyası otomatik güncellemenin kendi dosyaları, \
    onları indirmen gerekmiyor.";

/// Does this path reach the board, the server or the phone? The root
/// package.json does not: what it changes in a build is in the lock file.
fn is_product(path: &str) -> bool {
    let inside = |folders: &[&str]| folders.iter().any(|f| path.starts_with(f));
    let aside = [".test.ts", ".test.tsx", ".md"]
        .iter()
        .any(|end| path.ends_with(end))
        // Tests of a Rust package.
        || path.contains("/tests/")
        || inside(&[
            "docs/",
            "contracts/fixtures/",
            "server/tp-computer/",
            "server/tp-tunel/",
            "server/tp-lab/",
            "server/tp-release/",
            // The installation test: it checks the package, it is not in it.
            "packaging/debian/smoke.sh",
            // The try in an iPhone's browser before a release.
            "apps/kumanda/iphone/",
        ]);
    !aside
        && (inside(&[
            "apps/",
            "packages/",
            "contracts/",
            "packaging/",
            "board/",
            "server/",
            "infra/fly-edge/",
        ]) || [
            "pnpm-lock.yaml",
            "pnpm-workspace.yaml",
            "tsconfig.base.json",
        ]
        .contains(&path))
}

/// What is wrong with a note; empty when it is fine.
fn problems(text: &str) -> Vec<String> {
    let text = text.trim();
    let mut out = Vec::new();
    if !text
        .strip_prefix("# ")
        .is_some_and(|title| title.starts_with(|c: char| !c.is_whitespace()))
    {
        out.push("ilk satır \"# Başlık\" olmalı".to_owned());
    }
    if text.split('\n').filter(|l| l.starts_with("# ")).count() > 1 {
        out.push("tek bir \"# \" başlığı olmalı".to_owned());
    }
    if !text.split('\n').any(|l| l.starts_with("- ")) {
        out.push("yenilikler \"- \" ile tek tek yazılmalı".to_owned());
    }
    if text.encode_utf16().count() < SHORTEST {
        out.push(format!(
            "not en az {SHORTEST} harf olmalı, yapılan her şey anlatılmalı"
        ));
    }
    out
}

/// The release text: which file to install, then every note in full.
fn render(version: &str, notes: &[String], commit: &str) -> String {
    let mut parts = vec![
        format!("**Tahtaya kuracağın dosya:** `tahtapilot_{version}_amd64.deb`"),
        INSTALL.to_owned(),
        "## Bu sürümde".to_owned(),
    ];
    parts.extend(notes.iter().map(|note| {
        let deeper = |line: &str| {
            if line.starts_with('#') {
                format!("##{line}")
            } else {
                line.to_owned()
            }
        };
        note.trim()
            .lines()
            .map(deeper)
            .collect::<Vec<_>>()
            .join("\n")
    }));
    parts.push(format!("Kaynak: {}", commit.get(..7).unwrap_or(commit)));
    format!("{}\n", parts.join("\n\n"))
}

/// 5.9 before 5.10: digits are compared as numbers.
fn natural(a: &str, b: &str) -> Ordering {
    fn pieces(text: &str) -> Vec<(u64, String)> {
        let mut out = Vec::new();
        let mut rest = text.chars().peekable();
        while rest.peek().is_some() {
            let mut number = 0_u64;
            while let Some(digit) = rest.peek().and_then(|c| c.to_digit(10)) {
                number = number.saturating_mul(10).saturating_add(digit.into());
                rest.next();
            }
            let mut words = String::new();
            while let Some(c) = rest.next_if(|c| !c.is_ascii_digit()) {
                words.push(c.to_ascii_lowercase());
            }
            out.push((number, words));
        }
        out
    }
    pieces(a).cmp(&pieces(b)).then_with(|| a.cmp(b))
}

/// The notes since `before`, oldest first, or `None` when there is nothing to release.
fn plan(root: &Path, before: &str, after: &str) -> Result<Option<Vec<String>>, Failure> {
    let known = repo::git_works(root, &["cat-file", "-e", &format!("{before}^{{commit}}")])?;
    // An old run started again: its commit is released already.
    if known && repo::git_works(root, &["merge-base", "--is-ancestor", after, before])? {
        return Ok(None);
    }
    let changed = |filter: &[&str]| -> Result<Vec<String>, Failure> {
        let mut args = vec!["-c", "core.quotePath=false"];
        if known {
            args.extend(["diff", "--name-only"]);
            args.extend(filter);
            args.extend([before, after]);
        } else {
            args.extend(["diff-tree", "--root", "--no-commit-id", "--name-only", "-r"]);
            args.extend(filter);
            args.push(after);
        }
        Ok(repo::git(root, &args)?
            .split('\n')
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect())
    };
    let mut added = Vec::new();
    for path in changed(&["--diff-filter=A", "--no-renames"])? {
        if !path.starts_with(NOTES) || !path.ends_with(".md") {
            continue;
        }
        let age = repo::git(
            root,
            &[
                "log",
                "--diff-filter=A",
                "--format=%ct",
                "-1",
                after,
                "--",
                &path,
            ],
        )?;
        let age: u64 = age
            .trim()
            .parse()
            .map_err(|_| Failure::new(format!("{path}: eklendiği commit bulunamadı")))?;
        let text = repo::git(root, &["show", &format!("{after}:{path}")])?;
        added.push((age, path, text));
    }
    if added.is_empty() {
        if !changed(&[])?.iter().any(|path| is_product(path)) {
            return Ok(None);
        }
        return Err(Failure::new(format!(
            "Ürün değişti ama {NOTES} klasörüne sürüm notu eklenmedi."
        )));
    }
    added.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| natural(&a.1, &b.1)));
    for (_, path, text) in &added {
        let wrong = problems(text);
        if !wrong.is_empty() {
            let name = path.rsplit('/').next().unwrap_or(path);
            return Err(Failure::new(format!("{name}: {}.", wrong.join("; "))));
        }
    }
    Ok(Some(added.into_iter().map(|(_, _, text)| text).collect()))
}

/// The way GitHub Actions shows an error.
fn annotated(mut failure: Failure) -> Failure {
    failure.text.insert_str(0, "::error::");
    failure
}

/// Keeps the notes in `file` and returns the line the release job reads.
fn plan_line(root: &Path, before: &str, after: &str, file: &Path) -> Result<String, Failure> {
    let notes = plan(root, before, after)?;
    if let Some(notes) = &notes {
        fs::write(file, serde_json::to_string(notes)?)?;
    }
    Ok(format!("publish={}", notes.is_some()))
}

fn release_text(version: &str, commit: &str, file: &Path) -> Result<String, Failure> {
    let notes: Vec<String> = serde_json::from_str(&fs::read_to_string(file)?)?;
    Ok(render(version, &notes, commit))
}

pub fn plan_to(root: &Path, before: &str, after: &str, file: &Path) -> Done {
    let line = plan_line(root, before, after, file).map_err(annotated)?;
    println!("{line}");
    Ok(())
}

pub fn render_from(version: &str, commit: &str, file: &Path) -> Done {
    print!(
        "{}",
        release_text(version, commit, file).map_err(annotated)?
    );
    Ok(())
}

#[cfg(test)]
#[expect(
    clippy::many_single_char_names,
    reason = "commits, in the order they are made"
)]
mod tests {
    use super::*;

    fn note(title: &str) -> String {
        format!(
            "# {title}\n\nNe değişti.\n\n- {}\n",
            "Ayrıntılı anlatım. ".repeat(20)
        )
    }

    /// A repository of its own; `commit` returns the new commit.
    struct Repository(tempfile::TempDir);

    impl Repository {
        fn new() -> Self {
            let repository = Self(tempfile::tempdir().unwrap());
            repository.git(&["init", "-q"]);
            repository
        }

        fn git(&self, args: &[&str]) -> String {
            repo::git(self.0.path(), args)
                .ok()
                .expect("git")
                .trim()
                .to_owned()
        }

        fn commit(&self, files: &[(&str, &str)]) -> String {
            for (path, text) in files {
                let path = self.0.path().join(path);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, text).unwrap();
            }
            self.git(&["add", "-A"]);
            let who = [
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.org",
                "-c",
                "commit.gpgsign=false",
            ];
            self.git(&[&who[..], &["commit", "-q", "-m", "x"]].concat());
            self.git(&["rev-parse", "HEAD"])
        }

        fn plan(&self, before: &str, after: &str) -> Result<Option<Vec<String>>, String> {
            plan(self.0.path(), before, after).map_err(|f| f.text)
        }
    }

    #[test]
    fn only_what_reaches_the_board_the_server_or_the_phone_is_the_product() {
        for p in [
            "board/tahtapilotd/src/main.rs",
            "packaging/debian/postinst",
            "server/Cargo.lock",
            "server/tahtapilot-server-update/src/main.rs",
            "apps/kumanda/src/a.tsx",
            "pnpm-lock.yaml",
        ] {
            assert!(is_product(p), "{p}");
        }
        for p in [
            "docs/STATUS.md",
            "package.json",
            "packaging/debian/smoke.sh",
            "server/tp-release/src/page.rs",
            "server/tp-lab/Cargo.toml",
            "server/tp-computer/src/lib.rs",
            "tools/tp-arac/src/main.rs",
            "apps/a.test.tsx",
            "apps/kumanda/iphone/check.ts",
            "server/tahtapilot-sunucu/tests/api/world.rs",
            "board/README.md",
            "computer/tahta-ekran/src/main.rs",
        ] {
            assert!(!is_product(p), "{p}");
        }
    }

    #[test]
    fn a_push_without_a_product_change_makes_no_release() {
        let r = Repository::new();
        let a = r.commit(&[("docs/a.md", "a")]);
        let b = r.commit(&[("docs/b.md", "b")]);
        assert_eq!(r.plan(&a, &b), Ok(None));
    }

    #[test]
    fn a_product_change_without_a_note_is_refused_and_the_note_alone_is_enough_afterwards() {
        let r = Repository::new();
        let a = r.commit(&[("docs/a.md", "a")]);
        let b = r.commit(&[("server/a.rs", "a")]);
        assert!(r.plan(&a, &b).unwrap_err().contains("sürüm notu eklenmedi"));
        let c = r.commit(&[("docs/surum-notlari/5.1.md", &note("Bir"))]);
        assert_eq!(r.plan(&b, &c), Ok(Some(vec![note("Bir")])));
        // A later correction of the text is no release, and neither is an old run.
        let d = r.commit(&[("docs/surum-notlari/5.1.md", &note("Düzeltilmiş"))]);
        assert_eq!(r.plan(&c, &d), Ok(None));
        assert_eq!(r.plan(&c, &c), Ok(None));
        assert_eq!(r.plan(&c, &b), Ok(None));
    }

    #[test]
    fn the_release_job_gets_its_line_and_the_notes_file() {
        let r = Repository::new();
        let a = r.commit(&[("docs/a.md", "a")]);
        let b = r.commit(&[
            ("server/a.rs", "a"),
            ("docs/surum-notlari/5.1.md", &note("Bir")),
        ]);
        let file = r.0.path().join("notes.json");
        let line = |before: &str, after: &str| {
            plan_line(r.0.path(), before, after, &file)
                .ok()
                .expect("a plan")
        };
        assert_eq!(line(&b, &b), "publish=false");
        assert!(!file.exists());
        assert_eq!(line(&a, &b), "publish=true");
        let text = release_text("0.370", &b, &file).ok().expect("a text");
        assert!(text.contains("### Bir"));
        assert_eq!(annotated(Failure::new("x")).text, "::error::x");
    }

    #[test]
    fn what_a_refused_push_brought_is_released_and_told_with_the_next_one() {
        let r = Repository::new();
        let released = r.commit(&[("docs/a.md", "a")]);
        let refused = r.commit(&[
            ("server/a.rs", "a"),
            ("docs/surum-notlari/5.1.md", "# Kısa\n\n- Düzeltme.\n"),
        ]);
        assert!(
            r.plan(&released, &refused)
                .unwrap_err()
                .starts_with("5.1.md: not en az")
        );
        let corrected = r.commit(&[("docs/surum-notlari/5.1.md", &note("Bir"))]);
        assert_eq!(r.plan(&released, &corrected), Ok(Some(vec![note("Bir")])));
        let next = r.commit(&[
            ("server/b.rs", "b"),
            ("docs/surum-notlari/5.2.md", &note("İki")),
        ]);
        let mut told = r.plan(&released, &next).unwrap().unwrap();
        told.sort();
        assert_eq!(told, [note("Bir"), note("İki")]);
    }

    #[test]
    fn every_note_in_the_repository_can_be_released() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(NOTES);
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            assert_eq!(problems(&text), [""; 0], "{}", path.display());
        }
    }

    #[test]
    fn a_note_that_says_nothing_is_refused() {
        assert_eq!(problems(&note("Başlık")), [""; 0]);
        assert_eq!(problems("- Küçük düzeltmeler ve iyileştirmeler.").len(), 2);
        assert_eq!(
            problems(&format!("# A\n\n{}", "x".repeat(SHORTEST))).len(),
            1
        );
        assert_eq!(problems(&format!("{}{}", note("A"), note("B"))).len(), 1);
    }

    #[test]
    fn all_notes_of_a_push_come_in_order_also_when_the_commit_before_is_unknown() {
        let r = Repository::new();
        let a = r.commit(&[
            ("docs/surum-notlari/5.10.md", &note("On")),
            ("docs/surum-notlari/5.9.md", &note("Dokuz")),
        ]);
        assert_eq!(
            r.plan(&"0".repeat(40), &a),
            Ok(Some(vec![note("Dokuz"), note("On")]))
        );
    }

    #[test]
    fn the_release_text_carries_the_notes_in_full() {
        let text = render("0.370", &[note("Bir"), note("İki")], "abcdef0123");
        assert!(text.starts_with("**Tahtaya kuracağın dosya:** `tahtapilot_0.370_amd64.deb`\n"));
        assert!(text.contains("## Bu sürümde\n\n### Bir\n"));
        assert!(text.contains("\n### İki\n"));
        assert!(text.ends_with("\n\nKaynak: abcdef0\n"));
    }
}
