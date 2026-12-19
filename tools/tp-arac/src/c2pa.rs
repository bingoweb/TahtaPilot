//! Removes embedded C2PA provenance manifests from image assets (D102, ADR
//! 0015). Pixels and vector paths are not touched; only the manifest goes.

use std::{fs, path::Path, sync::LazyLock};

use regex::Regex;

use crate::{Done, Failure, repo};

const PNG: [u8; 8] = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
const GIF_BLOCK: &[u8] = b"\x21\xff\x0bC2PA_GIF";

fn find(bytes: &[u8], from: usize) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(GIF_BLOCK.len())
        .position(|w| w == GIF_BLOCK)
        .map(|at| at + from)
}

fn svg(bytes: &[u8]) -> Result<Vec<u8>, String> {
    static MANIFEST: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"<metadata>\s*<c2pa:manifest>[^<]*</c2pa:manifest>\s*</metadata>")
            .expect("a fixed pattern")
    });
    static NAMESPACE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"\s+xmlns:c2pa="http://c2pa\.org/manifest""#).expect("a fixed pattern")
    });
    let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    Ok(NAMESPACE
        .replace_all(&MANIFEST.replace_all(text, ""), "")
        .into_owned()
        .into_bytes())
}

fn png(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if !bytes.starts_with(&PNG) {
        return Err("PNG değil".into());
    }
    let mut out = PNG.to_vec();
    let mut rest = &bytes[PNG.len()..];
    while !rest.is_empty() {
        // Length, name, data and checksum.
        let (length, _) = rest.split_first_chunk().ok_or("PNG yarıda kesik")?;
        let size = usize::try_from(u32::from_be_bytes(*length))
            .map_err(|e| e.to_string())?
            .saturating_add(12);
        let (chunk, after) = rest.split_at_checked(size).ok_or("PNG yarıda kesik")?;
        if &chunk[4..8] != b"caBX" {
            out.extend_from_slice(chunk);
        }
        rest = after;
    }
    Ok(out)
}

fn gif(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let Some(start) = find(bytes, 0) else {
        return Ok(bytes.to_vec());
    };
    if find(bytes, start + 1).is_some() {
        return Err("birden fazla C2PA_GIF bloğu var".into());
    }
    let mut offset = start + 14;
    loop {
        match bytes.get(offset) {
            None => return Err("GIF yarıda kesik".into()),
            Some(0) => break,
            Some(size) => offset += usize::from(*size) + 1,
        }
    }
    Ok([&bytes[..start], &bytes[offset + 1..]].concat())
}

fn strip(name: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    let kind = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let out = match kind.as_str() {
        "svg" => svg(bytes)?,
        "png" => png(bytes)?,
        "gif" => gif(bytes)?,
        _ => return Err("bu dosya türü desteklenmiyor".into()),
    };
    if repo::contains_c2pa(&out) {
        Err("etiket tam silinemedi".into())
    } else {
        Ok(out)
    }
}

/// Cleans the given files, or every image of the repository.
pub fn run(root: &Path, files: &[&str]) -> Done {
    let targets: Vec<String> = if files.is_empty() {
        let image = Regex::new(r"(?i)\.(svg|png|gif)$").expect("a fixed pattern");
        repo::files(root)?
            .into_iter()
            .filter(|f| image.is_match(f))
            .collect()
    } else {
        files.iter().map(|f| (*f).to_owned()).collect()
    };
    let mut changed = 0;
    for name in targets {
        let path = root.join(&name);
        let bytes = fs::read(&path).map_err(|e| Failure::new(format!("{name}: {e}")))?;
        if !repo::contains_c2pa(&bytes) {
            continue;
        }
        let out = strip(&name, &bytes).map_err(|e| Failure::new(format!("{name}: {e}")))?;
        fs::write(&path, &out)?;
        changed += 1;
        println!("{name}: {} -> {}", bytes.len(), out.len());
    }
    println!("strip-c2pa: {changed} dosya temizlendi");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(name: [u8; 4], data: &[u8]) -> Vec<u8> {
        let length = u32::try_from(data.len()).unwrap().to_be_bytes();
        [&length[..], &name, data, b"crc!"].concat()
    }

    #[test]
    fn only_the_manifest_leaves_each_format() {
        let clean = [&PNG[..], &chunk(*b"IHDR", b"a"), &chunk(*b"IEND", b"")].concat();
        let tagged = [
            &PNG[..],
            &chunk(*b"IHDR", b"a"),
            &chunk(*b"caBX", b"c2pa"),
            &chunk(*b"IEND", b""),
        ]
        .concat();
        assert_eq!(strip("a.PNG", &tagged).unwrap(), clean);

        let tagged = b"GIF89a\x21\xff\x0bC2PA_GIF\x01\x00\x00\x03abc\x02de\x00;";
        assert_eq!(strip("a.gif", tagged).unwrap(), b"GIF89a;");

        let tagged = concat!(
            r#"<svg xmlns:c2pa="http://c2pa.org/manifest" a="b"><metadata> "#,
            "<c2pa:manifest>x</c2pa:manifest></metadata><path/></svg>"
        );
        assert_eq!(
            strip("a.svg", tagged.as_bytes()).unwrap(),
            br#"<svg a="b"><path/></svg>"#
        );
    }

    #[test]
    fn a_broken_or_unknown_file_is_refused() {
        assert!(strip("a.png", &[&PNG[..], b"\0\0\0\x09caBXc2pa"].concat()).is_err());
        assert!(strip("a.gif", b"GIF89a\x21\xff\x0bC2PA_GIF\x01\x00\x00\x09a").is_err());
        assert!(strip("a.svg", b"<svg><c2pa/></svg>").is_err());
        assert!(strip("a.webp", b"c2pa").is_err());
    }
}
