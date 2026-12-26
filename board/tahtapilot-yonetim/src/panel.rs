//! The screen itself, over the two wires every HDMI cable has for it
//! (DDC/CI): its light, its contrast and the level of its own loudspeaker.
//! Not every screen answers; then the dashboard does not offer it.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use i2cdev::{core::I2CDevice as _, linux::LinuxI2CDevice};
use serde_json::{Value, json};

use crate::board::{Answer, Board, Failure};

/// Where a screen listens, and what the standard names it in a checksum.
const ADDRESS: u16 = 0x37;
const TO: u8 = 0x6e;
const FROM: u8 = 0x50;
const HOST: u8 = 0x51;
/// The standard asks for 40 ms before an answer and 50 ms between requests.
const THINKS: Duration = Duration::from_millis(40);
/// For one that was silent: not every screen keeps to the standard.
const SLOWER: Duration = Duration::from_millis(60);
const RESTS: Duration = Duration::from_millis(50);
const TRIES: usize = 3;

pub type Reply = [u8; 11];

/// With the least a level may be: nobody is left with a dark screen.
const PARTS: [(&str, u8, u64); 3] = [
    ("brightness", 0x10, 5),
    ("contrast", 0x12, 20),
    ("volume", 0x62, 0),
];

/// Percentages; nothing for what the screen does not have.
pub fn read(board: &impl Board) -> Value {
    ready(board);
    let part = |code| get(board, code).map(|p| p.percent());
    let Some(light) = part(PARTS[0].1) else {
        return Value::Null;
    };
    json!({ "brightness": light, "contrast": part(PARTS[1].1), "volume": part(PARTS[2].1) })
}

/// Sets one part and answers with what the screen then says.
pub fn set(board: &impl Board, with: &Value) -> Answer {
    let code = PARTS.iter().find(|(name, ..)| with["part"] == *name);
    let (_, code, least) = code.ok_or_else(|| Failure::wrong("part"))?;
    let level = with["level"].as_u64();
    let level = level.filter(|l| (*least..=100).contains(l));
    let level = level.ok_or_else(|| Failure::wrong("level"))?;
    let silent = || Failure::new("ekran-yanitsiz", "");
    ready(board);
    let most = get(board, *code).ok_or_else(silent)?.most;
    let new = (u64::from(most) * level + 50) / 100;
    let new = u16::try_from(new).map_err(|_| Failure::wrong("level"))?;
    let [high, low] = new.to_be_bytes();
    board.panel(&frame(&[0x03, *code, high, low]), None)?;
    board.sleep(Duration::from_millis(150));
    Ok(json!(get(board, *code).ok_or_else(silent)?.percent()))
}

/// The kernel hands the wires out only when asked to.
fn ready(board: &impl Board) {
    let _ = board.run("modprobe", &["i2c-dev"]);
}

#[derive(Debug, PartialEq, Eq)]
struct Part {
    now: u16,
    most: u16,
}

impl Part {
    fn percent(&self) -> u32 {
        let (now, most) = (u32::from(self.now), u32::from(self.most));
        ((now * 100 + most / 2) / most).min(100)
    }
}

/// The wires carry noise now and then; the checksum tells.
fn get(board: &impl Board, code: u8) -> Option<Part> {
    (0..TRIES).find_map(|n| {
        if n > 0 {
            board.sleep(RESTS);
        }
        let wait = if n == 0 { THINKS } else { SLOWER };
        let reply = board.panel(&frame(&[0x01, code]), Some(wait)).ok()??;
        part(&reply, code)
    })
}

fn frame(message: &[u8]) -> Vec<u8> {
    let length = 0x80 | u8::try_from(message.len()).unwrap_or_default();
    let mut all = vec![HOST, length];
    all.extend(message);
    all.push(sum(TO, &all));
    all
}

fn sum(start: u8, bytes: &[u8]) -> u8 {
    bytes.iter().fold(start, |sum, b| sum ^ b)
}

fn part(reply: &Reply, code: u8) -> Option<Part> {
    let [said @ .., check] = reply;
    let [from, 0x88, 0x02, 0, of, _, m1, m0, n1, n0] = *said else {
        return None;
    };
    let most = u16::from_be_bytes([m1, m0]);
    let now = u16::from_be_bytes([n1, n0]);
    (from == TO && of == code && *check == sum(FROM, said) && most > 0)
        .then_some(Part { now, most })
}

/// One at a time: an answer belongs to the request before it. Until when the
/// screen rests after the last one.
static WIRES: Mutex<Option<Instant>> = Mutex::new(None);

/// Sends a frame to the real screen and reads its answer after that time.
pub fn talk(frame: &[u8], answers: Option<Duration>) -> Result<Option<Reply>, Failure> {
    let silent = |e: &dyn std::fmt::Display| Failure::new("ekran-yanitsiz", e.to_string());
    let bus = bus(Path::new("/sys/class/drm")).ok_or_else(|| silent(&"no screen"))?;
    let mut rests = WIRES.lock().map_err(|e| silent(&e))?;
    if let Some(until) = *rests {
        thread::sleep(until.saturating_duration_since(Instant::now()));
    }
    let mut wires = LinuxI2CDevice::new(&bus, ADDRESS).map_err(|e| silent(&e))?;
    let mut reply = Reply::default();
    let done = wires.write(frame).and_then(|()| {
        if let Some(wait) = answers {
            thread::sleep(wait);
            wires.read(&mut reply)?;
        }
        Ok(())
    });
    *rests = Some(Instant::now() + RESTS);
    done.map_err(|e| silent(&e))?;
    Ok(answers.map(|_| reply))
}

/// The wires of the first screen that is connected.
fn bus(drm: &Path) -> Option<PathBuf> {
    let mut ports: Vec<PathBuf> = fs::read_dir(drm)
        .ok()?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    ports.sort();
    ports.iter().find_map(|port| {
        let status = fs::read_to_string(port.join("status")).ok()?;
        if status.trim() != "connected" {
            return None;
        }
        let wires = fs::canonicalize(port.join("ddc")).ok()?;
        Some(Path::new("/dev").join(wires.file_name()?))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::tests::Fake;

    /// As the board of 2026-12-19 said it: 97 of 100.
    const LIGHT: Reply = [
        0x6e, 0x88, 0x02, 0x00, 0x10, 0x00, 0x00, 0x64, 0x00, 0x61, 0xa1,
    ];

    #[test]
    fn a_real_screens_words_are_understood() {
        assert_eq!(frame(&[0x01, 0x10]), [0x51, 0x82, 0x01, 0x10, 0xac]);
        let light = part(&LIGHT, 0x10).unwrap();
        assert_eq!(light, Part { now: 97, most: 100 });
        assert_eq!(light.percent(), 97);
        // Another part's answer, one with noise, and "I do not have that".
        assert_eq!(part(&LIGHT, 0x12), None);
        let mut noise = LIGHT;
        noise[9] = 0x60;
        assert_eq!(part(&noise, 0x10), None);
        let mut without = LIGHT;
        without[3] = 1;
        without[10] = sum(FROM, &without[..10]);
        assert_eq!(part(&without, 0x10), None);
        assert_eq!(
            Part {
                now: 128,
                most: 255
            }
            .percent(),
            50
        );
    }

    #[test]
    fn the_light_is_set_and_read_back() {
        let board = Fake::default().screen(&[None, Some(LIGHT)]);
        let with = json!({"part": "brightness", "level": 30});
        assert_eq!(set(&board, &with).unwrap(), 97);
        // 30 of 100, after one answer that did not come.
        let sent = board.called(&format!("panel {:?}", frame(&[3, 0x10, 0, 30])));
        assert_eq!(sent, 1);
        assert_eq!(*board.waits.lock().unwrap(), [THINKS, SLOWER, THINKS]);
        for with in [
            json!({"part": "x", "level": 3}),
            json!({"part": "volume", "level": 101}),
            json!({"part": "brightness", "level": 4}),
            json!({"part": "contrast", "level": 0}),
        ] {
            assert_eq!(set(&board, &with).unwrap_err().code, "istek");
        }
        assert_eq!(read(&Fake::default()), Value::Null);
    }

    #[cfg(unix)]
    #[test]
    fn the_connected_screens_wires_are_found() {
        let dir = tempfile::tempdir().unwrap();
        let wires = dir.path().join("i2c-4");
        fs::create_dir(&wires).unwrap();
        let drm = dir.path().join("drm");
        for (port, status) in [
            ("card0-DP-1", "disconnected\n"),
            ("card0-HDMI", "connected\n"),
        ] {
            fs::create_dir_all(drm.join(port)).unwrap();
            fs::write(drm.join(port).join("status"), status).unwrap();
            std::os::unix::fs::symlink(&wires, drm.join(port).join("ddc")).unwrap();
        }
        assert_eq!(bus(&drm).unwrap(), Path::new("/dev/i2c-4"));
    }
}
