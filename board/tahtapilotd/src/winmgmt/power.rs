//! Switching a Windows board off and starting it again (the page "Kilit ve
//! güç"). Locking belongs to the person's own session: see the helper.

use std::time::Duration;

use serde_json::Value;

use super::{Answer, Failure, packages};
use crate::winroot::system32;

/// A few seconds, so that the answer gets out before the board goes.
const WAIT: &str = "3";

pub async fn answer(what: &str) -> Answer {
    let flag = match what {
        "restart" => "/r",
        "off" => "/s",
        _ => return Err(Failure::new("bilinmiyor", what)),
    };
    ready(packages::busy())?;
    let mut shutdown = tokio::process::Command::new(system32("shutdown.exe"));
    // The programs that would not end are ended: a board that waits for a
    // question nobody sees is not switched off.
    shutdown.args([flag, "/f", "/t", WAIT]);
    let out = tokio::time::timeout(Duration::from_secs(30), shutdown.output())
        .await
        .map_err(|_| Failure::new("gecikti", "shutdown"))?
        .map_err(|e| Failure::new("olmadi", e.to_string()))?;
    if out.status.success() {
        return Ok(Value::Null);
    }
    let said = String::from_utf8_lossy(&out.stderr);
    let last = said.lines().rev().find(|l| !l.trim().is_empty());
    Err(Failure::new("olmadi", last.unwrap_or("shutdown").trim()))
}

/// Cut short, an installation leaves half a program.
fn ready(installs: bool) -> Result<(), Failure> {
    if installs {
        return Err(Failure::new("kurulum", ""));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_restart_and_off_are_known() {
        assert_eq!(answer("lock").await.unwrap_err().code, "bilinmiyor");
        assert_eq!(answer("format").await.unwrap_err().code, "bilinmiyor");
    }

    #[test]
    fn an_installation_is_not_cut_short() {
        assert_eq!(ready(true).unwrap_err().code, "kurulum");
        assert!(ready(false).is_ok());
    }
}
