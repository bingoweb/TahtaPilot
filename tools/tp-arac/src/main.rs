//! `tp-arac`: the repository's own tools in one program (ADR 0026 point 2).

mod audit;
mod board;
mod c2pa;
mod check;
mod contracts;
mod crates;
mod gallery;
mod guards;
mod notes;
mod repo;
mod server_key;

use std::{path::Path, process::ExitCode};

const USAGE: &str = "\
tp-arac check [--fast]                        bütün denetimler (bitti tanımı)
tp-arac guards                                AGENTS.md kuralları
tp-arac contracts                             sözleşme örnekleri şemaya uyuyor mu
tp-arac crates                                ortak crate sürümleri board/ ile aynı mı
tp-arac audit [ref]                           denetim ön raporu
tp-arac notes plan <önce> <sonra> <dosya>     bu gönderim sürüm çıkarır mı
tp-arac notes render <sürüm> <commit> <dosya> sürüm metni
tp-arac strip-c2pa [dosya...]                 görsellerden kaynak etiketini siler
tp-arac server-key --check | <board.env>      paketin sunucu anahtarı
tp-arac gallery                               packages/assets/gallery.html
tp-arac tahta dogru                           tahtanın değerleri ikinci bir okumayla aynı mı
tp-arac tahta hiz [program]                   tahta sorulara ne kadar çabuk yanıt veriyor
tp-arac tahta tur evet                        iz bırakmayan değişiklikler, yalnız sahibinin izniyle";

/// A failed step: what to print and the exit code.
pub struct Failure {
    text: String,
    code: u8,
}

impl Failure {
    fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            code: 1,
        }
    }
}

impl<E: std::error::Error> From<E> for Failure {
    fn from(error: E) -> Self {
        Self::new(error.to_string())
    }
}

type Done = Result<(), Failure>;

fn run(args: &[&str]) -> Done {
    let root = repo::root()?;
    match args {
        ["check"] => check::run(&root, false),
        ["check", "--fast"] => check::run(&root, true),
        ["guards"] => guards::run(&root),
        ["contracts"] => contracts::run(&root),
        ["crates"] => crates::run(&root),
        ["audit"] => audit::run(&root, None),
        ["audit", base] => audit::run(&root, Some(base)),
        ["notes", "plan", before, after, file] => {
            notes::plan_to(&root, before, after, Path::new(file))
        }
        ["notes", "render", version, commit, file] => {
            notes::render_from(version, commit, Path::new(file))
        }
        ["strip-c2pa", files @ ..] => c2pa::run(&root, files),
        ["server-key", "--check"] => server_key::check(&root),
        ["server-key", output] => server_key::prepare(&root, Path::new(output)),
        ["gallery"] => gallery::run(&root),
        ["tahta", what] => board::run(what, None),
        ["tahta", what, program] => board::run(what, Some(program)),
        _ => Err(Failure {
            text: USAGE.into(),
            code: 2,
        }),
    }
}

/// What was asked. In a worktree inside the repository cargo joins the two
/// `arac` aliases it finds, and the second one's own words come along.
fn asked<'a>(args: &'a [&'a str]) -> &'a [&'a str] {
    args.rsplit(|arg| *arg == "--").next().unwrap_or(args)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(asked(&args.iter().map(String::as_str).collect::<Vec<_>>())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            if !failure.text.is_empty() {
                eprintln!("{}", failure.text);
            }
            ExitCode::from(failure.code)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_alias_given_twice_still_asks_for_one_thing() {
        assert_eq!(asked(&["check", "--fast"]), ["check", "--fast"]);
        let twice = ["run", "--quiet", "--manifest-path", "a", "--", "check"];
        assert_eq!(asked(&twice), ["check"]);
    }
}
