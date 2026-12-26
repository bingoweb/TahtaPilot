//! The board's disks and the sticks in it: how full, how healthy, what takes
//! the room; and a stick can be taken out safely or emptied (ADR 0030).

use std::time::Duration;

use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure, as_user, session};

const FIELDS: &str = "NAME,PATH,SIZE,FSTYPE,LABEL,UUID,MOUNTPOINTS,TYPE,TRAN,MODEL,SERIAL,\
                      RO,FSUSED,FSAVAIL,FSSIZE,PTTYPE";

/// A slow stick may still have much to write before it lets go.
const WRITES: Duration = Duration::from_mins(15);

pub fn answer(board: &impl Board, what: &str, with: &Value) -> Answer {
    match what {
        "get" => get(board),
        "usage" => usage(board, with),
        "eject" => {
            let (disk, _) = stick(board, with)?;
            release(board, &disk)?;
            let path = text(&disk, "path");
            board
                .run_for(WRITES, "udisksctl", &["power-off", "--block-device", path])
                .map(|_| Value::Null)
        }
        "mount" => {
            let (_, part) = stick(board, with)?;
            mount(board, text(&part, "path")).map(|_| Value::Null)
        }
        "format" => format(board, with),
        _ => Err(Failure::new("bilinmiyor", what)),
    }
}

fn text<'a>(of: &'a Value, key: &str) -> &'a str {
    of[key].as_str().unwrap_or_default()
}

fn mounts(of: &Value) -> Vec<&str> {
    let all = of["mountpoints"].as_array().into_iter().flatten();
    all.filter_map(Value::as_str).collect()
}

fn all(board: &impl Board) -> Result<Vec<Value>, Failure> {
    let said = board.run("lsblk", &["--json", "--bytes", "--output", FIELDS])?;
    let mut said: Value =
        serde_json::from_str(&said).map_err(|e| Failure::new("program", e.to_string()))?;
    let Value::Array(all) = said["blockdevices"].take() else {
        return Ok(Vec::new());
    };
    Ok(all.into_iter().filter(|d| d["type"] == "disk").collect())
}

/// A disk's parts; one without a table is its own.
fn parts(disk: &Value) -> Vec<Value> {
    disk["children"]
        .as_array()
        .cloned()
        .unwrap_or_else(|| vec![disk.clone()])
}

/// Only what is plugged in, never what the board runs from.
fn loose(disk: &Value) -> bool {
    text(disk, "tran") == "usb" && !needed(disk)
}

/// Something of the board is on it, however deep: an encrypted part, say.
fn needed(of: &Value) -> bool {
    mounts(of).iter().any(|at| !at.starts_with("/media/"))
        || of["children"].as_array().into_iter().flatten().any(needed)
}

/// As whoever is logged in: what root opens, only root may read.
fn mount(board: &impl Board, path: &str) -> Result<String, Failure> {
    match session(board) {
        Ok(who) => as_user(board, &who, &["gio", "mount", "--device", path]),
        Err(e) if e.late() => Err(e),
        Err(_) => board.run("udisksctl", &["mount", "--block-device", path]),
    }
}

fn get(board: &impl Board) -> Answer {
    let number = |v: &Value| v.as_u64().or_else(|| v.as_str()?.parse().ok());
    let disks = all(board)?.into_iter().filter_map(|disk| {
        let size = number(&disk["size"]).filter(|s| *s > 0)?;
        let path = text(&disk, "path");
        let loose = loose(&disk);
        let parts = parts(&disk);
        let parts = parts.iter().map(|p| {
            json!({
                "path": p["path"], "size": number(&p["size"]), "kind": p["fstype"],
                "name": p["label"], "uuid": p["uuid"], "at": mounts(p).first(),
                "used": number(&p["fsused"]), "free": number(&p["fsavail"]),
                "room": number(&p["fssize"]),
            })
        });
        Some(json!({
            "path": path, "size": size, "name": disk["model"], "serial": disk["serial"],
            "usb": text(&disk, "tran") == "usb", "loose": loose, "fixed": disk["ro"],
            "parts": parts.collect::<Vec<_>>(),
            "health": if loose { Value::Null } else { health(board, path) },
        }))
    });
    Ok(disks.collect())
}

/// What the disk says of itself; its bits of failure are no failure here.
fn health(board: &impl Board, path: &str) -> Value {
    let args = ["--json", "--health", "--attributes", path];
    let Ok(said) = serde_json::from_str::<Value>(&board.said("smartctl", &args)) else {
        return Value::Null;
    };
    let nvme = &said["nvme_smart_health_information_log"];
    if said["smart_status"]["passed"].is_null() {
        return Value::Null;
    }
    json!({
        "well": said["smart_status"]["passed"],
        "heat": said["temperature"]["current"],
        "hours": said["power_on_time"]["hours"],
        // Percent of what it was made for.
        "worn": nvme["percentage_used"],
        "errors": nvme["media_errors"],
    })
}

/// What is in a folder by size, on its own disk only.
fn usage(board: &impl Board, with: &Value) -> Answer {
    let path = with["path"].as_str().filter(|p| p.starts_with('/'));
    let path = path.ok_or_else(|| Failure::wrong("path"))?;
    let args = [
        "--one-file-system",
        "--all",
        "--max-depth=1",
        "--block-size=1",
        "--null",
        "--",
        path,
    ];
    // What may not be read, or went away meanwhile, makes it end with 1.
    let said = board.said_for(Duration::from_secs(90), "du", &args);
    let mut rows: Vec<(u64, &str)> = said
        .split('\0')
        .filter_map(|l| {
            let (size, name) = l.split_once('\t')?;
            Some((size.trim().parse().ok()?, name))
        })
        .collect();
    let own = path.trim_end_matches('/');
    let is_own = |name: &str| name.trim_end_matches('/') == own;
    let Some(total) = rows.iter().find(|(_, n)| is_own(n)).map(|r| r.0) else {
        return Err(Failure::new("olcum-uzun", path));
    };
    rows.retain(|(_, n)| !is_own(n));
    rows.sort_by_key(|(size, _)| std::cmp::Reverse(*size));
    let rows = rows.into_iter().take(60);
    let rows = rows.map(|(size, path)| {
        let folder = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir());
        json!({ "path": path, "size": size, "folder": folder })
    });
    Ok(json!({ "total": total, "rows": rows.collect::<Vec<_>>() }))
}

/// The disk and the part that was shown, if it is still that one.
fn stick(board: &impl Board, with: &Value) -> Result<(Value, Value), Failure> {
    for disk in all(board)? {
        for part in parts(&disk) {
            if part["path"] != with["path"] || with["path"].is_null() {
                continue;
            }
            if !loose(&disk) {
                return Err(Failure::new("gerekli", text(&part, "path")));
            }
            // Another may have been plugged in under the same name.
            if part["uuid"] != with["uuid"] || disk["serial"] != with["serial"] {
                return Err(Failure::new("degisti-disk", ""));
            }
            return Ok((disk, part));
        }
    }
    Err(Failure::new("yok", text(with, "path")))
}

fn release(board: &impl Board, disk: &Value) -> Result<(), Failure> {
    for part in parts(disk) {
        if !mounts(&part).is_empty() {
            let args = ["unmount", "--block-device", text(&part, "path")];
            board.run_for(WRITES, "udisksctl", &args).map_err(|e| {
                if e.detail.contains("busy") {
                    Failure::new("kullanimda", text(&part, "label"))
                } else {
                    e
                }
            })?;
        }
    }
    Ok(())
}

fn format(board: &impl Board, with: &Value) -> Answer {
    let label = with["name"].as_str().unwrap_or_default().trim();
    let plain = |c: char| c.is_ascii_alphanumeric() || " _-".contains(c);
    if label.is_empty() || label.len() > 11 || label.starts_with('-') || !label.chars().all(plain) {
        return Err(Failure::new("disk-adi", ""));
    }
    let (disk, part) = stick(board, with)?;
    if disk["ro"] == true {
        return Err(Failure::new("salt-okunur", ""));
    }
    let path = text(&part, "path");
    let (program, args): (&str, &[&str]) = match text(with, "kind") {
        "exfat" => ("mkfs.exfat", &["-L", label, path]),
        // Both want to be told when there is no partition table.
        "vfat" => ("mkfs.vfat", &["-I", "-F", "32", "-n", label, path]),
        "ntfs" => ("mkfs.ntfs", &["--quick", "--force", "--label", label, path]),
        _ => return Err(Failure::wrong("kind")),
    };
    release(board, &disk)?;
    board.run_for(WRITES, "wipefs", &["--all", path])?;
    board.run_for(WRITES, program, args)?;
    // Windows goes by the table's own word for it as well.
    let disk_path = text(&disk, "path");
    if let Some(number) = path.strip_prefix(disk_path).filter(|n| !n.is_empty()) {
        let kind = match (text(&disk, "pttype"), text(with, "kind")) {
            ("gpt", _) => "EBD0A0A2-B9E5-4433-87C0-68B6B72699C7",
            (_, "vfat") => "c",
            _ => "7",
        };
        let _ = board.run("sfdisk", &["--part-type", disk_path, number, kind]);
    }
    let _ = board.run("udevadm", &["settle", "--timeout=10"]);
    let _ = mount(board, path);
    Ok(Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    const DISKS: &str = r#"{"blockdevices":[
      {"name":"nvme0n1","path":"/dev/nvme0n1","size":990204461056,"fstype":null,"label":null,"uuid":null,"mountpoints":[null],"type":"disk","tran":"nvme","model":"SSD","serial":"N1","ro":false,"children":[
        {"name":"nvme0n1p2","path":"/dev/nvme0n1p2","size":990000000000,"fstype":"ext4","label":null,"uuid":"r","mountpoints":["/"],"type":"part","tran":"nvme","fsused":"61799321600","fsavail":"865162711040","fssize":"975173664768"}]},
      {"name":"sda","path":"/dev/sda","size":15500000000,"mountpoints":[null],"type":"disk","tran":"usb","model":"DataTraveler","serial":"S1","ro":false,"children":[
        {"name":"sda1","path":"/dev/sda1","size":15499000000,"fstype":"vfat","label":"DERS","uuid":"AAAA-1","mountpoints":["/media/ogretmen/DERS"],"type":"part","tran":null}]},
      {"name":"sdb","path":"/dev/sdb","size":500000000000,"mountpoints":[null],"type":"disk","tran":"usb","serial":"S2","ro":false,"children":[
        {"name":"sdb1","path":"/dev/sdb1","size":500000000000,"fstype":"ext4","uuid":"b","mountpoints":["/home"],"type":"part"}]},
      {"name":"sdc","path":"/dev/sdc","size":0,"mountpoints":[null],"type":"disk","tran":"usb","serial":"S3","ro":false},
      {"name":"sdd","path":"/dev/sdd","size":500000000000,"mountpoints":[null],"type":"disk","tran":"usb","serial":"S4","ro":false,"children":[
        {"name":"sdd1","path":"/dev/sdd1","size":500000000000,"fstype":"crypto_LUKS","uuid":"d","mountpoints":[null],"type":"part","children":[
          {"name":"ev","path":"/dev/mapper/ev","size":499000000000,"fstype":"ext4","uuid":"e","mountpoints":["/home"],"type":"crypt"}]}]},
      {"name":"loop0","path":"/dev/loop0","size":4096,"mountpoints":["/x"],"type":"loop"}]}"#;

    fn stick() -> Value {
        json!({"path": "/dev/sda1", "uuid": "AAAA-1", "serial": "S1", "name": "DERS 2", "kind": "exfat"})
    }

    #[test]
    fn disks_with_their_health_and_sticks() {
        let smart = r#"{"smart_status":{"passed":true},"temperature":{"current":41},"power_on_time":{"hours":812},"nvme_smart_health_information_log":{"percentage_used":1,"media_errors":0}}"#;
        let board = Fake::default()
            .on("lsblk", &[DISKS])
            .on("smartctl", &[smart]);
        let all = answer(&board, "get", &Value::Null).unwrap();
        assert_eq!(all.as_array().unwrap().len(), 4);
        // Under an encrypted part, two levels down.
        assert_eq!(all[3]["loose"], false);
        assert_eq!(
            all[0]["health"],
            json!({"well": true, "heat": 41, "hours": 812, "worn": 1, "errors": 0})
        );
        assert_eq!(
            (&all[0]["loose"], &all[0]["parts"][0]["used"]),
            (&json!(false), &json!(61_799_321_600_u64))
        );
        assert_eq!(
            (&all[1]["loose"], &all[1]["parts"][0]["at"]),
            (&json!(true), &json!("/media/ogretmen/DERS"))
        );
        // Something of the board is on it.
        assert_eq!(all[2]["loose"], false);
    }

    #[test]
    fn only_a_stick_is_emptied_and_only_the_one_that_was_shown() {
        let board = Fake::logged_in().on("lsblk", &[DISKS]);
        let with = |key: &str, value: &str| {
            let mut with = stick();
            with[key] = json!(value);
            with
        };
        for (with, code) in [
            (
                json!({"path": "/dev/nvme0n1p2", "uuid": "r", "serial": "N1", "name": "A", "kind": "exfat"}),
                "gerekli",
            ),
            (
                json!({"path": "/dev/sdb1", "uuid": "b", "serial": "S2", "name": "A", "kind": "exfat"}),
                "gerekli",
            ),
            (with("uuid", "BBBB-2"), "degisti-disk"),
            (with("serial", "S9"), "degisti-disk"),
            (with("path", "/dev/sdz1"), "yok"),
            (with("name", "-L"), "disk-adi"),
            (with("name", "ÇOK UZUN BİR AD"), "disk-adi"),
            (with("kind", "ext4"), "istek"),
        ] {
            assert_eq!(
                answer(&board, "format", &with).unwrap_err().code,
                code,
                "{with}"
            );
        }
        assert_eq!(
            board.called("mkfs") + board.called("wipefs") + board.called("unmount"),
            0
        );
        answer(&board, "format", &stick()).unwrap();
        assert_eq!(board.called("unmount --block-device /dev/sda1"), 1);
        assert_eq!(board.called("mkfs.exfat -L DERS 2 /dev/sda1"), 1);
        for slow in ["mkfs", "wipefs", "unmount"] {
            assert_eq!(board.limit(slow), WRITES, "{slow}");
        }
        assert_eq!(board.called("sfdisk --part-type /dev/sda 1 7"), 1);
        // For whoever is at the board, not for root.
        assert_eq!(board.called("runuser -u etapadmin"), 1);
        assert_eq!(board.called("gio mount --device /dev/sda1"), 1);
    }

    #[test]
    fn a_stick_in_use_stays() {
        let board = Fake::default()
            .on("lsblk", &[DISKS])
            .on("unmount", &["!target is busy"]);
        let what = ["eject", "format"].map(|w| answer(&board, w, &stick()).unwrap_err().code);
        assert_eq!(what, ["kullanimda"; 2]);
        assert_eq!(board.called("power-off") + board.called("mkfs"), 0);
    }

    #[test]
    fn what_takes_the_room() {
        let said = "5\t/var/a\0".to_owned() + "90\t/var/b\nc\0" + "95\t/var\0";
        let board = Fake::default().on("du", &[&said]);
        let all = answer(&board, "usage", &json!({"path": "/var/"})).unwrap();
        assert_eq!(
            (&all["total"], &all["rows"][0]["path"]),
            (&json!(95), &json!("/var/b\nc"))
        );
        assert_eq!(all["rows"].as_array().unwrap().len(), 2);
        // Cut off before the sum.
        let slow = Fake::default().on("du", &["5\t/var/a\0"]);
        assert_eq!(
            answer(&slow, "usage", &json!({"path": "/var"}))
                .unwrap_err()
                .code,
            "olcum-uzun"
        );
        assert_eq!(
            answer(&slow, "usage", &json!({"path": "var"}))
                .unwrap_err()
                .code,
            "istek"
        );
    }
}
