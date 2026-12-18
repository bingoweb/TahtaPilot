//! The Tight encoding: a solid colour, a JPEG, or zlib data that is plain,
//! indexed by a palette, or predicted from its neighbours ("gradient").

use std::io::{self, Read};

use flate2::{Decompress, FlushDecompress, Status};
use zune_jpeg::{
    JpegDecoder,
    zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions},
};

use crate::rfb::{bad, bytes};

/// Data shorter than this is sent without zlib.
const PLAIN_LIMIT: usize = 12;

pub struct Decoder {
    /// The four zlib streams live as long as the connection.
    zlib: [Decompress; 4],
    packed: Vec<u8>,
    data: Vec<u8>,
}

fn rgb([r, g, b]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

/// One to three bytes, seven bits each, the last one eight.
fn length(from: &mut impl Read) -> io::Result<usize> {
    let mut n = 0;
    for shift in [0, 7, 14] {
        let [b] = bytes(from)?;
        if shift == 14 {
            return Ok(n | usize::from(b) << 14);
        }
        n |= usize::from(b & 0x7F) << shift;
        if b & 0x80 == 0 {
            break;
        }
    }
    Ok(n)
}

impl Decoder {
    pub fn new() -> Self {
        Self {
            zlib: std::array::from_fn(|_| Decompress::new(true)),
            packed: Vec::new(),
            data: Vec::new(),
        }
    }

    /// Fills `to` (`w * h` pixels) from one Tight rectangle.
    pub fn decode(
        &mut self,
        from: &mut impl Read,
        w: usize,
        h: usize,
        to: &mut [u32],
    ) -> io::Result<()> {
        let [control] = bytes(from)?;
        for (i, stream) in self.zlib.iter_mut().enumerate() {
            if control & (1 << i) != 0 {
                stream.reset(true);
            }
        }
        match control >> 4 {
            8 => to.fill(rgb(bytes(from)?)),
            9 => self.jpeg(from, w, h, to)?,
            kind @ 0..=7 => {
                let stream = usize::from(kind & 3);
                let filter = if kind & 4 == 0 {
                    0
                } else {
                    bytes::<1>(from)?[0]
                };
                match filter {
                    0 => {
                        self.inflate(from, stream, w * h * 3)?;
                        for (px, c) in to.iter_mut().zip(self.data.as_chunks::<3>().0) {
                            *px = rgb(*c);
                        }
                    }
                    1 => self.palette(from, stream, w, h, to)?,
                    2 => {
                        self.inflate(from, stream, w * h * 3)?;
                        gradient(&self.data, w, to);
                    }
                    other => return Err(bad(format!("Tight filter {other}"))),
                }
            }
            other => return Err(bad(format!("Tight kind {other}"))),
        }
        Ok(())
    }

    fn palette(
        &mut self,
        from: &mut impl Read,
        stream: usize,
        w: usize,
        h: usize,
        to: &mut [u32],
    ) -> io::Result<()> {
        let [n] = bytes(from)?;
        // An index past the end shows black, it does not end the session.
        let mut colours = [0_u32; 256];
        for c in &mut colours[..=usize::from(n)] {
            *c = rgb(bytes(from)?);
        }
        if n > 1 {
            self.inflate(from, stream, w * h)?;
            for (px, i) in to.iter_mut().zip(&self.data) {
                *px = colours[usize::from(*i)];
            }
        } else {
            let stride = w.div_ceil(8);
            self.inflate(from, stream, stride * h)?;
            for (line, bits) in to.chunks_exact_mut(w).zip(self.data.chunks_exact(stride)) {
                for (i, px) in line.iter_mut().enumerate() {
                    *px = colours[usize::from(bits[i / 8] >> (7 - i % 8) & 1)];
                }
            }
        }
        Ok(())
    }

    /// Reads `size` bytes of rectangle data into `self.data`.
    fn inflate(&mut self, from: &mut impl Read, stream: usize, size: usize) -> io::Result<()> {
        self.data.clear();
        self.data.resize(size, 0);
        if size < PLAIN_LIMIT {
            return from.read_exact(&mut self.data);
        }
        let n = length(from)?;
        self.packed.resize(n, 0);
        from.read_exact(&mut self.packed)?;
        let zlib = &mut self.zlib[stream];
        let (mut read, mut written) = (0, 0);
        while written < size {
            let (before_in, before_out) = (zlib.total_in(), zlib.total_out());
            let status = zlib
                .decompress(
                    &self.packed[read..],
                    &mut self.data[written..],
                    FlushDecompress::Sync,
                )
                .map_err(|e| bad(format!("zlib: {e}")))?;
            let took = usize::try_from(zlib.total_in() - before_in).unwrap_or(0);
            let gave = usize::try_from(zlib.total_out() - before_out).unwrap_or(0);
            read += took;
            written += gave;
            if written < size && (status == Status::StreamEnd || took + gave == 0) {
                return Err(bad("zlib data too short"));
            }
        }
        // The sync marker after the last byte still belongs to this stream.
        while read < self.packed.len() {
            let before = zlib.total_in();
            let mut rest = [0; 16];
            zlib.decompress(&self.packed[read..], &mut rest, FlushDecompress::Sync)
                .map_err(|e| bad(format!("zlib: {e}")))?;
            let took = usize::try_from(zlib.total_in() - before).unwrap_or(0);
            if took == 0 {
                break;
            }
            read += took;
        }
        Ok(())
    }

    fn jpeg(&mut self, from: &mut impl Read, w: usize, h: usize, to: &mut [u32]) -> io::Result<()> {
        let n = length(from)?;
        self.packed.resize(n, 0);
        from.read_exact(&mut self.packed)?;
        let options = DecoderOptions::default()
            .set_max_width(w)
            .set_max_height(h)
            .jpeg_set_out_colorspace(ColorSpace::RGB);
        let mut decoder = JpegDecoder::new_with_options(ZCursor::new(&self.packed), options);
        let picture = decoder.decode().map_err(|e| bad(format!("JPEG: {e:?}")))?;
        if decoder.dimensions() != Some((w, h)) || picture.len() != w * h * 3 {
            return Err(bad("JPEG of another size"));
        }
        for (px, c) in to.iter_mut().zip(picture.as_chunks::<3>().0) {
            *px = rgb(*c);
        }
        Ok(())
    }
}

/// Each channel holds the difference to left + above - above left, clamped.
fn gradient(data: &[u8], w: usize, to: &mut [u32]) {
    let mut above = vec![[0_u8; 3]; w];
    for (line, out) in data.chunks_exact(w * 3).zip(to.chunks_exact_mut(w)) {
        let mut left = [0_u8; 3];
        let mut above_left = [0_u8; 3];
        for ((diff, up), px) in line.as_chunks::<3>().0.iter().zip(&mut above).zip(out) {
            let mut c = [0_u8; 3];
            for i in 0..3 {
                let guess = i16::from(left[i]) + i16::from(up[i]) - i16::from(above_left[i]);
                let guess = u8::try_from(guess.clamp(0, 255)).unwrap_or(0);
                c[i] = guess.wrapping_add(diff[i]);
            }
            above_left = *up;
            *up = c;
            left = c;
            *px = rgb(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use flate2::{Compress, Compression, FlushCompress};

    use super::*;

    /// One persistent stream, as the server keeps it, with the length prefix.
    struct Packer(Compress);

    impl Packer {
        fn new() -> Self {
            Self(Compress::new(Compression::default(), true))
        }
        fn pack(&mut self, data: &[u8]) -> Vec<u8> {
            let mut out = Vec::with_capacity(data.len() + 256);
            self.0
                .compress_vec(data, &mut out, FlushCompress::Sync)
                .unwrap();
            let n = out.len();
            let mut b = Vec::new();
            for shift in [0, 7, 14] {
                let more = shift < 14 && n >> (shift + 7) != 0;
                let bits = u8::try_from(n >> shift & if shift == 14 { 0xFF } else { 0x7F });
                b.push(bits.unwrap() | if more { 0x80 } else { 0 });
                if !more {
                    break;
                }
            }
            b.extend(out);
            b
        }
    }

    fn decode(d: &mut Decoder, b: &[u8], w: usize, h: usize) -> io::Result<Vec<u32>> {
        let mut px = vec![0; w * h];
        let mut from = b;
        d.decode(&mut from, w, h, &mut px)?;
        assert!(from.is_empty(), "every byte is read");
        Ok(px)
    }

    #[test]
    fn solid_and_short_data() {
        let mut d = Decoder::new();
        let px = decode(&mut d, &[0x80, 1, 2, 3], 2, 2).unwrap();
        assert_eq!(px, [0x0001_0203; 4]);
        // Three pixels are nine bytes: too short for zlib.
        let px = decode(&mut d, &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], 3, 1).unwrap();
        assert_eq!(px, [0x0001_0203, 0x0004_0506, 0x0007_0809]);
    }

    #[test]
    fn streams_continue_until_they_are_reset() {
        let mut d = Decoder::new();
        let mut p = Packer::new();
        let data: Vec<u8> = (0..=255).cycle().take(64 * 64 * 3).collect();
        for _ in 0..3 {
            let mut b = vec![0x10]; // stream 1, no filter
            b.extend(p.pack(&data));
            let px = decode(&mut d, &b, 64, 64).unwrap();
            assert_eq!(px[0], 0x0000_0102);
            assert_eq!(px[1], 0x0003_0405);
        }
        // A fresh server stream needs the reset bit of stream 1.
        let packed = Packer::new().pack(&data);
        let without = [&[0x10], packed.as_slice()].concat();
        assert!(decode(&mut d, &without, 64, 64).is_err());
        let with = [&[0x12], packed.as_slice()].concat();
        assert_eq!(decode(&mut d, &with, 64, 64).unwrap()[1], 0x0003_0405);
    }

    #[test]
    fn palettes() {
        let mut d = Decoder::new();
        // Two colours, one bit a pixel, rows padded to bytes; short.
        let b = [0x40, 1, 1, 0, 0, 0, 9, 9, 9, 0b0100_0000, 0b1010_0000];
        let px = decode(&mut d, &b, 3, 2).unwrap();
        assert_eq!(px, [0, 0x0009_0909, 0, 0x0009_0909, 0, 0x0009_0909]);
        // Three colours, a byte a pixel, zlib.
        let mut b = vec![0x40, 1, 2, 1, 1, 1, 2, 2, 2, 3, 3, 3];
        let index: Vec<u8> = (0..16).map(|i| i % 3).collect();
        b.extend(Packer::new().pack(&index));
        let px = decode(&mut d, &b, 16, 1).unwrap();
        assert_eq!(
            px[..4],
            [0x0001_0101, 0x0002_0202, 0x0003_0303, 0x0001_0101]
        );
    }

    #[test]
    fn gradients() {
        let mut d = Decoder::new();
        let want: Vec<[u8; 3]> = (0..24_u8).map(|i| [i * 7, 200 - i, i ^ 0x55]).collect();
        let (w, h) = (6, 4);
        let at = |x: isize, y: isize, c: usize| {
            if x < 0 || y < 0 {
                0
            } else {
                i16::from(want[y.cast_unsigned() * w + x.cast_unsigned()][c])
            }
        };
        let mut data = Vec::new();
        for y in 0..h {
            for x in 0..w.cast_signed() {
                for c in 0..3 {
                    let guess =
                        (at(x - 1, y, c) + at(x, y - 1, c) - at(x - 1, y - 1, c)).clamp(0, 255);
                    data.push(u8::try_from((at(x, y, c) - guess).rem_euclid(256)).unwrap());
                }
            }
        }
        let mut b = vec![0x40, 2];
        b.extend(Packer::new().pack(&data));
        let px = decode(&mut d, &b, w, h.cast_unsigned()).unwrap();
        assert_eq!(px, want.iter().map(|c| rgb(*c)).collect::<Vec<_>>());
    }

    #[test]
    fn damaged_data_is_an_error() {
        let mut d = Decoder::new();
        assert!(decode(&mut d, &[0xA0], 1, 1).is_err());
        assert!(decode(&mut d, &[0x40, 3, 0, 0, 0], 1, 1).is_err());
        let mut short = vec![0];
        short.extend(Packer::new().pack(&[0; 30]));
        assert!(decode(&mut d, &short, 20, 1).is_err());
        assert!(decode(&mut d, &[0x90, 3, 1, 2, 3], 1, 1).is_err());
    }
}
