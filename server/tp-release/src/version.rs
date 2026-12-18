//! Release numbers `A.BBB`: a feature card opens the next ten, anything else
//! counts one on, and a "Sürüm: A.BBB" line in the commit names one.

use tp_protocol::release;

/// The version after `last` ("none" before the first release).
pub fn next(last: &str, message: &str) -> Result<String, String> {
    let last = match last {
        "none" => None,
        v if release::is_release(v) => Some(v),
        v => return Err(format!("invalid last release version {v:?}")),
    };
    let mut named = message
        .lines()
        .filter_map(|l| l.strip_prefix("Sürüm: "))
        .filter(|v| release::is_release(v));
    if let Some(wanted) = named.next() {
        if named.next().is_some() {
            return Err("more than one \"Sürüm:\" line".to_owned());
        }
        if last.is_some_and(|last| release::compare(wanted, last).is_le()) {
            return Err(format!("{wanted} is not after the last release"));
        }
        return Ok(wanted.to_owned());
    }
    let Some((major, count)) = last.and_then(|v| v.split_once('.')) else {
        return Ok("0.001".to_owned());
    };
    let number = |v: &str| v.parse::<u32>().map_err(|e| format!("version {v:?}: {e}"));
    let (major, count) = (number(major)?, number(count)?);
    let count = if is_feature(message) {
        (count / 10 + 1) * 10
    } else {
        count + 1
    };
    Ok(if count > 999 {
        format!("{}.000", major + 1)
    } else {
        format!("{major}.{count:03}")
    })
}

/// A numbered card (`Card: 2.3`), not a fix (`Card: D3`) or a part (`5.19c`).
fn is_feature(message: &str) -> bool {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    message
        .trim()
        .lines()
        .last()
        .and_then(|l| l.trim().strip_prefix("Card: "))
        .and_then(|card| card.split_once('.'))
        .is_some_and(|(phase, step)| digits(phase) && digits(step))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commit_decides_the_number() {
        for (last, message, want) in [
            ("none", "First code release\n\nCard: 1.1\n", "0.001"),
            ("0.014", "Bug fix\n\nCard: D3\n", "0.015"),
            ("0.014", "Feature\n\nCard: 2.3\n", "0.020"),
            ("0.020", "Next feature\n\nCard: 2.4\n", "0.030"),
            ("0.362", "A part\n\nCard: 5.19c\n", "0.363"),
            ("0.999", "Fix\n\nCard: D1\n", "1.000"),
            ("0.995", "Feature\n\nCard: 2.3\n", "1.000"),
            (
                "0.014",
                "School release\n\nSürüm: 1.000\nCard: D3\n",
                "1.000",
            ),
            ("none", "Sürüm: 0.010\n", "0.010"),
            ("0.014", "Sürüm: soon\nCard: D3\n", "0.015"),
        ] {
            assert_eq!(next(last, message).as_deref(), Ok(want), "{last} {message}");
        }
        for (last, message) in [
            ("0.014", "Sürüm: 0.010\nCard: D3\n"),
            ("0.014", "Sürüm: 0.014\n"),
            ("0.014", "Sürüm: 0.020\nSürüm: 0.030\n"),
            ("0.14", "Fix\n"),
        ] {
            assert!(next(last, message).is_err(), "{last} {message}");
        }
    }
}
