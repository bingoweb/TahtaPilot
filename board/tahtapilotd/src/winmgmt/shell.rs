//! PowerShell as the board's hands for what Windows says only in its own
//! words (services, events, programs): a script in, its text out.

use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;

use super::Failure;

/// What every script starts with: quiet, and text as UTF-8.
const PROLOGUE: &str = "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
    [Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8;\n";

fn program() -> PathBuf {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    PathBuf::from(root)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe")
}

/// A script as the one argument `-EncodedCommand` takes: UTF-16, in base64.
fn encode(script: &str) -> String {
    let utf16: Vec<u8> = format!("{PROLOGUE}{script}")
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    STANDARD.encode(utf16)
}

/// The script's output, trimmed; a failure says its last line.
pub async fn run(script: &str, within: Duration) -> Result<String, Failure> {
    let child = tokio::process::Command::new(program())
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-OutputFormat",
            "Text",
        ])
        .args(["-EncodedCommand", &encode(script)])
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output();
    let out = tokio::time::timeout(within, child)
        .await
        .map_err(|_| Failure::new("gecikti", "powershell"))?
        .map_err(|e| Failure::new("program", e.to_string()))?;
    if !out.status.success() {
        let said = plain(&String::from_utf8_lossy(&out.stderr));
        return Err(Failure::new("olmadi", said));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// What a failure said, in one line: PowerShell may wrap its errors in XML.
fn plain(said: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if said.contains("<Objs") {
        for part in said.split("<S S=\"Error\">").skip(1) {
            let part = part.split("</S>").next().unwrap_or_default();
            parts.push(part.replace("_x000D__x000A_", "\n").replace("_x000D_", ""));
        }
    }
    let said = if parts.is_empty() {
        said.to_owned()
    } else {
        parts.join("\n")
    };
    let first = said.lines().find(|l| !l.trim().is_empty());
    first
        .unwrap_or("powershell")
        .trim()
        .chars()
        .take(300)
        .collect()
}

/// The script's output as JSON; nothing at all is `null`.
pub async fn json(script: &str, within: Duration) -> Result<Value, Failure> {
    let text = run(script, within).await?;
    if text.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&text).map_err(|e| Failure::new("program", e.to_string()))
}

/// A word inside a single-quoted PowerShell string.
///
/// PowerShell reads the typographic single quotes (U+2018 to U+201B) as
/// quotes too, so each of them is doubled like the plain one.
pub fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('\'');
    for c in text.chars() {
        out.push(c);
        if matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}') {
            out.push(c);
        }
    }
    out.push('\'');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_script_answers_in_utf8_and_a_failure_says_why() {
        let said = run("'Şahin İlkokulu'", Duration::from_secs(30)).await;
        assert_eq!(said.unwrap(), "Şahin İlkokulu");
        let value = json(
            "@{ a = 1; b = 'ı' } | ConvertTo-Json -Compress",
            Duration::from_secs(30),
        )
        .await;
        assert_eq!(value.unwrap()["b"], "ı");
        let failed = run("throw 'bozuk'", Duration::from_secs(30)).await;
        assert_eq!(failed.unwrap_err().code, "olmadi");
        let slow = run("Start-Sleep 20", Duration::from_millis(300)).await;
        assert_eq!(slow.unwrap_err().code, "gecikti");
    }

    #[test]
    fn a_failure_written_as_xml_is_said_in_one_line() {
        let xml = "<Objs Version=\"1.1.0.1\"><S S=\"Error\">boom : Not found _x000D__x000A_</S><S S=\"Error\">At line:21</S></Objs>";
        assert_eq!(plain(xml), "boom : Not found");
        assert_eq!(plain("one\ntwo\n"), "one");
        assert_eq!(plain(""), "powershell");
    }

    #[test]
    fn a_quote_inside_a_word_is_doubled() {
        assert_eq!(quote("it's"), "'it''s'");
    }
}
