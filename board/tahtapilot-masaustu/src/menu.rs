//! The programs of the board, read from their `.desktop` files as a desktop
//! does itself (Desktop Entry Specification 1.5). Cinnamon can be asked for
//! them, XFCE cannot (D185).

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

/// A file of this name that is longer is something else.
const LONGEST: u64 = 256 << 10;
/// Folders within folders; a link may lead back to where it is.
const DEEPEST: usize = 4;

/// One program, also one that no menu shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    pub id: String,
    pub name: String,
    pub file: PathBuf,
    /// The menu has it.
    pub shown: bool,
    /// `StartupWMClass`: what its windows call themselves.
    class: String,
    /// The program itself, without its folder.
    runs: String,
    types: Vec<String>,
}

impl Program {
    #[must_use]
    pub fn opens(&self, mime: &str) -> bool {
        self.types.iter().any(|t| t == mime)
    }
}

/// What decides whether a program is there and shown.
pub struct Around<'a> {
    /// Where `.desktop` files are, the account's own first.
    pub folders: &'a [PathBuf],
    /// `$XDG_CURRENT_DESKTOP`
    pub desktop: &'a str,
    /// `$PATH`
    pub path: &'a str,
}

pub struct Menu(Vec<Program>);

impl Menu {
    #[must_use]
    pub fn read(around: &Around) -> Self {
        let mut found = Self(Vec::new());
        // The first file of a name counts, also when it only hides the others.
        let mut seen = HashSet::new();
        for folder in around.folders {
            found.look(around, folder, "", &mut seen, 0);
        }
        found
    }

    fn look(
        &mut self,
        around: &Around,
        folder: &Path,
        before: &str,
        seen: &mut HashSet<String>,
        deep: usize,
    ) {
        let all = fs::read_dir(folder).into_iter().flatten().flatten();
        let mut all: Vec<PathBuf> = all.map(|e| e.path()).collect();
        all.sort();
        for path in all {
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let id = format!("{before}{name}");
            let Ok(about) = fs::metadata(&path) else {
                continue;
            };
            if about.is_dir() && deep < DEEPEST {
                self.look(around, &path, &format!("{id}-"), seen, deep + 1);
            } else if about.is_file()
                && about.len() <= LONGEST
                && id.ends_with(".desktop")
                && seen.insert(id.clone())
                && let Ok(raw) = fs::read(&path)
            {
                let text = String::from_utf8_lossy(&raw);
                self.0.extend(program(around, id, &path, &text));
            }
        }
    }

    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Program> {
        self.0.iter().find(|p| p.id == id)
    }

    pub fn shown(&self) -> impl Iterator<Item = &Program> {
        self.0.iter().filter(|p| p.shown)
    }

    /// Whose window it is, by the two names a window gives itself. The surest
    /// sign counts first, and of two programs the one in the menu.
    #[must_use]
    pub fn of_window(&self, instance: &str, class: &str) -> Option<&Program> {
        let id = |p: &Program| p.id.trim_end_matches(".desktop").to_owned();
        // `org.xfce.mousepad` calls its windows `Mousepad`.
        let last = |p: &Program| match id(p).rsplit_once('.') {
            Some((before, last)) if before.contains('.') => last.to_owned(),
            _ => String::new(),
        };
        let signs: [&dyn Fn(&Program) -> String; 4] =
            [&|p| p.class.clone(), &id, &last, &|p| p.runs.clone()];
        let words = [instance, class].map(|w| w.replace(' ', "-"));
        signs.iter().find_map(|sign| {
            words.iter().filter(|w| !w.is_empty()).find_map(|word| {
                let is = |p: &&Program| sign(p).replace(' ', "-").eq_ignore_ascii_case(word);
                let mut hidden = self.0.iter().filter(|p| !p.shown);
                self.shown().find(is).or_else(|| hidden.find(is))
            })
        })
    }
}

/// Nothing for one that is hidden, or not installed after all.
fn program(around: &Around, id: String, file: &Path, text: &str) -> Option<Program> {
    let value = |key: &str| value(text, key);
    let is = |key: &str| value(key) == Some("true");
    if value("Type") != Some("Application") || is("Hidden") {
        return None;
    }
    let exec = first(value("Exec").unwrap_or_default());
    let tried = value("TryExec").filter(|t| !t.is_empty());
    let there = |program: &str| program.is_empty() || installed(around.path, program);
    if !there(exec) || !there(tried.unwrap_or_default()) {
        return None;
    }
    let here = |key: &str| {
        let named = value(key)?.split(';');
        Some(
            named
                .filter(|d| !d.is_empty())
                .any(|d| around.desktop.split(':').any(|now| now == d)),
        )
    };
    Some(Program {
        name: value("Name[tr]").or_else(|| value("Name"))?.to_owned(),
        shown: !is("NoDisplay")
            && here("OnlyShowIn") != Some(false)
            && here("NotShowIn") != Some(true),
        class: value("StartupWMClass").unwrap_or_default().to_owned(),
        runs: exec.rsplit('/').next().unwrap_or_default().to_owned(),
        types: value("MimeType")
            .unwrap_or_default()
            .split(';')
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect(),
        id,
        file: file.to_owned(),
    })
}

/// Of the entry itself, not of its actions.
fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines()
        .skip_while(|l| l.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .find_map(|l| Some(l.strip_prefix(key)?.trim_start().strip_prefix('=')?.trim()))
}

/// The program of a command line, which may be in quotes.
fn first(exec: &str) -> &str {
    let quoted = exec.strip_prefix('"').and_then(|e| e.split('"').next());
    quoted.unwrap_or_else(|| exec.split_whitespace().next().unwrap_or_default())
}

fn installed(path: &str, program: &str) -> bool {
    if program.contains('/') {
        return Path::new(program).is_file();
    }
    std::env::split_paths(path).any(|d| d.join(program).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Board(tempfile::TempDir);

    impl Board {
        fn new() -> Self {
            let board = Self(tempfile::tempdir().unwrap());
            for program in ["pad", "chrome", "soffice", "term", "Thunar"] {
                board.put(&format!("bin/{program}"), "");
            }
            board
        }

        fn put(&self, at: &str, text: &str) {
            let path = self.0.path().join(at);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn entry(&self, at: &str, lines: &str) {
            let text = format!(
                "#!/usr/bin/env xdg-open\n[Desktop Entry]\nType=Application\n{lines}\n[Desktop Action new]\nName=Yeni\nNoDisplay=true\n"
            );
            self.put(at, &text);
        }

        fn menu(&self) -> Menu {
            let at = |part: &str| self.0.path().join(part);
            Menu::read(&Around {
                folders: &[at("own"), at("yok"), at("system")],
                desktop: "XFCE",
                path: &at("bin").to_string_lossy(),
            })
        }
    }

    #[test]
    fn the_menu_is_what_the_desktop_shows() {
        let board = Board::new();
        board.entry(
            "system/pad.desktop",
            "Name=Pad\nName[tr]=Not Defteri\nExec=pad %F\nMimeType=text/plain;text/html;",
        );
        board.entry(
            "system/kde/term.desktop",
            "Name=Term\nExec=\"term\" -x\nOnlyShowIn=GNOME;XFCE;",
        );
        for (file, lines) in [
            ("gnome", "Name=G\nExec=pad\nOnlyShowIn=GNOME;"),
            ("not", "Name=N\nExec=pad\nNotShowIn=XFCE;KDE;"),
            ("part", "Name=P\nExec=pad\nNoDisplay=true"),
            ("gone", "Name=Y\nExec=/opt/yok/yok"),
            ("tried", "Name=T\nExec=pad\nTryExec=yok"),
            ("mine", "Name=M\nExec=pad"),
        ] {
            board.entry(&format!("system/{file}.desktop"), lines);
        }
        board.put(
            "system/link.desktop",
            "[Desktop Entry]\nType=Link\nName=L\nURL=x\n",
        );
        board.put("system/oku.txt", "x");
        // The account took one out of its menu.
        board.entry("own/mine.desktop", "Name=M\nExec=pad\nHidden=true");
        let menu = board.menu();
        let shown: Vec<(&str, &str)> = menu.shown().map(|p| (&*p.id, &*p.name)).collect();
        assert_eq!(
            shown,
            [("kde-term.desktop", "Term"), ("pad.desktop", "Not Defteri")]
        );
        assert!(menu.get("pad.desktop").unwrap().opens("text/html"));
        assert!(!menu.get("part.desktop").unwrap().shown);
        for none in [
            "gone.desktop",
            "tried.desktop",
            "mine.desktop",
            "link.desktop",
        ] {
            assert_eq!(menu.get(none), None, "{none}");
        }
    }

    #[test]
    fn a_window_is_known_by_its_names() {
        let board = Board::new();
        for (file, lines) in [
            (
                "a-chrome-hidden",
                "Name=Eski\nExec=chrome\nNoDisplay=true\nStartupWMClass=Google-chrome",
            ),
            (
                "google-chrome",
                "Name=Chrome\nExec=chrome %U\nStartupWMClass=Google-chrome",
            ),
            (
                "chrome-eba",
                "Name=EBA\nExec=chrome --app-id=x\nStartupWMClass=crx_x",
            ),
            (
                "libreoffice-writer",
                "Name=Writer\nExec=soffice --writer\nStartupWMClass=libreoffice-writer",
            ),
            ("org.xfce.mousepad", "Name=Mousepad\nExec=pad %U"),
            ("xfce4-terminal", "Name=Uçbirim\nExec=term"),
            ("thunar", "Name=Dosyalar\nExec=Thunar"),
        ] {
            board.entry(&format!("system/{file}.desktop"), lines);
        }
        let menu = board.menu();
        for (instance, class, name) in [
            ("google-chrome", "Google-chrome", Some("Chrome")),
            ("crx_x", "Google-chrome", Some("EBA")),
            ("libreoffice", "libreoffice-writer", Some("Writer")),
            ("mousepad", "Mousepad", Some("Mousepad")),
            ("Term", "Baska", Some("Uçbirim")),
            ("Thunar", "Thunar", Some("Dosyalar")),
            ("yok", "Yok", None),
            ("", "", None),
        ] {
            let found = menu.of_window(instance, class).map(|p| &*p.name);
            assert_eq!(found, name, "{instance} {class}");
        }
    }
}
