use serde::Serialize;
use std::path::Path;

const VAULT: &str = "/var/lib/tahtapilot/vault";
const EXTENSIONS: &[(&str, &str)] = &[
    ("pdf", "pdf"),
    ("jpg", "image"), ("png", "image"), ("webp", "image"), ("gif", "image"),
    ("mp4", "video"), ("webm", "video"), ("mov", "video"),
    ("mp3", "audio"), ("m4a", "audio"), ("wav", "audio"), ("ogg", "audio"),
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct VaultEntry {
    path: String,
    media: String,
}

fn valid_material_id(id: &str) -> bool {
    id.len() == 22 && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn lookup_in(vault: &Path, material_id: &str) -> Option<VaultEntry> {
    if !valid_material_id(material_id) { return None; }
    for (extension, media) in EXTENSIONS {
        let path = vault.join(format!("{material_id}.{extension}"));
        if std::fs::symlink_metadata(&path).is_ok_and(|info| info.file_type().is_file()) {
            return Some(VaultEntry { path: path.to_string_lossy().into_owned(), media: (*media).to_owned() });
        }
    }
    None
}

#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]
#[tauri::command]
pub fn vault_lookup(material_id: String) -> Option<VaultEntry> {
    lookup_in(Path::new(VAULT), &material_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temporary_vault() -> std::path::PathBuf {
        let unique = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path = std::env::temp_dir().join(format!("tahtapilot-vault-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn rejects_bad_id() {
        let dir = temporary_vault();
        for id in ["../outside", "bad", "AAAAAAAAAAAAAAAAAAAAA/", "AAAAAAAAAAAAAAAAAAAAA."] {
            assert!(lookup_in(&dir, id).is_none());
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn finds_by_extension_order() {
        let dir = temporary_vault();
        let id = "AAAAAAAAAAAAAAAAAAAAAA";
        std::fs::write(dir.join(format!("{id}.png")), b"image").unwrap();
        std::fs::write(dir.join(format!("{id}.pdf")), b"pdf").unwrap();
        let result = lookup_in(&dir, id).unwrap();
        assert_eq!(Path::new(&result.path).extension(), Some(std::ffi::OsStr::new("pdf")));
        assert_eq!(result.media, "pdf");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn maps_media() {
        let dir = temporary_vault();
        let id = "AAAAAAAAAAAAAAAAAAAAAA";
        for (extension, media) in [("jpg", "image"), ("mp4", "video"), ("mov", "video"), ("mp3", "audio")] {
            let file = dir.join(format!("{id}.{extension}"));
            std::fs::write(&file, b"sample").unwrap();
            assert_eq!(lookup_in(&dir, id).unwrap().media, media);
            std::fs::remove_file(file).unwrap();
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
