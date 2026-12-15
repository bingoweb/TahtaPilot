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

/// 32-bit `ZPixmap` (B, G, R, unused) to packed RGB.
///
/// # Errors
/// When the data does not hold exactly `width` × `height` pixels.
pub fn bgrx_to_rgb(raw: &[u8], width: u16, height: u16) -> Result<Vec<u8>, &'static str> {
    let pixels = usize::from(width) * usize::from(height);
    if raw.len() != pixels * 4 {
        return Err("capture_failed");
    }
    let mut rgb = Vec::with_capacity(pixels * 3);
    for p in raw.as_chunks::<4>().0 {
        rgb.extend_from_slice(&[p[2], p[1], p[0]]);
    }
    Ok(rgb)
}

/// Averages boxes of pixels down to at most `max_width` wide, keeping the
/// aspect ratio.
///
/// # Errors
/// An empty picture or data that does not match its size.
pub fn box_scale_rgb(
    rgb: &[u8],
    width: u16,
    height: u16,
    max_width: u16,
) -> Result<(Vec<u8>, u16, u16), &'static str> {
    if width == 0
        || height == 0
        || max_width == 0
        || rgb.len() != usize::from(width) * usize::from(height) * 3
    {
        return Err("capture_failed");
    }
    let out_w = width.min(max_width);
    let out_h = if out_w == width {
        height
    } else {
        let h = (u32::from(height) * u32::from(out_w) + u32::from(width) / 2) / u32::from(width);
        u16::try_from(h.max(1)).map_err(|_| "capture_failed")?
    };
    if (out_w, out_h) == (width, height) {
        return Ok((rgb.to_vec(), width, height));
    }
    let (w, h, dw, dh) = (
        usize::from(width),
        usize::from(height),
        usize::from(out_w),
        usize::from(out_h),
    );
    let mut scaled = Vec::with_capacity(dw * dh * 3);
    for y in 0..dh {
        let y0 = y * h / dh;
        let y1 = ((y + 1) * h / dh).max(y0 + 1);
        for x in 0..dw {
            let x0 = x * w / dw;
            let x1 = ((x + 1) * w / dw).max(x0 + 1);
            let mut totals = [0u64; 3];
            for sy in y0..y1 {
                let row = &rgb[(sy * w + x0) * 3..(sy * w + x1) * 3];
                for p in row.as_chunks::<3>().0 {
                    for (t, c) in totals.iter_mut().zip(p) {
                        *t += u64::from(*c);
                    }
                }
            }
            let count = ((y1 - y0) * (x1 - x0)) as u64;
            for sum in totals {
                scaled.push(u8::try_from(sum / count).map_err(|_| "capture_failed")?);
            }
        }
    }
    Ok((scaled, out_w, out_h))
}

/// Scales and encodes a picture for `purpose`, lowering the quality until
/// it fits.
///
/// # Errors
/// `capture_failed` when even the lowest quality does not fit.
pub fn encode(rgb: &[u8], width: u16, height: u16, purpose: Purpose) -> Result<Jpeg, &'static str> {
    let (pixels, width, height) = box_scale_rgb(rgb, width, height, purpose.max_width())?;
    for quality in purpose.qualities() {
        let mut bytes = Vec::new();
        jpeg_encoder::Encoder::new(&mut bytes, *quality)
            .encode(&pixels, width, height, jpeg_encoder::ColorType::Rgb)
            .map_err(|_| "capture_failed")?;
        if bytes.len() <= purpose.max_bytes() {
            return Ok(Jpeg {
                bytes,
                width,
                height,
            });
        }
    }
    Err("capture_failed")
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
        let data = [10, 20, 30, 255, 40, 50, 60, 0];
        assert_eq!(
            bgrx_to_rgb(&data, 2, 1).unwrap(),
            vec![30, 20, 10, 60, 50, 40]
        );
        assert!(bgrx_to_rgb(&data[..7], 2, 1).is_err());
        let src = [
            10, 20, 30, 10, 20, 30, 20, 30, 40, 20, 30, 40, //
            30, 40, 50, 30, 40, 50, 40, 50, 60, 40, 50, 60,
        ];
        let (pixels, width, height) = box_scale_rgb(&src, 4, 2, 2).unwrap();
        assert_eq!((width, height), (2, 1));
        assert_eq!(pixels, vec![20, 30, 40, 30, 40, 50]);
        let (_, width, height) = box_scale_rgb(&src, 4, 2, 1920).unwrap();
        assert_eq!((width, height), (4, 2));
    }

    #[test]
    fn a_board_screen_becomes_a_small_frame() {
        let (w, h) = (3840u16, 2160u16);
        let rgb: Vec<u8> = (0..usize::from(w) * usize::from(h) * 3)
            .map(|i| u8::try_from((i / 3 % 3840) * 255 / 3840).unwrap())
            .collect();
        let frame = encode(&rgb, w, h, Purpose::Frame).unwrap();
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
