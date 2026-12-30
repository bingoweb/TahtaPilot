//! The board's sound on this computer: what the board plays, never what its
//! microphones hear. `parec` records the board's output, `ffmpeg` packs it as
//! Opus, and an `ssh tahta` of its own carries it. Nothing is installed on
//! the board, and its own loudness does not change.

#[cfg(windows)]
use std::sync::atomic::{AtomicBool, Ordering};
use std::{
    collections::VecDeque,
    io::{self, Read},
    sync::{Arc, Mutex},
};

use ropus::{Channels, DecodeMode, Decoder};

use crate::{
    feed::{self, End, Source, Words},
    link::lock,
    rfb::bad,
};

pub const WORDS: Words = Words {
    name: "sound",
    opening: "Tahtanın sesi açılıyor.",
    lost: "Tahtanın sesi alınamıyor.",
    here: "Bu bilgisayarda ses çalınamıyor.",
    said: ("oturum-yok", "Tahtada açık oturum yok, ses alınamıyor."),
};

/// Sets `u` to the person whose session is on the board's screen, also while
/// the login screen is over it; others may be logged in behind it.
pub const SESSION: &str = r#"for s in $(loginctl show-seat seat0 -p ActiveSession --value) $(loginctl show-seat seat0 -p Sessions --value); do
  [ "$(loginctl show-session "$s" -p Class --value)" = user ] && u=$(loginctl show-session "$s" -p Name --value) && break
done"#;

/// The only way the board's sound is taken, here and in `record.rs`.
///
/// Without `stream.capture.sink` a recording whose output went away (a
/// television turned off) moves to the microphone. With it, it moves to the
/// output in use; measured on the board's `PipeWire` 0.3.65. Another sound
/// server would ignore it and record the microphone, so `REAL` comes first.
pub const PLAYED: &str = "parec --raw --format=s16le --rate=48000 --channels=2 --latency-msec=20 --property=stream.capture.sink=true";
pub const REAL: &str = "pactl info | grep -q PipeWire";

const ON_THE_BOARD: &str = r#"u=
SESSION
[ -n "$u" ] || { echo oturum-yok >&2; exit 3; }
export WAS="$u" ASK='s=$(loginctl show-seat seat0 -p ActiveSession --value)
  [ -z "$s" ] || [ "$(loginctl show-session "$s" -p Class --value)" != user ] || loginctl show-session "$s" -p Name --value'
FOLLOW
cd /; exec runuser -u "$u" -- env "XDG_RUNTIME_DIR=/run/user/$(id -u "$u")" sh -c '
REAL || { echo "not PipeWire" >&2; exit 4; }
sh -c "$WATCH" sh PLAYED |
ffmpeg -nostdin -hide_banner -loglevel error -probesize 32 -analyzeduration 0 -f s16le -ar 48000 -ac 2 -i - \
  -c:a libopus -b:a 96k -frame_duration 20 -f ogg -page_duration 20000 -flush_packets 1 -'"#;

const RATE: u32 = 48_000;
/// Samples of both ears in a millisecond.
const MS: usize = 96;
/// Collected before playing, against the network's unevenness.
const ENOUGH: usize = 300 * MS;
/// More than this is a delay nobody wants: the oldest is skipped.
const MOST: usize = 800 * MS;
/// The longest Opus packet.
const PACKET: usize = 120 * MS;

pub struct Sound;

/// It stays with the same person over a lock.
pub fn script() -> String {
    ON_THE_BOARD
        .replace("SESSION", SESSION)
        .replace("FOLLOW", feed::WATCH)
        .replace("REAL", REAL)
        .replace("PLAYED", PLAYED)
}

impl Source for Sound {
    fn script(&self) -> String {
        script()
    }

    fn play(&mut self, mut from: &mut dyn Read, started: &dyn Fn()) -> Result<!, End> {
        let mut decoder =
            Decoder::new(RATE, Channels::Stereo).map_err(|e| End::Here(format!("{e:?}")))?;
        let queue = Arc::new(Mutex::new(Queue::default()));
        let mut speaker = None;
        let mut first = true;
        let mut ogg = Ogg::default();
        let mut pcm = vec![0.0; PACKET];
        loop {
            for packet in ogg.page(&mut from)? {
                if packet.starts_with(b"OpusHead") || packet.starts_with(b"OpusTags") {
                    continue;
                }
                let n = decoder
                    .decode_float(&packet, &mut pcm, DecodeMode::Normal)
                    .map_err(|e| End::Board(format!("{e:?}")))?;
                lock(&queue).push(&pcm[..n * 2]);
                // Opened again when Windows took it away.
                if !speaker.as_ref().is_some_and(Speaker::works) {
                    speaker.take();
                    speaker = Some(Speaker::open(Arc::clone(&queue)).map_err(End::Here)?);
                }
                if std::mem::take(&mut first) {
                    started();
                }
            }
        }
    }
}

/// Reads packets out of Ogg pages. SSH has checked the bytes already, so the
/// pages' own checksum is left alone.
#[derive(Default)]
struct Ogg {
    /// The beginning of a packet that goes on in the next page.
    part: Vec<u8>,
}

impl Ogg {
    fn page(&mut self, from: &mut impl Read) -> io::Result<Vec<Vec<u8>>> {
        let mut head = [0; 27];
        from.read_exact(&mut head)?;
        if !head.starts_with(b"OggS") {
            return Err(bad("not an Ogg page"));
        }
        let mut sizes = vec![0; usize::from(head[26])];
        from.read_exact(&mut sizes)?;
        let mut packets = Vec::new();
        for size in sizes {
            let start = self.part.len();
            self.part.resize(start + usize::from(size), 0);
            from.read_exact(&mut self.part[start..])?;
            // A full piece means that the packet goes on.
            if size < 255 {
                packets.push(std::mem::take(&mut self.part));
            }
        }
        Ok(packets)
    }
}

/// Between the network and the speaker.
#[derive(Default)]
struct Queue {
    samples: VecDeque<f32>,
    flowing: bool,
}

impl Queue {
    fn push(&mut self, new: &[f32]) {
        self.samples.extend(new);
        if self.samples.len() > MOST {
            let late = self.samples.len() - ENOUGH;
            self.samples.drain(..late);
        }
    }

    /// Fills `out`, with silence where there is nothing to play.
    #[cfg_attr(
        not(any(windows, test)),
        expect(dead_code, reason = "only Windows plays it")
    )]
    fn pull(&mut self, out: &mut [f32]) {
        self.flowing |= self.samples.len() >= ENOUGH;
        let n = if self.flowing {
            out.len().min(self.samples.len())
        } else {
            0
        };
        for (to, sample) in out.iter_mut().zip(self.samples.drain(..n)) {
            *to = sample;
        }
        out[n..].fill(0.0);
        self.flowing &= n == out.len();
    }
}

#[cfg(windows)]
struct Speaker {
    _stream: cpal::Stream,
    broken: Arc<AtomicBool>,
}

#[cfg(windows)]
impl Speaker {
    /// Windows' own output; it converts to what the device wants.
    fn open(queue: Arc<Mutex<Queue>>) -> Result<Self, String> {
        use cpal::{
            ErrorKind,
            traits::{DeviceTrait as _, HostTrait as _, StreamTrait as _},
        };
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("no output device")?;
        let config = cpal::StreamConfig {
            channels: 2,
            sample_rate: RATE,
            buffer_size: cpal::BufferSize::Default,
        };
        let broken = Arc::new(AtomicBool::new(false));
        let failed = Arc::clone(&broken);
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| lock(&queue).pull(out),
                move |e: cpal::Error| {
                    if !matches!(e.kind(), ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                        failed.store(true, Ordering::Relaxed);
                    }
                },
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Self {
            _stream: stream,
            broken,
        })
    }

    fn works(&self) -> bool {
        !self.broken.load(Ordering::Relaxed)
    }
}

/// The program is used on Windows; elsewhere it only has to build.
#[cfg(not(windows))]
struct Speaker;

#[cfg(not(windows))]
impl Speaker {
    fn open(_: Arc<Mutex<Queue>>) -> Result<Self, String> {
        Err("only on Windows".to_owned())
    }

    #[expect(clippy::unused_self, reason = "as on Windows")]
    const fn works(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    fn page(sizes: &[u8], body: &[u8]) -> Vec<u8> {
        let mut page = b"OggS".to_vec();
        page.resize(26, 0);
        page.push(u8::try_from(sizes.len()).unwrap());
        page.extend(sizes);
        page.extend(body);
        page
    }

    #[test]
    fn packets_are_put_together_across_pages() {
        let mut all = page(&[2, 255], &[&[7; 2][..], &[8; 255]].concat());
        all.extend(page(&[3], &[8; 3]));
        all.extend(page(&[255, 0], &[9; 255]));
        let (mut ogg, mut from) = (Ogg::default(), &all[..]);
        assert_eq!(ogg.page(&mut from).unwrap(), [vec![7; 2]]);
        assert_eq!(ogg.page(&mut from).unwrap(), [vec![8; 258]]);
        assert_eq!(ogg.page(&mut from).unwrap(), [vec![9; 255]]);
        assert!(ogg.page(&mut from).is_err());
        assert!(ogg.page(&mut &[0; 40][..]).is_err());
    }

    /// A decoder slower than the sound itself falls further and further
    /// behind (measured with another crate, 2026-12-19).
    #[test]
    fn decoding_is_much_faster_than_the_sound() {
        let mut encoder =
            ropus::Encoder::builder(RATE, Channels::Stereo, ropus::Application::Audio)
                .build()
                .unwrap();
        let mut decoder = Decoder::new(RATE, Channels::Stereo).unwrap();
        let (mut seed, mut packet) = (1_u32, [0; 4000]);
        let mut pcm = vec![0.0; PACKET];
        let mut spent = Duration::ZERO;
        for _ in 0..50 {
            let noise: Vec<i16> = (0..20 * MS)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 19) as i16
                })
                .collect();
            let n = encoder.encode(&noise, &mut packet).unwrap();
            let begun = Instant::now();
            let frames = decoder.decode_float(&packet[..n], &mut pcm, DecodeMode::Normal);
            spent += begun.elapsed();
            assert_eq!(frames, Ok(10 * MS));
        }
        assert!(spent < Duration::from_millis(500), "{spent:?}");
    }

    /// The people in the classroom are never listened to.
    #[test]
    fn only_what_the_board_plays_is_taken() {
        let script = Sound.script();
        assert_eq!(script.matches("parec").count(), 1);
        assert!(script.contains("--property=stream.capture.sink=true |"));
        assert!(script.find("grep -q PipeWire || {") < script.find("parec"));
        for word in ["--device", " -d ", "MONITOR", "SOURCE", "SESSION\n"] {
            assert!(!script.contains(word), "{word}");
        }
    }

    #[test]
    fn playing_waits_until_there_is_enough() {
        let mut q = Queue::default();
        let all = |out: &[f32], n: f32| out.iter().all(|s| (s - n).abs() < 1e-6);
        let mut out = [9.0; 4 * MS];
        q.push(&vec![0.5; ENOUGH - 1]);
        q.pull(&mut out);
        assert!(all(&out, 0.0));
        q.push(&[0.5]);
        q.pull(&mut out);
        assert!(all(&out, 0.5));
        // Run dry, it collects again instead of crackling.
        q.samples.truncate(MS);
        q.pull(&mut out);
        assert!(all(&out[..MS], 0.5) && all(&out[MS..], 0.0));
        q.push(&[0.5; 4 * MS]);
        q.pull(&mut out);
        assert!(all(&out, 0.0));
    }

    #[test]
    fn a_burst_does_not_leave_a_delay() {
        let mut q = Queue::default();
        q.push(&vec![0.1; MOST]);
        assert_eq!(q.samples.len(), MOST);
        q.push(&[0.9; 2]);
        assert_eq!(q.samples.len(), ENOUGH);
        assert_eq!(q.samples.back(), Some(&0.9));
    }
}
