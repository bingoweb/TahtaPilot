//! Release numbers (Go: `internal/version` and `internal/update`): `A.BBB`,
//! where the three digits after the dot count releases.

use std::cmp::Ordering;

/// The three names that take turns as release codenames.
pub const SIGNATURE: [&str; 3] = ["Taylan", "Arya", "Melinda"];

/// Whether `version` is a release number `A.BBB` (Go: `^\d+\.\d{3}$`).
#[must_use]
pub fn is_release(version: &str) -> bool {
    version.split_once('.').is_some_and(|(major, minor)| {
        !major.is_empty()
            && minor.len() == 3
            && major.bytes().all(|b| b.is_ascii_digit())
            && minor.bytes().all(|b| b.is_ascii_digit())
    })
}

/// The release's codename (Go: `version.Codename`): the names take turns by
/// the release number after the dot; anything else is the first.
#[must_use]
pub fn codename(version: &str) -> &'static str {
    if !is_release(version) {
        return SIGNATURE[0];
    }
    version
        .split_once('.')
        .and_then(|(_, minor)| minor.parse::<usize>().ok())
        .map_or(SIGNATURE[0], |n| SIGNATURE[n % 3])
}

/// Compares two release numbers numerically; anything that is not a release
/// number (a development build) is older than every release (Go:
/// `update.CompareVersion`).
#[must_use]
pub fn compare(a: &str, b: &str) -> Ordering {
    match (is_release(a), is_release(b)) {
        (false, false) => return Ordering::Equal,
        (false, true) => return Ordering::Less,
        (true, false) => return Ordering::Greater,
        (true, true) => {}
    }
    let split = |v: &str| {
        let (major, minor) = v.split_once('.').unwrap_or((v, ""));
        let major = major.trim_start_matches('0');
        (
            if major.is_empty() { "0" } else { major }.to_owned(),
            minor.to_owned(),
        )
    };
    let ((ma, na), (mb, nb)) = (split(a), split(b));
    ma.len()
        .cmp(&mb.len())
        .then_with(|| ma.cmp(&mb))
        .then_with(|| na.cmp(&nb))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codename_matches_go() {
        for (version, name) in [
            ("0.001", "Arya"),
            ("0.002", "Melinda"),
            ("0.003", "Taylan"),
            ("0.999", "Taylan"),
            ("1.000", "Taylan"),
            ("1.001", "Arya"),
            ("0.251", "Melinda"),
            ("dev", "Taylan"),
            ("0.0.0-dev", "Taylan"),
            ("0.01", "Taylan"),
            ("x.001", "Taylan"),
        ] {
            assert_eq!(codename(version), name, "{version}");
        }
    }

    #[test]
    fn compare_matches_go() {
        // Go: TestVersionCompare.
        for (a, b, want) in [
            ("0.010", "0.009", Ordering::Greater),
            ("1.000", "0.999", Ordering::Greater),
            ("0.009", "0.010", Ordering::Less),
            ("0.009", "0.009", Ordering::Equal),
            ("00.009", "0.009", Ordering::Equal),
            ("10.000", "9.999", Ordering::Greater),
            ("0.0.0-dev", "0.001", Ordering::Less),
            ("0.001", "dev", Ordering::Greater),
            ("dev", "0.0.0-dev", Ordering::Equal),
        ] {
            assert_eq!(compare(a, b), want, "{a} vs {b}");
        }
    }
}
