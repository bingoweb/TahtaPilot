//! What can be done with a Windows board's printers: the default one, pausing,
//! a test page and cancelling what waits. Adding and removing them is not
//! offered: a printer removed from afar could not be added again.

use std::time::Duration;

use serde_json::{Value, json};

use super::{Answer, Failure, cache, session, shell};

const WITHIN: Duration = Duration::from_secs(60);

pub(super) async fn answer(what: &str, with: &Value) -> Answer {
    let id = with["id"].as_str().unwrap_or_default();
    if id.is_empty() || id.len() > 250 || id.contains(char::is_control) {
        return Err(Failure::wrong("id"));
    }
    let done = if what == "main" {
        // Every user has a default of their own: the one at the board sets it.
        session::ask(json!({ "do": "printer.main", "name": id }))
            .await
            .map(drop)
    } else {
        let script = script(what).ok_or_else(|| Failure::new("bilinmiyor", what))?;
        shell::run_with(&script, &[("TP_ID", id)], WITHIN)
            .await
            .map(drop)
    };
    cache::forget("printers");
    match done {
        Ok(()) => Ok(Value::Null),
        Err(e) if e.detail.contains("TP:yok") => Err(Failure::new("yok", id)),
        Err(e) => Err(e),
    }
}

/// Only what Windows lists under that very name is touched.
fn script(what: &str) -> Option<String> {
    let method = match what {
        "pause" => "Pause",
        "resume" => "Resume",
        "test" => "PrintTestPage",
        "cancel" => return Some(CANCEL.to_owned()),
        _ => return None,
    };
    Some(format!("$method = '{method}'\n{PRINTER}"))
}

const PRINTER: &str = r"
$one = Get-CimInstance Win32_Printer | Where-Object { $_.Name -eq $env:TP_ID }
if (-not $one) { throw 'TP:yok' }
$said = Invoke-CimMethod -InputObject $one -MethodName $method
if ($said.ReturnValue -ne 0) { throw ('Windows ' + $said.ReturnValue + ' dedi') }
";

const CANCEL: &str = r"
$job = Get-CimInstance Win32_PrintJob | Where-Object { $_.Name -eq $env:TP_ID }
if (-not $job) { throw 'TP:yok' }
$job | Remove-CimInstance
";

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_a_listed_printer_is_touched() {
        for what in ["pause", "resume", "test", "cancel"] {
            let with = json!({ "id": "tp-sinama-yok'; exit 1; '" });
            assert_eq!(answer(what, &with).await.unwrap_err().code, "yok", "{what}");
        }
        let no = |with| async move { answer("pause", &with).await.unwrap_err().code };
        assert_eq!(no(json!({})).await, "istek");
        assert_eq!(no(json!({ "id": "a\nb" })).await, "istek");
        let bad = answer("delete", &json!({ "id": "x" })).await;
        assert_eq!(bad.unwrap_err().code, "bilinmiyor");
    }
}
