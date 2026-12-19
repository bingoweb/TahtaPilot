//! Release numbers `A.B.C` (D142). Until 0.481 they were `A.BBB`; such a
//! number is read as `A.BB.B`, so 0.48.2 comes after 0.481.

use std::cmp::Ordering;

/// The three names that take turns as release codenames.
pub const SIGNATURE: [&str; 3] = ["Taylan", "Arya", "Melinda"];

/// The three numbers of a release, or `None` for anything else.
fn numbers(version: &str) -> Option<(u32, u32, u32)> {
    let digits = |s: &str| !s.is_empty() && s.len() <= 6 && s.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = version.split('.').collect();
    if !parts.iter().all(|p| digits(p)) {
        return None;
    }
    // One release has one name: no 0.48.02.
    let number = |s: &str| s.parse().ok().filter(|_| s == "0" || !s.starts_with('0'));
    match parts[..] {
        [a, b] if b.len() == 3 => {
            Some((a.parse().ok()?, b[..2].parse().ok()?, b[2..].parse().ok()?))
        }
        [a, b, c] => Some((number(a)?, number(b)?, number(c)?)),
        _ => None,
    }
}

/// Whether `version` is a release number, of the old kind or the new.
#[must_use]
pub fn is_release(version: &str) -> bool {
    numbers(version).is_some()
}

/// The release's codename: the names take turns by the numbers after the
/// first dot, read as one; anything else is the first.
#[must_use]
pub fn codename(version: &str) -> &'static str {
    numbers(version).map_or(SIGNATURE[0], |(_, b, c)| {
        SIGNATURE[((b * 10 + c) % 3) as usize]
    })
}

/// Compares two release numbers; anything that is not a release number (a
/// development build) is older than every release.
#[must_use]
pub fn compare(a: &str, b: &str) -> Ordering {
    numbers(a).cmp(&numbers(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_take_turns() {
        for (version, name) in [
            ("0.001", "Arya"),
            ("0.002", "Melinda"),
            ("0.003", "Taylan"),
            ("0.999", "Taylan"),
            ("1.000", "Taylan"),
            ("1.001", "Arya"),
            ("0.251", "Melinda"),
            ("0.481", "Arya"),
            ("0.48.2", "Melinda"),
            ("0.48.3", "Taylan"),
            ("0.48.10", "Arya"),
            ("dev", "Taylan"),
            ("0.0.0-dev", "Taylan"),
            ("0.01", "Taylan"),
            ("x.001", "Taylan"),
        ] {
            assert_eq!(codename(version), name, "{version}");
        }
    }

    #[test]
    fn old_and_new_numbers_are_in_one_order() {
        for (a, b, want) in [
            ("0.010", "0.009", Ordering::Greater),
            ("1.000", "0.999", Ordering::Greater),
            ("0.009", "0.010", Ordering::Less),
            ("0.009", "0.009", Ordering::Equal),
            ("00.009", "0.009", Ordering::Equal),
            ("10.000", "9.999", Ordering::Greater),
            ("0.48.2", "0.481", Ordering::Greater),
            ("0.48.1", "0.481", Ordering::Equal),
            ("0.48.1", "0.480", Ordering::Greater),
            ("0.48.10", "0.48.9", Ordering::Greater),
            ("0.49.0", "0.48.12", Ordering::Greater),
            ("1.0.0", "0.99.9", Ordering::Greater),
            ("0.0.0-dev", "0.001", Ordering::Less),
            ("0.0.0-dev", "0.0.1", Ordering::Less),
            ("0.001", "dev", Ordering::Greater),
            ("dev", "0.0.0-dev", Ordering::Equal),
        ] {
            assert_eq!(compare(a, b), want, "{a} vs {b}");
        }
    }

    #[test]
    fn only_whole_numbers_are_releases() {
        for yes in ["0.480", "12.000", "0.48.2", "0.0.1", "10.0.123"] {
            assert!(is_release(yes), "{yes}");
        }
        for no in [
            "",
            "0",
            "0.48",
            "0.4800",
            "0.48.",
            ".48.2",
            "0.48.2.1",
            "0.48.02",
            "00.48.2",
            "0.+8.2",
            "0.48.2-dev",
            " 0.48.2",
            "0.48.1234567",
            "0.4é",
        ] {
            assert!(!is_release(no), "{no}");
        }
    }
}
