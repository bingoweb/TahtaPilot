//! Makes one MP4 file out of a recording's pieces, which are the board's FLV
//! streams as they came. The pictures (H.264) and the sound (AAC) are copied
//! as they are; only the order and the lists around them are new. Every
//! Windows program plays the result, and it can be searched from the start.

use std::{
    fs::File,
    io::{self, BufReader, Read, Seek as _, SeekFrom, Write},
    path::PathBuf,
};

use crate::{log, rfb::bad};

/// Samples of the sound in a second, and in one AAC frame.
const RATE: i64 = 48_000;
const FRAME: i64 = 1024;
/// A silent AAC-LC frame in stereo.
const SILENCE: [u8; 6] = [0x21, 0x10, 0x04, 0x60, 0x8C, 0x1C];
/// The last picture of a piece is shown this long.
const PICTURE_MS: u32 = 33;
/// The pictures and the sound take turns in the file this often.
const TURN_MS: u64 = 1000;

/// Bytes in one of the pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    piece: usize,
    at: u64,
    size: u32,
}

#[derive(Debug, PartialEq, Eq)]
struct Picture {
    place: Place,
    ms: u32,
    key: bool,
    /// Which of the parameter sets it needs.
    set: usize,
}

/// What goes into the file.
#[derive(Debug, Default)]
struct Film {
    pictures: Vec<Picture>,
    sets: Vec<Vec<u8>>,
    /// Nothing means silence.
    sound: Vec<Option<Place>>,
    sound_set: Vec<u8>,
    /// How long the pictures last.
    ms: u64,
}

/// Samples of one track that lie together.
struct Chunk {
    sound: bool,
    from: usize,
    to: usize,
    set: usize,
}

/// One piece, read once from the start to the end.
#[derive(Default)]
struct Piece {
    pictures: Vec<(u32, bool, Place)>,
    set: Vec<u8>,
    sound: Vec<(u32, Place)>,
    sound_set: Vec<u8>,
}

/// How much of a file has the board's sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sound {
    Whole,
    Partly,
    None,
}

/// Less than this does not count as missing: the sound may begin or end a
/// moment before the pictures.
const MISSED_MS: u64 = 5000;

/// Writes the file; nothing is written when there is no picture.
pub fn join(
    pieces: &[PathBuf],
    size: (u16, u16),
    to: &mut impl Write,
) -> io::Result<Option<Sound>> {
    let mut film = Film::default();
    for (i, path) in pieces.iter().enumerate() {
        film.add(read_piece(i, File::open(path)?)?);
    }
    if film.pictures.is_empty() {
        return Ok(None);
    }
    let chunks = film.chunks();
    let head = boxed(
        *b"ftyp",
        &[b"isom", &512_u32.to_be_bytes(), b"isomiso2avc1mp41"],
    );
    let length = film.moov(&chunks, size, 0).len();
    let start = (head.len() + length + 16) as u64;
    to.write_all(&head)?;
    to.write_all(&film.moov(&chunks, size, start))?;
    let bytes: u64 = chunks.iter().map(|c| film.length(c)).sum();
    // With a long size, for files over 4 GB.
    to.write_all(&[0, 0, 0, 1])?;
    to.write_all(b"mdat")?;
    to.write_all(&(bytes + 16).to_be_bytes())?;
    let mut source = Source::new(pieces);
    for chunk in &chunks {
        for i in chunk.from..chunk.to {
            match film.place(chunk.sound, i) {
                Some(place) => to.write_all(source.get(place)?)?,
                None => to.write_all(&SILENCE)?,
            }
        }
    }
    Ok(Some(film.heard()))
}

/// A piece may end in the middle of anything: the connection was cut there.
fn read_piece(piece: usize, file: File) -> io::Result<Piece> {
    let length = file.metadata()?.len();
    let mut from = BufReader::with_capacity(256 * 1024, file);
    let mut found = Piece::default();
    let mut head = [0; 13];
    if length < 13 {
        return Ok(found);
    }
    from.read_exact(&mut head)?;
    if !head.starts_with(b"FLV") {
        // Whatever it is, the other pieces are not lost with it.
        log::write(&format!("piece {piece} of a recording is not FLV"));
        return Ok(found);
    }
    let mut at = 13;
    while at + 11 <= length {
        let mut tag = [0; 11];
        from.read_exact(&mut tag)?;
        let [kind, a, b, c, t1, t2, t3, t0, ..] = tag;
        let size = u32::from_be_bytes([0, a, b, c]);
        let time = u32::from_be_bytes([t0, t1, t2, t3]);
        // The size of the tag comes once more behind it.
        let next = at + 15 + u64::from(size);
        if next > length {
            break;
        }
        let front = match kind {
            9 => 5,
            8 => 2,
            _ => 0,
        };
        let mut first = [0; 5];
        if front > 0 && size > front {
            let first = &mut first[..front as usize];
            from.read_exact(first)?;
            let what = first[1];
            let place = Place {
                piece,
                at: at + 11 + u64::from(front),
                size: size - front,
            };
            match (kind, what) {
                (9, 0) => found.set = take(&mut from, place.size)?,
                (8, 0) => found.sound_set = take(&mut from, place.size)?,
                (9, 1) => found.pictures.push((time, first[0] >> 4 == 1, place)),
                (8, 1) => found.sound.push((time, place)),
                _ => {}
            }
        }
        let read = from.stream_position()?;
        from.seek_relative(next.cast_signed() - read.cast_signed())?;
        at = next;
    }
    // Nothing can be shown before the first whole picture.
    let key = found.pictures.iter().position(|(_, key, _)| *key);
    found.pictures.drain(..key.unwrap_or(found.pictures.len()));
    if found.set.is_empty() {
        found.pictures.clear();
    }
    Ok(found)
}

fn take(from: &mut impl Read, size: u32) -> io::Result<Vec<u8>> {
    let mut all = vec![0; size as usize];
    from.read_exact(&mut all)?;
    Ok(all)
}

impl Film {
    fn add(&mut self, piece: Piece) {
        let Some((begun, ..)) = piece.pictures.first().copied() else {
            return;
        };
        let set = self.sets.iter().position(|s| *s == piece.set);
        let set = set.unwrap_or_else(|| {
            self.sets.push(piece.set);
            self.sets.len() - 1
        });
        let start = self.ms;
        let times = piece.pictures.iter().map(|p| p.0);
        let nexts = times.skip(1).map(Some).chain([None]);
        for ((time, key, place), next) in piece.pictures.iter().zip(nexts) {
            let ms = next.map_or(PICTURE_MS, |next| next.saturating_sub(*time).max(1));
            self.ms += u64::from(ms);
            self.pictures.push(Picture {
                place: *place,
                ms,
                key: *key,
                set,
            });
        }
        if piece.sound_set.is_empty() {
            return;
        }
        self.sound_set = piece.sound_set;
        for (time, place) in piece.sound {
            // Where it belongs, in samples from the start of the film.
            let ms = start.cast_signed() + i64::from(time) - i64::from(begun);
            let wanted = ms * RATE / 1000;
            if wanted + FRAME <= start.cast_signed() * RATE / 1000
                || wanted >= self.ms.cast_signed() * RATE / 1000
            {
                continue;
            }
            // The times are whole milliseconds, so a little is no gap.
            if wanted > self.sounded() + 2 * FRAME {
                while wanted >= self.sounded() + FRAME {
                    self.sound.push(None);
                }
            }
            if wanted + 2 * FRAME >= self.sounded() {
                self.sound.push(Some(place));
            }
        }
    }

    fn heard(&self) -> Sound {
        let frames = self.sound.iter().flatten().count() as u64;
        let ms = frames * FRAME.cast_unsigned() * 1000 / RATE.cast_unsigned();
        match ms {
            0 => Sound::None,
            _ if ms + MISSED_MS < self.ms => Sound::Partly,
            _ => Sound::Whole,
        }
    }

    /// How many samples the sound has.
    fn sounded(&self) -> i64 {
        self.sound.len().cast_signed() as i64 * FRAME
    }

    fn place(&self, sound: bool, i: usize) -> Option<Place> {
        if sound {
            self.sound[i]
        } else {
            Some(self.pictures[i].place)
        }
    }

    fn size(&self, sound: bool, i: usize) -> u32 {
        self.place(sound, i)
            .map_or(number(SILENCE.len() as u64), |place| place.size)
    }

    fn length(&self, chunk: &Chunk) -> u64 {
        (chunk.from..chunk.to)
            .map(|i| u64::from(self.size(chunk.sound, i)))
            .sum()
    }

    fn chunks(&self) -> Vec<Chunk> {
        let mut chunks = Vec::new();
        let (mut shown, mut heard, mut ms, mut until) = (0, 0, 0, 0);
        while shown < self.pictures.len() || heard < self.sound.len() {
            until += TURN_MS;
            while shown < self.pictures.len() && ms < until {
                let (from, set) = (shown, self.pictures[shown].set);
                while let Some(p) = self.pictures.get(shown)
                    && p.set == set
                    && ms < until
                {
                    ms += u64::from(p.ms);
                    shown += 1;
                }
                chunks.push(Chunk {
                    sound: false,
                    from,
                    to: shown,
                    set,
                });
            }
            let end = (until * RATE.cast_unsigned() / 1000).div_ceil(FRAME.cast_unsigned());
            let end = usize::try_from(end).unwrap_or(usize::MAX);
            let end = end.min(self.sound.len());
            if heard < end {
                chunks.push(Chunk {
                    sound: true,
                    from: heard,
                    to: end,
                    set: 0,
                });
                heard = end;
            }
        }
        chunks
    }

    /// The lists in front of the pictures and the sound; `start` is where
    /// those begin, and the length does not depend on it.
    fn moov(&self, chunks: &[Chunk], size: (u16, u16), start: u64) -> Vec<u8> {
        let mut at = start;
        let mut places = [Vec::new(), Vec::new()];
        for chunk in chunks {
            places[usize::from(chunk.sound)].push((chunk, at));
            at += self.length(chunk);
        }
        let ms = number(self.ms);
        let mvhd = boxed(
            *b"mvhd",
            &[
                &words(&[0, 0, 0, 1000, ms, 0x1_0000, 0x0100_0000, 0, 0]),
                &matrix(),
                &words(&[0, 0, 0, 0, 0, 0, 3]),
            ],
        );
        let (w, h) = (u32::from(size.0) << 16, u32::from(size.1) << 16);
        let pictures = trak(1, ms, (w, h), 0, &self.picture_track(&places[0], size));
        let sound = if self.sound.is_empty() {
            Vec::new()
        } else {
            trak(2, ms, (0, 0), 0x0100_0000, &self.sound_track(&places[1]))
        };
        boxed(*b"moov", &[&mvhd, &pictures, &sound])
    }

    fn picture_track(&self, chunks: &[(&Chunk, u64)], (w, h): (u16, u16)) -> Vec<u8> {
        let entries: Vec<u8> = self
            .sets
            .iter()
            .flat_map(|set| {
                let mut entry = vec![0, 0, 0, 0, 0, 0, 0, 1];
                entry.extend([0; 16]);
                entry.extend(w.to_be_bytes());
                entry.extend(h.to_be_bytes());
                // 72 points an inch, one picture in a sample.
                entry.extend(words(&[0x48_0000, 0x48_0000, 0]));
                entry.extend([0, 1]);
                entry.extend([0; 32]);
                entry.extend([0, 24, 0xFF, 0xFF]);
                // BT.709 with video levels, as `video.rs` asks for it.
                let colour = boxed(*b"colr", &[b"nclx", &[0, 1, 0, 1, 0, 1, 0]]);
                boxed(*b"avc1", &[&entry, &boxed(*b"avcC", &[set]), &colour])
            })
            .collect();
        let keys = self.pictures.iter().zip(1..).filter(|(p, _)| p.key);
        let keys: Vec<u32> = keys.map(|(_, n)| n).collect();
        let lists = self.lists(
            false,
            &(self.sets.len(), entries),
            self.pictures.iter().map(|p| p.ms),
            chunks,
            &counted(*b"stss", keys.len(), &keys),
        );
        let kind = boxed(*b"vmhd", &[&words(&[1, 0, 0])]);
        mdia((1000, number(self.ms)), *b"vide", &kind, &lists)
    }

    fn sound_track(&self, chunks: &[(&Chunk, u64)]) -> Vec<u8> {
        let mut entry = vec![0, 0, 0, 0, 0, 0, 0, 1];
        entry.extend([0; 8]);
        // Two channels of 16 bits.
        entry.extend([0, 2, 0, 16, 0, 0, 0, 0]);
        entry.extend(words(&[48_000 << 16]));
        // ISO/IEC 14496-1: AAC, and how the decoder is set up.
        let set = described(5, &[&self.sound_set]);
        let decoder = described(4, &[&[0x40, 0x15, 0, 0, 0], &words(&[128_000; 2]), &set]);
        let stream = described(3, &[&[0, 2, 0], &decoder, &described(6, &[&[2]])]);
        let esds = boxed(*b"esds", &[&[0; 4], &stream]);
        let entry = boxed(*b"mp4a", &[&entry, &esds]);
        let frame = number(FRAME.cast_unsigned());
        let times = self.sound.iter().map(|_| frame);
        let lists = self.lists(true, &(1, entry), times, chunks, &[]);
        let length = number(self.sounded().cast_unsigned());
        let kind = boxed(*b"smhd", &[&[0; 8]]);
        mdia((48_000, length), *b"soun", &kind, &lists)
    }

    fn lists(
        &self,
        sound: bool,
        (count, entries): &(usize, Vec<u8>),
        times: impl Iterator<Item = u32>,
        chunks: &[(&Chunk, u64)],
        more: &[u8],
    ) -> Vec<u8> {
        let count = number(*count as u64);
        let stsd = boxed(*b"stsd", &[&words(&[0, count]), entries]);
        let mut runs: Vec<[u32; 2]> = Vec::new();
        for time in times {
            match runs.last_mut() {
                Some([n, same]) if *same == time => *n += 1,
                _ => runs.push([1, time]),
            }
        }
        let mut groups: Vec<[u32; 3]> = Vec::new();
        for ((chunk, _), n) in chunks.iter().zip(1..) {
            let held = number((chunk.to - chunk.from) as u64);
            let set = number(chunk.set as u64) + 1;
            if groups.last().is_none_or(|g| g[1..] != [held, set]) {
                groups.push([n, held, set]);
            }
        }
        let all = if sound {
            self.sound.len()
        } else {
            self.pictures.len()
        };
        let sizes: Vec<u32> = (0..all).map(|i| self.size(sound, i)).collect();
        let sizes_head = words(&[0, 0, number(all as u64)]);
        let places = chunks.iter().flat_map(|(_, at)| at.to_be_bytes());
        boxed(
            *b"stbl",
            &[
                &stsd,
                &counted(*b"stts", runs.len(), runs.as_flattened()),
                more,
                &counted(*b"stsc", groups.len(), groups.as_flattened()),
                &boxed(*b"stsz", &[&sizes_head, &words(&sizes)]),
                &boxed(
                    *b"co64",
                    &[
                        &words(&[0, number(chunks.len() as u64)]),
                        &places.collect::<Vec<u8>>(),
                    ],
                ),
            ],
        )
    }
}

/// Reads samples out of the pieces, a large part at a time.
struct Source<'a> {
    pieces: &'a [PathBuf],
    open: Option<(usize, File)>,
    start: u64,
    held: Vec<u8>,
}

impl<'a> Source<'a> {
    const PART: u64 = 8 << 20;
    /// The sound lies a little before the pictures just copied.
    const BACK: u64 = 2 << 20;

    const fn new(pieces: &'a [PathBuf]) -> Self {
        Self {
            pieces,
            open: None,
            start: 0,
            held: Vec::new(),
        }
    }

    fn get(&mut self, place: Place) -> io::Result<&[u8]> {
        let end = place.at + u64::from(place.size);
        let same = self.open.as_ref().is_some_and(|(p, _)| *p == place.piece);
        if !same || place.at < self.start || end > self.start + self.held.len() as u64 {
            if !same {
                self.open = Some((place.piece, File::open(&self.pieces[place.piece])?));
            }
            let Some((_, file)) = &mut self.open else {
                return Err(bad("no piece"));
            };
            self.start = place.at.saturating_sub(Self::BACK);
            file.seek(SeekFrom::Start(self.start))?;
            self.held.clear();
            let part = Self::PART.max(end - self.start);
            file.take(part).read_to_end(&mut self.held)?;
        }
        let from = usize::try_from(place.at - self.start).unwrap_or(usize::MAX);
        self.held
            .get(from..from.saturating_add(place.size as usize))
            .ok_or_else(|| bad("a short piece"))
    }
}

fn number(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn words(all: &[u32]) -> Vec<u8> {
    all.iter().flat_map(|n| n.to_be_bytes()).collect()
}

/// A box of ISO/IEC 14496-12.
fn boxed(kind: [u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut all = words(&[number(body.len() as u64 + 8)]);
    all.extend(kind);
    all.extend(body);
    all
}

/// A box with a list, the number of its entries in front.
fn counted(kind: [u8; 4], entries: usize, list: &[u32]) -> Vec<u8> {
    boxed(kind, &[&words(&[0, number(entries as u64)]), &words(list)])
}

/// A descriptor of ISO/IEC 14496-1; all of them here are short.
fn described(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let mut all = vec![kind, u8::try_from(body.len()).unwrap_or(0x7F)];
    all.extend(body);
    all
}

/// Neither turned nor scaled.
fn matrix() -> Vec<u8> {
    words(&[0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000])
}

fn trak(id: u32, ms: u32, (w, h): (u32, u32), volume: u32, mdia: &[u8]) -> Vec<u8> {
    let tkhd = boxed(
        *b"tkhd",
        &[
            // Used, and part of the film.
            &words(&[3, 0, 0, id, 0, ms, 0, 0, 0, volume]),
            &matrix(),
            &words(&[w, h]),
        ],
    );
    boxed(*b"trak", &[&tkhd, mdia])
}

fn mdia((scale, length): (u32, u32), kind: [u8; 4], head: &[u8], lists: &[u8]) -> Vec<u8> {
    // The language is not told ("und").
    let mdhd = boxed(*b"mdhd", &[&words(&[0, 0, 0, scale, length, 0x55C4_0000])]);
    let hdlr = boxed(
        *b"hdlr",
        &[&words(&[0, 0]), &kind, &words(&[0, 0, 0]), b"TahtaPilot\0"],
    );
    let here = boxed(*b"url ", &[&words(&[1])]);
    let dinf = boxed(*b"dinf", &[&boxed(*b"dref", &[&words(&[0, 1]), &here])]);
    let minf = boxed(*b"minf", &[head, &dinf, lists]);
    boxed(*b"mdia", &[&mdhd, &hdlr, &minf])
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A recording's piece: pictures at these times, the first one a key
    /// picture, and sound at those.
    pub fn piece(pictures: &[u32], sound: &[u32]) -> Vec<u8> {
        let tag = |kind: u8, time: u32, body: &[u8]| {
            let (size, t) = (number(body.len() as u64).to_be_bytes(), time.to_be_bytes());
            let head = [kind, size[1], size[2], size[3], t[1], t[2], t[3], t[0]];
            [&head[..], &[0; 3], body, &[0; 4]].concat()
        };
        let mut all = b"FLV\x01\x05\0\0\0\x09\0\0\0\0".to_vec();
        all.extend(tag(18, 0, b"onMetaData"));
        all.extend(tag(9, 0, b"\x17\0\0\0\0SET"));
        if !sound.is_empty() {
            all.extend(tag(8, 0, b"\xAF\0\x11\x90"));
        }
        let mut tags: Vec<(u32, Vec<u8>)> = Vec::new();
        for (i, time) in pictures.iter().enumerate() {
            let kind = if i == 0 { 0x17 } else { 0x27 };
            let name = format!("P{time}.");
            let body = [&[kind, 1, 0, 0, 0][..], name.as_bytes()].concat();
            tags.push((*time, tag(9, *time, &body)));
        }
        for time in sound {
            let body = [&b"\xAF\x01"[..], format!("s{time}.").as_bytes()].concat();
            tags.push((*time, tag(8, *time, &body)));
        }
        tags.sort_by_key(|t| t.0);
        all.extend(tags.into_iter().flat_map(|t| t.1));
        all
    }

    struct Files(PathBuf, Vec<PathBuf>);

    impl Files {
        fn new(name: &str, pieces: &[Vec<u8>]) -> Self {
            let folder = std::env::temp_dir().join(format!("tahta-ekran-mp4-{name}"));
            std::fs::create_dir_all(&folder).unwrap();
            let paths = pieces.iter().zip(0..).map(|(piece, i)| {
                let path = folder.join(format!("{i}.flv"));
                std::fs::write(&path, piece).unwrap();
                path
            });
            let paths = paths.collect();
            Self(folder, paths)
        }

        fn film(&self) -> Film {
            let mut film = Film::default();
            for (i, path) in self.1.iter().enumerate() {
                film.add(read_piece(i, File::open(path).unwrap()).unwrap());
            }
            film
        }
    }

    impl Drop for Files {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// The body of the first box of this kind, wherever it lies.
    fn find(all: &[u8], kind: [u8; 4]) -> &[u8] {
        let at = all.windows(4).position(|w| w == kind).unwrap();
        let size = u32::from_be_bytes(all[at - 4..at].try_into().unwrap());
        &all[at + 4..at - 4 + size as usize]
    }

    #[test]
    fn the_lists_point_at_the_pictures_and_the_sound() {
        let sound: Vec<u32> = (0..70).map(|n| n * 64 / 3).collect();
        let files = Files::new("liste", &[piece(&[0, 33, 1000], &sound)]);
        let mut all = Vec::new();
        let heard = join(&files.1, (1920, 1080), &mut all).unwrap();
        assert_eq!(heard, Some(Sound::Whole));
        assert_eq!(&all[4..8], b"ftyp");
        let places = find(&all, *b"co64");
        let place = |n: usize| {
            let at = u64::from_be_bytes(places[8 + n * 8..][..8].try_into().unwrap());
            &all[usize::try_from(at).unwrap()..]
        };
        assert_eq!(u32::from_be_bytes(places[4..8].try_into().unwrap()), 2);
        assert!(place(0).starts_with(b"P0.P33."));
        assert!(place(1).starts_with(b"P1000."));
        // Two pictures of other lengths, then the last one's own.
        assert_eq!(find(&all, *b"stts")[4..], words(&[3, 1, 33, 1, 967, 1, 33]));
        assert_eq!(find(&all, *b"stss")[4..], words(&[1, 1]));
        // The sound's lists come after the pictures'.
        let at = all.windows(4).position(|w| w == b"mp4a").unwrap();
        let places = find(&all[at..], *b"co64");
        let at = u64::from_be_bytes(places[8..16].try_into().unwrap());
        assert!(all[usize::try_from(at).unwrap()..].starts_with(b"s0.s21.s42."));
        assert_eq!(all.len() as u64, {
            let at = all.windows(4).position(|w| w == b"mdat").unwrap();
            at as u64 - 4 + u64::from_be_bytes(all[at + 4..at + 12].try_into().unwrap())
        });
    }

    #[test]
    fn a_cut_piece_gives_what_is_whole() {
        let mut cut = piece(&[0, 33, 66], &[]);
        cut.truncate(cut.len() - 5);
        let files = Files::new("kesik", &[cut, b"FLV".to_vec(), Vec::new()]);
        let film = files.film();
        assert_eq!((film.pictures.len(), film.ms), (2, 66));
        let files = Files::new("bos", &[piece(&[], &[0, 21])]);
        let mut all = Vec::new();
        assert_eq!(join(&files.1, (1920, 1080), &mut all).unwrap(), None);
        assert_eq!(all, b"");
    }

    #[test]
    fn a_strange_piece_costs_only_itself() {
        let pieces = [b"Permission denied\n".to_vec(), piece(&[0, 33], &[])];
        let files = Files::new("yabanci", &pieces);
        assert_eq!(files.film().pictures.len(), 2);
    }

    #[test]
    fn missing_sound_is_noticed() {
        let pictures: Vec<u32> = (0..400).map(|n| n * 33).collect();
        let sound: Vec<u32> = (0..600).map(|n| n * 64 / 3).collect();
        let heard =
            |name, sound: &[u32]| Files::new(name, &[piece(&pictures, sound)]).film().heard();
        assert_eq!(heard("tam", &sound), Sound::Whole);
        assert_eq!(heard("yarim", &sound[..200]), Sound::Partly);
        assert_eq!(heard("yok", &[]), Sound::None);
    }

    /// Another rate can bring other parameters.
    #[test]
    fn each_picture_keeps_its_parameters() {
        let one = piece(&[0, 33], &[]);
        let mut two = one.clone();
        let at = two.windows(3).position(|w| w == b"SET").unwrap();
        two[at..at + 3].copy_from_slice(b"TWO");
        let files = Files::new("ayar", &[one.clone(), two, one]);
        let mut all = Vec::new();
        join(&files.1, (1920, 1080), &mut all).unwrap();
        assert_eq!(find(&all, *b"stsd")[4..8], words(&[2]));
        assert!(all.windows(7).any(|w| w == b"avcCSET") && all.windows(7).any(|w| w == b"avcCTWO"));
        // From this chunk on: so many pictures with these parameters.
        assert_eq!(
            find(&all, *b"stsc")[4..],
            words(&[3, 1, 2, 1, 2, 2, 2, 3, 2, 1])
        );
    }

    /// Every piece's clock starts anew, its sound before its pictures.
    #[test]
    fn sound_and_picture_stay_together_across_pieces() {
        let pictures: Vec<u32> = (0..60).map(|n| 500 + n * 33).collect();
        let sound: Vec<u32> = (0..140).map(|n| n * 64 / 3).collect();
        let one = piece(&pictures, &sound);
        // The second one has no sound for a while.
        let late: Vec<u32> = sound.iter().copied().filter(|t| *t > 1500).collect();
        let files = Files::new("ses", &[one.clone(), piece(&pictures, &late), one]);
        let film = files.film();
        assert_eq!(film.ms, 3 * 60 * 33);
        assert_eq!(film.sets.len(), 1);
        let heard = film.sounded() * 1000 / RATE;
        assert!((heard - film.ms.cast_signed()).abs() < 50, "{heard}");
        assert!(film.sound.iter().any(Option::is_none));
        for start in [0, 2 * 60 * 33] {
            let i = usize::try_from(i64::from(start) * RATE / 1000 / FRAME).unwrap() + 3;
            let place = film.sound[i].unwrap();
            let mut source = Source::new(&files.1);
            let name = String::from_utf8(source.get(place).unwrap().to_vec()).unwrap();
            let time: i64 = name[1..name.len() - 1].parse().unwrap();
            let ms = i64::try_from(i).unwrap() * FRAME * 1000 / RATE;
            let off = (ms - i64::from(start)) - (time - 500);
            assert!(off.abs() <= 45, "{start}: {off}");
        }
    }
}
