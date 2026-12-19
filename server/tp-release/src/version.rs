//! Release numbers `A.B.C` (D142): every release counts the last one on, and
//! a "Sürüm: A.B.C" line in the commit names one. A number of the old kind
//! (`0.481`) is counted on as it is: installed updaters must first have learned
//! the new kind, so the first one is always named.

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
        .filter(|v| release::is_release(v) && v.matches('.').count() == 2);
    if let Some(wanted) = named.next() {
        if named.next().is_some() {
            return Err("more than one \"Sürüm:\" line".to_owned());
        }
        if last.is_some_and(|last| release::compare(wanted, last).is_le()) {
            return Err(format!("{wanted} is not after the last release"));
        }
        return Ok(wanted.to_owned());
    }
    let Some((before, count)) = last.and_then(|v| v.rsplit_once('.')) else {
        return Ok("0.0.1".to_owned());
    };
    let number = count
        .parse::<u32>()
        .map_err(|e| format!("version {count:?}: {e}"))?
        + 1;
    let next = if before.contains('.') {
        format!("{before}.{number}")
    } else {
        format!("{before}.{number:03}")
    };
    if release::is_release(&next) {
        Ok(next)
    } else {
        Err(format!("no number follows {before}.{count}"))
    }
}

/// The releases among `tags` (`v0.48.2`, one on each line), the newest first.
pub fn newest(tags: &str) -> Vec<&str> {
    let mut all: Vec<&str> = tags
        .lines()
        .filter(|t| t.strip_prefix('v').is_some_and(release::is_release))
        .collect();
    all.sort_by(|a, b| release::compare(&b[1..], &a[1..]));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_commit_decides_the_number() {
        for (last, message, want) in [
            ("none", "First\n\nCard: 1.1\n", "0.0.1"),
            ("0.48.2", "Fix\n\nCard: D3\n", "0.48.3"),
            ("0.48.2", "Feature\n\nCard: 5.37\n", "0.48.3"),
            ("0.48.9", "Feature\n\nCard: 5.37\n", "0.48.10"),
            ("0.48.10", "Big\n\nSürüm: 0.49.0\nCard: 6.1\n", "0.49.0"),
            ("0.49.0", "School\n\nSürüm: 1.0.0\nCard: D3\n", "1.0.0"),
            ("0.48.2", "Sürüm: soon\nCard: D3\n", "0.48.3"),
            // The old kind goes on until the new one is named.
            ("0.480", "Feature\n\nCard: 5.37\n", "0.481"),
            ("0.480", "Sürüm: 0.490\nCard: D3\n", "0.481"),
            ("0.481", "Sürüm: 0.48.2\nCard: 5.37\n", "0.48.2"),
        ] {
            assert_eq!(next(last, message).as_deref(), Ok(want), "{last} {message}");
        }
        for (last, message) in [
            ("0.48.2", "Sürüm: 0.48.1\nCard: D3\n"),
            ("0.48.2", "Sürüm: 0.48.2\n"),
            ("0.481", "Sürüm: 0.48.1\n"),
            ("0.48.2", "Sürüm: 0.49.0\nSürüm: 0.50.0\n"),
            ("0.48", "Fix\n"),
            ("0.999", "Fix\n"),
        ] {
            assert!(next(last, message).is_err(), "{last} {message}");
        }
    }

    #[test]
    fn the_newest_release_is_first() {
        let tags = "v0.480\nkanal\nv0.48.2\nv0.481\nv0.48.10\nv0.48.9\n0.50.0\nv0.479\n";
        let want = [
            "v0.48.10", "v0.48.9", "v0.48.2", "v0.481", "v0.480", "v0.479",
        ];
        assert_eq!(newest(tags), want);
    }
}
