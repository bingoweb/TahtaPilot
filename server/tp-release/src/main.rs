//! `tp-release`: what CI needs to make a release (.github/workflows/ci.yml):
//! the next version number, the signed manifest and the public page.

mod page;
mod sign;
mod version;

use std::{fs, path::PathBuf, process::ExitCode};

use clap::{Parser, Subcommand};

/// The private seed; only ever read from here, never an argument.
const SIGNING_KEY: &str = "TP_RELEASE_SIGNING_KEY";

#[derive(Parser)]
#[command(about = "Numbers, signs and announces TahtaPilot releases")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Makes a signing key: the private seed into a new file, the public key to the screen
    Keygen {
        #[arg(long)]
        out: PathBuf,
    },
    /// Prints the version after the last published one
    NextVersion {
        /// The last published version, or "none"
        #[arg(long)]
        last: String,
        /// The commit message: a "Sürüm: A.B.C" line names the version
        #[arg(long)]
        message_file: PathBuf,
    },
    /// Reads tags, one on each line, and prints those of releases, the newest first
    Newest,
    /// Writes manifest.json and its signature (key in `TP_RELEASE_SIGNING_KEY`)
    Sign {
        #[arg(long)]
        deb: PathBuf,
        #[arg(long)]
        server: PathBuf,
        #[arg(long)]
        web: PathBuf,
        #[arg(long)]
        version: String,
        #[arg(long)]
        commit: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Fills the public release page
    Page {
        #[arg(long)]
        template: PathBuf,
        /// The published releases as `gh` prints them
        #[arg(long)]
        releases: PathBuf,
        /// The newest version, or "none"
        #[arg(long)]
        latest: String,
        /// The newest version's date, YYYY-MM-DD
        #[arg(long)]
        date: String,
        #[arg(long)]
        out: PathBuf,
    },
}

fn read(path: &PathBuf) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Keygen { out } => println!("{}", sign::keygen(&out)?),
        Command::NextVersion { last, message_file } => {
            println!("{}", version::next(&last, &read(&message_file)?)?);
        }
        Command::Newest => {
            let tags = std::io::read_to_string(std::io::stdin()).map_err(|e| e.to_string())?;
            for tag in version::newest(&tags) {
                println!("{tag}");
            }
        }
        Command::Sign {
            deb,
            server,
            web,
            version,
            commit,
            out,
        } => {
            let seed = std::env::var(SIGNING_KEY).map_err(|_| format!("{SIGNING_KEY} missing"))?;
            let now = jiff::Timestamp::now();
            let files = sign::Files { deb, server, web };
            sign::sign(&seed, &files, &version, &commit, now, &out)?;
        }
        Command::Page {
            template,
            releases,
            latest,
            date,
            out,
        } => {
            let page = page::render(&read(&template)?, &read(&releases)?, &latest, &date)?;
            fs::write(&out, page).map_err(|e| format!("{}: {e}", out.display()))?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
