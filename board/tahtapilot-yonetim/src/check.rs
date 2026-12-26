//! Tries the board's way to the internet step by step, so that the dashboard
//! can say where it ends: the router, the names, the pages, `TahtaPilot`'s
//! own servers, and how fast it is.

use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

use crate::{board::Board, net};

/// A page the school network surely lets through.
const PAGE: &str = "https://www.eba.gov.tr/";
const NAME: &str = "www.eba.gov.tr";
/// A large file of Pardus' own store, read for a few seconds and thrown away.
const LARGE: &str = "http://depo.etap.org.tr/pardus/dists/yirmiuc-deb/main/Contents-amd64.gz";

pub fn run(board: &impl Board, files: &[&Path]) -> Value {
    let servers = net::servers(files);
    let (gateway, names, page, servers) = thread::scope(|all| {
        let gateway = all.spawn(|| gateway(board));
        let names = all.spawn(|| names(board));
        let page = all.spawn(|| page(board, PAGE));
        let servers: Vec<_> = servers
            .iter()
            .map(|url| all.spawn(move || server(board, url)))
            .collect();
        let servers: Vec<Value> = servers.into_iter().filter_map(|s| s.join().ok()).collect();
        (
            gateway.join().unwrap_or_default(),
            names.join().unwrap_or_default(),
            page.join().unwrap_or_default(),
            servers,
        )
    });
    // Alone: it fills the line the others are measured on.
    let speed = if page["ok"] == true {
        speed(board)
    } else {
        None
    };
    json!({ "gateway": gateway, "names": names, "page": page, "servers": servers, "speed": speed })
}

/// Null without a way out of the board.
fn gateway(board: &impl Board) -> Value {
    let said = board.said("ip", &["-4", "route", "show", "default"]);
    let mut words = said.split_whitespace();
    let Some(at) = words.find(|w| *w == "via").and_then(|_| words.next()) else {
        return Value::Null;
    };
    let args = ["-n", "-q", "-c", "4", "-i", "0.2", "-W", "1", at];
    let said = board.said("ping", &args);
    // `rtt min/avg/max/mdev = 1.150/1.182/1.263/0.047 ms`
    let middle = said.lines().find_map(|l| {
        let numbers = l.strip_prefix("rtt ")?.split(" = ").nth(1)?;
        numbers.split('/').nth(1)?.parse::<f64>().ok()
    });
    json!({ "at": at, "ms": middle })
}

fn names(board: &impl Board) -> Value {
    let from = Instant::now();
    let found = board.run_for(Duration::from_secs(6), "getent", &["ahostsv4", NAME]);
    let ms = u64::try_from(from.elapsed().as_millis()).unwrap_or(u64::MAX);
    json!({ "ok": found.is_ok_and(|f| !f.is_empty()), "ms": ms })
}

/// The answer's number, how long it took in seconds and the bytes a second.
fn fetch(board: &impl Board, most: &str, url: &str) -> Option<(u16, f64, f64)> {
    let what = "%{http_code} %{time_total} %{speed_download}";
    let args = ["-s", "-o", "/dev/null", "--max-time", most, "-w", what, url];
    // What ran out of time still says how far it came.
    let said = board.said("curl", &args);
    let mut numbers = said.split_whitespace();
    let code = numbers.next()?.parse().ok()?;
    let seconds = numbers.next()?.parse().ok()?;
    Some((code, seconds, numbers.next()?.parse().ok()?))
}

fn page(board: &impl Board, url: &str) -> Value {
    match fetch(board, "8", url) {
        Some((code @ 200..=399, seconds, _)) => {
            json!({ "ok": true, "code": code, "ms": (seconds * 1000.0).round() })
        }
        other => json!({ "ok": false, "code": other.map_or(0, |o| o.0), "ms": null }),
    }
}

/// A filter in between answers too, with a page and a number of its own: only
/// 200 is the server.
fn server(board: &impl Board, url: &str) -> Value {
    let host = url.split("://").nth(1).unwrap_or(url);
    let host = host.split('/').next().unwrap_or_default();
    let said = page(board, &format!("{}/healthz", url.trim_end_matches('/')));
    let ok = said["code"] == 200;
    json!({ "host": host, "ok": ok, "ms": if ok { said["ms"].clone() } else { Value::Null } })
}

/// In bytes a second.
fn speed(board: &impl Board) -> Option<f64> {
    let (code, _, speed) = fetch(board, "6", LARGE)?;
    (code == 200 && speed > 0.0).then(|| speed.round())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::board::tests::Fake;

    #[test]
    fn every_step_is_measured() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("board.env");
        let urls = "# a\nTP_SERVER_URLS=https://bir.example, https://iki.example/\n";
        fs::write(&file, urls).unwrap();
        let ping = "4 packets transmitted, 4 received\nrtt min/avg/max/mdev = 1.1/1.2/1.3/0.1 ms";
        let board = Fake::default()
            .on("ip -4 route", &["default via 10.0.0.1 dev e proto dhcp"])
            .on("ping", &[ping])
            .on("getent", &["85.111.38.85 STREAM eba.gov.tr"])
            .on("https://bir.example/healthz", &["302 0.2 900"])
            .on("https://iki.example/healthz", &["200 0.3732 90"])
            .on("www.eba.gov.tr/", &["302 0.061 120"])
            .on("depo.etap.org.tr", &["200 5.99 2765628"]);
        let all = run(&board, &[&file]);
        assert_eq!(all["gateway"], json!({"at": "10.0.0.1", "ms": 1.2}));
        assert_eq!(all["names"]["ok"], true);
        assert_eq!(all["page"], json!({"ok": true, "code": 302, "ms": 61.0}));
        // The school's filter answered for the first one.
        let servers = json!([
            {"host": "bir.example", "ok": false, "ms": null},
            {"host": "iki.example", "ok": true, "ms": 373.0},
        ]);
        assert_eq!(all["servers"], servers);
        assert_eq!(all["speed"], 2_765_628.0);
    }

    #[test]
    fn a_board_without_a_way_out_says_so_at_every_step() {
        let board = Fake::default()
            .on("getent", &["!"])
            .on("curl", &["000 0.001 0"]);
        let all = run(&board, &[]);
        let nothing = (&all["gateway"], &all["speed"]);
        assert_eq!(nothing, (&Value::Null, &Value::Null));
        let refused = (&all["names"]["ok"], &all["page"]["ok"]);
        assert_eq!(refused, (&json!(false), &json!(false)));
        assert_eq!(board.called("depo.etap.org.tr"), 0);
        // A router that does not answer is still the router.
        let quiet = Fake::default().on("ip -4", &["default via 10.0.0.1 dev e"]);
        assert_eq!(gateway(&quiet), json!({"at": "10.0.0.1", "ms": null}));
    }
}
