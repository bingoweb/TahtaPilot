//! Screen pictures in memory (ADR 0020 §7): X11 pixels to RGB, a box
//! scale, JPEG, and lab chunks. Nothing is written to disk.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use tp_protocol::agent::{MAX_CHUNK_CHARS, MAX_FRAME_BYTES, MAX_SHOT_BYTES};

/// What a picture is for: size and quality follow from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// A phone frame or a lab live frame: 960 px wide, ≈ 20 KB.
    Frame,
    /// A lab screenshot: 1920 px wide.
    Shot,
}

impl Purpose {
    #[must_use]
    pub fn max_width(self) -> u16 {
        match self {
            Self::Frame => 960,
            Self::Shot => 1920,
        }
    }

    /// Qualities tried in turn until the picture fits.
    #[must_use]
    pub fn qualities(self) -> &'static [u8] {
        match self {
            Self::Frame => &[60, 40, 25],
            Self::Shot => &[85, 65, 45],
        }
    }

    #[must_use]
    pub fn max_bytes(self) -> usize {
        match self {
            Self::Frame => MAX_FRAME_BYTES,
            Self::Shot => MAX_SHOT_BYTES,
        }
    }
}

/// An encoded picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jpeg {
    pub bytes: Vec<u8>,
    pub width: u16,
    pub height: u16,
}

/// Takes the screen strip by strip (32-bit `ZPixmap` rows: B, G, R, unused)
/// and averages boxes of pixels down to a picture of at most the given
/// width, keeping the aspect ratio. Only the small picture stays in memory.
pub struct Scaler {
    width: usize,
    height: usize,
    out_width: u16,
    out_height: u16,
    /// The first source column of every output column, and the end.
    columns: Vec<usize>,
    /// Channel sums of the output row being filled.
    sums: Vec<u32>,
    /// Source rows taken so far, and how many of them are in `sums`.
    taken: usize,
    summed: usize,
    rgb: Vec<u8>,
}

impl Scaler {
    /// # Errors
    /// An empty screen or picture.
    pub fn new(width: u16, height: u16, max_width: u16) -> Result<Self, &'static str> {
        if width == 0 || height == 0 || max_width == 0 {
            return Err("capture_failed");
        }
        let out_width = width.min(max_width);
        let scaled =
            (u32::from(height) * u32::from(out_width) + u32::from(width) / 2) / u32::from(width);
        let out_height = u16::try_from(scaled.max(1)).map_err(|_| "capture_failed")?;
        let (w, dw) = (usize::from(width), usize::from(out_width));
        Ok(Self {
            width: w,
            height: usize::from(height),
            out_width,
            out_height,
            columns: (0..=dw).map(|x| x * w / dw).collect(),
            sums: vec![0; dw * 3],
            taken: 0,
            summed: 0,
            rgb: Vec::with_capacity(dw * usize::from(out_height) * 3),
        })
    }

    /// Adds whole rows, top to bottom.
    ///
    /// # Errors
    /// Data that is not whole rows, or more rows than the screen has.
    pub fn push(&mut self, strip: &[u8]) -> Result<(), &'static str> {
        let row_bytes = self.width * 4;
        if !strip.len().is_multiple_of(row_bytes)
            || self.taken + strip.len() / row_bytes > self.height
        {
            return Err("capture_failed");
        }
        for row in strip.chunks_exact(row_bytes) {
            let pixels = row.as_chunks::<4>().0;
            for (sums, ends) in self
                .sums
                .as_chunks_mut::<3>()
                .0
                .iter_mut()
                .zip(self.columns.windows(2))
            {
                for p in &pixels[ends[0]..ends[1]] {
                    sums[0] += u32::from(p[2]);
                    sums[1] += u32::from(p[1]);
                    sums[2] += u32::from(p[0]);
                }
            }
            self.taken += 1;
            self.summed += 1;
            let done = self.rgb.len() / self.sums.len();
            if self.taken == (done + 1) * self.height / usize::from(self.out_height) {
                self.finish_row()?;
            }
        }
        Ok(())
    }

    fn finish_row(&mut self) -> Result<(), &'static str> {
        for (sums, ends) in self
            .sums
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .zip(self.columns.windows(2))
        {
            let count =
                u32::try_from((ends[1] - ends[0]) * self.summed).map_err(|_| "capture_failed")?;
            for sum in sums {
                self.rgb
                    .push(u8::try_from(*sum / count).map_err(|_| "capture_failed")?);
                *sum = 0;
            }
        }
        self.summed = 0;
        Ok(())
    }

    /// Encodes the finished picture, lowering the quality until it fits.
    ///
    /// # Errors
    /// `capture_failed` when rows are missing or even the lowest quality
    /// does not fit.
    pub fn encode(&self, purpose: Purpose) -> Result<Jpeg, &'static str> {
        if self.taken != self.height {
            return Err("capture_failed");
        }
        for quality in purpose.qualities() {
            let mut bytes = Vec::new();
            jpeg_encoder::Encoder::new(&mut bytes, *quality)
                .encode(
                    &self.rgb,
                    self.out_width,
                    self.out_height,
                    jpeg_encoder::ColorType::Rgb,
                )
                .map_err(|_| "capture_failed")?;
            if bytes.len() <= purpose.max_bytes() {
                return Ok(Jpeg {
                    bytes,
                    width: self.out_width,
                    height: self.out_height,
                });
            }
        }
        Err("capture_failed")
    }
}

/// Standard base64 chunks of at most [`MAX_CHUNK_CHARS`] for `lab-shot`.
#[must_use]
pub fn chunks(bytes: &[u8]) -> Vec<String> {
    const RAW: usize = MAX_CHUNK_CHARS / 4 * 3;
    bytes
        .chunks(RAW)
        .map(|part| STANDARD.encode(part))
        .collect()
}

#[must_use]
pub fn base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_convert_and_scale() {
        // Two rows of four B, G, R, unused pixels.
        let screen = [
            30, 20, 10, 0, 30, 20, 10, 9, 40, 30, 20, 0, 40, 30, 20, 0, //
            50, 40, 30, 0, 50, 40, 30, 0, 60, 50, 40, 0, 60, 50, 40, 0,
        ];
        let mut half = Scaler::new(4, 2, 2).unwrap();
        half.push(&screen[..16]).unwrap();
        assert!(half.encode(Purpose::Frame).is_err(), "a row is missing");
        half.push(&screen[16..]).unwrap();
        assert_eq!((half.out_width, half.out_height), (2, 1));
        assert_eq!(half.rgb, [20, 30, 40, 30, 40, 50]);
        assert!(
            half.push(&screen[..16]).is_err(),
            "more rows than the screen"
        );
        let mut whole = Scaler::new(4, 2, 1920).unwrap();
        whole.push(&screen).unwrap();
        assert_eq!((whole.out_width, whole.out_height), (4, 2));
        assert_eq!(whole.rgb[..6], [10, 20, 30, 10, 20, 30]);
        assert!(Scaler::new(4, 2, 2).unwrap().push(&screen[..15]).is_err());
        assert!(Scaler::new(0, 2, 2).is_err());
    }

    /// The boxes of an uneven scale still cover every source row and column.
    #[test]
    fn an_uneven_scale_loses_no_pixel() {
        let (w, h) = (1366u16, 768u16);
        let mut picture = Scaler::new(w, h, 960).unwrap();
        let row = vec![200; usize::from(w) * 4];
        for _ in 0..h {
            picture.push(&row).unwrap();
        }
        assert_eq!((picture.out_width, picture.out_height), (960, 540));
        assert_eq!(picture.rgb.len(), 960 * 540 * 3);
        assert!(picture.rgb.iter().all(|c| *c == 200));
    }

    #[test]
    fn a_board_screen_becomes_a_small_frame() {
        let (w, h) = (3840u16, 2160u16);
        let row: Vec<u8> = (0..usize::from(w) * 4)
            .map(|i| u8::try_from((i / 4) * 255 / 3840).unwrap())
            .collect();
        let mut picture = Scaler::new(w, h, Purpose::Frame.max_width()).unwrap();
        for _ in 0..h {
            picture.push(&row).unwrap();
        }
        let frame = picture.encode(Purpose::Frame).unwrap();
        assert_eq!((frame.width, frame.height), (960, 540));
        assert!(frame.bytes.len() <= MAX_FRAME_BYTES);
        assert_eq!(&frame.bytes[..2], &[0xFF, 0xD8]);
    }

    #[test]
    fn chunks_fit_the_line_limit() {
        let bytes: Vec<u8> = (0..251).cycle().take(100_000).collect();
        let parts = chunks(&bytes);
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|p| p.len() <= MAX_CHUNK_CHARS));
        assert_eq!(parts[0].len(), MAX_CHUNK_CHARS);
        let joined: Vec<u8> = parts
            .iter()
            .flat_map(|p| STANDARD.decode(p).unwrap())
            .collect();
        assert_eq!(joined, bytes);
    }
}
