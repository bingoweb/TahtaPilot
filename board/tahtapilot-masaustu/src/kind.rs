//! Which kind of program a window or a file belongs to, and how each kind is
//! driven (ADR 0020 §4; programs measured on the classroom board in Step
//! 5.1: Evince, `ONLYOFFICE`, `LibreOffice` Writer and Calc, Ristretto,
//! Celluloid, Chrome).

use std::collections::HashMap;

use tp_protocol::v2::{Action, ProgramKind};

/// X11 keysyms used by the key maps.
pub mod sym {
    pub const PAGE_UP: u32 = 0xff55;
    pub const PAGE_DOWN: u32 = 0xff56;
    pub const HOME: u32 = 0xff50;
    pub const END: u32 = 0xff57;
    pub const LEFT: u32 = 0xff51;
    pub const RIGHT: u32 = 0xff53;
    pub const ESCAPE: u32 = 0xff1b;
    pub const F5: u32 = 0xffc2;
    pub const F11: u32 = 0xffc8;
    pub const CONTROL: u32 = 0xffe3;
    pub const SHIFT: u32 = 0xffe1;
    /// Keypad plus and minus: the same on every layout (Turkish Q moves `+`).
    pub const KP_ADD: u32 = 0xffab;
    pub const KP_SUBTRACT: u32 = 0xffad;
    pub const SPACE: u32 = 0x20;
    pub const PLUS: u32 = 0x2b;
    pub const MINUS: u32 = 0x2d;
    pub const EQUAL: u32 = 0x3d;
    pub const ZERO: u32 = 0x30;
    pub const F: u32 = 0x66;
    pub const J: u32 = 0x6a;
}

/// How an action reaches the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Plan {
    /// Press these keysyms in order, release them in reverse.
    Keys(Vec<u32>),
    /// `_NET_CLOSE_WINDOW` on the active window.
    CloseWindow,
    /// Press these keysyms (none for a program without such keys), then set
    /// the window's own fullscreen state to the other value. Writer hides its
    /// bars for the keys but leaves the panel and the title on the screen
    /// (measured on the board, 2026-12-23).
    Fullscreen(Vec<u32>),
    /// Through the media player's MPRIS interface.
    Mpris(Action),
}

/// The program kind of a window from its `WM_CLASS` (instance and class).
#[must_use]
pub fn of_class(instance: &str, class: &str) -> ProgramKind {
    let names = [instance.to_ascii_lowercase(), class.to_ascii_lowercase()];
    let any = |f: &dyn Fn(&str) -> bool| names.iter().any(|n| f(n));
    if any(&|n| n == "evince" || n == "org.gnome.evince") {
        ProgramKind::Pdf
    } else if any(&|n| is_onlyoffice(n) || n == "libreoffice-impress") {
        ProgramKind::Slides
    } else if any(&|n| n == "libreoffice-writer") {
        ProgramKind::Document
    } else if any(&|n| n == "libreoffice-calc") {
        ProgramKind::Sheet
    } else if any(&|n| {
        is_ristretto(n) || matches!(n, "eog" | "org.gnome.eog" | "gwenview" | "org.kde.gwenview")
    }) {
        ProgramKind::Image
    } else if any(&|n| n.contains("celluloid") || n == "vlc" || n == "mpv") {
        ProgramKind::Media
    } else if any(&|n| {
        n.starts_with("google-chrome") || n.starts_with("firefox") || n == "chromium"
    }) {
        ProgramKind::Browser
    } else {
        ProgramKind::Other
    }
}

/// Every material extension (`MATERIAL_EXTENSIONS`, `FILM_EXTENSION`): its MIME type, which
/// `xdg-mime` is asked about, and its program kind.
const MATERIALS: [(&str, &str, ProgramKind); 25] = {
    use ProgramKind::{Document, Image, Media, Pdf, Sheet, Slides};
    [
        ("pdf", "application/pdf", Pdf),
        (
            "pptx",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            Slides,
        ),
        (
            "ppsx",
            "application/vnd.openxmlformats-officedocument.presentationml.slideshow",
            Slides,
        ),
        ("ppt", "application/vnd.ms-powerpoint", Slides),
        (
            "odp",
            "application/vnd.oasis.opendocument.presentation",
            Slides,
        ),
        (
            "docx",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            Document,
        ),
        ("doc", "application/msword", Document),
        ("odt", "application/vnd.oasis.opendocument.text", Document),
        ("rtf", "application/rtf", Document),
        ("txt", "text/plain", Document),
        (
            "xlsx",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Sheet,
        ),
        ("xls", "application/vnd.ms-excel", Sheet),
        (
            "ods",
            "application/vnd.oasis.opendocument.spreadsheet",
            Sheet,
        ),
        ("jpg", "image/jpeg", Image),
        ("png", "image/png", Image),
        ("webp", "image/webp", Image),
        ("gif", "image/gif", Image),
        ("mp4", "video/mp4", Media),
        ("webm", "video/webm", Media),
        ("mov", "video/quicktime", Media),
        ("mkv", "video/x-matroska", Media),
        ("mp3", "audio/mpeg", Media),
        ("m4a", "audio/mp4", Media),
        ("wav", "audio/x-wav", Media),
        ("ogg", "audio/ogg", Media),
    ]
};

fn material(ext: &str) -> Option<&'static (&'static str, &'static str, ProgramKind)> {
    MATERIALS
        .iter()
        .find(|(e, _, _)| e.eq_ignore_ascii_case(ext))
}

/// The kind of a material file from its extension.
#[must_use]
pub fn of_extension(ext: &str) -> ProgramKind {
    material(ext).map_or(ProgramKind::Other, |m| m.2)
}

/// `ONLYOFFICE` by a name of its window (`DesktopEditors`, `ONLYOFFICE`) or
/// of its `.desktop` file.
#[must_use]
pub fn is_onlyoffice(name: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    name == "desktopeditors" || name.starts_with("onlyoffice")
}

/// What `ONLYOFFICE` shows of a file with this extension. All its files are
/// tabs of one window, whose name says nothing of them (measured with 10.0,
/// 2026-12-30).
#[must_use]
pub fn in_onlyoffice(ext: &str) -> ProgramKind {
    match of_extension(ext) {
        kind @ (ProgramKind::Document | ProgramKind::Sheet) => kind,
        _ => ProgramKind::Slides,
    }
}

/// The MIME type of a material extension.
#[must_use]
pub fn mime_of(ext: &str) -> Option<&'static str> {
    material(ext).map(|m| m.1)
}

/// The kind of the program a `.desktop` id starts (`xdg-mime query default`).
#[must_use]
pub fn of_desktop_id(id: &str) -> Option<ProgramKind> {
    let id = id.trim().trim_end_matches(".desktop").to_ascii_lowercase();
    let kind = match id.as_str() {
        "org.gnome.evince" | "evince" => ProgramKind::Pdf,
        "onlyoffice-desktopeditors" | "libreoffice-impress" => ProgramKind::Slides,
        "libreoffice-writer" => ProgramKind::Document,
        "libreoffice-calc" => ProgramKind::Sheet,
        "org.xfce.ristretto" | "ristretto" | "org.gnome.eog" | "eog" | "org.kde.gwenview" => {
            ProgramKind::Image
        }
        "io.github.celluloid_player.celluloid" | "celluloid" | "vlc" | "mpv" => ProgramKind::Media,
        "google-chrome" | "firefox-esr" | "firefox" | "chromium" => ProgramKind::Browser,
        _ => return None,
    };
    Some(kind)
}

/// How `action` is done in a program of `kind`; `None` when that program
/// cannot do it. Every kind has next, previous, fullscreen and close.
/// `LibreOffice` Writer and Calc get no zoom keys: there Ctrl with the keypad
/// signs inserts a soft hyphen or inserts and deletes cells.
#[must_use]
pub fn plan(kind: ProgramKind, action: Action) -> Option<Plan> {
    use Action::{
        Close, First, Fullscreen, Last, Next, Pause, Play, Prev, SeekBack, SeekForward, Toggle,
        ZoomFit, ZoomIn, ZoomOut,
    };
    use ProgramKind::{Browser, Document, Image, Media, Other, Pdf, Sheet, Slides};
    use sym::{
        CONTROL, END, EQUAL, F, F5, F11, HOME, J, KP_ADD, KP_SUBTRACT, LEFT, MINUS, PAGE_DOWN,
        PAGE_UP, PLUS, RIGHT, SHIFT, ZERO,
    };
    let keys = |k: &[u32]| Some(Plan::Keys(k.to_vec()));
    match (kind, action) {
        (_, Close) => Some(Plan::CloseWindow),
        (Media, Play | Pause | Toggle | Next | Prev) => Some(Plan::Mpris(action)),
        (Media, SeekBack) => keys(&[LEFT]),
        (Media, SeekForward) => keys(&[RIGHT]),
        (Media, Fullscreen) | (Pdf, ZoomFit) => keys(&[F]),
        (Sheet, Next) => keys(&[CONTROL, PAGE_DOWN]),
        (Sheet, Prev) => keys(&[CONTROL, PAGE_UP]),
        (_, Next) => keys(&[PAGE_DOWN]),
        (_, Prev) => keys(&[PAGE_UP]),
        (Document | Sheet, ZoomIn | ZoomOut) => None,
        // Ristretto knows only the signs of the main keys, not the keypad's.
        (Image, ZoomIn) => keys(&[CONTROL, PLUS]),
        (Image, ZoomOut) => keys(&[CONTROL, MINUS]),
        (Image, ZoomFit) => keys(&[CONTROL, EQUAL]),
        (_, ZoomIn) => keys(&[CONTROL, KP_ADD]),
        (_, ZoomOut) => keys(&[CONTROL, KP_SUBTRACT]),
        (Pdf | Document | Sheet, First) => keys(&[CONTROL, HOME]),
        (Pdf | Document | Sheet, Last) => keys(&[CONTROL, END]),
        (Slides | Image | Browser, First) => keys(&[HOME]),
        (Slides | Image | Browser, Last) => keys(&[END]),
        (Browser, ZoomFit) => keys(&[CONTROL, ZERO]),
        (Slides, Fullscreen) => keys(&[F5]),
        (Pdf | Image | Browser, Fullscreen) => keys(&[F11]),
        (Document | Sheet, Fullscreen) => Some(Plan::Fullscreen(vec![CONTROL, SHIFT, J])),
        (Other, Fullscreen) => Some(Plan::Fullscreen(Vec::new())),
        (_, Play | Pause | Toggle | SeekBack | SeekForward | First | Last | ZoomFit) => None,
    }
}

/// The picture viewer whose zoom keys differ from the others'.
#[must_use]
pub fn is_ristretto(name: &str) -> bool {
    name.eq_ignore_ascii_case("ristretto")
}

/// The keycodes to press for `keysyms`, from the keyboard's map of a keysym to
/// its key and whether Shift goes with it. Shift is pressed once, before the
/// first key that needs it: on a Turkish keyboard `+` is Shift with `4`.
///
/// # Errors
/// A keysym this keyboard has no key for.
pub fn strokes(keysyms: &[u32], keyboard: &HashMap<u32, (u8, bool)>) -> Result<Vec<u8>, String> {
    let find = |sym: u32| {
        keyboard
            .get(&sym)
            .copied()
            .ok_or_else(|| format!("no key for keysym {sym:#x}"))
    };
    let mut shifted = keysyms.contains(&sym::SHIFT);
    let mut codes = Vec::with_capacity(keysyms.len() + 1);
    for keysym in keysyms {
        let (code, shift) = find(*keysym)?;
        if shift && !shifted {
            codes.push(find(sym::SHIFT)?.0);
            shifted = true;
        }
        codes.push(code);
    }
    Ok(codes)
}

/// The keys that start a slideshow, or end the one that is `running`. F5
/// does nothing in `ONLYOFFICE`, which starts with Ctrl+F5; in Impress that
/// opens the navigator (both measured on the board, 2026-12-17).
#[must_use]
pub fn slideshow(instance: &str, running: bool) -> Vec<u32> {
    if running {
        vec![sym::ESCAPE]
    } else if is_onlyoffice(instance) {
        vec![sym::CONTROL, sym::F5]
    } else {
        vec![sym::F5]
    }
}

/// Pardus Kalem lies over the whole screen while the teacher writes: an
/// action is meant for the program behind it. No other program is passed
/// over.
#[must_use]
pub fn is_overlay(instance: &str, class: &str) -> bool {
    instance.eq_ignore_ascii_case("pardus-pen") || class.eq_ignore_ascii_case("Pardus Kalem")
}

/// A `WM_CLASS` name as the state's `app` (`[A-Za-z0-9._-]{1,64}`).
#[must_use]
pub fn app_name(class: &str) -> String {
    let name: String = class
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .take(64)
        .collect();
    if name.is_empty() {
        "unknown".into()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_programs_have_their_kinds() {
        assert_eq!(of_class("evince", "Evince"), ProgramKind::Pdf);
        assert_eq!(
            of_class("DesktopEditors", "DesktopEditors"),
            ProgramKind::Slides
        );
        assert_eq!(
            of_class("libreoffice", "libreoffice-writer"),
            ProgramKind::Document
        );
        assert_eq!(
            of_class("libreoffice", "libreoffice-calc"),
            ProgramKind::Sheet
        );
        assert_eq!(of_class("ristretto", "Ristretto"), ProgramKind::Image);
        assert_eq!(of_class("gwenview", "gwenview"), ProgramKind::Image);
        assert_eq!(
            of_class("io.github.celluloid_player.Celluloid", "Celluloid"),
            ProgramKind::Media
        );
        assert_eq!(
            of_class("google-chrome", "Google-chrome"),
            ProgramKind::Browser
        );
        assert_eq!(of_class("nemo-desktop", "Nemo-desktop"), ProgramKind::Other);
        assert_eq!(
            of_desktop_id("org.gnome.Evince.desktop\n"),
            Some(ProgramKind::Pdf)
        );
        assert_eq!(
            of_desktop_id("onlyoffice-desktopeditors.desktop"),
            Some(ProgramKind::Slides)
        );
        assert_eq!(of_desktop_id("gimp.desktop"), None);
        for (ext, kind) in [
            ("docx", ProgramKind::Document),
            ("XLSX", ProgramKind::Sheet),
            ("pptx", ProgramKind::Slides),
            ("pdf", ProgramKind::Slides),
        ] {
            assert_eq!(in_onlyoffice(ext), kind, "{ext}");
        }
        assert_eq!(of_extension("PPTX"), ProgramKind::Slides);
        for ext in tp_protocol::v2::MATERIAL_EXTENSIONS {
            assert!(mime_of(ext).is_some(), "{ext}");
            assert_ne!(of_extension(ext), ProgramKind::Other, "{ext}");
        }
        assert_eq!(
            mime_of(tp_protocol::v2::FILM_EXTENSION),
            Some("video/x-matroska")
        );
    }

    #[test]
    fn every_kind_has_the_common_actions() {
        use ProgramKind::{Browser, Document, Image, Media, Other, Pdf, Sheet, Slides};
        for kind in [Pdf, Slides, Document, Sheet, Image, Media, Browser, Other] {
            assert_eq!(plan(kind, Action::Close), Some(Plan::CloseWindow));
            assert!(plan(kind, Action::Next).is_some(), "{kind:?}");
            assert!(plan(kind, Action::Prev).is_some(), "{kind:?}");
            assert!(plan(kind, Action::Fullscreen).is_some(), "{kind:?}");
        }
        assert_eq!(
            plan(Sheet, Action::Next),
            Some(Plan::Keys(vec![sym::CONTROL, sym::PAGE_DOWN]))
        );
        assert_eq!(
            plan(Slides, Action::Fullscreen),
            Some(Plan::Keys(vec![sym::F5]))
        );
        assert_eq!(
            plan(Media, Action::Toggle),
            Some(Plan::Mpris(Action::Toggle))
        );
        assert_eq!(plan(Other, Action::Play), None);
        assert_eq!(
            plan(Document, Action::ZoomOut),
            None,
            "Ctrl+- would edit the text"
        );
        assert_eq!(
            plan(Sheet, Action::ZoomIn),
            None,
            "Ctrl++ would insert cells"
        );
        assert_eq!(
            plan(Pdf, Action::ZoomIn),
            Some(Plan::Keys(vec![sym::CONTROL, sym::KP_ADD]))
        );
    }

    #[test]
    fn a_picture_zooms_with_the_main_keys() {
        // Ristretto 0.12: Ctrl with the keypad signs does nothing there.
        let keys = |action| plan(ProgramKind::Image, action);
        let ctrl = |key| Some(Plan::Keys(vec![sym::CONTROL, key]));
        assert_eq!(keys(Action::ZoomIn), ctrl(sym::PLUS));
        assert_eq!(keys(Action::ZoomOut), ctrl(sym::MINUS));
        assert_eq!(keys(Action::ZoomFit), ctrl(sym::EQUAL));
    }

    #[test]
    fn a_sign_above_a_digit_is_pressed_with_shift() {
        // Turkish Q: `+` is Shift+4, `-` a key of its own.
        let keyboard = HashMap::from([
            (sym::CONTROL, (37, false)),
            (sym::SHIFT, (50, false)),
            (sym::PLUS, (13, true)),
            (sym::MINUS, (20, false)),
            (sym::J, (44, false)),
        ]);
        let press = |keys: &[u32]| strokes(keys, &keyboard);
        assert_eq!(press(&[sym::CONTROL, sym::PLUS]), Ok(vec![37, 50, 13]));
        assert_eq!(press(&[sym::CONTROL, sym::MINUS]), Ok(vec![37, 20]));
        assert_eq!(
            press(&[sym::CONTROL, sym::SHIFT, sym::PLUS]),
            Ok(vec![37, 50, 13]),
            "Shift once"
        );
        assert!(press(&[sym::F5]).is_err());
    }

    #[test]
    fn app_names_fit_the_state() {
        assert_eq!(app_name("Google-chrome"), "Google-chrome");
        assert_eq!(
            app_name("io.github.celluloid_player.Celluloid"),
            "io.github.celluloid_player.Celluloid"
        );
        assert_eq!(app_name("Ödev üç"), "dev");
        assert_eq!(app_name(""), "unknown");
        assert_eq!(app_name(&"a".repeat(80)).len(), 64);
    }
}
