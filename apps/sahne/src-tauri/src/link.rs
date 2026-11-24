fn valid_url(url: &str) -> bool {
    url.len() <= 2048
        && (url.starts_with("https://") || url.starts_with("http://"))
        && !url.chars().any(|ch| ch.is_whitespace() || ch.is_control())
}

#[expect(clippy::needless_pass_by_value, reason = "Tauri command arguments are extracted by value")]
#[tauri::command]
pub fn open_link(url: String) -> Result<(), String> {
    if !valid_url(&url) {
        return Err("invalid url".to_string());
    }
    std::process::Command::new("xdg-open")
        .arg(&url)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::valid_url;

    #[test]
    fn accepts_http_and_https() {
        assert!(valid_url("https://eba.gov.tr"));
        assert!(valid_url("http://example.org/video"));
    }

    #[test]
    fn rejects_other_schemes_and_control_chars() {
        assert!(!valid_url("javascript:alert(1)"));
        assert!(!valid_url("file:///etc/passwd"));
        assert!(!valid_url("ftp://example.org"));
        assert!(!valid_url("https://example.org/a b"));
        assert!(!valid_url("https://example.org/a\n"));
        assert!(!valid_url(&format!("https://example.org/{}", "a".repeat(2049))));
    }
}
