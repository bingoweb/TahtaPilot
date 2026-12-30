//! How the board looks and what opens what: the wallpaper and the default
//! programs of whoever is logged in, and fonts for every account.

use std::{
    fmt::Write as _,
    fs,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::{
    board::{Answer, Board, Failure, Session, as_user, desktop, session, unescape},
    files::{beginning, file_name, path},
    xfce,
};

const FONT: u64 = 64 << 20;
const PICTURES: [&str; 5] = ["jpg", "jpeg", "png", "webp", "svg"];
const STYLES: [&str; 4] = ["zoom", "scaled", "stretched", "centered"];

/// Kinds of files, the one that counts first. The others follow as far as the
/// chosen program opens them.
const KINDS: [(&str, &[&str]); 10] = [
    (
        "web",
        &[
            "x-scheme-handler/https",
            "x-scheme-handler/http",
            "text/html",
        ],
    ),
    ("pdf", &["application/pdf"]),
    (
        "slides",
        &[
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "application/vnd.openxmlformats-officedocument.presentationml.slideshow",
            "application/vnd.ms-powerpoint",
            "application/vnd.oasis.opendocument.presentation",
        ],
    ),
    (
        "documents",
        &[
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "application/msword",
            "application/vnd.oasis.opendocument.text",
        ],
    ),
    (
        "tables",
        &[
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "application/vnd.ms-excel",
            "application/vnd.oasis.opendocument.spreadsheet",
        ],
    ),
    (
        "pictures",
        &[
            "image/jpeg",
            "image/png",
            "image/webp",
            "image/gif",
            "image/bmp",
        ],
    ),
    (
        "videos",
        &[
            "video/mp4",
            "video/x-matroska",
            "video/webm",
            "video/x-msvideo",
            "video/quicktime",
            "video/mpeg",
        ],
    ),
    (
        "sounds",
        &[
            "audio/mpeg",
            "audio/mp4",
            "audio/x-wav",
            "audio/flac",
            "audio/ogg",
            "audio/x-vorbis+ogg",
        ],
    ),
    ("texts", &["text/plain"]),
    (
        "archives",
        &[
            "application/zip",
            "application/x-7z-compressed",
            "application/vnd.rar",
            "application/x-tar",
        ],
    ),
];

/// A small picture, in base64. With the account's own rights: that it can be
/// made shows that the account can see it.
const SMALL: &str = "p=$(ffmpeg -v quiet -i \"$1\" -vf scale=320:-2 -frames:v 1 -q:v 5 -f mjpeg - | base64 -w0); \
    [ -n \"$p\" ] || { t=$(mktemp) && gdk-pixbuf-thumbnailer -s 320 \"$1\" \"$t\" && p=$(base64 -w0 \"$t\"); rm -f \"$t\"; }; \
    [ -n \"$p\" ] && printf %s \"$p\"";

/// A copy of their own stays when the stick is pulled out or the file goes.
const OWN: &str = "umask 022; h=$(getent passwd \"$(id -u)\" | cut -d: -f6); d=\"$h/.local/share/tahtapilot\"; \
    f=\"$d/duvar-$(date +%s%N).$2\"; mkdir -p \"$d\" && cp -- \"$1\" \"$f\" && printf %s \"$f\"";
const ONLY: &str = "find \"${1%/*}\" -maxdepth 1 -type f -name 'duvar-*' ! -path \"$1\" -delete";

/// `of(type)`: the programs for it that a menu shows. Gio's own list leaves
/// out Chrome, which is there twice, once hidden.
const PROGRAMS: &str = "const G = imports.gi.Gio.AppInfo, shown = G.get_all().filter(a => a.should_show()), \
    of = t => { const ids = G.get_all_for_type(t).map(a => a.get_id()); return shown.filter(a => \
    ids.includes(a.get_id()) || (a.get_supported_types() || []).includes(t)); };";

const BACKGROUND: &str =
    "new imports.gi.Gio.Settings({schema_id: 'org.cinnamon.desktop.background'})";

pub struct Places<'a> {
    pub pictures: &'a Path,
    /// What was added from the dashboard, and nothing else.
    pub fonts: &'a Path,
}

impl Places<'static> {
    pub fn real() -> Self {
        Self {
            pictures: Path::new("/usr/share/backgrounds"),
            fonts: Path::new("/usr/local/share/fonts/tahtapilot"),
        }
    }
}

pub fn answer(board: &impl Board, at: &Places, what: &str, with: &Value) -> Answer {
    match what {
        "get" => Ok(get(board, at)),
        "small" => {
            let picture = small(board, &session(board)?, &path(with, "path")?)?;
            let kind = if picture.starts_with("/9j/") {
                "jpeg"
            } else {
                "png"
            };
            Ok(json!(format!("data:image/{kind};base64,{picture}")))
        }
        "wallpaper" => wallpaper(board, at, &path(with, "path")?),
        "style" => {
            let style = with["style"].as_str().filter(|s| STYLES.contains(s));
            let style = style.ok_or_else(|| Failure::wrong("style"))?;
            set(board, &session(board)?, "picture-options", style)
        }
        "open" => open(board, with),
        "font-add" => font_add(board, at, &path(with, "path")?),
        "font-remove" => {
            let file = with["file"].as_str().filter(|f| is_font(f));
            let file = file.ok_or_else(|| Failure::wrong("file"))?;
            fs::remove_file(at.fonts.join(file)).map_err(|e| Failure::io(&e, file))?;
            known(board, at);
            Ok(Value::Null)
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

/// Without somebody logged in only what belongs to every account.
fn get(board: &impl Board, at: &Places) -> Value {
    let session = session(board).ok();
    let own = session.as_ref().and_then(|s| {
        if s.xfce {
            return xfce::look(board, s, &json!(KINDS)).ok();
        }
        let ask = format!(
            "(b => {{ {PROGRAMS} return {{uri: b.get_string('picture-uri'), style: b.get_string('picture-options'), \
             opens: {}.map(([kind, types]) => {{ const now = G.get_default_for_type(types[0], false), all = of(types[0]); \
             if (now && !all.some(a => a.get_id() === now.get_id())) all.unshift(now); \
             return {{kind, now: now && now.get_id(), all: all.map(a => ({{id: a.get_id(), name: a.get_display_name()}}))}}; \
             }})}}; }})({BACKGROUND})",
            json!(KINDS)
        );
        desktop(board, s, &ask).ok()
    });
    let silent = session.is_some() && own.is_none();
    let own = own.unwrap_or_default();
    json!({
        "user": session.map(|s| s.user),
        // Somebody is there, but their desktop does not answer.
        "silent": silent,
        "wallpaper": own["uri"].as_str().and_then(from_uri),
        "style": own["style"],
        "pictures": pictures(at.pictures),
        "opens": own["opens"],
        "fonts": fonts(board, at.fonts),
    })
}

pub fn from_uri(uri: &str) -> Option<String> {
    String::from_utf8(unescape(uri.strip_prefix("file://")?)?).ok()
}

pub fn to_uri(path: &str) -> String {
    let mut uri = "file://".to_owned();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            uri.push(char::from(b));
        } else {
            let _ = write!(uri, "%{b:02X}");
        }
    }
    uri
}

fn ending(path: &Path) -> String {
    let ending = path.extension().unwrap_or_default();
    ending.to_string_lossy().to_lowercase()
}

/// What the system brought, also in folders of its own.
fn pictures(folder: &Path) -> Vec<PathBuf> {
    let read = |folder: &Path| {
        let all = fs::read_dir(folder).into_iter().flatten().flatten();
        all.map(|e| e.path()).collect::<Vec<_>>()
    };
    let (folders, mut all): (Vec<_>, Vec<_>) = read(folder).into_iter().partition(|p| p.is_dir());
    all.extend(folders.iter().flat_map(|f| read(f)));
    all.retain(|p| PICTURES.contains(&&*ending(p)) && p.is_file());
    all.sort();
    all
}

fn small(board: &impl Board, session: &Session, path: &Path) -> Result<String, Failure> {
    let path = path.to_string_lossy();
    let command = ["nice", "sh", "-c", SMALL, "sh", &*path];
    as_user(board, session, &command)
        .map_err(|_| Failure::new("resim-degil", file_name(Path::new(&*path))))
}

fn wallpaper(board: &impl Board, at: &Places, path: &Path) -> Answer {
    let session = session(board)?;
    let (from, ending) = (path.to_string_lossy(), ending(path));
    if !PICTURES.contains(&&*ending) {
        return Err(Failure::new("resim-degil", file_name(path)));
    }
    fs::metadata(path).map_err(|e| Failure::io(&e, path.display()))?;
    small(board, &session, path)?;
    if path.starts_with(at.pictures) {
        return set(
            board,
            &session,
            "picture-uri",
            &to_uri(&path.to_string_lossy()),
        );
    }
    let own = as_user(board, &session, &["sh", "-c", OWN, "sh", &*from, &ending])?;
    set(board, &session, "picture-uri", &to_uri(&own))?;
    // The one before it; that it stays would hurt nobody.
    let _ = as_user(board, &session, &["sh", "-c", ONLY, "sh", &own]);
    Ok(Value::Null)
}

fn set(board: &impl Board, session: &Session, key: &str, to: &str) -> Answer {
    if session.xfce {
        return xfce::set_look(board, session, key, to);
    }
    let ask = format!(
        "{BACKGROUND}.set_string({}, {}) && (imports.gi.Gio.Settings.sync(), true)",
        json!(key),
        json!(to)
    );
    match desktop(board, session, &ask)? {
        Value::Bool(true) => Ok(Value::Null),
        _ => Err(Failure::new("masaustu", key)),
    }
}

fn open(board: &impl Board, with: &Value) -> Answer {
    let kind = KINDS.iter().find(|(kind, _)| with["kind"] == *kind);
    let (_, types) = kind.ok_or_else(|| Failure::wrong("kind"))?;
    let id = with["id"].as_str().ok_or_else(|| Failure::wrong("id"))?;
    let session = session(board)?;
    let ask = format!(
        "((types, id) => {{ {PROGRAMS} const its = t => of(t).find(a => a.get_id() === id), a = its(types[0]); \
         return a ? types.filter(its).every(t => a.set_as_default_for_type(t)) : null; }})({}, {})",
        json!(types),
        json!(id)
    );
    let said = if session.xfce {
        let ask = json!({ "do": "default", "id": id, "types": types });
        xfce::ask(board, &session, &ask)
    } else {
        desktop(board, &session, &ask)
    };
    match said? {
        Value::Bool(true) => Ok(Value::Null),
        Value::Null => Err(Failure::new("yok", id)),
        _ => Err(Failure::new("masaustu", id)),
    }
}

fn is_font(name: &str) -> bool {
    let font = ["ttf", "otf", "ttc"].contains(&&*ending(Path::new(name)));
    font && !name.starts_with('.') && !name.contains('/')
}

/// `file`, its family and style in turn, a line each.
fn scan(board: &impl Board, at: &Path) -> Vec<Value> {
    let args = ["--format", "%{file}\t%{family[0]}\t%{style[0]}\n"];
    let said = board.said("fc-scan", &[&args[..], &[&*at.to_string_lossy()]].concat());
    let rows = said.lines().filter_map(|l| {
        let mut parts = l.split('\t');
        let (file, family, style) = (parts.next()?, parts.next()?, parts.next()?);
        let file = file_name(Path::new(file));
        Some(json!({ "file": file, "family": family, "style": style }))
    });
    rows.filter(|r| r["family"] != "").collect()
}

fn fonts(board: &impl Board, folder: &Path) -> Vec<Value> {
    if !folder.is_dir() {
        return Vec::new();
    }
    let mut all = scan(board, folder);
    all.sort_by_key(|f| f["family"].to_string());
    all
}

fn font_add(board: &impl Board, at: &Places, from: &Path) -> Answer {
    let name = file_name(from);
    let wrong = || Failure::new("yazi-tipi-degil", &name);
    if !is_font(&name) {
        return Err(wrong());
    }
    let failed = |e: std::io::Error| Failure::io(&e, &name);
    // A link that somebody put there is not followed.
    let raw = beginning(from, FONT + 1, false).map_err(failed)?;
    if raw.len() as u64 > FONT {
        return Err(wrong());
    }
    fs::create_dir_all(at.fonts).map_err(failed)?;
    // Programs do not look at a name with a dot before it.
    let new = at.fonts.join(format!(".{name}"));
    let done = fs::write(&new, raw)
        .and_then(|()| fs::set_permissions(&new, fs::Permissions::from_mode(0o644)))
        .map_err(failed)
        .and_then(|()| scan(board, &new).into_iter().next().ok_or_else(wrong))
        .and_then(|font| {
            fs::rename(&new, at.fonts.join(&name)).map_err(failed)?;
            Ok(font["family"].clone())
        });
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    let family = done?;
    known(board, at);
    Ok(family)
}

/// Saves the programs that start from now on the work; they find it anyway.
fn known(board: &impl Board, at: &Places) {
    board.said("fc-cache", &[&*at.fonts.to_string_lossy()]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    fn places(dir: &Path) -> Places<'_> {
        Places {
            pictures: dir,
            fonts: dir,
        }
    }

    #[test]
    fn what_there_is_also_without_anybody() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(dir.path());
        fs::create_dir(dir.path().join("eba")).unwrap();
        for name in ["b.webp", "eba/a.JPG", "oku.txt"] {
            fs::write(dir.path().join(name), "x").unwrap();
        }
        let said = answer(&Fake::default(), &at, "get", &Value::Null).unwrap();
        assert_eq!(
            (&said["user"], &said["silent"]),
            (&Value::Null, &json!(false))
        );
        assert_eq!(said["opens"], Value::Null);
        let all = [dir.path().join("b.webp"), dir.path().join("eba/a.JPG")];
        assert_eq!(said["pictures"], json!(all));

        let hung = Fake::logged_in().on("Eval", &["(false, '')"]);
        let said = answer(&hung, &at, "get", &Value::Null).unwrap();
        assert_eq!(
            (&said["user"], &said["silent"]),
            (&json!("etapadmin"), &json!(true))
        );

        let eval = "(true, '\"%7B%22uri%22%3A%22file%3A%2F%2F%2Fa%2520%25C5%259F.png%22%2C%22style%22%3A%22zoom%22%2C%22opens%22%3A%5B%5D%7D\"')";
        let board = Fake::logged_in().on("Eval", &[eval]).on(
            "fc-scan",
            &["/x/B.ttf\tBeta\tKalın\n/x/A.ttf\tAlfa\tNormal\n/x/oku.txt\t\t"],
        );
        let said = answer(&board, &at, "get", &Value::Null).unwrap();
        assert_eq!(
            (&said["user"], &said["wallpaper"], &said["style"]),
            (&json!("etapadmin"), &json!("/a ş.png"), &json!("zoom"))
        );
        assert_eq!(
            said["fonts"],
            json!([
                {"file": "A.ttf", "family": "Alfa", "style": "Normal"},
                {"file": "B.ttf", "family": "Beta", "style": "Kalın"},
            ])
        );
    }

    #[test]
    fn plain_pardus_tells_and_takes_its_look() {
        let dir = tempfile::tempdir().unwrap();
        let at = places(dir.path());
        let board = xfce::tests::open()
            .on(
                "xrandr",
                &["DP-1 connected 1920x1080+0+0
   1920x1080  60.00*"],
            )
            .on(
                "-c xfce4-desktop -lv",
                &["/backdrop/screen0/monitorDP-1/workspace0/last-image  /a b.png"],
            )
            .on(r#""do":"defaults""#, &[r#"[{"kind":"web"}]"#])
            .on(r#""do":"default""#, &["true", "null"]);
        let said = answer(&board, &at, "get", &Value::Null).unwrap();
        assert_eq!(
            (&said["wallpaper"], &said["style"], &said["opens"]),
            (
                &json!("/a b.png"),
                &json!("zoom"),
                &json!([{"kind": "web"}])
            )
        );
        let with = json!({ "kind": "texts", "id": "a.desktop" });
        assert_eq!(answer(&board, &at, "open", &with), Ok(Value::Null));
        assert_eq!(answer(&board, &at, "open", &with).unwrap_err().code, "yok");
        answer(&board, &at, "style", &json!({ "style": "scaled" })).unwrap();
        assert!(board.called("image-style -n -t int -s 4") > 0);
        assert_eq!(board.called("gdbus"), 0);
    }

    #[test]
    fn a_name_is_written_as_an_address_and_back() {
        let uri = to_uri("/ev/Ekran görüntüsü 5%.png");
        assert_eq!(
            uri,
            "file:///ev/Ekran%20g%C3%B6r%C3%BCnt%C3%BCs%C3%BC%205%25.png"
        );
        assert_eq!(from_uri(&uri).unwrap(), "/ev/Ekran görüntüsü 5%.png");
        assert_eq!(from_uri("http://a/b.png"), None);
    }

    #[test]
    fn a_picture_from_elsewhere_is_copied_first() {
        let dir = tempfile::tempdir().unwrap();
        let (system, stick) = (dir.path().join("system"), dir.path().join("stick"));
        for folder in [&system, &stick] {
            fs::create_dir(folder).unwrap();
            for name in ["a b.webp", "x.PNG", "x.mp4"] {
                fs::write(folder.join(name), "x").unwrap();
            }
        }
        let at = places(&system);
        let board = || Fake::logged_in().on("Eval", &["(true, '\"true\"')"]);
        let ask = |board: &Fake, folder: &Path, name: &str| {
            let path = folder.join(name);
            answer(board, &at, "wallpaper", &json!({ "path": path })).map_err(|e| e.code)
        };
        let ours = board();
        ask(&ours, &system, "a b.webp").unwrap();
        assert_eq!(ours.called("a%20b.webp"), 1);
        assert_eq!(ours.called("cp --"), 0);

        let own = board().on("cp --", &["/home/a/.local/share/tahtapilot/duvar-1.png"]);
        ask(&own, &stick, "x.PNG").unwrap();
        assert_eq!(own.called("cp --"), 1);
        assert_eq!(
            own.called("file:///home/a/.local/share/tahtapilot/duvar-1.png"),
            1
        );
        assert_eq!(own.called("-delete"), 1);

        let broken = board().on("gdk-pixbuf", &["!no"]);
        assert_eq!(ask(&broken, &stick, "x.PNG"), Err("resim-degil"));
        assert_eq!(broken.called("Eval"), 0);
        for folder in [&system, &stick] {
            assert_eq!(ask(&board(), folder, "x.mp4"), Err("resim-degil"));
            assert_eq!(ask(&board(), folder, "gitti.png"), Err("yok"));
        }
        assert_eq!(ask(&board(), &stick, "../b.png"), Err("istek"));
        assert_eq!(ask(&Fake::default(), &stick, "x.PNG"), Err("oturum"));
    }

    #[test]
    fn a_small_picture_says_what_it_is() {
        let at = Places::real();
        for (raw, kind) in [("/9j/4A", "jpeg"), ("iVBOR", "png")] {
            let board = Fake::logged_in().on("ffmpeg", &[raw]);
            let said = answer(&board, &at, "small", &json!({"path": "/a.png"}));
            assert_eq!(said.unwrap(), format!("data:image/{kind};base64,{raw}"));
        }
    }

    #[test]
    fn a_program_is_chosen_for_all_of_a_kind() {
        let at = Places::real();
        let board = Fake::logged_in().on(
            "Eval",
            &[
                "(true, '\"true\"')",
                "(true, '\"null\"')",
                "(true, '\"false\"')",
                "(true, '\"true\"')",
            ],
        );
        let ask = |kind: &str| {
            let with = json!({"kind": kind, "id": "vlc\"').desktop"});
            answer(&board, &at, "open", &with).map_err(|e| e.code)
        };
        ask("videos").unwrap();
        assert_eq!(board.called("video/x-matroska"), 1);
        assert_eq!(ask("videos"), Err("yok"));
        assert_eq!(ask("videos"), Err("masaustu"));
        answer(&board, &at, "style", &json!({"style": "scaled"})).unwrap();
        assert_eq!(board.called("picture-options"), 1);
        assert_eq!(ask("yok"), Err("istek"));
        let no = answer(&board, &at, "style", &json!({"style": "none"}));
        assert_eq!(no.unwrap_err().code, "istek");
    }

    #[test]
    fn only_a_font_becomes_one() {
        let dir = tempfile::tempdir().unwrap();
        let fonts = dir.path().join("tahtapilot");
        let at = places(&fonts);
        let from = dir.path().join("Yazı.ttf");
        fs::write(&from, "x").unwrap();
        let add = |board: &Fake, from: &Path| {
            answer(board, &at, "font-add", &json!({ "path": from })).map_err(|e| e.code)
        };
        let here = || fs::read_dir(&fonts).map_or(0, Iterator::count);

        assert_eq!(add(&Fake::default(), &from), Err("yazi-tipi-degil"));
        assert_eq!(here(), 0);
        let board = Fake::default().on("fc-scan", &["/x/.Yazı.ttf\tYazı\tNormal"]);
        assert_eq!(add(&board, &from), Ok(json!("Yazı")));
        assert!(fonts.join("Yazı.ttf").is_file());
        assert_eq!((here(), board.called("fc-cache")), (1, 1));

        let other = dir.path().join("oku.txt");
        fs::write(&other, "x").unwrap();
        assert_eq!(add(&board, &other), Err("yazi-tipi-degil"));
        let link = dir.path().join("b.ttf");
        std::os::unix::fs::symlink(&from, &link).unwrap();
        add(&board, &link).unwrap_err();

        let remove = |file: &str| {
            answer(&board, &at, "font-remove", &json!({ "file": file })).map_err(|e| e.code)
        };
        assert_eq!(remove("../Yazı.ttf"), Err("istek"));
        remove("Yazı.ttf").unwrap();
        assert_eq!((here(), board.called("fc-cache")), (0, 2));
        assert!(from.is_file());
    }
}
