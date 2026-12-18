//! From a pressed key to the X keysym the board understands. Characters are
//! resolved by this computer's keyboard layout, so the board types what is
//! printed on the key here, whatever its own layout is.

use winit::keyboard::{Key, KeyLocation, NamedKey};

use crate::rfb::Out;

pub const CONTROL_LEFT: u32 = 0xFFE3;
pub const CONTROL_RIGHT: u32 = 0xFFE4;
pub const RETURN: u32 = 0xFF0D;
const TAB: u32 = 0xFF09;

/// Shift, Ctrl, Alt and their like: held, never repeated.
const fn is_modifier(sym: u32) -> bool {
    matches!(sym, 0xFFE1..=0xFFEE)
}

/// The keysym of a character. The Turkish letters have old names of their
/// own, and the board's `tr` layout lists its keys under those.
pub fn of_char(c: char) -> u32 {
    match c {
        'ı' => 0x02B9,
        'İ' => 0x02A9,
        'ş' => 0x01BA,
        'Ş' => 0x01AA,
        'ğ' => 0x02BB,
        'Ğ' => 0x02AB,
        '€' => 0x20AC,
        '\n' | '\r' => RETURN,
        '\t' => TAB,
        ' '..='~' | '\u{A0}'..='\u{FF}' => u32::from(c),
        _ => 0x0100_0000 | u32::from(c),
    }
}

/// The key of a Ctrl+Alt+Shift shortcut: its letter as Shift makes it, for
/// x11vnc lifts a held Shift to type a small letter.
pub fn shifted(key: Key, shift: bool) -> Key {
    match key {
        Key::Character(s) if shift => {
            let upper: String = s
                .chars()
                .flat_map(|c| match c {
                    'i' => "İ".chars().collect::<Vec<_>>(),
                    _ => c.to_uppercase().collect(),
                })
                .collect();
            Key::Character(upper.into())
        }
        _ => key,
    }
}

/// What one press of a key that stands for `syms` sends. X takes no second
/// press of a key that is down, and x11vnc turns the board's own key repeat
/// off, so a repeat lets go first.
pub fn to_send(syms: &[u32], repeat: bool) -> Vec<Out> {
    let mut sent = Vec::new();
    for sym in syms.iter().copied().filter(|s| !repeat || !is_modifier(*s)) {
        if repeat {
            sent.push(Out::Key { down: false, sym });
        }
        sent.push(Out::Key { down: true, sym });
    }
    sent
}

/// The keysyms one press sends: usually one; more when a dead key did not
/// combine ("^q"); none for keys that stay on this computer.
pub fn of_press(key: &Key, location: KeyLocation, text: Option<&str>, shortcut: bool) -> Vec<u32> {
    if let Key::Named(named) = key {
        if let Some(sym) = of_named(*named, location) {
            return vec![sym];
        }
        if *named != NamedKey::Space {
            return Vec::new();
        }
    }
    // With Ctrl or Alt the text is a control character or another letter;
    // the key's own letter is the shortcut.
    if !shortcut
        && let Some(text) = text
        && !text.is_empty()
        && !text.chars().any(char::is_control)
    {
        return text.chars().map(of_char).collect();
    }
    match key {
        Key::Character(s) => s.chars().map(of_char).collect(),
        Key::Named(NamedKey::Space) => vec![of_char(' ')],
        _ => Vec::new(),
    }
}

fn of_named(key: NamedKey, location: KeyLocation) -> Option<u32> {
    let right = location == KeyLocation::Right;
    Some(match key {
        NamedKey::Backspace => 0xFF08,
        NamedKey::Tab => TAB,
        NamedKey::Enter if location == KeyLocation::Numpad => 0xFF8D,
        NamedKey::Enter => RETURN,
        NamedKey::Escape => 0xFF1B,
        NamedKey::Delete => 0xFFFF,
        NamedKey::Insert => 0xFF63,
        NamedKey::Home => 0xFF50,
        NamedKey::ArrowLeft => 0xFF51,
        NamedKey::ArrowUp => 0xFF52,
        NamedKey::ArrowRight => 0xFF53,
        NamedKey::ArrowDown => 0xFF54,
        NamedKey::PageUp => 0xFF55,
        NamedKey::PageDown => 0xFF56,
        NamedKey::End => 0xFF57,
        NamedKey::PrintScreen => 0xFF61,
        NamedKey::ContextMenu => 0xFF67,
        NamedKey::Shift if right => 0xFFE2,
        NamedKey::Shift => 0xFFE1,
        NamedKey::Control if right => CONTROL_RIGHT,
        NamedKey::Control => CONTROL_LEFT,
        NamedKey::Alt => 0xFFE9,
        NamedKey::F1 => 0xFFBE,
        NamedKey::F2 => 0xFFBF,
        NamedKey::F3 => 0xFFC0,
        NamedKey::F4 => 0xFFC1,
        NamedKey::F5 => 0xFFC2,
        NamedKey::F6 => 0xFFC3,
        NamedKey::F7 => 0xFFC4,
        NamedKey::F8 => 0xFFC5,
        NamedKey::F9 => 0xFFC6,
        NamedKey::F10 => 0xFFC7,
        NamedKey::F12 => 0xFFC9,
        NamedKey::AudioVolumeDown => 0x1008_FF11,
        NamedKey::AudioVolumeMute => 0x1008_FF12,
        NamedKey::AudioVolumeUp => 0x1008_FF13,
        // F11 is this window's full screen; the Windows key, Caps Lock, Num
        // Lock and AltGr act here and arrive as finished characters.
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &Key, text: Option<&str>, shortcut: bool) -> Vec<u32> {
        of_press(key, KeyLocation::Standard, text, shortcut)
    }

    fn letter(s: &str) -> Key {
        Key::Character(s.into())
    }

    #[test]
    fn turkish_letters_use_the_layouts_names() {
        let syms: Vec<u32> = "ıİşŞğĞçÇöÖüÜâ₺€".chars().map(of_char).collect();
        assert_eq!(
            syms,
            [
                0x2B9,
                0x2A9,
                0x1BA,
                0x1AA,
                0x2BB,
                0x2AB,
                0xE7,
                0xC7,
                0xF6,
                0xD6,
                0xFC,
                0xDC,
                0xE2,
                0x0100_20BA,
                0x20AC
            ]
        );
    }

    #[test]
    fn text_wins_unless_it_is_a_shortcut() {
        assert_eq!(press(&letter("a"), Some("a"), false), [0x61]);
        // A dead circumflex, then a or q.
        assert_eq!(press(&letter("a"), Some("â"), false), [0xE2]);
        assert_eq!(press(&letter("q"), Some("^q"), false), [0x5E, 0x71]);
        assert_eq!(press(&letter("c"), Some("\u{3}"), true), [0x63]);
        assert_eq!(press(&letter("ş"), None, true), [0x1BA]);
        assert_eq!(
            press(&Key::Named(NamedKey::Space), Some(" "), false),
            [0x20]
        );
        assert_eq!(press(&Key::Named(NamedKey::Space), None, true), [0x20]);
    }

    #[test]
    fn a_repeat_lets_go_first_and_modifiers_never_repeat() {
        let key = |down, sym| Out::Key { down, sym };
        assert_eq!(to_send(&[0x61], false), [key(true, 0x61)]);
        assert_eq!(to_send(&[0x61], true), [key(false, 0x61), key(true, 0x61)]);
        assert_eq!(to_send(&[CONTROL_LEFT], false), [key(true, CONTROL_LEFT)]);
        assert_eq!(to_send(&[CONTROL_LEFT], true), []);
    }

    #[test]
    fn ctrl_alt_shift_keeps_the_large_letter() {
        assert_eq!(shifted(letter("t"), true), letter("T"));
        assert_eq!(shifted(letter("i"), true), letter("İ"));
        assert_eq!(shifted(letter("ı"), true), letter("I"));
        assert_eq!(shifted(letter("t"), false), letter("t"));
        let f5 = Key::Named(NamedKey::F5);
        assert_eq!(shifted(f5.clone(), true), f5);
        // Ctrl+Alt+T is the T key, not the AltGr character on it.
        assert_eq!(press(&letter("t"), Some("₺"), true), [0x74]);
    }

    #[test]
    fn some_keys_stay_here() {
        for key in [
            NamedKey::F11,
            NamedKey::Super,
            NamedKey::CapsLock,
            NamedKey::NumLock,
            NamedKey::AltGraph,
        ] {
            assert_eq!(press(&Key::Named(key), None, false), [0_u32; 0]);
        }
        assert_eq!(press(&Key::Dead(Some('^')), None, false), [0_u32; 0]);
        let right = of_press(
            &Key::Named(NamedKey::Control),
            KeyLocation::Right,
            None,
            false,
        );
        assert_eq!(right, [CONTROL_RIGHT]);
    }
}
