//! How the board is doing: what failed, how warm it is, how it started and
//! ended, and what is plugged into it.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure};
use crate::services;

pub const SYS: &str = "/sys";
/// What logind writes when the board is switched off or started again.
const ENDS: &str = "MESSAGE_ID=98268866d1d54a499c4e98921d93bc40";
const BOOTS: usize = 10;
const SLOW: usize = 8;

pub fn answer(board: &impl Board, sys: &Path, what: &str, with: &Value) -> Answer {
    match what {
        "get" => get(board, sys),
        // Only the mark goes; a service that fails again gets it again.
        "clear" => {
            let name = services::unit(with, "")?;
            let done = board.run("systemctl", &["reset-failed", "--", name]);
            done.map(|_| Value::Null)
        }
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn get(board: &impl Board, sys: &Path) -> Answer {
    thread::scope(|all| {
        let start = all.spawn(|| start(board));
        let boots = all.spawn(|| boots(board, BOOTS));
        let killed = all.spawn(|| killed(board));
        Ok(json!({
            "failed": failed(board)?,
            "heat": heat(sys),
            "memory": memory(&soon(board, "dmidecode", &["--type", "17"])),
            "usb": usb(sys),
            "start": start.join().unwrap_or_default(),
            "boots": boots.join().unwrap_or_default(),
            "killed": killed.join().unwrap_or_default(),
        }))
    })
}

/// One that hangs must not pile up, for this is asked again and again.
const SOON: Duration = Duration::from_secs(10);

/// What it says in that time.
fn soon(board: &impl Board, program: &str, args: &[&str]) -> String {
    board.said_for(SOON, program, args)
}

/// The programs of a login (`user@1001.service`). On Pardus they are killed when
/// it ends, which systemd calls a failure although the board is well. The list of
/// failed units does not say why; one that broke otherwise is among the events.
pub fn of_an_account(unit: &str) -> bool {
    unit.starts_with("user@") && unit.ends_with(".service")
}

fn failed(board: &impl Board) -> Answer {
    let args = ["list-units", "--failed", "--no-pager", "--output=json"];
    let said = board.run_for(SOON, "systemctl", &args)?;
    let all: Vec<Value> =
        serde_json::from_str(&said).map_err(|e| Failure::new("program", e.to_string()))?;
    let rows = all
        .iter()
        .filter(|u| !of_an_account(u["unit"].as_str().unwrap_or_default()));
    Ok(rows
        .map(|u| json!({ "name": u["unit"], "about": u["description"] }))
        .collect())
}

fn read(at: &Path) -> Option<String> {
    Some(fs::read_to_string(at).ok()?.trim().to_owned())
}

fn inside(at: &Path) -> Vec<PathBuf> {
    let all = fs::read_dir(at).into_iter().flatten();
    let mut all: Vec<_> = all.filter_map(Result::ok).map(|e| e.path()).collect();
    all.sort();
    all
}

/// The warmest place of every chip, and where it would switch itself off.
fn heat(sys: &Path) -> Vec<Value> {
    let chips = inside(&sys.join("class/hwmon")).into_iter();
    let chips = chips.filter_map(|chip| {
        let files = inside(&chip).into_iter();
        let warm = files.filter_map(|f| {
            let place = f.file_name()?.to_str()?.strip_suffix("_input")?;
            let number = |part: &str| {
                let at = chip.join(format!("{place}_{part}"));
                read(&at)?.parse::<i64>().ok().map(|t| t / 1000)
            };
            place.starts_with("temp").then_some(())?;
            // Nought and below is a chip that does not measure.
            let now = number("input").filter(|t| *t > 0)?;
            Some((now, number("crit").filter(|t| *t > 0)))
        });
        let (now, most) = warm.max_by_key(|(now, _)| *now)?;
        Some(json!({ "chip": read(&chip.join("name")), "now": now, "most": most }))
    });
    chips.collect()
}

/// The parts of the last start in milliseconds; nothing while it goes on.
fn start(board: &impl Board) -> Value {
    let fields = "--property=FirmwareTimestampMonotonic,LoaderTimestampMonotonic,UserspaceTimestampMonotonic,FinishTimestampMonotonic";
    let said = soon(board, "systemctl", &["show", fields]);
    let at = |key: &str| {
        let mut lines = said.lines();
        let found = lines.find_map(|l| l.strip_prefix(key)?.strip_prefix("TimestampMonotonic="));
        found.and_then(|n| n.parse::<u64>().ok()).unwrap_or(0) / 1000
    };
    // The first two are counted back from the kernel's beginning.
    let (firmware, loader) = (at("Firmware"), at("Loader"));
    let (system, finish) = (at("Userspace"), at("Finish"));
    if finish == 0 {
        return Value::Null;
    }
    let slow = soon(board, "systemd-analyze", &["blame", "--no-pager"]);
    let slow = slow.lines().filter_map(|l| {
        let (time, name) = l.trim().rsplit_once(' ')?;
        Some(json!({ "name": name, "ms": length(time)? }))
    });
    json!({
        "firmware": firmware.saturating_sub(loader),
        "loader": loader,
        "kernel": system,
        "system": finish.saturating_sub(system),
        "slow": slow.take(SLOW).collect::<Vec<_>>(),
    })
}

/// `1min 2.345s` and `888ms`, in milliseconds.
fn length(text: &str) -> Option<u64> {
    let parts = text.split_whitespace().map(|part| {
        let unit = part.find(|c: char| c.is_ascii_alphabetic())?;
        let (number, unit) = part.split_at(unit);
        let (whole, rest) = number.split_once('.').unwrap_or((number, ""));
        let each = match unit {
            "h" => 3_600_000,
            "min" => 60_000,
            "s" => 1000,
            "ms" => 1,
            "us" => return Some(0),
            _ => return None,
        };
        let rest: u64 = format!("{rest:0<3}").get(..3)?.parse().ok()?;
        Some(whole.parse::<u64>().ok()? * each + rest * each / 1000)
    });
    parts.sum()
}

fn lines(said: &str) -> Vec<Value> {
    let all = said.lines();
    all.filter_map(|l| serde_json::from_str(l).ok()).collect()
}

/// The last times it was on, the newest first. `end`: `off`, `again`, or
/// nothing when the journal breaks off: the power went, or it hung.
pub fn boots(board: &impl Board, most: usize) -> Vec<Value> {
    let args = ["--list-boots", "--no-pager", "--output=json"];
    let said = soon(board, "journalctl", &args);
    let all: Vec<Value> = serde_json::from_str(&said).unwrap_or_default();
    let args = [
        "--quiet",
        "--no-pager",
        "--output=json",
        "--output-fields=_BOOT_ID,MESSAGE",
        "--lines=200",
        ENDS,
    ];
    let ends = lines(&soon(board, "journalctl", &args));
    let ends: HashMap<&str, &str> = ends
        .iter()
        .filter_map(|l| {
            let again = l["MESSAGE"].as_str()?.contains("reboot");
            Some((l["_BOOT_ID"].as_str()?, if again { "again" } else { "off" }))
        })
        .collect();
    let seconds = |v: &Value| v.as_u64().map(|t| t / 1_000_000);
    let rows = all.iter().rev().take(most).map(|b| {
        json!({
            "from": seconds(&b["first_entry"]),
            "to": seconds(&b["last_entry"]),
            "now": b["index"] == 0,
            "end": b["boot_id"].as_str().and_then(|id| ends.get(id)),
        })
    });
    rows.collect()
}

/// What the kernel ended in the last week because the memory was full.
fn killed(board: &impl Board) -> Vec<Value> {
    let args = [
        "--dmesg",
        "--boot=all",
        "--since=-7days",
        "--grep=out of memory: killed process",
        "--quiet",
        "--no-pager",
        "--output=json",
        "--output-fields=MESSAGE",
    ];
    // Without `--lines`: with it the search goes back through the whole journal.
    let said = lines(&soon(board, "journalctl", &args));
    let rows = said.iter().rev().take(20).filter_map(|l| {
        let (_, name) = l["MESSAGE"].as_str()?.split_once('(')?;
        let when = l["__REALTIME_TIMESTAMP"].as_str()?.parse::<u64>().ok()?;
        Some(json!({ "name": name.split(')').next(), "when": when / 1_000_000 }))
    });
    rows.collect()
}

/// Every place for a memory module; an empty one has no size.
fn memory(said: &str) -> Vec<Value> {
    let places = said.split("\n\n");
    let places = places.filter(|p| p.contains("\nMemory Device\n"));
    let places = places.map(|place| {
        let value = |key: &str| {
            let mut lines = place.lines();
            let found = lines.find_map(|l| l.trim().strip_prefix(key)?.strip_prefix(": "));
            found
                .map(str::trim)
                .filter(|v| !matches!(*v, "Unknown" | "Not Specified" | "None" | ""))
        };
        json!({
            "size": value("Size").filter(|s| s.starts_with(|c: char| c.is_ascii_digit())),
            "kind": value("Type"),
            "speed": value("Configured Memory Speed").or_else(|| value("Speed")),
            "maker": value("Manufacturer"),
        })
    });
    places.collect()
}

/// What is plugged in, without the hubs between.
fn usb(sys: &Path) -> Vec<Value> {
    let all = inside(&sys.join("bus/usb/devices")).into_iter();
    let all = all.filter_map(|d| {
        let name = read(&d.join("product"))?;
        let hub = read(&d.join("bDeviceClass"))? == "09";
        let maker = read(&d.join("manufacturer"));
        (!hub).then(|| json!({ "name": name, "maker": maker }))
    });
    all.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    fn put(at: &Path, files: &[(&str, &str)]) {
        fs::create_dir_all(at).unwrap();
        for (name, text) in files {
            fs::write(at.join(name), format!("{text}\n")).unwrap();
        }
    }

    fn get(board: &Fake, sys: &Path) -> Value {
        answer(board, sys, "get", &Value::Null).unwrap()
    }

    #[test]
    fn a_board_that_says_nothing_more_is_well() {
        let dir = tempfile::tempdir().unwrap();
        let board = Fake::default().on("--failed", &["[]"]);
        let said = get(&board, dir.path());
        assert_eq!(said["start"], Value::Null);
        for part in ["failed", "heat", "boots", "killed", "memory", "usb"] {
            assert_eq!(said[part], json!([]), "{part}");
        }
        // What cannot be asked is not called well.
        let mute = Fake::default().on("--failed", &["!no"]);
        answer(&mute, dir.path(), "get", &Value::Null).unwrap_err();
    }

    #[test]
    fn what_failed_is_named_and_its_mark_taken() {
        let dir = tempfile::tempdir().unwrap();
        let unit = r#"[{"unit":"user@1001.service","description":"User Manager for UID 1001"},{"unit":"ahenk.service","load":"loaded","active":"failed","sub":"failed","description":"Ahenk"}]"#;
        let board = Fake::default().on("--failed", &[unit]);
        let failed = json!([{"name": "ahenk.service", "about": "Ahenk"}]);
        assert_eq!(get(&board, dir.path())["failed"], failed);
        let clear = |name: &str| answer(&board, dir.path(), "clear", &json!({ "name": name }));
        clear("ahenk.service").unwrap();
        clear(r"mnt-a\x20b.mount").unwrap();
        assert_eq!(board.called("systemctl reset-failed -- ahenk.service"), 1);
        for bad in ["", "-a", ".a", "a b", "a;b", "*"] {
            assert_eq!(clear(bad).unwrap_err().code, "istek", "{bad}");
        }
        assert_eq!(board.called("reset-failed"), 2);
    }

    #[test]
    fn the_warmest_place_of_a_chip_counts() {
        let dir = tempfile::tempdir().unwrap();
        let chip = |n: &str| dir.path().join("class/hwmon").join(n);
        let processor = [
            ("name", "coretemp"),
            ("temp1_input", "48000"),
            ("temp1_crit", "100000"),
            ("temp2_input", "51500"),
            ("temp2_crit", "100000"),
            ("fan1_input", "90000"),
        ];
        put(&chip("hwmon0"), &processor);
        put(
            &chip("hwmon1"),
            &[("name", "acpitz"), ("temp1_input", "27800")],
        );
        put(
            &chip("hwmon2"),
            &[("name", "iwlwifi_1"), ("temp1_input", "")],
        );
        put(&chip("hwmon3"), &[("name", "asus")]);
        assert_eq!(
            heat(dir.path()),
            [
                json!({"chip": "coretemp", "now": 51, "most": 100}),
                json!({"chip": "acpitz", "now": 27, "most": null}),
            ]
        );
    }

    #[test]
    fn the_start_in_its_parts() {
        let times = "FirmwareTimestampMonotonic=18035917\nLoaderTimestampMonotonic=8479400\nUserspaceTimestampMonotonic=2638635\nFinishTimestampMonotonic=11958557";
        let blame = "1min 6.286s NetworkManager-wait-online.service\n       888ms tahtapilot-update.service\n        12us a.service\n";
        let board = Fake::default()
            .on("systemctl show", &[times])
            .on("blame", &[blame]);
        assert_eq!(
            start(&board),
            json!({
                "firmware": 9556, "loader": 8479, "kernel": 2638, "system": 9320,
                "slow": [
                    {"name": "NetworkManager-wait-online.service", "ms": 66286},
                    {"name": "tahtapilot-update.service", "ms": 888},
                    {"name": "a.service", "ms": 0},
                ],
            })
        );
        // Still starting.
        let early = Fake::default().on("systemctl show", &["FinishTimestampMonotonic=0"]);
        assert_eq!((start(&early), early.called("blame")), (Value::Null, 0));
        let odd = [
            ("2.5s", Some(2500)),
            ("1h 1min", Some(3_660_000)),
            ("x", None),
            ("3y", None),
        ];
        for (text, ms) in odd {
            assert_eq!(length(text), ms, "{text}");
        }
    }

    #[test]
    fn a_start_without_an_end_is_seen() {
        let all = r#"[{"index":-3,"boot_id":"a","first_entry":1000000,"last_entry":2000000},
            {"index":-2,"boot_id":"b","first_entry":3000000,"last_entry":4000000},
            {"index":-1,"boot_id":"c","first_entry":5000000,"last_entry":6000000},
            {"index":0,"boot_id":"d","first_entry":7000000,"last_entry":8000000}]"#;
        let ends = r#"{"_BOOT_ID":"a","MESSAGE":"System is powering down."}
            {"_BOOT_ID":"c","MESSAGE":"System is rebooting."}"#;
        let board = Fake::default().on("--list-boots", &[all]).on(ENDS, &[ends]);
        assert_eq!(
            boots(&board, BOOTS),
            [
                json!({"from": 7, "to": 8, "now": true, "end": null}),
                json!({"from": 5, "to": 6, "now": false, "end": "again"}),
                json!({"from": 3, "to": 4, "now": false, "end": null}),
                json!({"from": 1, "to": 2, "now": false, "end": "off"}),
            ]
        );
    }

    #[test]
    fn what_the_full_memory_cost() {
        let said = r#"{"__REALTIME_TIMESTAMP":"5000000","MESSAGE":"Out of memory: Killed process 12 (chrome) total-vm:1kB"}
            {"__REALTIME_TIMESTAMP":"9000000","MESSAGE":"Memory cgroup out of memory: Killed process 7 (soffice.bin) total-vm:1kB"}"#;
        let board = Fake::default().on("--dmesg", &[said]);
        assert_eq!(
            killed(&board),
            [
                json!({"name": "soffice.bin", "when": 9}),
                json!({"name": "chrome", "when": 5}),
            ]
        );
    }

    #[test]
    fn memory_modules_and_empty_places() {
        let said = "# dmidecode 3.4\n\nHandle 0x0028, DMI type 16, 23 bytes\nPhysical Memory Array\n\tUse: System Memory\n\n\
            Handle 0x0029, DMI type 17, 92 bytes\nMemory Device\n\tSize: 32 GB\n\tType: DDR4\n\tType Detail: Synchronous\n\tSpeed: 3200 MT/s\n\tManufacturer: Kimtigo\n\tConfigured Memory Speed: 2933 MT/s\n\tVolatile Size: 32 GB\n\n\
            Handle 0x002A, DMI type 17, 92 bytes\nMemory Device\n\tSize: No Module Installed\n\tType: Unknown\n\tSpeed: Unknown\n\tManufacturer: Not Specified\n";
        assert_eq!(
            memory(said),
            [
                json!({"size": "32 GB", "kind": "DDR4", "speed": "2933 MT/s", "maker": "Kimtigo"}),
                json!({"size": null, "kind": null, "speed": null, "maker": null}),
            ]
        );
    }

    #[test]
    fn plugged_in_without_the_hubs() {
        let dir = tempfile::tempdir().unwrap();
        let at = |n: &str| dir.path().join("bus/usb/devices").join(n);
        put(
            &at("3-7"),
            &[("product", "USB2.0 Hub"), ("bDeviceClass", "09")],
        );
        let receiver = [
            ("product", "USB Receiver"),
            ("manufacturer", "Logitech"),
            ("bDeviceClass", "00"),
        ];
        put(&at("3-7.4"), &receiver);
        // An interface, not a device.
        put(&at("3-7.4:1.0"), &[("bInterfaceClass", "03")]);
        assert_eq!(
            usb(dir.path()),
            [json!({"name": "USB Receiver", "maker": "Logitech"})]
        );
    }
}
