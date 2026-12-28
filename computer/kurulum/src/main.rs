//! Installs "Tahta ekranı" for the person who opens it: into
//! `%LOCALAPPDATA%/Programs/TahtaPilot`, with shortcuts on the desktop and in
//! the Start menu, then opens it. Opening it again updates the programs.
//! `TP_KURULUM` names another folder and makes no shortcuts, for trials.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{fs, io, path::Path};

include!(concat!(env!("OUT_DIR"), "/programs.rs"));

/// Windows does not let a running program be overwritten, only renamed; the
/// old one goes with the next installation.
fn put(folder: &Path, name: &str, program: &[u8]) -> io::Result<()> {
    let (path, new, old) = (
        folder.join(name),
        folder.join(format!("{name}.yeni")),
        folder.join(format!("{name}.eski")),
    );
    fs::write(&new, program)?;
    let _ = fs::remove_file(&old);
    if fs::exists(&path)? {
        fs::rename(&path, &old)?;
    }
    fs::rename(&new, &path).inspect_err(|_| {
        let _ = fs::rename(&old, &path);
    })?;
    let _ = fs::remove_file(&old);
    Ok(())
}

fn install(folder: &Path, programs: &[(&str, &[u8])]) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    programs
        .iter()
        .try_for_each(|(name, program)| put(folder, name, program))
}

#[cfg(windows)]
mod windows {
    use std::{
        env,
        os::windows::process::CommandExt as _,
        path::{Path, PathBuf},
        process::{Command, ExitCode},
    };

    use rfd::{MessageDialog, MessageLevel};
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const WEBVIEW: &str = "Microsoft/EdgeUpdate/Clients/{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    const SHORTCUTS: &str = include_str!("kisayol.ps1");

    fn say(level: MessageLevel, text: &str) {
        MessageDialog::new()
            .set_level(level)
            .set_title("Tahta ekranı kurulumu")
            .set_description(text)
            .show();
    }

    fn has_webview() -> bool {
        let places = [
            (HKEY_LOCAL_MACHINE, "SOFTWARE/WOW6432Node/"),
            (HKEY_LOCAL_MACHINE, "SOFTWARE/"),
            (HKEY_CURRENT_USER, "Software/"),
        ];
        places.into_iter().any(|(root, above)| {
            let path: PathBuf = format!("{above}{WEBVIEW}").split('/').collect();
            RegKey::predef(root)
                .open_subkey(path)
                .and_then(|key| key.get_value::<String, _>("pv"))
                .is_ok_and(|version| !version.is_empty() && version != "0.0.0.0")
        })
    }

    fn has_ssh() -> bool {
        env::var_os("SystemRoot").is_some_and(|root| {
            let folder = Path::new(&root).join("System32/OpenSSH");
            folder.join("ssh.exe").is_file() && folder.join("ssh-keygen.exe").is_file()
        })
    }

    fn missing() -> Option<&'static str> {
        if !has_ssh() {
            Some(
                "Bu bilgisayarda Windows'un \"OpenSSH İstemcisi\" özelliği yok; program tahtalara onunla bağlanıyor.\n\nAyarlar'da \"İsteğe bağlı özellikler\" sayfasını açıp \"OpenSSH İstemcisi\" özelliğini ekleyin (Windows bunun için yönetici izni ister), sonra bu dosyayı yeniden açın.",
            )
        } else if !has_webview() {
            Some(
                "Bu bilgisayarda Microsoft Edge WebView2 yok; program sayfalarını onunla gösteriyor.\n\nMicrosoft'un sitesinden \"WebView2 Runtime\" programını kurun, sonra bu dosyayı yeniden açın.",
            )
        } else {
            None
        }
    }

    /// The folder goes in the environment: a name with a quote in it stays a name.
    fn shortcuts(program: &Path) -> bool {
        Command::new("powershell.exe")
            .args(["-NoProfile", "-NonInteractive", "-Command", SHORTCUTS])
            .env("TP_PROGRAM", program)
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .is_ok_and(|status| status.success())
    }

    pub fn main() -> ExitCode {
        if let Some(what) = missing() {
            say(MessageLevel::Warning, what);
            return ExitCode::FAILURE;
        }
        let trial = env::var_os("TP_KURULUM").map(PathBuf::from);
        let usual =
            || env::var_os("LOCALAPPDATA").map(|d| Path::new(&d).join("Programs/TahtaPilot"));
        let Some(folder) = trial.clone().or_else(usual) else {
            say(MessageLevel::Error, "Kurulacak klasör bulunamadı.");
            return ExitCode::FAILURE;
        };
        if let Err(e) = super::install(&folder, super::PROGRAMS) {
            say(
                MessageLevel::Error,
                &format!("Program kurulamadı. Tahta ekranı açıksa kapatıp yeniden deneyin.\n\n{e}"),
            );
            return ExitCode::FAILURE;
        }
        let program = folder.join("tahta-ekran.exe");
        if trial.is_none() && !shortcuts(&program) {
            let place = folder.display();
            say(
                MessageLevel::Warning,
                &format!(
                    "Program kuruldu ama kısayolu oluşturulamadı. Program şu klasörde:\n{place}"
                ),
            );
        }
        match Command::new(program).spawn() {
            Ok(_) => ExitCode::SUCCESS,
            Err(e) => {
                say(
                    MessageLevel::Error,
                    &format!("Program kuruldu ama açılamadı.\n\n{e}"),
                );
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    windows::main()
}

#[cfg(not(windows))]
fn main() {
    let _ = install(Path::new("."), PROGRAMS);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_installation_replaces_the_programs() {
        let folder = std::env::temp_dir().join(format!("tp-kurulum-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        install(&folder, &[("a.exe", b"1"), ("b.exe", b"1")]).unwrap();
        install(&folder, &[("a.exe", b"2"), ("b.exe", b"2")]).unwrap();
        assert_eq!(fs::read(folder.join("a.exe")).unwrap(), b"2");
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
        fs::remove_dir_all(&folder).unwrap();
    }
}
