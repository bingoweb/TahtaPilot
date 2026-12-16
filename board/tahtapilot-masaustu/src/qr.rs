//! The pairing QR as a PNG: the notification server shows no images (Step
//! 5.1), so the board's image viewer opens it (ADR 0020 §6). The code sits
//! on the formal pairing poster (ADR 0022): `assets/baglan-afis.png`
//! is rendered once from `assets/baglan-afis.html`, and the modules are
//! drawn into its white card here.

use qrcode::{Color, EcLevel, QrCode};
use std::sync::LazyLock;

/// The poster, 1600x900 RGB, with an empty white card for the code.
const POSTER: &[u8] = include_bytes!("../assets/baglan-afis.png");
/// The white card's top left corner and side on the poster, in pixels.
const CARD_X: usize = 920;
const CARD_Y: usize = 150;
const CARD_SIDE: usize = 600;
/// Light modules around the code, as the QR standard asks.
const QUIET: usize = 4;
/// The dark modules: the poster's night colour, dark enough for any camera.
const INK: [u8; 3] = [0x0E, 0x2E, 0x50];

/// The poster as raw RGB rows and its width and height.
/// RGB pixels with the width and height.
type Rgb = (Vec<u8>, usize, usize);

/// The poster decoded once; each code paints onto a copy.
static POSTER_RGB: LazyLock<Result<Rgb, String>> = LazyLock::new(poster);

fn poster() -> Result<Rgb, String> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(POSTER))
        .read_info()
        .map_err(|e| e.to_string())?;
    let mut rgb = vec![0; reader.output_buffer_size().ok_or("poster too large")?];
    let info = reader.next_frame(&mut rgb).map_err(|e| e.to_string())?;
    if info.color_type != png::ColorType::Rgb || info.bit_depth != png::BitDepth::Eight {
        return Err("poster is not 8-bit RGB".into());
    }
    rgb.truncate(info.buffer_size());
    Ok((rgb, info.width as usize, info.height as usize))
}

/// The pairing poster with `text` as a QR code in its card, as a PNG.
///
/// # Errors
/// When `text` is too long for a QR code, too dense for the card at 8 px a
/// module, or the PNG cannot be read or written.
pub fn png(text: &str) -> Result<Vec<u8>, String> {
    let code = QrCode::with_error_correction_level(text, EcLevel::M).map_err(|e| e.to_string())?;
    let modules = code.width();
    let colors = code.to_colors();
    let span = modules + 2 * QUIET;
    let scale = CARD_SIDE / span;
    if scale < 8 {
        return Err("the code is too dense for the poster".into());
    }
    let (mut rgb, width, height) = POSTER_RGB.clone()?;
    let side = span * scale;
    let left = CARD_X + (CARD_SIDE - side) / 2;
    let top = CARD_Y + (CARD_SIDE - side) / 2;
    let mut paint = |x0: usize, y0: usize, size: usize, color: [u8; 3]| {
        for y in y0..y0 + size {
            for x in x0..x0 + size {
                rgb[(y * width + x) * 3..(y * width + x) * 3 + 3].copy_from_slice(&color);
            }
        }
    };
    paint(left, top, side, [0xFF; 3]);
    for (i, color) in colors.iter().enumerate() {
        if *color == Color::Dark {
            let (mx, my) = (i % modules + QUIET, i / modules + QUIET);
            paint(left + mx * scale, top + my * scale, scale, INK);
        }
    }
    let mut out = Vec::new();
    let w32 = u32::try_from(width).map_err(|e| e.to_string())?;
    let h32 = u32::try_from(height).map_err(|e| e.to_string())?;
    let mut encoder = png::Encoder::new(&mut out, w32, h32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
    writer.finish().map_err(|e| e.to_string())?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(bytes: Vec<u8>) -> (Vec<u8>, usize, usize) {
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut buf = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut buf).unwrap();
        (buf, info.width as usize, info.height as usize)
    }

    #[test]
    fn the_poster_has_a_white_card_where_the_code_goes() {
        let (rgb, width, height) = poster().unwrap();
        assert_eq!((width, height), (1600, 900));
        assert!(CARD_X + CARD_SIDE <= width && CARD_Y + CARD_SIDE <= height);
        // The card's rounded corners stay out of the code's square: its
        // centre and an inner corner are white.
        for (x, y) in [(CARD_X + 300, CARD_Y + 300), (CARD_X + 30, CARD_Y + 30)] {
            assert_eq!(
                &rgb[(y * width + x) * 3..(y * width + x) * 3 + 3],
                &[0xFF; 3]
            );
        }
    }

    #[test]
    fn an_invite_lands_in_the_card_with_a_quiet_zone() {
        let url = format!("https://tahtapilot.example/i/{}", "A".repeat(43));
        let (rgb, width, height) = decode(png(&url).unwrap());
        assert_eq!((width, height), (1600, 900));
        let span = QrCode::new(&url).unwrap().width() + 2 * QUIET;
        let scale = CARD_SIDE / span;
        assert!(scale >= 8, "readable from across the room");
        let left = CARD_X + (CARD_SIDE - span * scale) / 2;
        let top = CARD_Y + (CARD_SIDE - span * scale) / 2;
        let at = |x: usize, y: usize| &rgb[(y * width + x) * 3..(y * width + x) * 3 + 3];
        // The quiet zone's top band is white, the finder pattern's corner is ink.
        for y in top..top + QUIET * scale {
            for x in left..left + span * scale {
                assert_eq!(at(x, y), &[0xFF; 3]);
            }
        }
        assert_eq!(at(left + QUIET * scale, top + QUIET * scale), &INK);
    }

    #[test]
    fn too_long_text_is_refused() {
        assert!(png(&"x".repeat(5000)).is_err());
        assert!(png(&"x".repeat(600)).is_err(), "too dense for the card");
    }
}
